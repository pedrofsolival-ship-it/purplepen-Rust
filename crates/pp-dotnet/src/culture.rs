//! Culture dependent behaviour of .NET that Purple Pen results depend on, with the culture as explicit input
//! instead of the thread's current culture: whether a region uses the metric system (`RegionInfo.IsMetric`) and
//! the comparison of strings (`string.Compare(a, b, StringComparison.CurrentCulture)`).
//!
//! The reference results were generated with the culture `en-GB`. The string comparison is an approximation of
//! the ICU collation of that culture, written for the codes of controls (ASCII letters and digits, with a
//! mapping of the Latin-1 accented letters): punctuation sorts before digits, digits before letters, letters
//! alphabetically ignoring case and accents first, then accents, then case with lower case first. The unit tests
//! hold the orderings observed on .NET 10 (SDK 10.0.403, ICU).

use crate::error::DotNetError;
use std::cmp::Ordering;

/// Extracts the region of a culture name (`en-GB` gives `GB`), like `new RegionInfo(cultureName)` does. A name
/// without a region (an empty or neutral culture such as `de`) is an `ArgumentException`.
pub fn region_of_culture(culture_name: &str) -> Result<String, DotNetError> {
    let region = culture_name.split('-').skip(1).find(|part| {
        (part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
            || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
    });
    match region {
        Some(region) => Ok(region.to_ascii_uppercase()),
        None => {
            Err(DotNetError::Argument(format!("Culture name '{culture_name}' is not supported (it has no region).")))
        }
    }
}

/// `RegionInfo.IsMetric` for a two-letter region code: false for the United States, Liberia and Myanmar, true
/// for all other regions (the United Kingdom included).
pub fn is_region_metric(region: &str) -> bool {
    !matches!(region.to_ascii_uppercase().as_str(), "US" | "LR" | "MM")
}

/// `RegionInfo.IsMetric` of the region of a culture name (for example `en-GB` is metric, `en-US` is not).
pub fn is_culture_metric(culture_name: &str) -> Result<bool, DotNetError> {
    Ok(is_region_metric(&region_of_culture(culture_name)?))
}

/// Punctuation and symbols in collation order (they sort before digits).
const PUNCTUATION_ORDER: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";

/// The collation weights of one character.
struct Weights {
    /// Primary weight: class and value.
    primary: (u8, u32),
    /// Secondary weight: 0 for no accent.
    accent: u8,
    /// Tertiary weight: 0 for lower case, 1 for upper case or ligature.
    case: u8,
}

/// Maps a Latin-1 accented letter to its base letter and an accent weight.
fn strip_accent(c: char) -> Option<(&'static str, u8)> {
    let (base, accent) = match c.to_ascii_lowercase() {
        'à' | 'À' => ("a", 1),
        'á' | 'Á' => ("a", 2),
        'â' | 'Â' => ("a", 3),
        'ã' | 'Ã' => ("a", 4),
        'ä' | 'Ä' => ("a", 5),
        'å' | 'Å' => ("a", 6),
        'ç' | 'Ç' => ("c", 1),
        'è' | 'È' => ("e", 1),
        'é' | 'É' => ("e", 2),
        'ê' | 'Ê' => ("e", 3),
        'ë' | 'Ë' => ("e", 4),
        'ì' | 'Ì' => ("i", 1),
        'í' | 'Í' => ("i", 2),
        'î' | 'Î' => ("i", 3),
        'ï' | 'Ï' => ("i", 4),
        'ñ' | 'Ñ' => ("n", 1),
        'ò' | 'Ò' => ("o", 1),
        'ó' | 'Ó' => ("o", 2),
        'ô' | 'Ô' => ("o", 3),
        'õ' | 'Õ' => ("o", 4),
        'ö' | 'Ö' => ("o", 5),
        'ù' | 'Ù' => ("u", 1),
        'ú' | 'Ú' => ("u", 2),
        'û' | 'Û' => ("u", 3),
        'ü' | 'Ü' => ("u", 4),
        'ý' | 'Ý' => ("y", 1),
        'ÿ' => ("y", 2),
        _ => return None,
    };
    Some((base, accent))
}

/// The collation weights of every character of a string, with expansions (`ß` is `ss`, `æ` is `ae`, `œ` is
/// `oe`).
fn weights(text: &str) -> Vec<Weights> {
    let mut result = Vec::new();
    for c in text.chars() {
        let is_upper = c.is_uppercase();
        if let Some((expansion, ligature)) = match c.to_lowercase().next().unwrap_or(c) {
            'ß' => Some(("ss", 1)),
            'æ' => Some(("ae", 1)),
            'œ' => Some(("oe", 1)),
            _ => None,
        } {
            for b in expansion.bytes() {
                result.push(Weights { primary: (3, u32::from(b)), accent: 0, case: ligature + u8::from(is_upper) });
            }
        } else if let Some((base, accent)) = strip_accent(c) {
            let b = base.bytes().next().unwrap_or(b'a');
            result.push(Weights { primary: (3, u32::from(b)), accent, case: u8::from(is_upper) });
        } else if c.is_ascii_alphabetic() {
            result.push(Weights {
                primary: (3, u32::from(c.to_ascii_lowercase() as u8)),
                accent: 0,
                case: u8::from(is_upper),
            });
        } else if c.is_ascii_digit() {
            result.push(Weights { primary: (2, u32::from(c) - u32::from('0')), accent: 0, case: 0 });
        } else if c.is_whitespace() {
            result.push(Weights { primary: (0, u32::from(c)), accent: 0, case: 0 });
        } else if let Some(position) = PUNCTUATION_ORDER.find(c) {
            result.push(Weights { primary: (1, u32::try_from(position).unwrap_or(0)), accent: 0, case: 0 });
        } else if c.is_alphabetic() {
            let lower = c.to_lowercase().next().unwrap_or(c);
            result.push(Weights { primary: (4, u32::from(lower)), accent: 0, case: u8::from(is_upper) });
        } else {
            result.push(Weights { primary: (1, 1000 + u32::from(c)), accent: 0, case: 0 });
        }
    }
    result
}

/// Compares two strings like `string.Compare(a, b, StringComparison.CurrentCulture)` for the culture `en-GB`
/// (see the module documentation for the approximation). Returns -1, 0 or 1.
pub fn compare_strings(a: &str, b: &str) -> i32 {
    let wa = weights(a);
    let wb = weights(b);
    let order = wa
        .iter()
        .map(|w| w.primary)
        .cmp(wb.iter().map(|w| w.primary))
        .then_with(|| wa.iter().map(|w| w.accent).cmp(wb.iter().map(|w| w.accent)))
        .then_with(|| wa.iter().map(|w| w.case).cmp(wb.iter().map(|w| w.case)));
    match order {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regions, as printed by `RegionInfo.IsMetric` on .NET 10.
    #[test]
    fn metric_regions() {
        for name in ["en-GB", "de-DE", "pt-PT", "fr-FR", "sv-SE", "en-AU", "en-CA"] {
            assert!(is_culture_metric(name).unwrap(), "{name}");
        }
        for name in ["en-US", "my-MM", "en-LR"] {
            assert!(!is_culture_metric(name).unwrap(), "{name}");
        }
        assert!(matches!(is_culture_metric(""), Err(DotNetError::Argument(_))));
        assert!(matches!(is_culture_metric("de"), Err(DotNetError::Argument(_))));
        assert_eq!(region_of_culture("zh-Hans-CN").unwrap(), "CN");
    }

    /// Orderings observed with `string.Compare(a, b, new CultureInfo("en-GB"), CompareOptions.None)`.
    #[test]
    fn orderings_match_dotnet() {
        // (a, b, sign of Compare(a, b))
        let cases: [(&str, &str, i32); 26] = [
            ("HI", "ab", 1),
            ("HI", "X", -1),
            ("HI", "HI", 0),
            ("ab", "AB", -1),
            ("a", "A", -1),
            ("Ab", "aB", 1),
            ("ab", "a-b", 1),
            ("a b", "a-b", -1),
            ("a-b", "ab", -1),
            ("_x", "5x", -1),
            ("5x", "apple", -1),
            ("résumé", "resume", 1),
            ("résumé", "Zebra", -1),
            ("resume", "Zebra", -1),
            ("Ñ", "n", 1),
            ("Ñ", "o", -1),
            ("o", "oe", -1),
            ("oe", "œ", -1),
            ("œ", "O", 1),
            ("X", "Zebra", -1),
            ("apple", "HI", -1),
            ("HI", "apple", 1),
            ("", "a", -1),
            ("a", "", 1),
            ("abc", "ab", 1),
            ("ab", "abc", -1),
        ];
        for (a, b, expected) in cases {
            assert_eq!(compare_strings(a, b), expected, "{a:?} vs {b:?}");
        }
    }
}
