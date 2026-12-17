//! Data sent to the web UI. Passwords, hidden custom fields and 2FA secrets are left out:
//! they cross to the UI only when the user reveals or edits them.

use std::collections::{HashMap, HashSet};

use pwman_core::analysis::{self, SecurityReport};
use pwman_core::models::{CustomField, Entry, TotpConfig, VaultSettings, in_folder};
use pwman_core::strength::StrengthReport;
use pwman_core::{Vault, totp};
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
            count: vault.entries.iter().filter(|e| !e.folder.is_empty() && in_folder(&e.folder, f)).count(),
            has_children: all_folders.iter().any(|c| c.len() > f.len() && in_folder(c, f)),
        })
        .collect();

    let mut tag_counts: HashMap<String, usize> = HashMap::new();
    for e in &vault.entries {
        for t in &e.tags {
            *tag_counts.entry(t.to_lowercase()).or_default() += 1;
        }
    }
    let tags = vault
        .all_tags()
        .into_iter()
        .map(|t| TagInfo { count: tag_counts.get(&t.to_lowercase()).copied().unwrap_or(0), name: t })
        .collect();

    let counts = Counts {
        all: vault.entries.len(),
        favorites: vault.entries.iter().filter(|e| e.favorite).count(),
        totp: vault.entries.iter().filter(|e| e.totp.is_some()).count(),
        weak: report.weak.len(),
        reused: report.reused.len(),
        old: report.old.len(),
        no_folder: vault.entries.iter().filter(|e| e.folder.is_empty()).count(),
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
}

pub fn entry_detail(vault: &Vault, e: &Entry) -> EntryDetail {
    let reused =
        vault.entries.iter().filter(|o| o.id != e.id && !e.password.is_empty() && o.password == e.password).count();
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
            item(id, format!("{} ({}/100)", r.label, r.quality))
        })
        .collect();
    weak.sort_by_key(|i| i.quality);
    let reused = report
        .reused
        .iter()
        .filter_map(|id| {
            let me = by_id.get(id.as_str())?;
            let others: Vec<&str> = vault
                .entries
                .iter()
                .filter(|o| o.id != *id && o.password == me.password)
                .map(|o| o.title.as_str())
                .collect();
            let mut text = others.iter().take(3).copied().collect::<Vec<_>>().join(", ");
            if others.len() > 3 {
                text.push_str(&format!(" and {} more", others.len() - 3));
            }
            item(id, format!("Also used by {text}"))
        })
        .collect();
    let mut old: Vec<ReportItem> = report
        .old
        .iter()
        .filter_map(|id| {
            let days = report.reports.get(id)?.age_days?;
            item(id, format!("{days} days old"))
        })
        .collect();
    old.sort_by_key(|i| std::cmp::Reverse(i.detail.split(' ').next().and_then(|d| d.parse::<i64>().ok()).unwrap_or(0)));
    let without_2fa = report
        .without_2fa
        .iter()
        .filter_map(|id| item(id, "Turn on 2FA on the website if it's offered".into()))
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
    fn hosts() {
        assert_eq!(host_of("https://www.Example.com/login?x=1"), "example.com");
        assert_eq!(host_of("bank.example"), "bank.example");
        assert_eq!(host_of("http://user@192.168.0.1:8080/"), "192.168.0.1:8080");
        assert_eq!(host_of(""), "");
    }
}
