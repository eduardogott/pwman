//! Password health rating.
//!
//! The overall score (0-100) combines four sub-scores:
//!
//! * **Strength** - how many guesses an attacker would need, estimated with zxcvbn
//!   (dictionary words, names, keyboard patterns, dates, l33t substitutions, repeats,
//!   sequences and the most common leaked passwords).
//! * **Length** - longer is better; 16+ characters is ideal.
//! * **Variety** - lower case, upper case, digits and symbols, plus how many characters
//!   are unique.
//! * **Age** - days since the password was last changed, relative to the configured maximum
//!   age. Age is a mild penalty: nothing until the password reaches the maximum age, then the
//!   score slowly drops, by at most 25 % (at three times the maximum age). A strong password
//!   stays at least "Good".
//!
//! A password reused across several entries is capped at "Weak", because one breached site
//! exposes all of them.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use zeroize::Zeroizing;
use zxcvbn::feedback::{Suggestion, Warning};

use crate::models::age_in_days;
use crate::{tr, trn};

pub const LABELS: [(u32, &str); 5] = [(80, "Strong"), (60, "Good"), (40, "Fair"), (20, "Weak"), (0, "Very weak")];
/// The oldest passwords lose at most this fraction of their score.
pub const AGE_MAX_PENALTY: f64 = 0.25;
/// Reused passwords are capped at this score ("Weak").
pub const REUSE_CAP: f64 = 35.0;
const ZXCVBN_MAX_CHARS: usize = 72; // longer input adds nothing and gets slow
const CACHE_LIMIT: usize = 5000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StrengthReport {
    /// Overall, including age and reuse penalties.
    pub score: u32,
    pub label: String,
    /// The password itself (strength, length, variety) - ignores age and reuse.
    pub quality: u32,
    pub strength_score: u32,
    pub length_score: u32,
    pub variety_score: u32,
    pub age_score: Option<u32>,
    pub age_days: Option<i64>,
    pub reused_count: usize,
    /// In the interface language, like `feedback`. `label` stays in English (it is a key).
    pub crack_time: String,
    pub feedback: Vec<String>,
}

pub fn label_for(score: u32) -> &'static str {
    LABELS.iter().find(|(threshold, _)| score >= *threshold).map(|(_, l)| *l).unwrap_or("Very weak")
}

fn round(x: f64) -> u32 {
    x.round_ties_even().clamp(0.0, 100.0) as u32
}

fn interp(x: f64, points: &[(f64, f64)]) -> f64 {
    if x <= points[0].0 {
        return points[0].1;
    }
    for w in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    points[points.len() - 1].1
}

// --------------------------------------------------------------------------- zxcvbn cache

#[derive(Clone)]
struct Analysis {
    guesses_log10: f64,
    warning: Option<Warning>,
    suggestions: Vec<Suggestion>,
    /// At 10^4 guesses per second (an offline attack on a slow hash).
    crack_seconds: u64,
}

/// Keyed by a hash so the cache itself holds no plaintext. Cleared when the vault locks.
fn cache() -> &'static Mutex<HashMap<[u8; 32], Analysis>> {
    static CACHE: OnceLock<Mutex<HashMap<[u8; 32], Analysis>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Drop cached analyses. Call on lock.
pub fn clear_cache() {
    if let Ok(mut c) = cache().lock() {
        c.clear();
    }
}

pub fn cache_len() -> usize {
    cache().lock().map(|c| c.len()).unwrap_or(0)
}

fn cache_key(truncated: &str, user_inputs: &[&str]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(truncated.as_bytes());
    for input in user_inputs {
        hasher.update([0u8]);
        hasher.update(input.as_bytes());
    }
    hasher.finalize().into()
}

