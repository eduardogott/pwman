//! The decrypted vault contents (entries, settings, folders) - parsed exactly as unlocking
//! does - followed by a save/load round trip, which must not change anything.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pwman_core::vault::inspect_payload;

fuzz_target!(|data: &[u8]| {
    let Ok((entries, settings, folders)) = inspect_payload(data) else { return };
    let again = serde_json::json!({ "entries": entries, "settings": settings, "folders": folders });
    let bytes = serde_json::to_vec(&again).expect("parsed data serializes");
    let (entries2, settings2, folders2) = inspect_payload(&bytes).expect("saved data loads again");
    assert_eq!(entries, entries2);
    assert_eq!(settings, settings2);
    assert_eq!(folders, folders2);
    for e in &entries {
        // Helpers used by the UI must cope with anything stored in an entry.
        let _ = e.search_text();
        let _ = e.password_age_days(time::OffsetDateTime::UNIX_EPOCH);
        let _ = (e.is_archived(), e.supports_totp());
        if let Some(t) = &e.totp {
            let _ = pwman_core::totp::generate_at(t, 1_700_000_000);
        }
    }
});
