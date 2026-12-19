//! Data sent to the web UI. Passwords, hidden custom fields and 2FA secrets are left out:
//! they cross to the UI only when the user reveals or edits them.

use std::collections::{HashMap, HashSet};

use pwman_core::analysis::{self, SecurityReport};
use pwman_core::i18n::tr;
use pwman_core::models::{CustomField, Entry, TotpConfig, VaultSettings, age_in_days, in_folder, parse_iso};
use pwman_core::strength::StrengthReport;
use pwman_core::{Vault, totp, tr, trn};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

pub fn host_of(url: &str) -> String {
    let url = url.trim();
    if url.is_empty() {
        return String::new();
    }
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let host = host.to_lowercase();
    host.strip_prefix("www.").map(str::to_string).unwrap_or(host)
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

#[derive(Serialize)]
pub struct EntrySummary {
    pub id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub host: String,
    pub favorite: bool,
    pub folder: String,
    pub tags: Vec<String>,
    pub has_totp: bool,
    pub has_password: bool,
    pub label: String,
    pub score: u32,
    pub weak: bool,
    pub reused: bool,
    pub old: bool,
    pub search: String,
    pub updated_at: String,
    pub template: String,
    pub archived: bool,
    pub archived_at: String,
}

#[derive(Serialize)]
pub struct FolderInfo {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub count: usize,
    pub has_children: bool,
}

#[derive(Serialize)]
pub struct TagInfo {
    pub name: String,
    pub count: usize,
}

#[derive(Serialize, Default)]
pub struct Counts {
    pub all: usize,
    pub favorites: usize,
    pub totp: usize,
    pub weak: usize,
    pub reused: usize,
    pub old: usize,
    pub no_folder: usize,
    pub archived: usize,
    /// Active entries per type id ("" = login).
    pub types: HashMap<String, usize>,
}

/// Should the UI remind the user to save a backup copy somewhere else?
#[derive(Serialize, Default)]
pub struct BackupStatus {
    pub due: bool,
    /// Days since the last backup copy, or `None` if there never was one.
    pub days_since: Option<i64>,
    pub last: String,
    /// The automatic backups folder (next to the vault).
    pub backups_dir: String,
}

/// Never backed up: remind after a week at most, so a new vault gets a copy early.
const FIRST_REMINDER_DAYS: u32 = 7;

pub fn backup_status(vault: &Vault, now: OffsetDateTime) -> BackupStatus {
    let s = &vault.settings;
    let days_since = (!s.last_backup_copy.is_empty()).then(|| age_in_days(&s.last_backup_copy, now)).flatten();
    let snoozed = parse_iso(&s.backup_reminder_snoozed_until).is_some_and(|t| t > now);
    let due = s.backup_reminder_days > 0
        && !snoozed
        && vault.active_entries().next().is_some()
        && match days_since {
            Some(days) => days >= i64::from(s.backup_reminder_days),
            None => age_in_days(vault.created(), now)
                .is_none_or(|age| age >= i64::from(s.backup_reminder_days.min(FIRST_REMINDER_DAYS))),
        };
    BackupStatus {
        due,
        days_since,
        last: s.last_backup_copy.clone(),
        backups_dir: vault.backup_dir().to_string_lossy().into_owned(),
    }
}

#[derive(Serialize)]
pub struct VaultView {
    pub name: String,
    pub path: String,
    pub entries: Vec<EntrySummary>,
    pub folders: Vec<FolderInfo>,
    pub tags: Vec<TagInfo>,
    pub counts: Counts,
    pub settings: VaultSettings,
    pub overall: u32,
    pub backup: BackupStatus,
}

pub fn report_for(vault: &Vault) -> SecurityReport {
    analysis::build_report(&vault.entries, vault.settings.password_max_age_days, OffsetDateTime::now_utc())
}

pub fn vault_view(vault: &Vault) -> VaultView {
    let report = report_for(vault);
    let weak: HashSet<&str> = report.weak.iter().map(String::as_str).collect();
    let reused: HashSet<&str> = report.reused.iter().map(String::as_str).collect();
    let old: HashSet<&str> = report.old.iter().map(String::as_str).collect();
    let mut entries: Vec<EntrySummary> = vault
        .entries
        .iter()
        .map(|e| {
            let r = report.reports.get(&e.id);
            EntrySummary {
                id: e.id.clone(),
                title: e.title.clone(),
                username: e.username.clone(),
                url: e.url.clone(),
                host: host_of(&e.url),
                favorite: e.favorite,
                folder: e.folder.clone(),
                tags: e.tags.clone(),
                has_totp: e.totp.is_some(),
                has_password: !e.password.is_empty(),
                label: r.map_or_else(|| "Empty".into(), |r| r.label.clone()),
                score: r.map_or(0, |r| r.score),
                weak: weak.contains(e.id.as_str()),
                reused: reused.contains(e.id.as_str()),
                old: old.contains(e.id.as_str()),
                search: e.search_text(),
                updated_at: e.updated_at.clone(),
                template: e.template.clone(),
                archived: e.is_archived(),
                archived_at: e.archived_at.clone(),
            }
        })
        .collect();
    entries.sort_by_cached_key(|e| (e.title.to_lowercase(), e.username.to_lowercase()));

    let all_folders = vault.all_folders();
    let folders = all_folders
        .iter()
        .map(|f| FolderInfo {
            path: f.clone(),
            name: f.rsplit('/').next().unwrap_or(f).to_string(),
            depth: f.matches('/').count(),
            count: vault.active_entries().filter(|e| !e.folder.is_empty() && in_folder(&e.folder, f)).count(),
            has_children: all_folders.iter().any(|c| c.len() > f.len() && in_folder(c, f)),
        })
        .collect();

    let mut tag_counts: HashMap<String, usize> = HashMap::new();
    for e in vault.active_entries() {
        for t in &e.tags {
            *tag_counts.entry(t.to_lowercase()).or_default() += 1;
        }
    }
    let tags = vault
        .all_tags()
        .into_iter()
        .map(|t| TagInfo { count: tag_counts.get(&t.to_lowercase()).copied().unwrap_or(0), name: t })
        .collect();

    let mut types: HashMap<String, usize> = HashMap::new();
    for e in vault.active_entries() {
        *types.entry(e.template.clone()).or_default() += 1;
    }
    let counts = Counts {
        all: vault.active_entries().count(),
        favorites: vault.active_entries().filter(|e| e.favorite).count(),
        totp: vault.active_entries().filter(|e| e.totp.is_some()).count(),
        weak: report.weak.len(),
        reused: report.reused.len(),
        old: report.old.len(),
        no_folder: vault.active_entries().filter(|e| e.folder.is_empty()).count(),
        archived: vault.entries.iter().filter(|e| e.is_archived()).count(),
        types,
    };

    VaultView {
        name: vault.path().file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        path: vault.path().to_string_lossy().into_owned(),
        entries,
        folders,
        tags,
        counts,
        settings: vault.settings.clone(),
        overall: report.overall,
        backup: backup_status(vault, OffsetDateTime::now_utc()),
    }
}

#[derive(Serialize)]
pub struct FieldView {
    pub index: usize,
    pub name: String,
    pub hidden: bool,
    /// `None` for hidden fields (fetch with `reveal`).
    pub value: Option<String>,
    pub length: usize,
}

#[derive(Serialize)]
pub struct TotpInfo {
    pub issuer: String,
    pub account: String,
    pub algorithm: String,
    pub digits: u32,
    pub period: u32,
}

#[derive(Serialize)]
pub struct EntryDetail {
    pub id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub host: String,
    pub notes: String,
    pub favorite: bool,
    pub folder: String,
    pub tags: Vec<String>,
    pub fields: Vec<FieldView>,
    pub password_length: usize,
    pub totp: Option<TotpInfo>,
    pub created_at: String,
    pub updated_at: String,
    pub password_changed_at: String,
    pub history_count: usize,
    pub report: Option<StrengthReport>,
    pub template: String,
    pub archived_at: String,
}

/// How many *other* active entries use this entry's password.
pub fn reuse_count(vault: &Vault, e: &Entry) -> usize {
    if e.password.is_empty() {
        return 0;
    }
    vault.active_entries().filter(|o| o.id != e.id && o.password == e.password).count()
}

pub fn entry_detail(vault: &Vault, e: &Entry) -> EntryDetail {
    let reused = reuse_count(vault, e);
    let report = (!e.password.is_empty())
        .then(|| analysis::rate_entry(e, vault.settings.password_max_age_days, reused, OffsetDateTime::now_utc()));
    EntryDetail {
        id: e.id.clone(),
        title: e.title.clone(),
        username: e.username.clone(),
        url: e.url.clone(),
        host: host_of(&e.url),
        notes: e.notes.clone(),
        favorite: e.favorite,
        folder: e.folder.clone(),
        tags: e.tags.clone(),
        fields: e
            .fields
            .iter()
            .enumerate()
            .map(|(index, f)| FieldView {
                index,
                name: f.name.clone(),
                hidden: f.hidden,
                value: (!f.hidden).then(|| f.value.clone()),
                length: char_len(&f.value),
            })
            .collect(),
        password_length: char_len(&e.password),
        totp: e.totp.as_ref().map(|t| TotpInfo {
            issuer: t.issuer.clone(),
            account: t.account.clone(),
            algorithm: t.algorithm.clone(),
            digits: t.digits,
            period: t.period,
        }),
        created_at: e.created_at.clone(),
        updated_at: e.updated_at.clone(),
        password_changed_at: e.password_changed_at.clone(),
        history_count: e.password_history.len(),
        report,
        template: e.template.clone(),
        archived_at: e.archived_at.clone(),
    }
}

/// Everything the entry editor needs (includes secrets).
#[derive(Serialize, Deserialize)]
pub struct EntryEdit {
    pub id: Option<String>,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub favorite: bool,
    pub folder: String,
    pub tags: Vec<String>,
    pub fields: Vec<CustomField>,
    /// otpauth:// URI or a base32 setup key; empty for none.
    pub totp: String,
    /// Entry type ("" = login).
    #[serde(default)]
    pub template: String,
}

impl EntryEdit {
    pub fn from_entry(e: &Entry) -> Self {
        Self {
            id: Some(e.id.clone()),
            title: e.title.clone(),
            username: e.username.clone(),
            password: e.password.clone(),
            url: e.url.clone(),
            notes: e.notes.clone(),
            favorite: e.favorite,
            folder: e.folder.clone(),
            tags: e.tags.clone(),
            fields: e.fields.clone(),
            totp: e.totp.as_ref().map(|t| totp::to_otpauth_uri(t, "")).unwrap_or_default(),
            template: e.template.clone(),
        }
    }
}

#[derive(Serialize)]
pub struct TotpPreview {
    pub uri: String,
    pub issuer: String,
    pub account: String,
    pub algorithm: String,
    pub digits: u32,
    pub period: u32,
    pub code: String,
    pub remaining: f64,
}

pub fn totp_preview(cfg: &TotpConfig) -> TotpPreview {
    let now = totp::unix_now();
    TotpPreview {
        uri: totp::to_otpauth_uri(cfg, ""),
        issuer: cfg.issuer.clone(),
        account: cfg.account.clone(),
        algorithm: cfg.algorithm.clone(),
        digits: cfg.digits,
        period: cfg.period,
        code: totp::generate_at(cfg, now as u64).unwrap_or_default(),
        remaining: totp::seconds_remaining(cfg, now),
    }
}

#[derive(Serialize)]
pub struct TotpCode {
    pub code: String,
    pub remaining: f64,
    pub period: u32,
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SecretRef {
    Username,
    Password,
    Url,
    Totp,
    Field { index: usize },
    History { index: usize },
}

#[derive(Serialize)]
pub struct HistoryItem {
    pub index: usize,
    pub changed_at: String,
    pub length: usize,
}

#[derive(Serialize)]
pub struct ReportItem {
    pub id: String,
    pub title: String,
    pub username: String,
    pub label: String,
    pub score: u32,
    pub quality: u32,
    pub detail: String,
}

#[derive(Serialize)]
pub struct ReportView {
    pub overall: u32,
    pub rated: usize,
    pub issue_count: usize,
    pub max_age_days: u32,
    pub weak: Vec<ReportItem>,
    pub reused: Vec<ReportItem>,
    pub old: Vec<ReportItem>,
    pub without_2fa: Vec<ReportItem>,
}

pub fn report_view(vault: &Vault) -> ReportView {
    let report = report_for(vault);
    let by_id: HashMap<&str, &Entry> = vault.entries.iter().map(|e| (e.id.as_str(), e)).collect();
    let item = |id: &String, detail: String| -> Option<ReportItem> {
        let e = by_id.get(id.as_str())?;
        let r = report.reports.get(id);
        Some(ReportItem {
            id: id.clone(),
            title: e.title.clone(),
            username: e.username.clone(),
            label: r.map_or_else(|| "Empty".into(), |r| r.label.clone()),
            score: r.map_or(0, |r| r.score),
            quality: r.map_or(0, |r| r.quality),
            detail,
        })
    };
    let mut weak: Vec<ReportItem> = report
        .weak
        .iter()
        .filter_map(|id| {
            let r = report.reports.get(id)?;
            item(id, tr!("{label} ({quality}/100)", label = tr(&r.label), quality = r.quality))
        })
        .collect();
    weak.sort_by_key(|i| i.quality);
    let reused = report
        .reused
        .iter()
        .filter_map(|id| {
            let me = by_id.get(id.as_str())?;
            let others: Vec<&str> = vault
                .active_entries()
                .filter(|o| o.id != *id && o.password == me.password)
                .map(|o| o.title.as_str())
                .collect();
            let titles = others.iter().take(3).copied().collect::<Vec<_>>().join(", ");
            let text = if others.len() > 3 {
                tr!("Also used by {titles} and {n} more", titles = titles, n = others.len() - 3)
            } else {
                tr!("Also used by {titles}", titles = titles)
            };
            item(id, text)
        })
        .collect();
    let mut old: Vec<(i64, ReportItem)> = report
        .old
        .iter()
        .filter_map(|id| {
            let days = report.reports.get(id)?.age_days?;
            Some((days, item(id, trn!("{n} day old", "{n} days old", days))?))
        })
        .collect();
    old.sort_by_key(|(days, _)| std::cmp::Reverse(*days));
    let old: Vec<ReportItem> = old.into_iter().map(|(_, i)| i).collect();
    let without_2fa = report
        .without_2fa
        .iter()
        .filter_map(|id| item(id, tr!("Turn on 2FA on the website if it's offered")))
        .collect();
    ReportView {
        overall: report.overall,
        rated: report.rated,
        issue_count: report.issue_count,
        max_age_days: vault.settings.password_max_age_days,
        weak,
        reused,
        old,
        without_2fa,
    }
}

#[derive(Serialize)]
pub struct ImportPreview {
    pub file_name: String,
    pub path: String,
    pub new_count: usize,
    pub with_2fa: usize,
    pub duplicates: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
    pub sample: Vec<ImportSample>,
}

#[derive(Serialize)]
pub struct ImportSample {
    pub title: String,
    pub username: String,
    pub folder: String,
    pub has_totp: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_reminder() {
        let dir = std::env::temp_dir().join(format!("pwman-dto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("v.pwm");
        let (mut vault, _) = Vault::create(&path, "pw", &pwman_core::crypto::KdfParams::fast_for_tests()).unwrap();
        let now = OffsetDateTime::now_utc();
        let later = |days: i64| now + time::Duration::days(days);
        assert!(!backup_status(&vault, later(100)).due, "an empty vault needs no reminder");
        vault.add(Entry::new("x"));
        assert!(!backup_status(&vault, now).due, "a brand new vault isn't nagged right away");
        assert!(backup_status(&vault, later(8)).due, "never backed up: remind after a week");
        vault.settings.last_backup_copy = pwman_core::models::format_iso(now);
        assert!(!backup_status(&vault, later(29)).due);
        let status = backup_status(&vault, later(30));
        assert!(status.due && status.days_since == Some(30));
        vault.settings.backup_reminder_snoozed_until = pwman_core::models::format_iso(later(37));
        assert!(!backup_status(&vault, later(36)).due && backup_status(&vault, later(38)).due);
        vault.settings.backup_reminder_days = 0;
        assert!(!backup_status(&vault, later(1000)).due);
        drop(vault);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hosts() {
        assert_eq!(host_of("https://www.Example.com/login?x=1"), "example.com");
        assert_eq!(host_of("bank.example"), "bank.example");
        assert_eq!(host_of("http://user@192.168.0.1:8080/"), "192.168.0.1:8080");
        assert_eq!(host_of(""), "");
    }
}