fn analyse(password: &str, user_inputs: &[&str]) -> Analysis {
    let truncated: Zeroizing<String> = Zeroizing::new(password.chars().take(ZXCVBN_MAX_CHARS).collect());
    let key = cache_key(&truncated, user_inputs);
    if let Some(hit) = cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
        return hit;
    }
    let result = zxcvbn::zxcvbn(&truncated, user_inputs);
    let feedback = result.feedback();
    let analysis = Analysis {
        guesses_log10: result.guesses_log10(),
        warning: feedback.and_then(|f| f.warning()),
        suggestions: feedback.map(|f| f.suggestions().to_vec()).unwrap_or_default(),
        crack_seconds: std::time::Duration::from(result.crack_times().offline_slow_hashing_1e4_per_second()).as_secs(),
    };
    if let Ok(mut c) = cache().lock() {
        if c.len() > CACHE_LIMIT {
            c.clear();
        }
        c.insert(key, analysis.clone());
    }
    analysis
}

fn warning_text(w: Warning) -> String {
    match w {
        Warning::StraightRowsOfKeysAreEasyToGuess => tr!("Straight rows of keys are easy to guess."),
        Warning::ShortKeyboardPatternsAreEasyToGuess => tr!("Short keyboard patterns are easy to guess."),
        Warning::RepeatsLikeAaaAreEasyToGuess => tr!("Repeats like “aaa” are easy to guess."),
        Warning::RepeatsLikeAbcAbcAreOnlySlightlyHarderToGuess => {
            tr!("Repeats like “abcabcabc” are only slightly harder to guess than “abc”.")
        }
        Warning::ThisIsATop10Password => tr!("This is a top-10 common password."),
        Warning::ThisIsATop100Password => tr!("This is a top-100 common password."),
        Warning::ThisIsACommonPassword => tr!("This is a very common password."),
        Warning::ThisIsSimilarToACommonlyUsedPassword => tr!("This is similar to a commonly used password."),
        Warning::SequencesLikeAbcAreEasyToGuess => tr!("Sequences like abc or 6543 are easy to guess."),
        Warning::RecentYearsAreEasyToGuess => tr!("Recent years are easy to guess."),
        Warning::AWordByItselfIsEasyToGuess => tr!("A word by itself is easy to guess."),
        Warning::DatesAreOftenEasyToGuess => tr!("Dates are often easy to guess."),
        Warning::NamesAndSurnamesByThemselvesAreEasyToGuess => {
            tr!("Names and surnames by themselves are easy to guess.")
        }
        Warning::CommonNamesAndSurnamesAreEasyToGuess => tr!("Common names and surnames are easy to guess."),
    }
}

fn suggestion_text(s: Suggestion) -> String {
    match s {
        Suggestion::UseAFewWordsAvoidCommonPhrases => tr!("Use a few words, avoid common phrases."),
        Suggestion::NoNeedForSymbolsDigitsOrUppercaseLetters => {
            tr!("No need for symbols, digits, or uppercase letters.")
        }
        Suggestion::AddAnotherWordOrTwo => tr!("Add another word or two. Uncommon words are better."),
        Suggestion::CapitalizationDoesntHelpVeryMuch => tr!("Capitalization doesn't help very much."),
        Suggestion::AllUppercaseIsAlmostAsEasyToGuessAsAllLowercase => {
            tr!("All-uppercase is almost as easy to guess as all-lowercase.")
        }
        Suggestion::ReversedWordsArentMuchHarderToGuess => tr!("Reversed words aren't much harder to guess."),
        Suggestion::PredictableSubstitutionsDontHelpVeryMuch => {
            tr!("Predictable substitutions like “@” instead of “a” don't help very much.")
        }
        Suggestion::UseALongerKeyboardPatternWithMoreTurns => tr!("Use a longer keyboard pattern with more turns."),
        Suggestion::AvoidRepeatedWordsAndCharacters => tr!("Avoid repeated words and characters."),
        Suggestion::AvoidSequences => tr!("Avoid sequences."),
        Suggestion::AvoidRecentYears => tr!("Avoid recent years."),
        Suggestion::AvoidYearsThatAreAssociatedWithYou => tr!("Avoid years that are associated with you."),
        Suggestion::AvoidDatesAndYearsThatAreAssociatedWithYou => {
            tr!("Avoid dates and years that are associated with you.")
        }
    }
}

