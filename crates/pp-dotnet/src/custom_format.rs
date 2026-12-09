//! The .NET custom numeric format strings of the shape `0`, `0.00` and `0.##` (the only ones the Purple Pen data
//! core uses), with the invariant culture.
//!
//! A custom format first reduces the value to 7 significant digits for a `float` and 15 for a `double`
//! (correctly rounded), then rounds that digit string at the requested number of decimals with ties going away
//! from zero (so `0.715f` gives `0.72`, unlike the exact `F` format). A negative value keeps its sign even when
//! it rounds to zero (`-0`). Verified against .NET 10 (SDK 10.0.403) in the unit tests of this module.

use crate::error::DotNetError;

/// Significant digits kept by a custom format for a `float`.
const FLOAT_DIGITS: usize = 7;
/// Significant digits kept by a custom format for a `double`.
const DOUBLE_DIGITS: usize = 15;

/// Parses a pattern `0`, `0.0`, `0.00`, `0.##`, `0.0#`, ... into the (minimum, maximum) number of decimals.
fn parse_pattern(pattern: &str) -> Result<(usize, usize), DotNetError> {
    let invalid = || DotNetError::Format(format!("Unsupported custom numeric format '{pattern}'."));
    let (integer, fraction) = match pattern.split_once('.') {
        Some((integer, fraction)) => (integer, fraction),
        None => (pattern, ""),
    };
    if integer != "0" {
        return Err(invalid());
    }
    let zeros = fraction.chars().take_while(|&c| c == '0').count();
    let hashes = fraction.chars().skip(zeros).take_while(|&c| c == '#').count();
    if zeros + hashes != fraction.chars().count() {
        return Err(invalid());
    }
    Ok((zeros, zeros + hashes))
}

/// Formats the magnitude `value` (finite, non-negative) with `significant` digits, then rounds at `max_decimals`
/// (ties away from zero) and pads to `min_decimals`.
fn format_magnitude(value: f64, significant: usize, min_decimals: usize, max_decimals: usize) -> String {
    // Digits of the value reduced to `significant` digits: 0.DIGITS x 10^pos.
    let (mut digits, mut pos): (Vec<u8>, i64) = if value == 0.0 {
        (vec![0; significant], 1)
    } else {
        let text = format!("{:.*e}", significant - 1, value);
        let (mantissa, exponent) = text.split_once('e').unwrap_or((text.as_str(), "0"));
        let exp10: i64 = exponent.parse().unwrap_or(0);
        (mantissa.bytes().filter(u8::is_ascii_digit).map(|d| d - b'0').collect(), exp10 + 1)
    };

    // Round at max_decimals: keep n digits.
    let keep = pos + i64::try_from(max_decimals).unwrap_or(0);
    if keep < 0 {
        digits.clear();
        pos = 1;
    } else {
        let keep = usize::try_from(keep).unwrap_or(0);
        if keep < digits.len() {
            let round_up = digits[keep] >= 5;
            digits.truncate(keep);
            if round_up {
                let mut i = digits.len();
                let mut carry = true;
                while carry && i > 0 {
                    i -= 1;
                    if digits[i] == 9 {
                        digits[i] = 0;
                    } else {
                        digits[i] += 1;
                        carry = false;
                    }
                }
                if carry {
                    digits.insert(0, 1);
                    pos += 1;
                }
            }
        }
    }

    // Integer part.
    let mut out = String::new();
    if pos <= 0 {
        out.push('0');
    } else {
        for i in 0..usize::try_from(pos).unwrap_or(0) {
            out.push(char::from(b'0' + digits.get(i).copied().unwrap_or(0)));
        }
    }

    // Fractional part: digits after the decimal point, at most max_decimals of them.
    let mut fraction: Vec<u8> = Vec::new();
    for j in 0..max_decimals {
        let index = pos + i64::try_from(j).unwrap_or(0);
        let digit =
            if index < 0 { 0 } else { digits.get(usize::try_from(index).unwrap_or(usize::MAX)).copied().unwrap_or(0) };
        fraction.push(digit);
    }
    while fraction.len() > min_decimals && fraction.last() == Some(&0) {
        fraction.pop();
    }
    if !fraction.is_empty() {
        out.push('.');
        out.extend(fraction.iter().map(|&d| char::from(b'0' + d)));
    }
    out
}

/// Common part of the `float` and `double` formatters.
fn format_value(value: f64, negative: bool, significant: usize, pattern: &str) -> Result<String, DotNetError> {
    let (min_decimals, max_decimals) = parse_pattern(pattern)?;
    if value.is_nan() {
        return Ok("NaN".to_string());
    }
    if value.is_infinite() {
        return Ok(if negative { "-Infinity" } else { "Infinity" }.to_string());
    }
    let body = format_magnitude(value.abs(), significant, min_decimals, max_decimals);
    Ok(if negative { format!("-{body}") } else { body })
}

/// Formats a `float` like `value.ToString(pattern, CultureInfo.InvariantCulture)` for the patterns `0`, `0.00`,
/// `0.##`, `0.0#` and the like; any other pattern is a `FormatException`.
pub fn format_pattern_f32(value: f32, pattern: &str) -> Result<String, DotNetError> {
    format_value(f64::from(value), value.is_sign_negative() && !value.is_nan(), FLOAT_DIGITS, pattern)
}

