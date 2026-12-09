//! The part of `Util` of `MapModel/Util.cs` that needs no map, no OCAD reader and no encodings: the Bezier
//! circle constant, line splitting, color distance, significant-digit rounding and formatting, and the small
//! array and list helpers.
//!
//! Not ported here: `GetDefaultOcadEncoding`, `ReadDelphiString`, `ReadUnicodeFixedString`,
//! `WriteDelphiString`, `WriteUnicodeFixedString` and `ReadByteArray` (they belong to the OCAD input and
//! output batch, with `FastBinaryReader` and the code pages), `BezierFromPoints` (needs `SymPath`, batch 2) and
//! `GetRelativePathTo` (file system helper). `Operation` is a delegate with no data, so it needs no port.

use crate::color::Color;
use pp_dotnet::fixed_point::format_f64;

/// The constant used to create a near-circle with Bezier curves (`Util.kappa`).
#[allow(clippy::excessive_precision)]
pub const KAPPA: f32 = 0.5522847498;

/// Splits a string with line breaks into lines (`Util.SplitLines`). OCAD treats `\r` or `\r\n` as a line
/// break and ignores a bare `\n`: each line ends at a `\r`, and the `\n` characters inside a line are removed.
/// A last line after the final `\r` is kept when it is not empty.
pub fn split_lines(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut start_line = 0;
    let mut lines = Vec::new();
    for (i, c) in chars.iter().enumerate() {
        if *c == '\r' {
            lines.push(chars[start_line..i].iter().filter(|c| **c != '\n').collect());
            start_line = i + 1;
        }
    }
    if start_line < chars.len() {
        lines.push(chars[start_line..].iter().filter(|c| **c != '\n').collect());
    }
    lines
}

/// The distance between two colors: the sum of the squares of the differences of red, green and blue
/// (`Util.ColorDistance`).
pub fn color_distance(col1: Color, col2: Color) -> i32 {
    let rd = i32::from(col1.r) - i32::from(col2.r);
    let gd = i32::from(col1.g) - i32::from(col2.g);
    let bd = i32::from(col1.b) - i32::from(col2.b);
    rd * rd + gd * gd + bd * bd
}

/// `Math.Round(double, int)` with the default rounding to even, as the .NET runtime computes it: for values
/// below 1e16 the value is scaled by a power of ten, rounded to an integer to even and scaled back.
fn math_round_digits(value: f64, digits: i32) -> f64 {
    if !value.is_finite() {
        return value;
    }
    if value.abs() < 1e16 {
        let power10 = 10f64.powi(digits);
        (value * power10).round_ties_even() / power10
    } else {
        value
    }
}

/// Rounds a number to a number of significant digits and returns it with the number of decimal places to show
/// (`Util.RoundToSignificant`).
pub fn round_to_significant(number: f64, sig_digits: i32) -> (f64, i32) {
    if number == 0.0 {
        return (number, 0);
    }
    // The number of digits before the decimal point.
    let digits = number.abs().log10().floor() as i32 + 1;
    let mut decimal_places = sig_digits - digits;
    if (0..=15).contains(&decimal_places) {
        (math_round_digits(number, decimal_places), decimal_places)
    } else {
        let scale = 10f64.powf(f64::from(-decimal_places));
        if decimal_places < 0 {
            decimal_places = 0;
        }
        ((number / scale).round_ties_even() * scale, decimal_places)
    }
}

