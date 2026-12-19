//! Merging another copy of a vault (for example the one on a laptop) into this one.
//!
//! Entries are matched by id. When the two copies of an entry differ, the one changed most
//! recently wins, with one exception: the password that was changed most recently is kept,
//! even if the other copy was edited later. The other copy's password and password history
//! go into the history, so no password is lost. Nothing is deleted: archived entries stay
//! archived (or restored) as in the newer copy. Entries only in the other vault are added,
//! unless an identical entry is already here. This vault's settings don't change.

use std::cmp::Ordering;

use serde::Serialize;
use time::OffsetDateTime;

use crate::models::{Entry, PASSWORD_HISTORY_LIMIT, PasswordHistoryItem, normalize_folder, parse_iso};
use crate::vault::wipe_string;

/// What a merge did (or would do, when run on a copy for a preview).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct MergeSummary {
    /// Titles of entries copied from the other vault.
    pub added: Vec<String>,
    /// Titles of entries replaced by a more recent version from the other vault.
    pub updated: Vec<String>,
    /// Entries that differ but are more recent here: they stay as they are.
    pub kept: usize,
    /// How many of the `kept` entries gained old passwords from the other copy's history.
    pub history_added: usize,
    /// Entries that are the same in both vaults.
    pub unchanged: usize,
    /// Entries in the other vault that are exact copies of another entry here (a different id,
    /// e.g. imported from the same CSV file on both computers). They are skipped.
    pub duplicates: usize,
    /// Folders created in the other vault that this one didn't have.
    pub folders_added: Vec<String>,
}

impl MergeSummary {
    /// `true` if the merge changes nothing.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.updated.is_empty() && self.history_added == 0 && self.folders_added.is_empty()
    }
}

