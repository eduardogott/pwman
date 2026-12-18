//! Data model for vault entries and vault-level settings.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{Date, OffsetDateTime, PrimitiveDateTime, UtcOffset};
use zeroize::Zeroize;

pub const PASSWORD_HISTORY_LIMIT: usize = 20;
pub const FOLDER_SEP: char = '/';

// --------------------------------------------------------------------------- time helpers

/// The current UTC time, to the second, as RFC 3339 (`2026-01-02T03:04:05Z`).
pub fn now_iso() -> String {
    format_iso(OffsetDateTime::now_utc())
}

pub fn format_iso(dt: OffsetDateTime) -> String {
    let dt = dt.to_offset(UtcOffset::UTC).replace_nanosecond(0).unwrap_or(dt);
    dt.format(&Rfc3339).unwrap_or_default()
}

/// Lenient ISO 8601 parsing. Values without a time zone are taken as UTC. Only years 1 to 9999
/// (in UTC) are accepted, since those are the ones [`format_iso`] can write back.
pub fn parse_iso(value: &str) -> Option<OffsetDateTime> {
    parse_iso_any(value).filter(|dt| (1..=9999).contains(&dt.to_offset(UtcOffset::UTC).year()))
}

fn parse_iso_any(value: &str) -> Option<OffsetDateTime> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let mut candidates = vec![value.to_string()];
    if value.len() > 10 && value.as_bytes()[10] == b' ' {
        candidates.push(format!("{}T{}", &value[..10], &value[11..]));
    }
    for c in &candidates {
        if let Ok(dt) = OffsetDateTime::parse(c, &Rfc3339) {
            return Some(dt);
        }
    }
    let naive_formats = [
        format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond]"),
        format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]"),
        format_description!("[year]-[month]-[day]T[hour]:[minute]"),
    ];
    for c in &candidates {
        for fmt in naive_formats {
            if let Ok(dt) = PrimitiveDateTime::parse(c, fmt) {
                return Some(dt.assume_utc());
            }
        }
    }
    Date::parse(value, format_description!("[year]-[month]-[day]")).ok().map(|d| d.midnight().assume_utc())
}

/// Whole days between `value` and `now` (never negative).
pub fn age_in_days(value: &str, now: OffsetDateTime) -> Option<i64> {
    let dt = parse_iso(value)?;
    Some((now - dt).whole_days().max(0))
}

// --------------------------------------------------------------------------- folders & tags

