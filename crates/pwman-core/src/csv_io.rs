//! Import from / export to CSV files produced by browsers and other password managers.
//!
//! Recognises the column names used by Chrome, Edge, Firefox, Brave, Bitwarden, LastPass,
//! 1Password, KeePass/KeePassXC, Proton Pass, Dashlane and generic files.

use std::path::Path;

use serde::Serialize;
use time::OffsetDateTime;

use crate::models::{
    CustomField, Entry, TEMPLATES, format_iso, normalize_folder, normalize_template, now_iso, parse_iso, parse_tags,
};
use crate::{templates, totp, tr};

const COLUMN_ALIASES: &[(&str, &[&str])] = &[
    ("title", &["title", "name", "account", "website name", "item name", "entry"]),
    (
        "url",
        &["url", "login_uri", "login uri", "website", "web site", "uri", "urls", "login url", "hostname", "origin"],
    ),
    (
        "username",
        &[
            "username",
            "login_username",
            "login username",
            "user name",
            "login",
            "email",
            "user",
            "e-mail",
            "username/email",
        ],
    ),
    ("password", &["password", "login_password", "login password", "pass"]),
    ("notes", &["notes", "note", "extra", "comments", "comment"]),
    (
        "totp",
        &[
            "totp",
            "login_totp",
            "otpauth",
            "otp",
            "2fa",
            "one-time password",
            "otp secret",
            "otpurl",
            "otp url",
            "otp_url",
        ],
    ),
    ("favorite", &["favorite", "favourite", "fav"]),
    (
        "password_changed",
        &["timepasswordchanged", "password changed", "last modified", "modified", "lastmodified", "modifytime"],
    ),
    ("created", &["timecreated", "created", "creation time", "createtime"]),
    ("folder", &["folder", "group", "grouping", "category", "path", "folder name", "vault"]),
    ("tags", &["tags", "tag", "labels", "keywords"]),
    ("fields", &["fields", "custom fields", "custom_fields", "extra fields"]),
    ("type", &["type", "item type", "entry type", "kind"]),
    ("archived", &["archived", "archived_at", "archived at"]),
];

/// Custom fields whose name looks like one of these are imported as hidden values.
const SECRET_FIELD_WORDS: &[&str] = &[
    "pin",
    "password",
    "passcode",
    "secret",
    "answer",
    "cvv",
    "cvc",
    "security code",
    "private",
    "token",
    "key",
    "seed",
    "recovery",
];

pub const EXPORT_COLUMNS: [&str; 14] = [
    "title",
    "username",
    "password",
    "url",
    "notes",
    "totp",
    "favorite",
    "folder",
    "tags",
    "fields",
    "created",
    "password_changed",
    "type",
    "archived",
];

#[derive(Debug, Default, Serialize)]
pub struct ImportResult {
    pub entries: Vec<Entry>,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

fn map_columns(header: &[String]) -> Vec<(&'static str, usize)> {
    let normalized: Vec<String> =
        header.iter().map(|h| h.trim().trim_start_matches('\u{feff}').trim().to_lowercase()).collect();
    let mut mapping = Vec::new();
    for (field, aliases) in COLUMN_ALIASES {
        if let Some(idx) = aliases.iter().find_map(|a| normalized.iter().position(|h| h == a)) {
            mapping.push((*field, idx));
        }
    }
    mapping
}

/// Timestamps: unix seconds or milliseconds (Firefox), or ISO 8601.
fn parse_time(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if value.bytes().all(|b| b.is_ascii_digit()) {
        let num: i64 = value.parse().ok()?;
        let seconds = if num > 100_000_000_000 { num / 1000 } else { num };
        return OffsetDateTime::from_unix_timestamp(seconds).ok().map(format_iso);
    }
    parse_iso(value).map(format_iso)
}

fn title_from_url(url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    let full = if url.contains("://") { url.to_string() } else { format!("https://{url}") };
    let host = url::Url::parse(&full).ok().and_then(|u| u.host_str().map(str::to_lowercase));
    let host = host.unwrap_or_else(|| url.to_string());
    host.strip_prefix("www.").unwrap_or(&host).trim().to_string()
}

/// Bitwarden-style custom fields: one `name: value` per line. A field is hidden if the
/// entry type says so (a card's "Card number") or its name sounds secret ("PIN").
fn parse_fields(text: &str, template: &str) -> Vec<CustomField> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let (name, value) = line.split_once(':').unwrap_or(("Field", line));
            let name = if name.trim().is_empty() { "Field" } else { name.trim() };
            let lowered = name.to_lowercase();
            let hidden =
                templates::is_hidden_field(template, name) || SECRET_FIELD_WORDS.iter().any(|w| lowered.contains(w));
            CustomField::new(name, value.trim(), hidden)
        })
        .collect()
}

