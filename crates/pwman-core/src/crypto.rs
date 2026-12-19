//! Cryptographic primitives.
//!
//! * Key derivation: Argon2id (memory-hard, resists GPU cracking).
//! * Encryption: AES-256-GCM (authenticated - any tampering is detected).
//! * Randomness: the operating system CSPRNG via `getrandom`.

use aes_gcm::aead::{Aead, AeadInOut, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::i18n::tr;
use crate::tr;

pub const KEY_LEN: usize = 32; // 256-bit keys
pub const NONCE_LEN: usize = 12; // 96-bit GCM nonces
pub const SALT_LEN: usize = 16;

/// Crockford base32: no I, L, O or U, so keys are easy to read and type.
const RECOVERY_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const RECOVERY_CHARS: usize = 32; // 32 chars * 5 bits = 160 bits of entropy
const RECOVERY_GROUP: usize = 4;

/// A 256-bit key that is wiped from memory when dropped.
pub type Key = Zeroizing<[u8; KEY_LEN]>;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("{}", tr("Decryption failed (wrong key, or the data was modified)."))]
    Decryption,
    #[error("{0}")]
    InvalidParams(String),
}

/// Argon2id cost parameters.
///
/// Defaults: 256 MiB of memory, 4 passes, 4 lanes - well under a second per unlock on a
/// typical PC, and very expensive to brute-force on GPUs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    pub algorithm: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self { algorithm: "argon2id".into(), memory_kib: 256 * 1024, iterations: 4, parallelism: 4 }
    }
}

impl KdfParams {
    /// Cheap parameters for tests only.
    pub fn fast_for_tests() -> Self {
        Self { algorithm: "argon2id".into(), memory_kib: 64, iterations: 1, parallelism: 1 }
    }

    /// Refuse absurd values so a crafted file cannot hang or exhaust the machine.
    pub fn validate(&self) -> Result<(), CryptoError> {
        if self.algorithm != "argon2id" {
            return Err(CryptoError::InvalidParams(tr!(
                "The vault uses an unsupported key derivation function: {name}",
                name = format!("{:?}", self.algorithm)
            )));
        }
        if !(1..=64).contains(&self.iterations) {
            return Err(CryptoError::InvalidParams(tr!("The vault has invalid key derivation settings.")));
        }
        if !(1..=64).contains(&self.parallelism) {
            return Err(CryptoError::InvalidParams(tr!("The vault has invalid key derivation settings.")));
        }
        if !(8 * self.parallelism..=4 * 1024 * 1024).contains(&self.memory_kib) {
            return Err(CryptoError::InvalidParams(tr!("The vault has invalid key derivation settings.")));
        }
        Ok(())
    }
}

/// NFC-normalise so the same password typed via different input methods matches.
pub fn normalize_secret(secret: &str) -> Zeroizing<String> {
    Zeroizing::new(secret.nfc().collect())
}

/// Derive a 256-bit key-encryption key from a password or recovery key.
pub fn derive_key(secret: &str, salt: &[u8], params: &KdfParams) -> Result<Key, CryptoError> {
    params.validate()?;
    let argon_params =
        Params::new(params.memory_kib, params.iterations, params.parallelism, Some(KEY_LEN)).map_err(|e| {
            CryptoError::InvalidParams(tr!("The vault has invalid key derivation settings ({error}).", error = e))
        })?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let normalized = normalize_secret(secret);
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(normalized.as_bytes(), salt, out.as_mut())
        .map_err(|e| CryptoError::InvalidParams(tr!("Key derivation failed: {error}", error = e)))?;
    Ok(out)
}

/// Fill a buffer from the OS random number generator.
pub fn fill_random(buf: &mut [u8]) {
    // Without a working CSPRNG nothing here is safe, so this is a hard failure.
    getrandom::fill(buf).expect("the operating system's random number generator failed");
}

pub fn random_array<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    fill_random(&mut out);
    out
}

pub fn random_key() -> Key {
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    fill_random(key.as_mut());
    key
}

/// A uniformly distributed random number in `0..n` (rejection sampling, no modulo bias).
pub fn random_below(n: usize) -> usize {
    assert!(n > 0 && n <= u32::MAX as usize, "random_below: invalid bound");
    let n = n as u64;
    let span = 1u64 << 32;
    let limit = span - (span % n);
    loop {
        let x = u64::from(getrandom::u32().expect("the operating system's random number generator failed"));
        if x < limit {
            return (x % n) as usize;
        }
    }
}

/// Fisher-Yates shuffle with the OS RNG.
pub fn shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let j = random_below(i + 1);
        items.swap(i, j);
    }
}

fn cipher(key: &[u8; KEY_LEN]) -> Aes256Gcm {
    Aes256Gcm::new_from_slice(key).expect("AES-256 key has the right length")
}

/// Encrypt with AES-256-GCM. Returns `(nonce, ciphertext_with_tag)`.
pub fn encrypt(key: &[u8; KEY_LEN], plaintext: &[u8], aad: &[u8]) -> ([u8; NONCE_LEN], Vec<u8>) {
    let nonce_bytes: [u8; NONCE_LEN] = random_array();
    let nonce = Nonce::<aes_gcm::aead::consts::U12>::from(nonce_bytes);
    let ciphertext = cipher(key)
        .encrypt(&nonce, Payload { msg: plaintext, aad })
        .expect("AES-GCM encryption cannot fail for in-memory sizes");
    (nonce_bytes, ciphertext)
}