fn time(value: &str) -> OffsetDateTime {
    parse_iso(value).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

fn later(a: &str, b: &str) -> Ordering {
    time(a).cmp(&time(b))
}

/// The same item entered separately in both vaults.
fn same_content(a: &Entry, b: &Entry) -> bool {
    a.title == b.title
        && a.username == b.username
        && a.password == b.password
        && a.url == b.url
        && a.notes == b.notes
        && a.template == b.template
}

/// Combine two versions of the same entry. `newer` is the one changed most recently.
fn combine(newer: &Entry, older: &Entry) -> Entry {
    let mut merged = newer.clone();
    let mut history: Vec<PasswordHistoryItem> =
        newer.password_history.iter().chain(&older.password_history).cloned().collect();

    if older.password != merged.password {
        if later(&older.password_changed_at, &merged.password_changed_at) == Ordering::Greater {
            // The older copy has the more recent password change: keep that password.
            let replaced = std::mem::replace(&mut merged.password, older.password.clone());
            history.push(PasswordHistoryItem { password: replaced, changed_at: older.password_changed_at.clone() });
            merged.password_changed_at = older.password_changed_at.clone();
        } else {
            history.push(PasswordHistoryItem {
                password: older.password.clone(),
                changed_at: merged.password_changed_at.clone(),
            });
        }
    }

    // One item per password (the latest), never the current one, newest first.
    history.retain(|h| !h.password.is_empty() && h.password != merged.password);
    history.sort_by(|a, b| later(&b.changed_at, &a.changed_at).then_with(|| a.password.cmp(&b.password)));
    let mut seen: Vec<String> = Vec::new();
    let mut kept = Vec::new();
    for mut item in history {
        if seen.contains(&item.password) {
            wipe_string(&mut item.password);
        } else {
            seen.push(item.password.clone());
            kept.push(item);
        }
    }
    for s in &mut seen {
        wipe_string(s);
    }
    for mut dropped in kept.drain(PASSWORD_HISTORY_LIMIT.min(kept.len())..) {
        wipe_string(&mut dropped.password);
    }
    merged.password_history = kept;

    if later(&older.created_at, &merged.created_at) == Ordering::Less {
        merged.created_at = older.created_at.clone();
    }
    if later(&older.updated_at, &merged.updated_at) == Ordering::Greater {
        merged.updated_at = older.updated_at.clone();
    }
    merged
}

/// Merge `theirs` (entries and explicit folders of another vault) into `ours`.
/// Running the same merge twice changes nothing the second time.
pub fn merge_into(
    ours: &mut Vec<Entry>,
    our_folders: &mut Vec<String>,
    theirs: &[Entry],
    their_folders: &[String],
) -> MergeSummary {
    let mut summary = MergeSummary::default();
    // Entries with the same id first, so the duplicate check below sees their final contents
    // (otherwise merging the same vault twice could add an entry the second time).
    let mut new_ones = Vec::new();
    for their in theirs {
        if let Some(our) = ours.iter_mut().find(|e| e.id == their.id) {
            if our == their {
                summary.unchanged += 1;
                continue;
            }
            let theirs_newer = later(&their.updated_at, &our.updated_at) == Ordering::Greater;
            let mut merged = if theirs_newer { combine(their, our) } else { combine(our, their) };
            merged.normalize();
            let only_time_differs = Entry { updated_at: our.updated_at.clone(), ..merged.clone() } == *our;
            if theirs_newer && only_time_differs {
                // Saved again on the other computer without a real change.
                summary.unchanged += 1;
            } else if theirs_newer {
                summary.updated.push(merged.title.clone());
            } else {
                summary.kept += 1;
                if merged != *our {
                    summary.history_added += 1;
                }
            }
            *our = merged;
        } else {
            new_ones.push(their);
        }
    }
    for their in new_ones {
        if ours.iter().any(|e| e.id == their.id || same_content(e, their)) {
            // An exact copy, or a second entry with the same id in the other vault.
            summary.duplicates += 1;
        } else {
            let mut added = their.clone();
            added.normalize();
            summary.added.push(added.title.clone());
            ours.push(added);
        }
    }
    for folder in their_folders {
        let folder = normalize_folder(folder);
        if !folder.is_empty() && !our_folders.contains(&folder) {
            our_folders.push(folder.clone());
            summary.folders_added.push(folder);
        }
    }
    summary.added.sort_by_key(|t| t.to_lowercase());
    summary.updated.sort_by_key(|t| t.to_lowercase());
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, title: &str, password: &str, updated: &str) -> Entry {
        Entry {
            id: id.into(),
            password: password.into(),
            created_at: "2025-01-01T00:00:00Z".into(),
            updated_at: updated.into(),
            password_changed_at: "2025-01-01T00:00:00Z".into(),
            ..Entry::new(title)
        }
    }

    #[test]
    fn newer_copy_wins_and_new_entries_are_added() {
        let mut ours = vec![
            entry("a", "Mail", "old-pass", "2025-03-01T00:00:00Z"),
            entry("b", "Bank", "bank-pass", "2025-06-01T00:00:00Z"),
            entry("c", "Same", "same", "2025-01-01T00:00:00Z"),
        ];
        let mut theirs = vec![
            Entry { notes: "edited on the laptop".into(), ..entry("a", "Mail", "old-pass", "2025-05-01T00:00:00Z") },
            Entry { notes: "older edit".into(), ..entry("b", "Bank", "bank-pass", "2025-02-01T00:00:00Z") },
            entry("c", "Same", "same", "2025-01-01T00:00:00Z"),
            entry("d", "New on laptop", "fresh", "2025-04-01T00:00:00Z"),
            // An exact copy entered separately on the laptop: skipped.
            entry("e", "Same", "same", "2025-01-01T00:00:00Z"),
        ];
        theirs[3].folder = "Laptop".into();
        let mut folders = vec!["Work".to_string()];
        let summary = merge_into(&mut ours, &mut folders, &theirs, &["Work".into(), "Trips/2025".into()]);

        assert_eq!(summary.added, ["New on laptop"]);
        assert_eq!(summary.updated, ["Mail"]);
        assert_eq!((summary.kept, summary.unchanged, summary.duplicates), (1, 1, 1));
        assert_eq!(summary.folders_added, ["Trips/2025"]);
        assert_eq!(folders, ["Work", "Trips/2025"]);
        assert_eq!(ours.len(), 4);
        assert_eq!(ours[0].notes, "edited on the laptop");
        assert_eq!(ours[1].notes, "", "the newer copy here stays");
        assert_eq!(ours[3].folder, "Laptop");
        assert!(!summary.is_empty());

        // A copy that was only saved again (newer time, same content) counts as unchanged.
        let resaved = Entry { updated_at: "2026-01-01T00:00:00Z".into(), ..ours[2].clone() };
        let summary = merge_into(&mut ours.clone(), &mut Vec::new(), &[resaved], &[]);
        assert_eq!((summary.unchanged, summary.updated.len()), (1, 0));

        // Merging the same vault again changes nothing.
        let before = ours.clone();
        let again = merge_into(&mut ours, &mut folders, &theirs, &[]);
        assert!(again.is_empty(), "{again:?}");
        assert_eq!(again.unchanged, 3);
        assert_eq!(ours, before);
    }

    #[test]
    fn no_password_is_lost() {
        // Changed the password on the desktop, then later edited the notes on the laptop.
        let mut desktop = entry("a", "Mail", "new-pass", "2025-03-01T00:00:00Z");
        desktop.password_changed_at = "2025-03-01T00:00:00Z".into();
        desktop.password_history =
            vec![PasswordHistoryItem { password: "old-pass".into(), changed_at: "2025-03-01T00:00:00Z".into() }];
        let mut laptop = entry("a", "Mail", "old-pass", "2025-04-01T00:00:00Z");
        laptop.notes = "laptop note".into();
        laptop.password_history =
            vec![PasswordHistoryItem { password: "ancient".into(), changed_at: "2024-06-01T00:00:00Z".into() }];

        let mut ours = vec![desktop];
        let summary = merge_into(&mut ours, &mut Vec::new(), &[laptop], &[]);
        assert_eq!(summary.updated, ["Mail"]);
        let e = &ours[0];
        assert_eq!(e.notes, "laptop note", "the laptop's later edit wins");
        assert_eq!(e.password, "new-pass", "but the more recent password change is kept");
        assert_eq!(e.password_changed_at, "2025-03-01T00:00:00Z");
        let history: Vec<&str> = e.password_history.iter().map(|h| h.password.as_str()).collect();
        assert_eq!(history, ["old-pass", "ancient"]);
        assert_eq!(e.updated_at, "2025-04-01T00:00:00Z");
    }

    #[test]
    fn archived_state_follows_the_newer_copy() {
        let mut ours = vec![entry("a", "Old forum", "x", "2025-01-01T00:00:00Z")];
        let archived = Entry {
            archived_at: "2025-02-01T00:00:00Z".into(),
            ..entry("a", "Old forum", "x", "2025-02-01T00:00:00Z")
        };
        merge_into(&mut ours, &mut Vec::new(), std::slice::from_ref(&archived), &[]);
        assert!(ours[0].is_archived());
        // Restored here later: stays restored, and nothing is deleted either way.
        ours[0].archived_at.clear();
        ours[0].updated_at = "2025-03-01T00:00:00Z".into();
        let summary = merge_into(&mut ours, &mut Vec::new(), &[archived], &[]);
        assert_eq!(summary.kept, 1);
        assert!(!ours[0].is_archived());
        assert_eq!(ours.len(), 1);
    }

    #[test]
    fn history_is_capped() {
        let history = |prefix: &str| -> Vec<PasswordHistoryItem> {
            (0..15)
                .map(|i| PasswordHistoryItem {
                    password: format!("{prefix}{i}"),
                    changed_at: format!("2024-01-{:02}T00:00:00Z", i + 1),
                })
                .collect()
        };
        let mut ours = vec![Entry { password_history: history("a"), ..entry("a", "X", "p", "2025-01-01T00:00:00Z") }];
        let theirs = Entry { password_history: history("b"), ..entry("a", "X", "p", "2025-02-01T00:00:00Z") };
        merge_into(&mut ours, &mut Vec::new(), &[theirs], &[]);
        assert_eq!(ours[0].password_history.len(), PASSWORD_HISTORY_LIMIT);
        assert_eq!(ours[0].password_history[0].changed_at, "2024-01-15T00:00:00Z");
    }
}