/// Entry type from another program's "type" column; types PwMan doesn't know become logins.
fn import_template(value: &str) -> String {
    let id = normalize_template(value);
    if TEMPLATES.contains(&id.as_str()) { id } else { String::new() }
}

/// "archived" column: a timestamp, or any yes-like value.
fn parse_archived(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() || ["0", "false", "no", "n"].contains(&value.to_lowercase().as_str()) {
        return String::new();
    }
    parse_time(value).unwrap_or_else(now_iso)
}

/// KeePass(XC) exports start every group with the root group's name ("Root/Work").
/// If every folder shares the same first component and none is empty, drop it.
fn strip_common_root(entries: &mut [Entry]) {
    if entries.len() < 2 {
        return;
    }
    let firsts: Vec<&str> = entries.iter().map(|e| e.folder.split('/').next().unwrap_or("")).collect();
    let root = firsts[0].to_string();
    if root.is_empty() || firsts.iter().any(|f| *f != root) {
        return;
    }
    if ["root", "passwords", "keepass", "database", "all"].contains(&root.to_lowercase().as_str()) {
        for e in entries.iter_mut() {
            e.folder = normalize_folder(&e.folder[root.len()..]);
        }
    }
}

/// Pick the delimiter that appears most in the header line (outside quotes).
fn sniff_delimiter(text: &str) -> u8 {
    let mut counts = [(b',', 0usize), (b';', 0), (b'\t', 0)];
    let mut in_quotes = false;
    for b in text.bytes() {
        match b {
            b'"' => in_quotes = !in_quotes,
            b'\n' | b'\r' if !in_quotes => break,
            _ if !in_quotes => {
                for c in counts.iter_mut() {
                    if c.0 == b {
                        c.1 += 1;
                    }
                }
            }
            _ => {}
        }
    }
    counts.iter().max_by_key(|c| c.1).filter(|c| c.1 > 0).map_or(b',', |c| c.0)
}