/// "less than a second", "3 hours", "centuries" (the same steps as zxcvbn).
pub fn crack_time_text(seconds: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = MINUTE * 60;
    const DAY: u64 = HOUR * 24;
    const MONTH: u64 = DAY * 31;
    const YEAR: u64 = MONTH * 12;
    const CENTURY: u64 = YEAR * 100;
    match seconds {
        0 => tr!("less than a second"),
        s if s < MINUTE => trn!("{n} second", "{n} seconds", s),
        s if s < HOUR => trn!("{n} minute", "{n} minutes", s / MINUTE),
        s if s < DAY => trn!("{n} hour", "{n} hours", s / HOUR),
        s if s < MONTH => trn!("{n} day", "{n} days", s / DAY),
        s if s < YEAR => trn!("{n} month", "{n} months", s / MONTH),
        s if s < CENTURY => trn!("{n} year", "{n} years", s / YEAR),
        _ => tr!("centuries"),
    }
}

// --------------------------------------------------------------------------- sub-scores

pub fn length_score(password: &str) -> u32 {
    const POINTS: [(f64, f64); 9] = [
        (0.0, 0.0),
        (4.0, 5.0),
        (6.0, 15.0),
        (8.0, 30.0),
        (10.0, 50.0),
        (12.0, 65.0),
        (14.0, 78.0),
        (16.0, 88.0),
        (20.0, 100.0),
    ];
    round(interp(password.chars().count() as f64, &POINTS))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CharacterClasses {
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl CharacterClasses {
    pub fn count(&self) -> usize {
        [self.lower, self.upper, self.digits, self.symbols].iter().filter(|x| **x).count()
    }
}

pub fn character_classes(password: &str) -> CharacterClasses {
    CharacterClasses {
        lower: password.chars().any(char::is_lowercase),
        upper: password.chars().any(char::is_uppercase),
        digits: password.chars().any(char::is_numeric),
        symbols: password.chars().any(|c| !c.is_alphanumeric()),
    }
}

pub fn variety_score(password: &str) -> u32 {
    let total = password.chars().count();
    if total == 0 {
        return 0;
    }
    let base = [0.0, 20.0, 50.0, 80.0, 100.0][character_classes(password).count()];
    let mut unique: Vec<char> = password.chars().collect();
    unique.sort_unstable();
    unique.dedup();
    // Heavily repeated characters ("aaaaaa1!") reduce variety.
    let factor = (0.4 + unique.len() as f64 / total as f64).min(1.0);
    round(base * factor)
}

/// 10^4 guesses (instant) = 5, 10^8 (minutes offline) = 30, 10^16 (centuries) = 100.
pub fn strength_score(guesses_log10: f64) -> u32 {
    const POINTS: [(f64, f64); 8] =
        [(0.0, 0.0), (4.0, 5.0), (6.0, 15.0), (8.0, 30.0), (10.0, 55.0), (12.0, 75.0), (14.0, 90.0), (16.0, 100.0)];
    round(interp(guesses_log10, &POINTS))
}

/// 100 until the maximum age, then falls linearly to 0 at three times the maximum age.
pub fn age_score(days: Option<i64>, max_age_days: u32) -> Option<u32> {
    let days = days?;
    if max_age_days == 0 {
        return None;
    }
    let n = f64::from(max_age_days);
    Some(round(interp(days as f64, &[(0.0, 100.0), (n, 100.0), (3.0 * n, 0.0)])))
}

/// Multiplier applied to the quality score: 1.0 (fresh) down to 0.75 (very old).
pub fn age_factor(age: Option<u32>) -> f64 {
    age.map_or(1.0, |a| 1.0 - AGE_MAX_PENALTY * (1.0 - f64::from(a) / 100.0))
}

// --------------------------------------------------------------------------- evaluation

#[derive(Clone, Debug)]
pub struct Context<'a> {
    pub changed_at: Option<&'a str>,
    pub max_age_days: u32,
    /// Number of *other* entries using the same password.
    pub reused_count: usize,
    pub user_inputs: Vec<&'a str>,
    pub now: OffsetDateTime,
}

impl Default for Context<'_> {
    fn default() -> Self {
        Self {
            changed_at: None,
            max_age_days: 365,
            reused_count: 0,
            user_inputs: Vec::new(),
            now: OffsetDateTime::now_utc(),
        }
    }
}

