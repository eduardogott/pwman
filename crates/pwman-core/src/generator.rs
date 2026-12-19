//! Password and passphrase generation using the OS cryptographic RNG.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::crypto::{random_below, shuffle};
use crate::tr;

pub const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
pub const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
pub const DIGITS: &str = "0123456789";
pub const DEFAULT_SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.<>?/~";
pub const AMBIGUOUS: &str = "Il1O0o|`'\"";

pub const MIN_LENGTH: u32 = 4;
pub const MAX_LENGTH: u32 = 128;
pub const MIN_WORDS: u32 = 3;
pub const MAX_WORDS: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneratorOptions {
    pub length: u32,
    pub use_lower: bool,
    pub use_upper: bool,
    pub use_digits: bool,
    pub use_symbols: bool,
    pub min_lower: u32,
    pub min_upper: u32,
    pub min_digits: u32,
    pub min_symbols: u32,
    pub exclude_ambiguous: bool,
    pub symbols: String,
    pub exclude_chars: String,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            length: 20,
            use_lower: true,
            use_upper: true,
            use_digits: true,
            use_symbols: true,
            min_lower: 1,
            min_upper: 1,
            min_digits: 2,
            min_symbols: 2,
            exclude_ambiguous: false,
            symbols: DEFAULT_SYMBOLS.into(),
            exclude_chars: String::new(),
        }
    }
}

/// One enabled character class: its name, allowed characters and minimum count.
#[derive(Clone, Debug)]
pub struct Pool {
    pub name: &'static str,
    pub chars: Vec<char>,
    pub minimum: u32,
}