pub fn parse_csv_text(text: &str) -> Result<ImportResult, String> {
    let mut result = ImportResult::default();
    let text = text.trim_start_matches('\u{feff}');
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(sniff_delimiter(text))
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut rows: Vec<Vec<String>> = Vec::new();
    for (i, record) in reader.records().enumerate() {
        let record =
            record.map_err(|e| tr!("The file couldn't be read as CSV (row {row}): {error}", row = i + 1, error = e))?;
        rows.push(record.iter().map(str::to_string).collect());
    }
    let Some(header) = rows.first() else {
        result.warnings.push(tr!("The file is empty."));
        return Ok(result);
    };
    let mapping = map_columns(header);
    if !mapping.iter().any(|(f, _)| *f == "password") {
        return Err(tr!("Couldn't find a “password” column. Supported exports: Chrome, Edge, Firefox, Bitwarden, \
             LastPass, 1Password, KeePass(XC), Proton Pass, Dashlane."));
    }
    let cell = |row: &[String], field: &str| -> String {
        mapping
            .iter()
            .find(|(f, _)| *f == field)
            .and_then(|(_, idx)| row.get(*idx))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    for (i, row) in rows.iter().enumerate().skip(1) {
        let line_no = i + 1;
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let password = cell(row, "password");
        let username = cell(row, "username");
        let url = cell(row, "url");
        let notes = cell(row, "notes");
        let fields_text = cell(row, "fields");
        let mut title = cell(row, "title");
        let mut template = import_template(&cell(row, "type"));
        if password.is_empty() && username.is_empty() && url.is_empty() {
            // Nothing to log in with: keep it only if it holds something (a note, card details...).
            if title.is_empty() || (notes.is_empty() && fields_text.is_empty()) {
                result.skipped += 1;
                continue;
            }
            if template.is_empty() {
                template = "note".into();
            }
        }
        if title.is_empty() {
            title = title_from_url(&url);
        }
        if title.is_empty() {
            title = username.clone();
        }
        if title.is_empty() {
            title = tr!("Imported entry {line}", line = line_no);
        }
        let changed = parse_time(&cell(row, "password_changed")).unwrap_or_else(now_iso);
        let created = parse_time(&cell(row, "created")).unwrap_or_else(|| changed.clone());
        let mut entry = Entry {
            username,
            password,
            url,
            notes,
            favorite: ["1", "true", "yes", "x", "*"].contains(&cell(row, "favorite").to_lowercase().as_str()),
            created_at: created,
            password_changed_at: changed,
            folder: normalize_folder(&cell(row, "folder")),
            tags: parse_tags(&cell(row, "tags")),
            fields: parse_fields(&fields_text, &template),
            archived_at: parse_archived(&cell(row, "archived")),
            template,
            ..Entry::new(title)
        };
        let secret = cell(row, "totp");
        if !secret.is_empty() {
            match totp::parse_any(&secret) {
                Ok(mut configs) => entry.totp = Some(configs.remove(0)),
                Err(e) => result.warnings.push(tr!(
                    "Line {line} ({title}): 2FA not imported - {error}",
                    line = line_no,
                    title = entry.title,
                    error = e
                )),
            }
        }
        result.entries.push(entry);
    }
    strip_common_root(&mut result.entries);
    Ok(result)
}

/// Decode a file's bytes: UTF-8 (with or without BOM), UTF-16 with BOM, else Windows-1252.
pub fn decode_text(raw: &[u8]) -> String {
    if let Some((encoding, bom_len)) = encoding_rs::Encoding::for_bom(raw) {
        let (text, _) = encoding.decode_without_bom_handling(&raw[bom_len..]);
        return text.into_owned();
    }
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(raw).0.into_owned(),
    }
}

pub fn parse_csv_file(path: &Path) -> Result<ImportResult, String> {
    let raw =
        std::fs::read(path).map_err(|e| tr!("Couldn't read {file}: {error}", file = path.display(), error = e))?;
    parse_csv_text(&decode_text(&raw))
}

