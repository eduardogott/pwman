//! CSV import (any encoding), then export and import again: nothing may get lost.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pwman_core::csv_io::{decode_text, export_csv_text, parse_csv_text};

fuzz_target!(|data: &[u8]| {
    let text = decode_text(data);
    let Ok(first) = parse_csv_text(&text) else { return };
    let exported = export_csv_text(&first.entries);
    let second = parse_csv_text(&exported).expect("our own export imports");
    assert_eq!(first.entries.len(), second.entries.len(), "entries lost in a round trip");
    for (a, b) in first.entries.iter().zip(&second.entries) {
        assert_eq!(
            (&a.title, &a.username, &a.password, &a.url, &a.notes),
            (&b.title, &b.username, &b.password, &b.url, &b.notes)
        );
        assert_eq!((&a.template, &a.archived_at, a.favorite), (&b.template, &b.archived_at, b.favorite));
        assert_eq!(a.totp.as_ref().map(|t| &t.secret), b.totp.as_ref().map(|t| &t.secret));
        assert_eq!(a.fields.len(), b.fields.len());
        assert_eq!(a.tags, b.tags);
    }
});
