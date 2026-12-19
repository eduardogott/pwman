//! Time-based one-time passwords (RFC 6238), as used by Google Authenticator & co.
//!
//! Accepts a raw base32 secret, an `otpauth://totp/...` URI, or a Google Authenticator
//! export (`otpauth-migration://offline?data=...`).

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use hmac::{Hmac, KeyInit, Mac};

use crate::models::TotpConfig;
use crate::tr;

pub const ALGORITHMS: [&str; 3] = ["SHA1", "SHA256", "SHA512"];
const B32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub type Result<T> = std::result::Result<T, String>;

// --------------------------------------------------------------------------- base32

fn b32_value(c: u8) -> Option<u8> {
    B32_ALPHABET.iter().position(|&x| x == c).map(|p| p as u8)
}

/// Decode unpadded upper-case base32 (trailing bits are ignored, like most authenticators).
pub fn base32_decode(secret: &str) -> Result<Vec<u8>> {
    if matches!(secret.len() % 8, 1 | 3 | 6) {
        return Err(tr!("The 2FA secret is not valid base32 (wrong length)."));
    }
    let mut out = Vec::with_capacity(secret.len() * 5 / 8);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for c in secret.bytes() {
        let v = b32_value(c).ok_or_else(|| tr!("The 2FA secret is not valid base32."))?;
        buffer = (buffer << 5) | u32::from(v);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(5) * 8);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &b in data {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(B32_ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(B32_ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// Upper-case, strip spaces/dashes/padding and validate a base32 secret.
pub fn normalize_secret(secret: &str) -> Result<String> {
    let cleaned: String =
        secret.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '=').flat_map(char::to_uppercase).collect();
    if cleaned.is_empty() {
        return Err(tr!("The 2FA secret is empty."));
    }
    let mut bad: Vec<char> = cleaned.chars().filter(|c| !c.is_ascii() || b32_value(*c as u8).is_none()).collect();
    if !bad.is_empty() {
        bad.sort_unstable();
        bad.dedup();
        let list: Vec<String> = bad.iter().map(char::to_string).collect();
        return Err(tr!(
            "The 2FA secret contains characters that are not valid base32: {chars}",
            chars = list.join(" ")
        ));
    }
    if base32_decode(&cleaned)?.len() < 5 {
        return Err(tr!("The 2FA secret is too short."));
    }
    Ok(cleaned)
}

// --------------------------------------------------------------------------- codes

fn hmac_digest<M: Mac + KeyInit>(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut mac = <M as KeyInit>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(msg);
    mac.finalize().into_bytes().to_vec()
}

/// The code for `config` at unix time `at` (seconds).
pub fn generate_at(config: &TotpConfig, at: u64) -> Result<String> {
    if config.period == 0 || !(1..=10).contains(&config.digits) {
        return Err(tr!("Invalid 2FA settings."));
    }
    let counter = at / u64::from(config.period);
    let key = base32_decode(&config.secret)?;
    let msg = counter.to_be_bytes();
    let mac = match config.algorithm.to_uppercase().as_str() {
        "SHA1" => hmac_digest::<Hmac<sha1::Sha1>>(&key, &msg),
        "SHA256" => hmac_digest::<Hmac<sha2::Sha256>>(&key, &msg),
        "SHA512" => hmac_digest::<Hmac<sha2::Sha512>>(&key, &msg),
        other => return Err(tr!("Unsupported 2FA algorithm: {name}", name = other)),
    };
    let offset = (mac[mac.len() - 1] & 0x0F) as usize;
    let value = u32::from_be_bytes([mac[offset], mac[offset + 1], mac[offset + 2], mac[offset + 3]]) & 0x7FFF_FFFF;
    let modulus = 10u64.pow(config.digits);
    Ok(format!("{:0width$}", u64::from(value) % modulus, width = config.digits as usize))
}

pub fn unix_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// The current code.
pub fn generate(config: &TotpConfig) -> Result<String> {
    generate_at(config, unix_now() as u64)
}

pub fn seconds_remaining(config: &TotpConfig, at: f64) -> f64 {
    let period = f64::from(config.period.max(1));
    period - at.rem_euclid(period)
}

/// `"123456"` -> `"123 456"` for readability.
pub fn format_code(code: &str) -> String {
    let mid = code.len() / 2;
    format!("{} {}", &code[..mid], &code[mid..])
}

// --------------------------------------------------------------------------- parsing

pub fn validate(mut config: TotpConfig) -> Result<TotpConfig> {
    config.secret = normalize_secret(&config.secret)?;
    config.algorithm = config.algorithm.to_uppercase();
    if !ALGORITHMS.contains(&config.algorithm.as_str()) {
        return Err(tr!("Unsupported algorithm {name} (use SHA1, SHA256 or SHA512).", name = config.algorithm));
    }
    if !(6..=8).contains(&config.digits) {
        return Err(tr!("2FA codes must have 6, 7 or 8 digits."));
    }
    if !(5..=300).contains(&config.period) {
        return Err(tr!("The 2FA period must be between 5 and 300 seconds."));
    }
    config.issuer = config.issuer.trim().to_string();
    config.account = config.account.trim().to_string();
    Ok(config)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            let hex = |b: u8| (b as char).to_digit(16).unwrap_or(0) as u8;
            out.push(hex(bytes[i + 1]) * 16 + hex(bytes[i + 2]));
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Split `scheme://host/path?query` without normalising anything.
fn split_uri(uri: &str) -> Option<(String, String, String, String)> {
    let (scheme, rest) = uri.split_once("://")?;
    let (before_query, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = before_query.split_once('/').unwrap_or((before_query, ""));
    Some((scheme.to_lowercase(), host.to_lowercase(), path.to_string(), query.to_string()))
}

/// Query parameters (keys lower-cased, `+` = space, empty values dropped, first value wins).
fn query_params(query: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let k = percent_decode(&k.replace('+', " ")).to_lowercase();
        let v = percent_decode(&v.replace('+', " "));
        if !k.is_empty() && !v.is_empty() && !out.iter().any(|(x, _)| *x == k) {
            out.push((k, v));
        }
    }
    out
}

fn param<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

pub fn parse_otpauth_uri(uri: &str) -> Result<TotpConfig> {
    let (scheme, host, path, query) = split_uri(uri.trim()).ok_or_else(|| tr!("Not an otpauth:// link."))?;
    if scheme != "otpauth" {
        return Err(tr!("Not an otpauth:// link."));
    }
    if host != "totp" {
        return Err(tr!("Only time-based (TOTP) codes are supported, not counter-based (HOTP)."));
    }
    let params = query_params(&query);
    let secret = param(&params, "secret").ok_or_else(|| tr!("The otpauth link has no secret."))?;
    let label = percent_decode(&path);
    let (mut issuer, account) = match label.split_once(':') {
        Some((i, a)) => (i.trim().to_string(), a.trim().to_string()),
        None => (String::new(), label.trim().to_string()),
    };
    if let Some(i) = param(&params, "issuer") {
        issuer = i.to_string();
    }
    let parse_num = |key: &str, default: u32| -> Result<u32> {
        match param(&params, key) {
            None => Ok(default),
            Some(v) => v.trim().parse().map_err(|_| tr!("The otpauth link has invalid digits/period values.")),
        }
    };
    validate(TotpConfig {
        secret: secret.to_string(),
        algorithm: param(&params, "algorithm").unwrap_or("SHA1").to_string(),
        digits: parse_num("digits", 6)?,
        period: parse_num("period", 30)?,
        issuer,
        account,
    })
}

pub fn to_otpauth_uri(config: &TotpConfig, fallback_label: &str) -> String {
    let account =
        [config.account.as_str(), fallback_label, "account"].into_iter().find(|s| !s.is_empty()).unwrap_or("account");
    let label = if config.issuer.is_empty() { account.to_string() } else { format!("{}:{account}", config.issuer) };
    let mut uri = format!(
        "otpauth://totp/{}?secret={}&algorithm={}&digits={}&period={}",
        percent_encode(&label),
        config.secret,
        config.algorithm,
        config.digits,
        config.period
    );
    if !config.issuer.is_empty() {
        uri.push_str(&format!("&issuer={}", percent_encode(&config.issuer)));
    }
    uri
}

// --------------------------------------------------------------------------- Google Authenticator export

fn damaged_export() -> String {
    tr!("The export link's data is damaged.")
}

fn read_varint(data: &[u8], pos: &mut usize) -> Result<u64> {
    let mut result = 0u64;
    let mut shift = 0;
    loop {
        let byte = *data.get(*pos).ok_or_else(damaged_export)?;
        *pos += 1;
        result |= u64::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift > 63 {
            return Err(damaged_export());
        }
    }
}

enum Field<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

/// Minimal protobuf reader returning (field_number, value) pairs.
fn parse_fields(data: &[u8]) -> Result<Vec<(u64, Field<'_>)>> {
    let mut out = Vec::new();
    let mut pos = 0;
    let take = |pos: &mut usize, n: usize| -> Result<&[u8]> {
        let end = pos.checked_add(n).filter(|e| *e <= data.len()).ok_or_else(damaged_export)?;
        let slice = &data[*pos..end];
        *pos = end;
        Ok(slice)
    };
    while pos < data.len() {
        let tag = read_varint(data, &mut pos)?;
        let (field_no, wire) = (tag >> 3, tag & 7);
        let value = match wire {
            0 => Field::Varint(read_varint(data, &mut pos)?),
            2 => {
                let len = read_varint(data, &mut pos)? as usize;
                Field::Bytes(take(&mut pos, len)?)
            }
            1 => Field::Bytes(take(&mut pos, 8)?),
            5 => Field::Bytes(take(&mut pos, 4)?),
            _ => return Err(damaged_export()),
        };
        out.push((field_no, value));
    }
    Ok(out)
}

/// Decode a Google Authenticator "Transfer accounts" QR code.
pub fn parse_migration_uri(uri: &str) -> Result<Vec<TotpConfig>> {
    let (scheme, _host, _path, query) =
        split_uri(uri.trim()).ok_or_else(|| tr!("Not a Google Authenticator export link."))?;
    if scheme != "otpauth-migration" {
        return Err(tr!("Not a Google Authenticator export link."));
    }
    let params = query_params(&query);
    let data = param(&params, "data").ok_or_else(|| tr!("The export link has no data."))?;
    // A literal '+' may have been turned into a space by query decoding.
    let mut data = data.replace(' ', "+");
    while data.len() % 4 != 0 {
        data.push('=');
    }
    let raw =
        STANDARD.decode(data.as_bytes()).or_else(|_| URL_SAFE.decode(data.as_bytes())).map_err(|_| damaged_export())?;
    let mut configs = Vec::new();
    for (field_no, value) in parse_fields(&raw)? {
        let (1, Field::Bytes(otp)) = (field_no, value) else { continue };
        let (mut secret, mut name, mut issuer) = (Vec::new(), String::new(), String::new());
        let (mut algo, mut digits, mut kind) = (1u64, 1u64, 2u64);
        for (f, v) in parse_fields(otp)? {
            match (f, v) {
                (1, Field::Bytes(b)) => secret = b.to_vec(),
                (2, Field::Bytes(b)) => name = String::from_utf8_lossy(b).into_owned(),
                (3, Field::Bytes(b)) => issuer = String::from_utf8_lossy(b).into_owned(),
                (4, Field::Varint(n)) => algo = n,
                (5, Field::Varint(n)) => digits = n,
                (6, Field::Varint(n)) => kind = n,
                _ => {}
            }
        }
        if kind != 2 {
            continue; // 1 = HOTP, 2 = TOTP
        }
        if issuer.is_empty() {
            if let Some((i, n)) = name.split_once(':') {
                (issuer, name) = (i.trim().to_string(), n.trim().to_string());
            }
        } else if let Some(rest) = name.strip_prefix(&format!("{issuer}:")) {
            name = rest.trim().to_string();
        }
        configs.push(validate(TotpConfig {
            secret: base32_encode(&secret),
            algorithm: match algo {
                2 => "SHA256",
                3 => "SHA512",
                _ => "SHA1",
            }
            .into(),
            digits: if digits == 2 { 8 } else { 6 },
            period: 30,
            issuer,
            account: name,
        })?);
    }
    if configs.is_empty() {
        return Err(tr!("The export contains no time-based (TOTP) accounts."));
    }
    Ok(configs)
}

/// Parse whatever the user pasted or a QR code contained.
pub fn parse_any(text: &str) -> Result<Vec<TotpConfig>> {
    let text = text.trim();
    let lowered = text.to_lowercase();
    if lowered.starts_with("otpauth-migration://") {
        return parse_migration_uri(text);
    }
    if lowered.starts_with("otpauth://") {
        return Ok(vec![parse_otpauth_uri(text)?]);
    }
    Ok(vec![validate(TotpConfig::new(text))?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rfc_secret(algo: &str) -> String {
        let seed: &[u8] = match algo {
            "SHA1" => b"12345678901234567890",
            "SHA256" => b"12345678901234567890123456789012",
            _ => b"1234567890123456789012345678901234567890123456789012345678901234",
        };
        base32_encode(seed)
    }

    // RFC 6238 appendix B test vectors
    const RFC_VECTORS: [(u64, &str, &str, &str); 6] = [
        (59, "94287082", "46119246", "90693936"),
        (1111111109, "07081804", "68084774", "25091201"),
        (1111111111, "14050471", "67062674", "99943326"),
        (1234567890, "89005924", "91819424", "93441116"),
        (2000000000, "69279037", "90698825", "38618901"),
        (20000000000, "65353130", "77737706", "47863826"),
    ];

    #[test]
    fn rfc6238_vectors() {
        for (t, sha1, sha256, sha512) in RFC_VECTORS {
            for (algo, expected) in [("SHA1", sha1), ("SHA256", sha256), ("SHA512", sha512)] {
                let cfg = TotpConfig { algorithm: algo.into(), digits: 8, ..TotpConfig::new(rfc_secret(algo)) };
                assert_eq!(generate_at(&cfg, t).unwrap(), expected, "{algo} at {t}");
            }
        }
        let cfg = TotpConfig { digits: 8, ..TotpConfig::new("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ") };
        assert_eq!(generate_at(&cfg, 59).unwrap(), "94287082");
    }

    #[test]
    fn base32_roundtrip() {
        for len in 0..40 {
            let data: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(base32_decode(&base32_encode(&data)).unwrap(), data);
        }
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
    }

    #[test]
    fn otpauth_uri() {
        let cfg = parse_otpauth_uri(
            "otpauth://totp/ACME%20Co:alex@example.com?secret=HXDMVJECJJWSRB3HWIZR4IFUGFTMXBOZ\
             &issuer=ACME%20Co&algorithm=SHA1&digits=6&period=30",
        )
        .unwrap();
        assert_eq!(cfg.issuer, "ACME Co");
        assert_eq!(cfg.account, "alex@example.com");
        assert_eq!(cfg.secret, "HXDMVJECJJWSRB3HWIZR4IFUGFTMXBOZ");
        assert_eq!(cfg.digits, 6);
        let again = parse_otpauth_uri(&to_otpauth_uri(&cfg, "")).unwrap();
        assert_eq!(again, cfg);
        let plain = parse_otpauth_uri("otpauth://totp/Example:alex?secret=JBSWY3DPEHPK3PXP").unwrap();
        assert_eq!((plain.issuer.as_str(), plain.account.as_str()), ("Example", "alex"));
    }

    #[test]
    fn raw_secret_with_spaces() {
        let cfgs = parse_any("jbsw y3dp ehpk 3pxp").unwrap();
        assert_eq!(cfgs[0].secret, "JBSWY3DPEHPK3PXP");
    }

    #[test]
    fn invalid_input() {
        for bad in [
            "",
            "not base32!",
            "otpauth://hotp/x?secret=JBSWY3DPEHPK3PXP",
            "otpauth://totp/x?digits=6",
            "AB",
            "otpauth://totp/x?secret=JBSWY3DPEHPK3PXP&digits=9",
            "otpauth://totp/x?secret=JBSWY3DPEHPK3PXP&period=abc",
            "otpauth://totp/x?secret=JBSWY3DPEHPK3PXP&algorithm=MD5",
        ] {
            assert!(parse_any(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    fn varint(mut n: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let b = (n & 0x7F) as u8;
            n >>= 7;
            out.push(b | if n > 0 { 0x80 } else { 0 });
            if n == 0 {
                return out;
            }
        }
    }

    fn field_int(no: u64, v: u64) -> Vec<u8> {
        [varint(no << 3), varint(v)].concat()
    }

    fn field_bytes(no: u64, v: &[u8]) -> Vec<u8> {
        [varint((no << 3) | 2), varint(v.len() as u64), v.to_vec()].concat()
    }

    #[test]
    fn google_authenticator_migration() {
        let otp1 = [
            field_bytes(1, b"12345678901234567890"),
            field_bytes(2, b"alex@example.com"),
            field_bytes(3, b"Example"),
            field_int(4, 1),
            field_int(5, 1),
            field_int(6, 2),
        ]
        .concat();
        let otp2 = [field_bytes(1, b"abcdefghij"), field_bytes(2, b"GitHub:sam"), field_int(6, 2)].concat();
        let hotp = [field_bytes(1, b"zzzzzzzzzz"), field_bytes(2, b"counter"), field_int(6, 1)].concat();
        let payload = [field_bytes(1, &otp1), field_bytes(1, &otp2), field_bytes(1, &hotp), field_int(2, 1)].concat();
        let encoded = STANDARD.encode(&payload).replace('+', "%2B").replace('/', "%2F").replace('=', "%3D");
        let uri = format!("otpauth-migration://offline?data={encoded}");
        let configs = parse_any(&uri).unwrap();
        let names: Vec<(&str, &str)> = configs.iter().map(|c| (c.issuer.as_str(), c.account.as_str())).collect();
        assert_eq!(names, [("Example", "alex@example.com"), ("GitHub", "sam")]);
        assert!(generate_at(&configs[0], 59).unwrap().ends_with("287082"));
    }

    #[test]
    fn seconds_remaining_and_format() {
        let cfg = TotpConfig::new("JBSWY3DPEHPK3PXP");
        assert_eq!(seconds_remaining(&cfg, 60.0), 30.0);
        assert_eq!(seconds_remaining(&cfg, 89.5), 0.5);
        assert_eq!(format_code("123456"), "123 456");
        assert_eq!(format_code("12345678"), "1234 5678");
    }
}