pub fn export_csv_text(entries: &[Entry]) -> String {
    let mut writer = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(Vec::new());
    writer.write_record(EXPORT_COLUMNS).expect("in-memory write");
    for e in entries {
        let totp = e
            .totp
            .as_ref()
            .map(|t| totp::to_otpauth_uri(t, if e.username.is_empty() { &e.title } else { &e.username }));
        let fields: Vec<String> = e.fields.iter().map(|f| format!("{}: {}", f.name, f.value)).collect();
        writer
            .write_record([
                e.title.as_str(),
                &e.username,
                &e.password,
                &e.url,
                &e.notes,
                totp.as_deref().unwrap_or(""),
                if e.favorite { "1" } else { "" },
                &e.folder,
                &e.tags.join(", "),
                &fields.join("\n"),
                &e.created_at,
                &e.password_changed_at,
                &e.template,
                &e.archived_at,
            ])
            .expect("in-memory write");
    }
    String::from_utf8(writer.into_inner().expect("in-memory flush")).expect("CSV of UTF-8 strings is UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "name,url,username,password,note\n\
        github.com,https://github.com/login,alex,gh-pass,\n\
        ,https://www.example.org/,sam,ex-pass,some note\n";

    const FIREFOX: &str = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\"timeCreated\",\"timeLastUsed\",\"timePasswordChanged\"\n\
        \"https://accounts.google.com\",\"kim@example.com\",\"g-pass\",,\"https://accounts.google.com\",\"{x}\",\"1600000000000\",\"1600000000000\",\"1650000000000\"\n";

    const BITWARDEN: &str = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
        ,1,login,Bank,,,0,https://bank.example,dana,b-pass,otpauth://totp/Bank:dana?secret=JBSWY3DPEHPK3PXP&issuer=Bank\n\
        ,,login,Broken2FA,,,0,https://x.example,erin,x-pass,not-a-secret!!\n";

    const KEEPASS_SEMICOLON: &str = "Title;Username;Password;URL;Notes\nRouter;admin;r-pass;http://192.168.0.1;\n";

    const KEEPASSXC: &str = "\"Group\",\"Title\",\"Username\",\"Password\",\"URL\",\"Notes\",\"TOTP\",\"Icon\",\"Last Modified\",\"Created\"\n\
        \"Root/Work\",\"VPN\",\"me\",\"v-pass\",\"\",\"\",\"\",\"0\",\"2024-01-02T10:00:00Z\",\"2023-01-02T10:00:00Z\"\n\
        \"Root/Personal/Banks\",\"Bank\",\"me\",\"b-pass\",\"\",\"\",\"\",\"0\",\"2024-01-02T10:00:00Z\",\"2023-01-02T10:00:00Z\"\n";

    const BITWARDEN_FIELDS: &str = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
        Finance,,login,Card,,\"PIN: 4321\nBranch: Downtown\",0,,,c-pass,\n";

    const ONEPASSWORD: &str = "Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes\n\
        Mail,https://mail.example,me,m-pass,,,,\"work, email\",\n";

    #[test]
    fn chrome() {
        let res = parse_csv_text(CHROME).unwrap();
        let got: Vec<(&str, &str, &str)> =
            res.entries.iter().map(|e| (e.title.as_str(), e.username.as_str(), e.password.as_str())).collect();
        assert_eq!(got, [("github.com", "alex", "gh-pass"), ("example.org", "sam", "ex-pass")]);
        assert_eq!(res.entries[1].notes, "some note");
    }

    #[test]
    fn firefox_timestamps() {
        let res = parse_csv_text(FIREFOX).unwrap();
        let e = &res.entries[0];
        assert_eq!((e.title.as_str(), e.password.as_str()), ("accounts.google.com", "g-pass"));
        assert!(e.password_changed_at.starts_with("2022-04-15"), "{}", e.password_changed_at);
        assert!(e.created_at.starts_with("2020-09-13"), "{}", e.created_at);
    }

    #[test]
    fn bitwarden_with_totp_and_warning() {
        let res = parse_csv_text(BITWARDEN).unwrap();
        let (bank, broken) = (&res.entries[0], &res.entries[1]);
        assert!(bank.favorite);
        let t = bank.totp.as_ref().unwrap();
        assert_eq!((t.secret.as_str(), t.issuer.as_str()), ("JBSWY3DPEHPK3PXP", "Bank"));
        assert!(broken.totp.is_none());
        assert_eq!(res.warnings.len(), 1);
    }

    #[test]
    fn semicolon_delimiter() {
        let res = parse_csv_text(KEEPASS_SEMICOLON).unwrap();
        let e = &res.entries[0];
        assert_eq!(
            (e.title.as_str(), e.username.as_str(), e.password.as_str(), e.url.as_str()),
            ("Router", "admin", "r-pass", "http://192.168.0.1")
        );
    }

    #[test]
    fn missing_password_column() {
        assert!(parse_csv_text("a,b\n1,2\n").is_err());
        assert!(parse_csv_text("").unwrap().entries.is_empty());
    }

    #[test]
    fn export_import_roundtrip() {
        let entries = parse_csv_text(BITWARDEN).unwrap().entries;
        let again = parse_csv_text(&export_csv_text(&entries)).unwrap().entries;
        let key = |e: &Entry| (e.title.clone(), e.password.clone(), e.favorite);
        assert_eq!(again.iter().map(key).collect::<Vec<_>>(), entries.iter().map(key).collect::<Vec<_>>());
        assert_eq!(again[0].totp, entries[0].totp);
        assert_eq!(again[0].password_changed_at, entries[0].password_changed_at);
    }

    #[test]
    fn keepassxc_groups_become_folders() {
        let res = parse_csv_text(KEEPASSXC).unwrap();
        assert_eq!(res.entries[0].folder, "Work");
        assert_eq!(res.entries[1].folder, "Personal/Banks");
        assert!(res.entries[1].password_changed_at.starts_with("2024-01-02"));
    }

    #[test]
    fn bitwarden_folder_and_custom_fields() {
        let res = parse_csv_text(BITWARDEN_FIELDS).unwrap();
        let card = &res.entries[0];
        assert_eq!(card.folder, "Finance");
        let fields: Vec<(&str, &str, bool)> =
            card.fields.iter().map(|f| (f.name.as_str(), f.value.as_str(), f.hidden)).collect();
        assert_eq!(fields, [("PIN", "4321", true), ("Branch", "Downtown", false)]);
    }

    #[test]
    fn tags_column() {
        let res = parse_csv_text(ONEPASSWORD).unwrap();
        assert_eq!(res.entries[0].tags, ["work", "email"]);
    }

    #[test]
    fn export_keeps_folders_tags_fields() {
        let mut entries = parse_csv_text(BITWARDEN_FIELDS).unwrap().entries;
        entries[0].tags = vec!["money".into(), "cards".into()];
        let again = parse_csv_text(&export_csv_text(&entries)).unwrap().entries;
        assert_eq!(again[0].folder, "Finance");
        assert_eq!(again[0].tags, ["money", "cards"]);
        let fields: Vec<(&str, &str)> = again[0].fields.iter().map(|f| (f.name.as_str(), f.value.as_str())).collect();
        assert_eq!(fields, [("PIN", "4321"), ("Branch", "Downtown")]);
    }

    const BITWARDEN_TYPES: &str = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
        ,,note,Safe,Combination 12-34-56,,0,,,,\n\
        ,,card,Visa,,\"Card number: 4111 1111 1111 1111\nExpiry date: 12/29\",0,,,,\n\
        ,,sshkey,Deploy key,key text,,0,,,,\n\
        ,,login,Empty,,,0,,,,\n";

    #[test]
    fn titles_from_urls() {
        assert_eq!(title_from_url("https://www.Example.com/login"), "example.com");
        assert_eq!(title_from_url("accounts.example.org"), "accounts.example.org");
        // Found by fuzzing: an unparsable URL gave a title with a leading tab, which changed on re-import.
        assert_eq!(title_from_url("www.\tx y"), "x y");
    }

    #[test]
    fn entry_types_and_archive() {
        let res = parse_csv_text(BITWARDEN_TYPES).unwrap();
        let got: Vec<(&str, &str)> = res.entries.iter().map(|e| (e.title.as_str(), e.template.as_str())).collect();
        // Unknown types become notes or logins; rows with nothing in them are skipped.
        assert_eq!(got, [("Safe", "note"), ("Visa", "card"), ("Deploy key", "note")]);
        assert_eq!(res.skipped, 1);
        let card = &res.entries[1];
        assert!(card.fields[0].hidden, "a card number is hidden");
        assert!(!card.fields[1].hidden);

        let mut entries = res.entries;
        entries[0].archived_at = "2026-03-04T05:06:07Z".into();
        let again = parse_csv_text(&export_csv_text(&entries)).unwrap().entries;
        assert_eq!(again[0].archived_at, "2026-03-04T05:06:07Z");
        assert_eq!(again[1].template, "card");
        assert!(!again[1].is_archived());
        assert_eq!(parse_archived("yes").len(), now_iso().len());
        assert_eq!(parse_archived("false"), "");
    }

    #[test]
    fn encodings() {
        let utf8_bom = [b"\xef\xbb\xbf".as_slice(), "name,password\nCaf\u{e9},p\n".as_bytes()].concat();
        assert_eq!(parse_csv_text(&decode_text(&utf8_bom)).unwrap().entries[0].title, "Caf\u{e9}");
        let cp1252 = b"name,password\nCaf\xe9,p\n";
        assert_eq!(parse_csv_text(&decode_text(cp1252)).unwrap().entries[0].title, "Caf\u{e9}");
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "name\tpassword\r\nCaf\u{e9}\tp\r\n".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        let res = parse_csv_text(&decode_text(&utf16)).unwrap();
        assert_eq!((res.entries[0].title.as_str(), res.entries[0].password.as_str()), ("Caf\u{e9}", "p"));
    }
}