/// `"  Work / Servers/ "` -> `"Work/Servers"`. Backslashes count as separators too.
pub fn normalize_folder(path: &str) -> String {
    path.replace('\\', "/")
        .split(FOLDER_SEP)
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// `"a/b/c"` -> `["a", "a/b", "a/b/c"]`.
pub fn folder_ancestors(path: &str) -> Vec<String> {
    if path.is_empty() {
        return Vec::new();
    }
    let parts: Vec<&str> = path.split(FOLDER_SEP).collect();
    (1..=parts.len()).map(|i| parts[..i].join("/")).collect()
}

/// True if `entry_folder` is `folder` or one of its sub-folders.
pub fn in_folder(entry_folder: &str, folder: &str) -> bool {
    entry_folder == folder
        || (entry_folder.len() > folder.len()
            && entry_folder.starts_with(folder)
            && entry_folder[folder.len()..].starts_with(FOLDER_SEP))
}

pub fn fold(s: &str) -> String {
    s.to_lowercase()
}

/// Clean a list of tags (each may itself be comma/semicolon separated); case-insensitive de-dup.
pub fn normalize_tags<S: AsRef<str>>(tags: &[S]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in tags {
        for piece in raw.as_ref().split([',', ';']) {
            let tag = piece.split_whitespace().collect::<Vec<_>>().join(" ");
            let tag = tag.trim_start_matches(|c: char| c == '#' || c.is_whitespace()).trim_end().to_string();
            if !tag.is_empty() && !out.iter().any(|t| fold(t) == fold(&tag)) {
                out.push(tag);
            }
        }
    }
    out
}

/// Parse a comma/semicolon separated tag string.
pub fn parse_tags(text: &str) -> Vec<String> {
    normalize_tags(&[text])
}

// --------------------------------------------------------------------------- entries

fn default_algorithm() -> String {
    "SHA1".into()
}
fn default_digits() -> u32 {
    6
}
fn default_period() -> u32 {
    30
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpConfig {
    /// Base32, normalised (upper case, no spaces/padding).
    pub secret: String,
    #[serde(default = "default_algorithm")]
    pub algorithm: String,
    #[serde(default = "default_digits")]
    pub digits: u32,
    #[serde(default = "default_period")]
    pub period: u32,
    #[serde(default)]
    pub issuer: String,
    #[serde(default)]
    pub account: String,
}

impl TotpConfig {
    pub fn new(secret: impl Into<String>) -> Self {
        Self {
            secret: secret.into(),
            algorithm: default_algorithm(),
            digits: 6,
            period: 30,
            issuer: String::new(),
            account: String::new(),
        }
    }
}

/// An extra named value on an entry, e.g. a PIN or a security question answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomField {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: String,
    /// Masked in the UI and treated like a password.
    #[serde(default)]
    pub hidden: bool,
}

impl CustomField {
    pub fn new(name: impl Into<String>, value: impl Into<String>, hidden: bool) -> Self {
        Self { name: name.into(), value: value.into(), hidden }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasswordHistoryItem {
    #[serde(default)]
    pub password: String,
    /// When this password stopped being the current one.
    #[serde(default)]
    pub changed_at: String,
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub totp: Option<TotpConfig>,
    pub favorite: bool,
    /// `""` = no folder; nested folders use `/` (`Work/Servers`).
    pub folder: String,
    pub tags: Vec<String>,
    pub fields: Vec<CustomField>,
    pub created_at: String,
    pub updated_at: String,
    pub password_changed_at: String,
    pub password_history: Vec<PasswordHistoryItem>,
    /// Entry type ("" = login, otherwise e.g. `card`, `wifi`, `note`); see [`TEMPLATES`].
    #[serde(skip_serializing_if = "String::is_empty")]
    pub template: String,
    /// When the entry was archived ("" = active). Entries are archived, never deleted.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub archived_at: String,
    /// Keys written by newer versions, preserved untouched.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Entry types the UI knows. Unknown ids from newer versions are kept as they are.
pub const TEMPLATES: &[&str] = &["login", "card", "wifi", "note", "identity", "bank", "server", "license"];

/// Entry types that can't have a 2FA code (not listed as "without 2FA" in the report).
const NO_TOTP_TEMPLATES: &[&str] = &["card", "wifi", "note", "identity", "license"];

/// Clean an entry type id: lower-case `a-z`, `0-9`, `-`, at most 24 characters; "login" becomes "".
pub fn normalize_template(id: &str) -> String {
    let clean: String = id
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == '_' || c == ' ' { '-' } else { c })
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .take(24)
        .collect();
    match clean.as_str() {
        "login" | "password" | "logins" => String::new(),
        "secure-note" | "securenote" | "notes" => "note".into(),
        "credit-card" | "creditcard" | "payment-card" | "cards" => "card".into(),
        "wi-fi" | "wireless" | "wireless-router" => "wifi".into(),
        "bank-account" | "bankaccount" => "bank".into(),
        "software-license" | "softwarelicense" => "license".into(),
        _ => clean,
    }
}

impl Default for Entry {
    fn default() -> Self {
        let now = now_iso();
        Self {
            id: new_id(),
            title: String::new(),
            username: String::new(),
            password: String::new(),
            url: String::new(),
            notes: String::new(),
            totp: None,
            favorite: false,
            folder: String::new(),
            tags: Vec::new(),
            fields: Vec::new(),
            created_at: now.clone(),
            updated_at: now.clone(),
            password_changed_at: now,
            password_history: Vec::new(),
            template: String::new(),
            archived_at: String::new(),
            extra: Map::new(),
        }
    }
}

impl Entry {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), ..Self::default() }
    }

    /// Clean up values loaded from disk or received from the UI.
    pub fn normalize(&mut self) {
        if self.id.trim().is_empty() {
            self.id = new_id();
        }
        self.folder = normalize_folder(&self.folder);
        self.tags = normalize_tags(&self.tags);
        self.template = normalize_template(&self.template);
        self.archived_at = self.archived_at.trim().to_string();
        if self.password_history.len() > PASSWORD_HISTORY_LIMIT {
            self.password_history.truncate(PASSWORD_HISTORY_LIMIT);
        }
    }

    /// Change the password, archiving the old one and resetting its age.
    pub fn set_password(&mut self, new_password: &str) {
        if new_password == self.password {
            return;
        }
        let old = std::mem::replace(&mut self.password, new_password.to_string());
        if !old.is_empty() {
            self.password_history.insert(0, PasswordHistoryItem { password: old, changed_at: now_iso() });
            for mut dropped in self.password_history.drain(PASSWORD_HISTORY_LIMIT.min(self.password_history.len())..) {
                dropped.password.zeroize();
            }
        }
        self.password_changed_at = now_iso();
    }

    pub fn touch(&mut self) {
        self.updated_at = now_iso();
    }

    pub fn is_archived(&self) -> bool {
        !self.archived_at.is_empty()
    }

    /// Whether this kind of entry can have a 2FA code (logins, bank accounts, servers...).
    pub fn supports_totp(&self) -> bool {
        !NO_TOTP_TEMPLATES.contains(&self.template.as_str())
    }

    pub fn password_age_days(&self, now: OffsetDateTime) -> Option<i64> {
        age_in_days(&self.password_changed_at, now)
    }

    /// Everything a search should match (hidden custom field values excluded), lower-cased.
    pub fn search_text(&self) -> String {
        let mut parts: Vec<&str> = vec![&self.title, &self.username, &self.url, &self.notes, &self.folder];
        parts.extend(self.tags.iter().map(String::as_str));
        for f in &self.fields {
            parts.push(&f.name);
            if !f.hidden {
                parts.push(&f.value);
            }
        }
        fold(&parts.join("\n"))
    }

    /// Overwrite secret values in memory (used when the vault locks).
    pub fn wipe(&mut self) {
        self.password.zeroize();
        self.notes.zeroize();
        self.username.zeroize();
        if let Some(t) = self.totp.as_mut() {
            t.secret.zeroize();
        }
        for f in &mut self.fields {
            f.value.zeroize();
        }
        for h in &mut self.password_history {
            h.password.zeroize();
        }
    }
}