/// Rate a password on its own (no age, no reuse).
pub fn evaluate_password(password: &str) -> StrengthReport {
    evaluate(password, &Context::default())
}

pub fn evaluate(password: &str, ctx: &Context<'_>) -> StrengthReport {
    if password.is_empty() {
        return StrengthReport {
            score: 0,
            label: "Empty".into(),
            quality: 0,
            strength_score: 0,
            length_score: 0,
            variety_score: 0,
            age_score: None,
            age_days: None,
            reused_count: ctx.reused_count,
            crack_time: String::new(),
            feedback: vec![tr!("No password set.")],
        };
    }
    let inputs: Vec<&str> = ctx.user_inputs.iter().copied().filter(|u| !u.is_empty()).collect();
    let result = analyse(password, &inputs);
    let s_strength = strength_score(result.guesses_log10);
    let s_length = length_score(password);
    let s_variety = variety_score(password);
    let days = ctx.changed_at.and_then(|c| age_in_days(c, ctx.now));
    let s_age = age_score(days, ctx.max_age_days);

    let quality = (0.5 * f64::from(s_strength) + 0.3 * f64::from(s_length) + 0.2 * f64::from(s_variety))
        // a guessable password can't be rescued by length
        .min(f64::from(s_strength) + 10.0);
    let mut score = quality * age_factor(s_age);
    if ctx.reused_count > 0 {
        score = score.min(REUSE_CAP);
    }
    let score = round(score);

    let mut feedback: Vec<String> = Vec::new();
    if let Some(w) = result.warning {
        feedback.push(warning_text(w));
    }
    if ctx.reused_count > 0 {
        feedback.push(trn!(
            "Reused in {n} other entry - use a unique password per site.",
            "Reused in {n} other entries - use a unique password per site.",
            ctx.reused_count
        ));
    }
    if password.chars().count() < 12 {
        feedback.push(tr!("Use at least 12 characters (16+ is better)."));
    }
    let classes = character_classes(password);
    let missing: Vec<String> = [
        (classes.lower, tr!("lower-case letters")),
        (classes.upper, tr!("upper-case letters")),
        (classes.digits, tr!("numbers")),
        (classes.symbols, tr!("symbols")),
    ]
    .into_iter()
    .filter(|(present, _)| !present)
    .map(|(_, name)| name)
    .collect();
    if !missing.is_empty() && s_strength < 90 {
        feedback.push(tr!("Add {kinds}.", kinds = missing.join(", ")));
    }
    if let (Some(_), Some(d)) = (s_age, days)
        && d >= i64::from(ctx.max_age_days)
    {
        feedback.push(tr!("Password is {days} days old - consider changing it.", days = d));
    }
    if s_strength < 80 {
        for s in result.suggestions.iter().map(|s| suggestion_text(*s)) {
            if !feedback.contains(&s) {
                feedback.push(s);
            }
        }
    }

    StrengthReport {
        score,
        label: label_for(score).into(),
        quality: round(quality),
        strength_score: s_strength,
        length_score: s_length,
        variety_score: s_variety,
        age_score: s_age,
        age_days: days,
        reused_count: ctx.reused_count,
        crack_time: crack_time_text(result.crack_seconds),
        feedback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{GeneratorOptions, generate_password};
    use crate::models::{format_iso, parse_iso};
    use time::Duration;

    #[test]
    fn generated_passwords_rate_strong() {
        let pw = generate_password(&GeneratorOptions::default()).unwrap();
        assert_eq!(evaluate_password(&pw).label, "Strong");
    }

    #[test]
    fn labels() {
        let cases: [(&str, &[&str]); 5] = [
            ("password", &["Very weak"]),
            ("Password123!", &["Very weak", "Weak"]),
            ("Summer2024!", &["Weak", "Fair"]),
            ("x7#Kp9!qLm2@", &["Good", "Strong"]),
            ("correct horse battery staple", &["Fair", "Good", "Strong"]),
        ];
        for (pw, expected) in cases {
            let r = evaluate_password(pw);
            assert!(expected.contains(&r.label.as_str()), "{pw}: got {} ({r:?})", r.label);
        }
        assert_eq!(evaluate_password("").label, "Empty");
    }

    #[test]
    fn age_reduces_score() {
        let pw = "Gd8#kL2!vQ9@zX4%tP6^";
        let now = parse_iso("2026-01-01T00:00:00Z").unwrap();
        let at = |days: i64, max: u32| {
            let changed = format_iso(now - Duration::days(days));
            evaluate(pw, &Context { changed_at: Some(&changed), max_age_days: max, now, ..Default::default() })
        };
        let (fresh, almost, old, ancient) = (at(10, 365), at(360, 365), at(400, 365), at(1000, 365));
        assert!(fresh.score == almost.score && almost.score > old.score && old.score > ancient.score);
        assert_eq!((fresh.age_days, fresh.age_score, almost.age_score), (Some(10), Some(100), Some(100)));
        assert!(old.feedback.iter().any(|f| f.contains("days old")));
        assert!(!almost.feedback.iter().any(|f| f.contains("days old")));
        // The penalty is mild: at most 25 %, so a strong password never drops below "Good".
        let very_old = at(5000, 365);
        assert_eq!(very_old.age_score, Some(0));
        assert!(very_old.score.abs_diff(round(f64::from(very_old.quality) * 0.75)) <= 1);
        assert_eq!(very_old.label, "Good");
        // 2 years old with the default 365-day maximum: half-way through the ramp -> -12.5 %.
        let two_years = at(730, 365);
        assert_eq!(two_years.age_score, Some(50));
        assert!(two_years.score.abs_diff(round(f64::from(two_years.quality) * 0.875)) <= 1);
        // Age can be ignored completely.
        let ignored = at(5000, 0);
        assert_eq!(ignored.age_score, None);
        assert_eq!(ignored.score, ignored.quality);
    }

    #[test]
    fn subscores() {
        assert_eq!(length_score(&"a".repeat(20)), 100);
        assert_eq!(length_score(""), 0);
        assert!(variety_score("abc") < variety_score("aB3$"));
        assert!(variety_score("aaaaaaaB3$") < variety_score("qwmzxkaB3$"));
        assert_eq!(strength_score(16.0), 100);
        assert_eq!(strength_score(8.0), 30);
    }

    #[test]
    fn reuse_caps_score() {
        let pw = "Gd8#kL2!vQ9@zX4%tP6^";
        let r = evaluate(pw, &Context { reused_count: 2, ..Default::default() });
        assert!(r.score <= 35);
        assert!(r.feedback.iter().any(|f| f.contains("Reused in 2 other entries")));
    }

    #[test]
    fn cache_clear() {
        let key = cache_key("something-unique-123", &[]);
        evaluate_password("something-unique-123");
        assert!(cache().lock().unwrap().contains_key(&key));
        clear_cache();
        assert!(!cache().lock().unwrap().contains_key(&key));
    }
}