/// Decrypt and authenticate. The plaintext is wiped from memory when dropped.
pub fn decrypt(
    key: &[u8; KEY_LEN],
    nonce: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    let nonce_bytes: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| CryptoError::Decryption)?;
    let nonce = Nonce::<aes_gcm::aead::consts::U12>::from(nonce_bytes);
    let mut buffer = Zeroizing::new(ciphertext.to_vec());
    cipher(key).decrypt_in_place(&nonce, aad, &mut *buffer).map_err(|_| CryptoError::Decryption)?;
    Ok(buffer)
}

pub fn b64e(data: &[u8]) -> String {
    B64.encode(data)
}

pub fn b64d(text: &str) -> Result<Vec<u8>, base64::DecodeError> {
    B64.decode(text.as_bytes())
}

// ------------------------------------------------------------------------- recovery key

/// A new random recovery key like `ABCD-EFGH-...` (8 groups of 4).
pub fn generate_recovery_key() -> Zeroizing<String> {
    let chars: Zeroizing<String> = Zeroizing::new(
        (0..RECOVERY_CHARS).map(|_| RECOVERY_ALPHABET[random_below(RECOVERY_ALPHABET.len())] as char).collect(),
    );
    format_recovery_key(&chars)
}

fn format_recovery_key(chars: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(chars.len() + chars.len() / RECOVERY_GROUP));
    for (i, ch) in chars.chars().enumerate() {
        if i > 0 && i % RECOVERY_GROUP == 0 {
            out.push('-');
        }
        out.push(ch);
    }
    out
}

/// Canonicalise user input: ignore case, spaces and dashes; fix look-alike letters.
pub fn normalize_recovery_key(text: &str) -> Result<Zeroizing<String>, String> {
    let cleaned: Zeroizing<String> = Zeroizing::new(
        text.chars()
            .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
            .flat_map(char::to_uppercase)
            .map(|c| match c {
                'O' => '0',
                'I' | 'L' => '1',
                other => other,
            })
            .collect(),
    );
    let count = cleaned.chars().count();
    if count != RECOVERY_CHARS {
        return Err(tr!(
            "A recovery key has {expected} characters (you entered {count}).",
            expected = RECOVERY_CHARS,
            count = count
        ));
    }
    let mut bad: Vec<char> =
        cleaned.chars().filter(|c| !c.is_ascii() || !RECOVERY_ALPHABET.contains(&(*c as u8))).collect();
    if !bad.is_empty() {
        bad.sort_unstable();
        bad.dedup();
        let list: Vec<String> = bad.iter().map(char::to_string).collect();
        return Err(tr!("Invalid character(s) in the recovery key: {chars}", chars = list.join(" ")));
    }
    Ok(format_recovery_key(&cleaned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_roundtrip_and_tamper() {
        let key = random_key();
        let (nonce, ct) = encrypt(&key, b"hello", b"aad");
        assert_eq!(&**decrypt(&key, &nonce, &ct, b"aad").unwrap(), b"hello");
        assert_eq!(decrypt(&key, &nonce, &ct, b"other"), Err(CryptoError::Decryption));
        let mut bad = ct.clone();
        bad[0] ^= 1;
        assert_eq!(decrypt(&key, &nonce, &bad, b"aad"), Err(CryptoError::Decryption));
        assert_eq!(decrypt(&random_key(), &nonce, &ct, b"aad"), Err(CryptoError::Decryption));
    }

    #[test]
    fn argon2id_known_answer() {
        // RFC 9106 style check: same input -> same key; different salt -> different key.
        let p = KdfParams::fast_for_tests();
        let a = derive_key("pw", b"0123456789abcdef", &p).unwrap();
        let b = derive_key("pw", b"0123456789abcdef", &p).unwrap();
        let c = derive_key("pw", b"fedcba9876543210", &p).unwrap();
        assert_eq!(*a, *b);
        assert_ne!(*a, *c);
    }

    #[test]
    fn argon2id_reference_vector() {
        // Argon2id v1.3, m=64 KiB, t=1, p=1, password "password", salt "somesalt",
        // tag length 32 (cross-checked with the reference implementation / argon2-cffi).
        let p = KdfParams { algorithm: "argon2id".into(), memory_kib: 64, iterations: 1, parallelism: 1 };
        let key = derive_key("password", b"somesalt", &p).unwrap();
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, ARGON2_VECTOR);
    }
    const ARGON2_VECTOR: &str = "729c7a54441bc13559bdca71348c4e554599e719c08a952601ed5c83618c1bbd";

    #[test]
    fn kdf_bounds() {
        let mut p = KdfParams::default();
        assert!(p.validate().is_ok());
        p.memory_kib = u32::MAX;
        assert!(p.validate().is_err());
        assert!(KdfParams { iterations: 0, ..Default::default() }.validate().is_err());
        assert!(KdfParams { algorithm: "scrypt".into(), ..Default::default() }.validate().is_err());
    }

    #[test]
    fn nfc_normalization() {
        let p = KdfParams::fast_for_tests();
        let composed = derive_key("caf\u{e9}", b"0123456789abcdef", &p).unwrap();
        let decomposed = derive_key("cafe\u{301}", b"0123456789abcdef", &p).unwrap();
        assert_eq!(*composed, *decomposed);
    }

    #[test]
    fn recovery_keys() {
        let key = generate_recovery_key();
        assert_eq!(key.len(), 39);
        assert_eq!(key.split('-').count(), 8);
        let sloppy = key.to_lowercase().replace('-', " ").replace('0', "o");
        assert_eq!(*normalize_recovery_key(&sloppy).unwrap(), *key);
        assert!(normalize_recovery_key("too-short").unwrap_err().contains("32 characters"));
        let bad = "U".repeat(32);
        assert!(normalize_recovery_key(&bad).unwrap_err().contains("Invalid character"));
    }

    #[test]
    fn random_below_covers_range() {
        let mut seen = [false; 7];
        for _ in 0..500 {
            seen[random_below(7)] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }
}
