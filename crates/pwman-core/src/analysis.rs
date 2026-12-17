//! Vault-wide password health: reuse detection and the security report.

use std::collections::HashMap;

use serde::Serialize;
use time::OffsetDateTime;

use crate::models::Entry;
use crate::strength::{self, Context, StrengthReport};

/// Below "Fair".
pub const WEAK_THRESHOLD: u32 = 40;

/// entry id -> number of *other* entries sharing the same password.
pub fn reuse_counts(entries: &[Entry]) -> HashMap<String, usize> {
    let mut by_password: HashMap<&str, Vec<&str>> = HashMap::new();
    for e in entries.iter().filter(|e| !e.password.is_empty()) {
        by_password.entry(e.password.as_str()).or_default().push(e.id.as_str());
    }
    let mut counts = HashMap::new();
    for ids in by_password.values() {
        for id in ids {
            counts.insert((*id).to_string(), ids.len() - 1);
        }
    }
    counts
}

pub fn rate_entry(entry: &Entry, max_age_days: u32, reused: usize, now: OffsetDateTime) -> StrengthReport {
    strength::evaluate(
        &entry.password,
        &Context {
            changed_at: Some(&entry.password_changed_at),
            max_age_days,
            reused_count: reused,
            user_inputs: vec![&entry.username, &entry.title],
            now,
        },
    )
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SecurityReport {
    pub reports: HashMap<String, StrengthReport>,
    pub weak: Vec<String>,
    pub reused: Vec<String>,
    pub old: Vec<String>,
    pub without_2fa: Vec<String>,
    pub overall: u32,
    pub issue_count: usize,
    pub rated: usize,
}

pub fn build_report(entries: &[Entry], max_age_days: u32, now: OffsetDateTime) -> SecurityReport {
    let mut report = SecurityReport { overall: 100, ..Default::default() };
    let reuse = reuse_counts(entries);
    let mut scores = Vec::new();
    for e in entries.iter().filter(|e| !e.password.is_empty()) {
        let r = rate_entry(e, max_age_days, reuse.get(&e.id).copied().unwrap_or(0), now);
        scores.push(r.score);
        if r.reused_count > 0 {
            report.reused.push(e.id.clone());
        }
        if r.quality < WEAK_THRESHOLD {
            report.weak.push(e.id.clone());
        }
        if max_age_days > 0 && r.age_days.is_some_and(|d| d >= i64::from(max_age_days)) {
            report.old.push(e.id.clone());
        }
        report.reports.insert(e.id.clone(), r);
    }
    for e in entries {
        if e.totp.is_none() && (!e.url.is_empty() || !e.username.is_empty()) {
            report.without_2fa.push(e.id.clone());
        }
    }
    if !scores.is_empty() {
        let mean = scores.iter().map(|s| f64::from(*s)).sum::<f64>() / scores.len() as f64;
        report.overall = mean.round_ties_even() as u32;
    }
    let mut issues: Vec<&String> = report.weak.iter().chain(&report.reused).chain(&report.old).collect();
    issues.sort();
    issues.dedup();
    report.issue_count = issues.len();
    report.rated = scores.len();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{GeneratorOptions, generate_password};

    #[test]
    fn reuse_detection_and_report() {
        let entries = vec![
            Entry { password: "Shared-Passw0rd-123!".into(), url: "a.com".into(), ..Entry::new("a") },
            Entry { password: "Shared-Passw0rd-123!".into(), ..Entry::new("b") },
            Entry { password: "password".into(), username: "x".into(), ..Entry::new("c") },
            Entry {
                password: generate_password(&GeneratorOptions::default()).unwrap(),
                password_changed_at: "2015-01-01T00:00:00+00:00".into(),
                ..Entry::new("d")
            },
        ];
        let titles = |ids: &[String]| -> Vec<String> {
            let mut t: Vec<String> =
                ids.iter().map(|id| entries.iter().find(|e| &e.id == id).unwrap().title.clone()).collect();
            t.sort();
            t
        };
        let counts = reuse_counts(&entries);
        assert_eq!(counts[&entries[0].id], 1);
        assert_eq!(counts[&entries[2].id], 0);
        let report = build_report(&entries, 365, OffsetDateTime::now_utc());
        assert_eq!(titles(&report.reused), ["a", "b"]);
        assert_eq!(titles(&report.weak), ["c"]);
        assert_eq!(titles(&report.old), ["d"]);
        assert!(report.reports[&entries[0].id].score <= 35);
        assert_eq!(titles(&report.without_2fa), ["a", "c"]);
        assert_eq!(report.issue_count, 4);
        assert_eq!(report.rated, 4);
    }
}