/// Formats a number with the "N" format and the given decimals, with the invariant culture: a comma every
/// three digits in the integer part and a point as decimal separator.
fn format_n(number: f64, decimals: usize) -> String {
    let text = format_f64(number, decimals);
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.as_str()),
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut grouped = String::new();
    for (i, c) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match frac_part {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// Formats a number with a number of significant digits, choosing the suffix from the magnitude
/// (`Util.FormatNumberWithSuffix`). `micro`, `milli`, `kilo` and `mega` may be absent; `unit` is required. The
/// number uses the invariant culture of the "N" format (the C# code uses the current culture).
pub fn format_number_with_suffix(
    number: f64,
    sig_digits: i32,
    micro: Option<&str>,
    milli: Option<&str>,
    unit: &str,
    kilo: Option<&str>,
    mega: Option<&str>,
) -> String {
    let mut number = number;
    let abs = number.abs();
    let suffix;
    if number == 0.0 {
        suffix = unit;
    } else if let (true, Some(micro)) = (abs < 1e-3 || (abs < 1.0 && milli.is_none()), micro) {
        suffix = micro;
        number *= 1e6;
    } else if let (true, Some(milli)) = (abs < 1.0, milli) {
        suffix = milli;
        number *= 1e3;
    } else if abs < 1000.0 || (kilo.is_none() && mega.is_none()) {
        suffix = unit;
    } else if let (true, Some(kilo)) = (abs < 1e6 || mega.is_none(), kilo) {
        suffix = kilo;
        number /= 1e3;
    } else if let Some(mega) = mega {
        suffix = mega;
        number /= 1e6;
    } else {
        return String::new();
    }

    let (rounded, decimals) = round_to_significant(number, sig_digits);
    format!("{} {}", format_n(rounded, decimals as usize), suffix)
}

/// A copy of the slice with another length: shortened, or extended with default values
/// (`Util.ChangeArrayLength`).
pub fn change_array_length<T: Clone + Default>(array: &[T], new_length: usize) -> Vec<T> {
    let mut new_array = vec![T::default(); new_length];
    let n = array.len().min(new_length);
    new_array[..n].clone_from_slice(&array[..n]);
    new_array
}

/// A copy of `length` elements of the slice starting at `start` (`Util.ArraySlice`); `None` when the range is
/// outside the slice (an `ArgumentException` in C#).
pub fn array_slice<T: Clone>(array: &[T], start: usize, length: usize) -> Option<Vec<T>> {
    array.get(start..start.checked_add(length)?).map(<[T]>::to_vec)
}

/// The items sorted into a vector (`Util.Sort`).
pub fn sort<T: Ord, I: IntoIterator<Item = T>>(collection: I) -> Vec<T> {
    let mut list: Vec<T> = collection.into_iter().collect();
    list.sort();
    list
}

/// A list with a clone of every item (`Util.DeepCloneList`); `None` stays `None`.
pub fn deep_clone_list<T: Clone>(src: Option<&[T]>) -> Option<Vec<T>> {
    src.map(<[T]>::to_vec)
}

/// `IdentityComparer<T>`: two values are equal only when they are the same object.
#[derive(Debug, Clone, Copy, Default)]
pub struct IdentityComparer;

impl IdentityComparer {
    /// True when both references point to the same object (`Equals`).
    pub fn equals<T>(&self, x: &T, y: &T) -> bool {
        std::ptr::eq(x, y)
    }

    /// A hash of the address of the object (`GetHashCode`).
    pub fn get_hash_code<T>(&self, obj: &T) -> usize {
        std::ptr::from_ref(obj) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both `\r` and `\r\n` end a line, a bare `\n` is dropped, a trailing empty line is not added.
    #[test]
    fn split_lines_cases() {
        assert_eq!(split_lines("a\rb\r\nc"), vec!["a", "b", "c"]);
        assert_eq!(split_lines("a\r"), vec!["a"]);
        assert_eq!(split_lines("a\nb"), vec!["ab"]);
        assert_eq!(split_lines("\r\r"), vec!["", ""]);
        assert!(split_lines("").is_empty());
    }

    /// Squares of the channel differences; alpha is ignored.
    #[test]
    fn color_distance_cases() {
        assert_eq!(color_distance(Color::from_rgb(0, 0, 0), Color::from_rgb(1, 2, 3)), 14);
        assert_eq!(color_distance(Color::from_argb(0, 255, 0, 0), Color::from_rgb(0, 0, 0)), 65025);
    }

    /// Rounding to significant digits, including the cases beyond 15 decimals and negative decimals.
    #[test]
    fn round_to_significant_cases() {
        assert_eq!(round_to_significant(0.0, 3), (0.0, 0));
        assert_eq!(round_to_significant(123.456, 3), (123.0, 0));
        assert_eq!(round_to_significant(1.23456, 3), (1.23, 2));
        assert_eq!(round_to_significant(0.0012345, 2), (0.0012, 4));
        assert_eq!(round_to_significant(12345.0, 2), (12000.0, 0));
        // Rounding to even at an exact tie.
        assert_eq!(round_to_significant(2.5, 1), (2.0, 0));
    }

    /// Suffix choice for the magnitudes, with and without optional suffixes.
    #[test]
    fn suffix_cases() {
        let f = |n: f64| format_number_with_suffix(n, 3, Some("um"), Some("mm"), "m", Some("km"), Some("Mm"));
        assert_eq!(f(0.0), "0 m");
        assert_eq!(f(0.0000125), "12.5 um");
        assert_eq!(f(0.25), "250 mm");
        assert_eq!(f(12.345), "12.3 m");
        assert_eq!(f(1234.0), "1.23 km");
        assert_eq!(f(2_500_000.0), "2.50 Mm");
        assert_eq!(format_number_with_suffix(1234.0, 4, None, None, "m", None, None), "1,234 m");
        assert_eq!(format_number_with_suffix(0.5, 3, Some("u"), None, "m", None, None), "500,000 u");
    }

    /// The array helpers.
    #[test]
    fn array_helpers() {
        assert_eq!(change_array_length(&[1, 2, 3], 2), vec![1, 2]);
        assert_eq!(change_array_length(&[1, 2], 4), vec![1, 2, 0, 0]);
        assert_eq!(array_slice(&[1, 2, 3, 4], 1, 2), Some(vec![2, 3]));
        assert_eq!(array_slice(&[1, 2, 3], 2, 5), None);
        assert_eq!(sort(vec![3, 1, 2]), vec![1, 2, 3]);
        assert_eq!(deep_clone_list(None::<&[i32]>), None);
        assert_eq!(deep_clone_list(Some(&[1, 2][..])), Some(vec![1, 2]));
    }

    /// Identity equality is by address.
    #[test]
    fn identity_comparer() {
        let a = 5;
        let b = 5;
        let c = IdentityComparer;
        assert!(c.equals(&a, &a));
        assert!(!c.equals(&a, &b));
        assert_eq!(c.get_hash_code(&a), c.get_hash_code(&a));
        assert_eq!(KAPPA, "0.5522847498".parse::<f32>().unwrap());
    }
}