/// Formats a `double` like `value.ToString(pattern, CultureInfo.InvariantCulture)` for the patterns `0`, `0.00`,
/// `0.##`, `0.0#` and the like; any other pattern is a `FormatException`.
pub fn format_pattern_f64(value: f64, pattern: &str) -> Result<String, DotNetError> {
    format_value(value, value.is_sign_negative() && !value.is_nan(), DOUBLE_DIGITS, pattern)
}

/// Formats a `float` with at most `max_decimals` decimals and no trailing zeros (the pattern `0.##` is
/// `(0, 2)`).
pub fn format_f32(value: f32, min_decimals: usize, max_decimals: usize) -> String {
    let negative = value.is_sign_negative() && !value.is_nan();
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if negative { "-Infinity" } else { "Infinity" }.to_string();
    }
    let body = format_magnitude(f64::from(value.abs()), FLOAT_DIGITS, min_decimals, max_decimals);
    if negative { format!("-{body}") } else { body }
}

/// Formats a `double` with at most `max_decimals` decimals and no trailing zeros (the pattern `0.##` is
/// `(0, 2)`).
pub fn format_f64(value: f64, min_decimals: usize, max_decimals: usize) -> String {
    let negative = value.is_sign_negative() && !value.is_nan();
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if negative { "-Infinity" } else { "Infinity" }.to_string();
    }
    let body = format_magnitude(value.abs(), DOUBLE_DIGITS, min_decimals, max_decimals);
    if negative { format!("-{body}") } else { body }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Float values and the three patterns printed by .NET 10.
    #[test]
    fn float_patterns_match_dotnet() {
        // (value, "0.##", "0", "0.00")
        let cases: [(f32, &str, &str, &str); 22] = [
            (0.715, "0.72", "1", "0.72"),
            (0.705, "0.71", "1", "0.71"),
            (1.005, "1.01", "1", "1.01"),
            (10.0899, "10.09", "10", "10.09"),
            (2.675, "2.68", "3", "2.68"),
            (-0.001, "-0", "-0", "-0.00"),
            (-0.005, "-0.01", "-0", "-0.01"),
            (-0.0, "-0", "-0", "-0.00"),
            (0.0, "0", "0", "0.00"),
            (1_234_567.9, "1234568", "1234568", "1234568.00"),
            (123_456.79, "123456.8", "123457", "123456.80"),
            (0.125, "0.13", "0", "0.13"),
            (5.555, "5.56", "6", "5.56"),
            (1e-5, "0", "0", "0.00"),
            (100.0, "100", "100", "100.00"),
            (9.995, "10", "10", "10.00"),
            (0.995, "1", "1", "1.00"),
            (12_345_678.0, "12345680", "12345680", "12345680.00"),
            (2.7, "2.7", "3", "2.70"),
            (1e10, "10000000000", "10000000000", "10000000000.00"),
            (0.5, "0.5", "1", "0.50"),
            (2.5, "2.5", "3", "2.50"),
        ];
        for (value, a, b, c) in cases {
            assert_eq!(format_pattern_f32(value, "0.##").unwrap(), a, "0.## of {value:?}");
            assert_eq!(format_pattern_f32(value, "0").unwrap(), b, "0 of {value:?}");
            assert_eq!(format_pattern_f32(value, "0.00").unwrap(), c, "0.00 of {value:?}");
        }
    }

    /// Double values: 15 significant digits, ties away from zero.
    #[test]
    fn double_patterns_match_dotnet() {
        let cases: [(f64, &str, &str); 12] = [
            (0.715, "0.72", "0.72"),
            (1.005, "1.01", "1.01"),
            (2.675, "2.68", "2.68"),
            (-0.001, "-0", "-0.00"),
            (1e-20, "0", "0.00"),
            (12_345_678_901_234_568.0, "12345678901234600", "12345678901234600.00"),
            (0.1 + 0.2, "0.3", "0.30"),
            (1.0 / 3.0, "0.33", "0.33"),
            (99.995, "100", "100.00"),
            (1_234_567.891_234_567, "1234567.89", "1234567.89"),
            (25.4 * 3.0, "76.2", "76.20"),
            (1234.5, "1234.5", "1234.50"),
        ];
        for (value, a, c) in cases {
            assert_eq!(format_pattern_f64(value, "0.##").unwrap(), a, "0.## of {value:?}");
            assert_eq!(format_pattern_f64(value, "0.00").unwrap(), c, "0.00 of {value:?}");
        }
        assert_eq!(format_pattern_f64(f64::NAN, "0.##").unwrap(), "NaN");
        assert_eq!(format_pattern_f64(f64::NEG_INFINITY, "0.##").unwrap(), "-Infinity");
    }

    /// Unsupported patterns are reported, the decimals form agrees with the pattern form.
    #[test]
    fn patterns_are_validated() {
        assert!(format_pattern_f32(1.0, "#,##0.0").is_err());
        assert!(format_pattern_f32(1.0, "0.#0").is_err());
        assert_eq!(format_pattern_f32(1.5, "0.0#").unwrap(), "1.5");
        assert_eq!(format_pattern_f32(1.255, "0.0#").unwrap(), "1.26");
        assert_eq!(format_f32(1.2, 0, 2), "1.2");
        assert_eq!(format_f64(1.2, 2, 2), "1.20");
    }
}