fn dedup_chars(chars: impl Iterator<Item = char>) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for c in chars {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

impl GeneratorOptions {
    /// Enabled character classes, after exclusions.
    pub fn pools(&self) -> Vec<Pool> {
        let excluded: Vec<char> =
            self.exclude_chars.chars().chain(if self.exclude_ambiguous { AMBIGUOUS } else { "" }.chars()).collect();
        let classes = [
            ("lower", self.use_lower, LOWER, self.min_lower),
            ("upper", self.use_upper, UPPER, self.min_upper),
            ("digits", self.use_digits, DIGITS, self.min_digits),
            ("symbols", self.use_symbols, self.symbols.as_str(), self.min_symbols),
        ];
        classes
            .into_iter()
            .filter(|(_, enabled, _, _)| *enabled)
            .map(|(name, _, chars, minimum)| Pool {
                name,
                chars: dedup_chars(chars.chars().filter(|c| !excluded.contains(c) && !c.is_whitespace())),
                minimum,
            })
            .collect()
    }

    /// Problems that make the options unusable (empty if they are fine).
    pub fn validate(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let pools = self.pools();
        if pools.is_empty() {
            problems.push(tr!("Select at least one character type."));
        }
        if !(MIN_LENGTH..=MAX_LENGTH).contains(&self.length) {
            problems.push(tr!("Length must be between {min} and {max}.", min = MIN_LENGTH, max = MAX_LENGTH));
        }
        for p in &pools {
            if p.chars.is_empty() {
                problems.push(match p.name {
                    "lower" => tr!("No lower-case letters left after exclusions."),
                    "upper" => tr!("No upper-case letters left after exclusions."),
                    "digits" => tr!("No numbers left after exclusions."),
                    _ => tr!("No symbols left after exclusions."),
                });
            }
        }
        let total_min: u32 = pools.iter().map(|p| p.minimum).sum();
        if total_min > self.length {
            problems.push(tr!(
                "The minimum counts add up to {total}, more than the length ({length}).",
                total = total_min,
                length = self.length
            ));
        }
        problems
    }

    pub fn alphabet(&self) -> Vec<char> {
        dedup_chars(self.pools().into_iter().flat_map(|p| p.chars))
    }

    pub fn entropy_bits(&self) -> f64 {
        let n = self.alphabet().len();
        if n == 0 { 0.0 } else { f64::from(self.length) * (n as f64).log2() }
    }
}

fn pick(chars: &[char]) -> char {
    chars[random_below(chars.len())]
}

pub fn generate_password(options: &GeneratorOptions) -> Result<String, String> {
    let problems = options.validate();
    if !problems.is_empty() {
        return Err(problems.join(" "));
    }
    let pools = options.pools();
    let mut chars: Vec<char> = Vec::with_capacity(options.length as usize);
    for p in &pools {
        chars.extend((0..p.minimum).map(|_| pick(&p.chars)));
    }
    let everything = options.alphabet();
    while chars.len() < options.length as usize {
        chars.push(pick(&everything));
    }
    shuffle(&mut chars);
    Ok(chars.into_iter().collect())
}

// --------------------------------------------------------------------------- passphrases

/// EFF large wordlist (7776 words, ~12.9 bits each). CC BY 3.0, see THIRD_PARTY_NOTICES.
pub fn wordlist() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        include_str!("../assets/eff_large_wordlist.txt").lines().map(str::trim).filter(|w| !w.is_empty()).collect()
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PassphraseOptions {
    pub words: u32,
    pub separator: String,
    pub capitalize: bool,
    pub include_number: bool,
}

impl Default for PassphraseOptions {
    fn default() -> Self {
        Self { words: 5, separator: "-".into(), capitalize: true, include_number: true }
    }
}

impl PassphraseOptions {
    pub fn entropy_bits(&self) -> f64 {
        let mut bits = f64::from(self.words) * (wordlist().len() as f64).log2();
        if self.include_number {
            bits += (10.0 * f64::from(self.words)).log2();
        }
        bits
    }
}

pub fn generate_passphrase(options: &PassphraseOptions) -> Result<String, String> {
    if !(MIN_WORDS..=MAX_WORDS).contains(&options.words) {
        return Err(tr!("Use between {min} and {max} words.", min = MIN_WORDS, max = MAX_WORDS));
    }
    let list = wordlist();
    let mut words: Vec<String> = (0..options.words)
        .map(|_| {
            let w = list[random_below(list.len())];
            if options.capitalize {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
            } else {
                w.to_string()
            }
        })
        .collect();
    if options.include_number {
        let idx = random_below(words.len());
        words[idx].push(char::from(b'0' + random_below(10) as u8));
    }
    Ok(words.join(&options.separator))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn respects_minimums() {
        for (length, min_digits, min_symbols) in [(8, 2, 2), (20, 5, 5), (12, 0, 12), (64, 10, 3)] {
            let opts =
                GeneratorOptions { length, min_digits, min_symbols, min_upper: 0, min_lower: 0, ..Default::default() };
            for _ in 0..200 {
                let pw = generate_password(&opts).unwrap();
                assert_eq!(pw.chars().count(), length as usize);
                assert!(pw.chars().filter(char::is_ascii_digit).count() >= min_digits as usize);
                assert!(pw.chars().filter(|c| opts.symbols.contains(*c)).count() >= min_symbols as usize);
            }
        }
    }

    #[test]
    fn character_sets() {
        let opts = GeneratorOptions {
            length: 30,
            use_upper: false,
            use_symbols: false,
            min_upper: 0,
            min_symbols: 0,
            ..Default::default()
        };
        for _ in 0..50 {
            let pw = generate_password(&opts).unwrap();
            assert!(pw.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
        }
    }

    #[test]
    fn excludes_ambiguous_and_custom() {
        let opts = GeneratorOptions {
            length: 100,
            exclude_ambiguous: true,
            exclude_chars: "abc#".into(),
            ..Default::default()
        };
        let all: String = (0..20).map(|_| generate_password(&opts).unwrap()).collect();
        assert!(!all.chars().any(|c| AMBIGUOUS.contains(c) || "abc#".contains(c)));
    }

    #[test]
    fn invalid_options() {
        let err =
            generate_password(&GeneratorOptions { length: 6, min_digits: 4, min_symbols: 4, ..Default::default() })
                .unwrap_err();
        assert!(err.contains("add up"));
        let err = generate_password(&GeneratorOptions {
            use_lower: false,
            use_upper: false,
            use_digits: false,
            use_symbols: false,
            ..Default::default()
        })
        .unwrap_err();
        assert!(err.contains("at least one"));
        assert!(generate_password(&GeneratorOptions { length: 3, ..Default::default() }).is_err());
        assert!(generate_password(&GeneratorOptions { symbols: " ".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn uses_whole_alphabet() {
        let opts = GeneratorOptions {
            length: 128,
            min_digits: 0,
            min_symbols: 0,
            min_lower: 0,
            min_upper: 0,
            ..Default::default()
        };
        let seen: HashSet<char> =
            (0..40).flat_map(|_| generate_password(&opts).unwrap().chars().collect::<Vec<_>>()).collect();
        let expected: HashSet<char> = format!("{LOWER}{UPPER}{DIGITS}{}", opts.symbols).chars().collect();
        assert_eq!(seen, expected);
    }

    #[test]
    fn passphrase() {
        let opts = PassphraseOptions { words: 6, separator: ".".into(), capitalize: true, include_number: true };
        let phrase = generate_passphrase(&opts).unwrap();
        let parts: Vec<&str> = phrase.split('.').collect();
        assert_eq!(parts.len(), 6);
        assert!(parts.iter().all(|p| p.chars().next().unwrap().is_uppercase()));
        assert_eq!(parts.iter().filter(|p| p.chars().any(|c| c.is_ascii_digit())).count(), 1);
        assert!(opts.entropy_bits() > 77.0);
        assert_eq!(wordlist().len(), 7776);
        assert!(generate_passphrase(&PassphraseOptions { words: 2, ..Default::default() }).is_err());
    }
}
