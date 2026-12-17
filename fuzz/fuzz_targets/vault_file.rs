//! A vault file as read from disk: everything PwMan parses before it derives a key from
//! the password (container JSON, version checks, header, key slots, payload encoding).
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Must return an error for anything that isn't a vault, never panic.
    let _ = pwman_core::vault::inspect_container(data);
});
