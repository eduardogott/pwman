//! Small text parsers fed by the user or by imported files: recovery keys, timestamps,
//! folders, tags and entry types. Normalizing must be stable (normalizing twice changes
//! nothing).
#![no_main]

use libfuzzer_sys::fuzz_target;
use pwman_core::crypto::normalize_recovery_key;
use pwman_core::models::{
    folder_ancestors, format_iso, normalize_folder, normalize_tags, normalize_template, parse_iso, parse_tags,
};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else { return };

    if let Ok(key) = normalize_recovery_key(text) {
        assert_eq!(*normalize_recovery_key(&key).expect("normalized keys stay valid"), *key);
    }

    if let Some(t) = parse_iso(text) {
        let formatted = format_iso(t);
        assert_eq!(parse_iso(&formatted).map(format_iso), Some(formatted));
    }

    let folder = normalize_folder(text);
    assert_eq!(normalize_folder(&folder), folder);
    if !folder.is_empty() {
        assert_eq!(folder_ancestors(&folder).last(), Some(&folder));
    }

    let tags = parse_tags(text);
    assert_eq!(normalize_tags(&tags), tags);
    assert_eq!(parse_tags(&tags.join(", ")), tags);

    let template = normalize_template(text);
    assert_eq!(normalize_template(&template), template);
});
