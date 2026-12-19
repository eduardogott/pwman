//! Interface language. English text is the key; other languages are looked up in a catalog
//! shared with the UI (`src/locales/<code>.json`), so a message is translated once for both.
//!
//! ```ignore
//! tr!("The vault is locked.")
//! tr!("Couldn't open {file}: {error}", file = path.display(), error = e)
//! trn!("{n} day", "{n} days", days)
//! ```
//!
//! Only text shown to the user is translated. Anything stored (vault contents, CSV columns,
//! template field names) stays in English, so files don't depend on the language.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    En,
    PtBr,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::En, Language::PtBr];

    /// The code used in settings and by the UI: `en`, `pt-BR`.
    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::PtBr => "pt-BR",
        }
    }

    /// A setting value (`en`, `pt-BR`); `None` for anything else, e.g. `system`.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code.trim()))
    }

    /// The best language for a system locale such as `pt_BR.UTF-8`, `pt-PT` or `en-US`.
    /// Any Portuguese gets the Brazilian translation; everything else gets English.
    pub fn from_locale(locale: &str) -> Self {
        let lang = locale.trim().split(['_', '-', '.', '@']).next().unwrap_or("");
        if lang.eq_ignore_ascii_case("pt") { Language::PtBr } else { Language::En }
    }

    /// Whether `n` takes the singular form ("1 day"; in Portuguese also "0 dia").
    pub fn is_one(self, n: u64) -> bool {
        match self {
            Language::En => n == 1,
            Language::PtBr => n <= 1,
        }
    }

    fn catalog(self) -> Option<&'static HashMap<String, String>> {
        static PT_BR: OnceLock<HashMap<String, String>> = OnceLock::new();
        match self {
            Language::En => None,
            Language::PtBr => Some(PT_BR.get_or_init(|| parse_catalog(PT_BR_JSON))),
        }
    }
}

const PT_BR_JSON: &str = include_str!("../../../src/locales/pt-BR.json");

fn parse_catalog(json: &str) -> HashMap<String, String> {
    // Checked by a test; a broken catalog must never stop the app (it falls back to English).
    serde_json::from_str(json).unwrap_or_default()
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(lang: Language) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Language::PtBr,
        _ => Language::En,
    }
}

/// The translation of `key` in `lang` (or `key` itself if there is none).
pub fn lookup_in(lang: Language, key: &str) -> &str {
    lang.catalog().and_then(|c| c.get(key)).map_or(key, String::as_str)
}

/// The translation of `key` in the current language.
pub fn lookup(key: &str) -> &str {
    lookup_in(language(), key)
}

/// Translate a message. Text that isn't in the catalog (including messages that are already
/// translated) comes back unchanged, so this is safe to apply to any message shown to the user.
pub fn tr(key: &str) -> String {
    lookup(key).to_string()
}

/// Replace `{name}` placeholders in a (translated) template.
pub fn fill(template: &str, params: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let name_len =
            after.find('}').filter(|&end| after[..end].chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        match name_len.and_then(|end| params.iter().find(|(n, _)| *n == &after[..end]).map(|(_, v)| (end, v))) {
            Some((end, value)) => {
                out.push_str(&value.to_string());
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Pick the singular or plural key for `n` in the current language.
pub fn plural_key<'a>(n: u64, one: &'a str, other: &'a str) -> &'a str {
    if language().is_one(n) { one } else { other }
}

/// Translate a message, filling in `name = value` placeholders.
#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::i18n::tr($key)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::fill(
            $crate::i18n::lookup($key),
            &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+],
        )
    };
}

/// Translate a message with a count: `trn!("{n} day", "{n} days", count, other = value)`.
#[macro_export]
macro_rules! trn {
    ($one:literal, $other:literal, $n:expr $(, $name:ident = $value:expr)* $(,)?) => {{
        let n = $n;
        $crate::i18n::fill(
            $crate::i18n::lookup($crate::i18n::plural_key(n as u64, $one, $other)),
            &[("n", &n as &dyn ::std::fmt::Display) $(, (stringify!($name), &$value as &dyn ::std::fmt::Display))*],
        )
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(text: &str) -> Vec<String> {
        let mut names: Vec<String> = text
            .split('{')
            .skip(1)
            .filter_map(|s| s.split_once('}').map(|(n, _)| n.to_string()))
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    #[test]
    fn catalog_is_valid() {
        let raw: serde_json::Value = serde_json::from_str(PT_BR_JSON).expect("pt-BR.json is valid JSON");
        let map = raw.as_object().expect("pt-BR.json is an object");
        assert!(map.len() > 100, "the catalog looks empty");
        for (key, value) in map {
            let value = value.as_str().unwrap_or_else(|| panic!("{key:?} is not a string"));
            assert!(!value.trim().is_empty(), "{key:?} has no translation");
            assert_eq!(placeholders(key), placeholders(value), "placeholders differ in {key:?}");
        }
        assert_eq!(Language::PtBr.catalog().map(HashMap::len), Some(map.len()));
    }

    #[test]
    fn lookup_and_fill() {
        assert_eq!(lookup_in(Language::En, "The vault is locked."), "The vault is locked.");
        assert_eq!(lookup_in(Language::PtBr, "The vault is locked."), "O cofre está bloqueado.");
        assert_eq!(lookup_in(Language::PtBr, "not in the catalog"), "not in the catalog");
        let file = "a.pwm";
        assert_eq!(fill("Open {file} ({n})", &[("file", &file), ("n", &3)]), "Open a.pwm (3)");
        assert_eq!(fill("{unknown} {} {file", &[("file", &file)]), "{unknown} {} {file");
        assert_eq!(fill("{file}{file}", &[("file", &file)]), "a.pwma.pwm");
    }

    #[test]
    fn languages() {
        assert_eq!(Language::from_code("pt-br"), Some(Language::PtBr));
        assert_eq!(Language::from_code("system"), None);
        assert_eq!(Language::from_locale("pt_BR.UTF-8"), Language::PtBr);
        assert_eq!(Language::from_locale("pt-PT"), Language::PtBr);
        assert_eq!(Language::from_locale("en-US"), Language::En);
        assert_eq!(Language::from_locale("de_DE"), Language::En);
        assert_eq!(Language::from_locale(""), Language::En);
        assert!(Language::PtBr.is_one(0) && !Language::En.is_one(0));
        assert!(Language::En.is_one(1) && !Language::En.is_one(2) && !Language::PtBr.is_one(2));
        // Tests run with the default language.
        assert_eq!(language(), Language::En);
        assert_eq!(trn!("{n} day", "{n} days", 2), "2 days");
        assert_eq!(tr!("{a} and {b}", a = 1, b = "two"), "1 and two");
    }
}
