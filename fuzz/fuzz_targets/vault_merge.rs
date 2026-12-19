//! Merging two vaults. The input is two vault contents separated by a NUL byte, parsed exactly
//! as unlocking does. The merge must never lose an entry or a current password, and merging
//! the same vault a second time must change nothing.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pwman_core::merge::merge_into;
use pwman_core::models::{Entry, PASSWORD_HISTORY_LIMIT};
use pwman_core::vault::inspect_payload;

/// Vaults made by PwMan never have two entries with the same id (ids are random).
fn unique_ids(entries: Vec<Entry>) -> Vec<Entry> {
    let mut seen = std::collections::HashSet::new();
    entries.into_iter().filter(|e| seen.insert(e.id.clone())).collect()
}

fn has_password(e: &Entry, password: &str) -> bool {
    password.is_empty() || e.password == password || e.password_history.iter().any(|h| h.password == password)
}

fuzz_target!(|data: &[u8]| {
    let Some(split) = data.iter().position(|b| *b == 0) else { return };
    let Ok((ours, _, our_folders)) = inspect_payload(&data[..split]) else { return };
    let Ok((theirs, _, their_folders)) = inspect_payload(&data[split + 1..]) else { return };

    // Whatever the files contain, merging must not panic.
    let (mut raw, mut raw_folders) = (ours.clone(), our_folders.clone());
    let _ = merge_into(&mut raw, &mut raw_folders, &theirs, &their_folders);

    let (ours, theirs) = (unique_ids(ours), unique_ids(theirs));
    let (mut merged, mut folders) = (ours.clone(), our_folders.clone());
    let summary = merge_into(&mut merged, &mut folders, &theirs, &their_folders);

    // No entry is lost: ours stay, theirs are added unless an exact copy is already here.
    for our in &ours {
        assert!(merged.iter().any(|e| e.id == our.id), "entry {:?} was lost", our.id);
    }
    let missing = theirs.iter().filter(|t| !merged.iter().any(|e| e.id == t.id)).count();
    assert_eq!(missing, summary.duplicates, "entries from the other vault were lost");
    assert_eq!(merged.len(), ours.len() + summary.added.len());
    for f in &our_folders {
        assert!(folders.contains(f));
    }

    // No current password is lost (as long as the history has room for all of them).
    for their in &theirs {
        let Some(our) = ours.iter().find(|e| e.id == their.id) else { continue };
        if our.password_history.len() + their.password_history.len() + 2 > PASSWORD_HISTORY_LIMIT {
            continue;
        }
        let result = merged.iter().find(|e| e.id == their.id).expect("checked above");
        assert!(has_password(result, &our.password), "this vault's password was lost");
        assert!(has_password(result, &their.password), "the other vault's password was lost");
        assert!(result.password_history.len() <= PASSWORD_HISTORY_LIMIT);
        assert!(result.password_history.iter().all(|h| h.password != result.password));
    }

    // Merging the same vault again changes nothing.
    let before = merged.clone();
    let again = merge_into(&mut merged, &mut folders, &theirs, &their_folders);
    assert!(again.is_empty(), "second merge changed something: {again:?}");
    assert_eq!(before.len(), merged.len());

    // The merged vault saves and loads without changes.
    let doc = serde_json::json!({ "entries": merged, "folders": folders });
    let bytes = serde_json::to_vec(&doc).expect("merged data serializes");
    let (loaded, _, loaded_folders) = inspect_payload(&bytes).expect("merged data loads again");
    assert_eq!(loaded, merged);
    assert_eq!(loaded_folders, folders);
});