// --------------------------------------------------------------------------- settings

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VaultSettings {
    /// 0 = never.
    pub auto_lock_minutes: u32,
    pub lock_on_minimize: bool,
    /// Windows: lock when the computer is locked.
    pub lock_on_system_lock: bool,
    /// 0 = never.
    pub clipboard_clear_seconds: u32,
    /// 0 = ignore password age.
    pub password_max_age_days: u32,
    /// Windows: hide the window from screenshots and screen sharing.
    pub screen_capture_protection: bool,
    pub backup_count: u32,
    /// Remind to save a backup copy (e.g. to a USB stick) after this many days; 0 = never.
    pub backup_reminder_days: u32,
    /// When "Save encrypted backup copy" last succeeded ("" = never).
    pub last_backup_copy: String,
    /// "Remind me later": no reminder before this time.
    pub backup_reminder_snoozed_until: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: 5,
            lock_on_minimize: false,
            lock_on_system_lock: true,
            clipboard_clear_seconds: 30,
            password_max_age_days: 365,
            screen_capture_protection: false,
            backup_count: 10,
            backup_reminder_days: 30,
            last_backup_copy: String::new(),
            backup_reminder_snoozed_until: String::new(),
            extra: Map::new(),
        }
    }
}

impl VaultSettings {
    /// Clamp values to sane ranges.
    pub fn sanitize(&mut self) {
        self.auto_lock_minutes = self.auto_lock_minutes.min(24 * 60);
        self.clipboard_clear_seconds = self.clipboard_clear_seconds.min(3600);
        self.password_max_age_days = self.password_max_age_days.min(10 * 365);
        self.backup_count = self.backup_count.min(100);
        self.backup_reminder_days = self.backup_reminder_days.min(10 * 365);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_tags() {
        assert_eq!(normalize_folder("  Work / Servers/ "), "Work/Servers");
        assert_eq!(normalize_folder("a\\b\\\\c"), "a/b/c");
        assert_eq!(folder_ancestors("a/b/c"), ["a", "a/b", "a/b/c"]);
        assert!(in_folder("a/b", "a") && in_folder("a", "a") && !in_folder("ab", "a"));
        assert_eq!(normalize_tags(&["#Work", "work", " two  words ", "x;y"]), ["Work", "two words", "x", "y"]);
        assert_eq!(parse_tags("work, email"), ["work", "email"]);
        // Found by fuzzing: "# #x" left a "#" behind, so cleaning twice gave a different tag.
        assert_eq!(parse_tags("# #x"), ["x"]);
    }

    #[test]
    fn password_history() {
        let mut e = Entry { password: "one".into(), ..Entry::new("t") };
        e.set_password("two");
        e.set_password("two"); // unchanged -> no new history entry
        e.set_password("three");
        let hist: Vec<&str> = e.password_history.iter().map(|h| h.password.as_str()).collect();
        assert_eq!(hist, ["two", "one"]);
        for i in 0..30 {
            e.set_password(&format!("p{i}"));
        }
        assert_eq!(e.password_history.len(), PASSWORD_HISTORY_LIMIT);
    }

    #[test]
    fn iso_parsing() {
        let t = parse_iso("2024-01-02T10:00:00Z").unwrap();
        assert_eq!(format_iso(t), "2024-01-02T10:00:00Z");
        assert_eq!(format_iso(parse_iso("2024-01-02 10:00:00").unwrap()), "2024-01-02T10:00:00Z");
        assert_eq!(format_iso(parse_iso("2024-01-02T12:00:00+02:00").unwrap()), "2024-01-02T10:00:00Z");
        assert_eq!(format_iso(parse_iso("2024-01-02").unwrap()), "2024-01-02T00:00:00Z");
        assert_eq!(format_iso(parse_iso("2024-01-02T10:00:00.123456").unwrap()), "2024-01-02T10:00:00Z");
        assert!(parse_iso("yesterday").is_none());
        // Found by fuzzing: years RFC 3339 can't write were accepted and then saved as "".
        assert!(parse_iso("-2024-03-02T12:00").is_none());
        assert!(parse_iso("+12024-03-02").is_none());
        assert!(parse_iso("0001-01-01T00:30:00+01:00").is_none());
        assert_eq!(format_iso(parse_iso("9999-12-31T23:59:59Z").unwrap()), "9999-12-31T23:59:59Z");
        let now = parse_iso("2024-01-12T09:00:00Z").unwrap();
        assert_eq!(age_in_days("2024-01-02T10:00:00Z", now), Some(9));
        assert_eq!(age_in_days("2030-01-01", now), Some(0));
    }

    #[test]
    fn unknown_fields_roundtrip() {
        let e: Entry = serde_json::from_str(r#"{"title":"t","future_field":[1,2]}"#).unwrap();
        assert_eq!(e.title, "t");
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["future_field"], serde_json::json!([1, 2]));
        let s: VaultSettings = serde_json::from_str(r#"{"auto_lock_minutes":9,"new_thing":true}"#).unwrap();
        assert_eq!(s.auto_lock_minutes, 9);
        assert_eq!(s.backup_count, 10);
        assert_eq!(serde_json::to_value(&s).unwrap()["new_thing"], true);
    }

    #[test]
    fn unknown_values_survive_saving() {
        // Found by fuzzing: without exact float parsing, unknown numbers drifted on every save.
        let mut s = VaultSettings::default();
        s.extra.insert("future_option".into(), serde_json::json!(3.657777777777777e54_f64));
        let again: VaultSettings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, again);
    }

    #[test]
    fn templates() {
        assert_eq!(normalize_template("Login"), "");
        assert_eq!(normalize_template(" Credit Card "), "card");
        assert_eq!(normalize_template("Wi-Fi"), "wifi");
        assert_eq!(normalize_template("secure_note"), "note");
        assert_eq!(normalize_template("Bank Account"), "bank");
        assert_eq!(normalize_template("future-type!"), "future-type");
        assert_eq!(normalize_template(&"x".repeat(100)).len(), 24);
        for t in TEMPLATES {
            let n = normalize_template(t);
            assert_eq!(normalize_template(&n), n);
        }
        let mut e: Entry =
            serde_json::from_str(r#"{"title":"t","template":"WiFi","archived_at":" 2026-01-01 "}"#).unwrap();
        e.normalize();
        assert_eq!(e.template, "wifi");
        assert!(e.is_archived() && !e.supports_totp());
        assert_eq!(e.archived_at, "2026-01-01");
        // Logins don't store the template or archive keys at all.
        let v = serde_json::to_value(Entry::new("x")).unwrap();
        assert!(v.get("template").is_none() && v.get("archived_at").is_none());
        assert!(Entry::new("x").supports_totp());
    }

    #[test]
    fn search_text_hides_hidden_fields() {
        let e = Entry {
            fields: vec![CustomField::new("PIN", "1234", true), CustomField::new("Port", "22", false)],
            ..Entry::new("Server")
        };
        let text = e.search_text();
        assert!(text.contains("pin") && text.contains("22") && !text.contains("1234"));
    }
}
