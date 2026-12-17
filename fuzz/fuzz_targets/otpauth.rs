//! 2FA setup codes: otpauth:// links, Google Authenticator export links and bare keys,
//! as typed, pasted or read from a QR code. Every accepted code must produce a 2FA code
//! and survive the round trip through PwMan's own otpauth:// link.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pwman_core::totp;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let Ok(configs) = totp::parse_any(text) else { return };
    assert!(!configs.is_empty());
    for cfg in configs {
        let code = totp::generate_at(&cfg, 1_700_000_000).expect("accepted secrets generate codes");
        assert_eq!(code.len(), cfg.digits as usize);
        let uri = totp::to_otpauth_uri(&cfg, "account");
        let back = totp::parse_any(&uri).expect("our own link parses");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].secret, cfg.secret);
        assert_eq!((back[0].digits, back[0].period), (cfg.digits, cfg.period));
        assert_eq!(back[0].algorithm, cfg.algorithm);
        assert_eq!(totp::generate_at(&back[0], 1_700_000_000).unwrap(), code);
    }
});
