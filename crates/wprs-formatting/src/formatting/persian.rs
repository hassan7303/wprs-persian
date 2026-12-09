//! Persian text helpers for search normalization and optional digit maps.
//!
//! **Important:** these functions must not be applied to stored post content.
//! Use [`search_normalize`] only for query/index comparison keys.

/// Arabic Yeh (ي U+064A) → Persian Yeh (ی U+06CC).
const ARABIC_YEH: char = '\u{064A}';
const PERSIAN_YEH: char = '\u{06CC}';
/// Arabic Kaf (ك U+0643) → Persian Kaf (ک U+06A9).
const ARABIC_KAF: char = '\u{0643}';
const PERSIAN_KAF: char = '\u{06A9}';
const ZWNJ: char = '\u{200C}';

const PERSIAN_DIGITS: &[char] = &['۰', '۱', '۲', '۳', '۴', '۵', '۶', '۷', '۸', '۹'];
const ARABIC_INDIC_DIGITS: &[char] = &['٠', '١', '٢', '٣', '٤', '٥', '٦', '٧', '٨', '٩'];

/// Fold Arabic Yeh/Kaf to Persian forms and optionally strip ZWNJ for search keys.
///
/// Does not alter punctuation beyond ZWNJ handling. Safe for mixed FA/EN text.
pub fn search_normalize(input: &str, strip_zwnj: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        let c = match c {
            ARABIC_YEH => PERSIAN_YEH,
            ARABIC_KAF => PERSIAN_KAF,
            ZWNJ if strip_zwnj => continue,
            other => other,
        };
        out.push(c);
    }
    out
}

/// Convert Latin digits `0-9` to Persian digits `۰-۹`.
pub fn to_persian_digits(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for c in input.chars() {
        if let Some(d) = c.to_digit(10) {
            out.push(PERSIAN_DIGITS[d as usize]);
        } else {
            out.push(c);
        }
    }
    out
}

/// Convert Persian / Arabic-Indic digits to Latin `0-9`.
pub fn to_latin_digits(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if let Some(i) = PERSIAN_DIGITS.iter().position(|&d| d == c) {
            out.push(char::from_digit(i as u32, 10).unwrap());
        } else if let Some(i) = ARABIC_INDIC_DIGITS.iter().position(|&d| d == c) {
            out.push(char::from_digit(i as u32, 10).unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yeh_kaf_zwnj_search_normalize() {
        // ك (Arabic kaf) + ي (Arabic yeh) → Persian forms
        let arabic = format!("كتا{ARABIC_YEH}ب");
        let normalized = search_normalize(&arabic, true);
        assert!(normalized.contains(PERSIAN_YEH), "{normalized}");
        assert!(normalized.contains(PERSIAN_KAF), "{normalized}");
        assert!(!normalized.contains(ARABIC_YEH));
        assert!(!normalized.contains(ARABIC_KAF));

        let with_zwnj = format!("برنامه{ZWNJ}نویسی");
        assert!(!search_normalize(&with_zwnj, true).contains(ZWNJ));
        assert!(search_normalize(&with_zwnj, false).contains(ZWNJ));
    }

    #[test]
    fn digit_maps_roundtrip() {
        assert_eq!(to_persian_digits("2026-12-09"), "۲۰۲۶-۱۲-۰۹");
        assert_eq!(to_latin_digits("۲۰۲۶-١٢-٠٩"), "2026-12-09");
        assert_eq!(to_latin_digits(&to_persian_digits("42")), "42");
    }

    #[test]
    fn mixed_text_unchanged_except_folds() {
        let s = "Hello کتاب 123";
        assert_eq!(search_normalize(s, true), s);
    }
}
