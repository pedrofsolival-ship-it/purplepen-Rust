//! The .NET "F" (fixed-point) format with the invariant culture, for example `value.ToString("F")` (two
//! decimals) and `{0:F}` in `string.Format`.
//!
//! Since .NET Core 3.0 the digits are those of the exact binary value, rounded at the requested number of
//! decimals, with ties going to the even digit. That is also what Rust's `{:.N}` does, so the work is done by
//! the Rust formatter; only the names of the special values differ. A negative value that rounds to zero keeps
//! its sign (`-0.00`). Verified against .NET 10 (SDK 10.0.403) in the unit tests of this module.

/// Number of decimals of `"F"` without a precision specifier (`NumberFormatInfo.NumberDecimalDigits`).
pub const DEFAULT_DECIMALS: usize = 2;

/// Name of a non-finite value as .NET prints it (`None` for finite values).
fn special_name(is_nan: bool, is_infinite: bool, negative: bool) -> Option<&'static str> {
    if is_nan {
        Some("NaN")
    } else if is_infinite {
        Some(if negative { "-Infinity" } else { "Infinity" })
    } else {
        None
    }
}

/// Formats a `float` like `value.ToString("F<decimals>", CultureInfo.InvariantCulture)`.
pub fn format_f32(value: f32, decimals: usize) -> String {
    match special_name(value.is_nan(), value.is_infinite(), value < 0.0) {
        Some(name) => name.to_string(),
        None => format!("{value:.decimals$}"),
    }
}

/// Formats a `double` like `value.ToString("F<decimals>", CultureInfo.InvariantCulture)`.
pub fn format_f64(value: f64, decimals: usize) -> String {
    match special_name(value.is_nan(), value.is_infinite(), value < 0.0) {
        Some(name) => name.to_string(),
        None => format!("{value:.decimals$}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Float values printed by .NET 10 with `"F"` (two decimals), including exact ties and sign of zero.
    #[test]
    fn float_two_decimals_match_dotnet() {
        let cases: [(f32, &str); 18] = [
            (0.0, "0.00"),
            (-0.0, "-0.00"),
            (0.35, "0.35"),
            (0.85, "0.85"),
            (0.125, "0.12"),
            (0.135, "0.14"),
            (0.145, "0.14"),
            (2.675, "2.67"),
            (1.005, "1.00"),
            (0.025, "0.03"),
            (9.995, "9.99"),
            (99.995, "100.00"),
            (-0.001, "-0.00"),
            (1e-5, "0.00"),
            (1e15, "999999986991104.00"),
            (1e20, "100000002004087734272.00"),
            (123_456_790.0, "123456792.00"),
            (0.333_333_34, "0.33"),
        ];
        for (value, expected) in cases {
            assert_eq!(format_f32(value, DEFAULT_DECIMALS), expected, "value {value:?}");
        }
        assert_eq!(format_f32(2.5, 0), "2");
        assert_eq!(format_f32(1.5, 0), "2");
        assert_eq!(format_f32(0.125, 1), "0.1");
        assert_eq!(format_f32(123_456.7, 3), "123456.703");
    }

    /// Double values, and the names of the special values.
    #[test]
    fn double_and_special_values_match_dotnet() {
        assert_eq!(format_f64(0.005, 2), "0.01");
        assert_eq!(format_f64(0.015, 2), "0.01");
        assert_eq!(format_f64(2.675, 2), "2.67");
        assert_eq!(format_f64(1e22, 2), "10000000000000000000000.00");
        assert_eq!(format_f64(123_456_789.987_654_33, 2), "123456789.99");
        assert_eq!(format_f64(f64::NAN, 2), "NaN");
        assert_eq!(format_f64(f64::INFINITY, 2), "Infinity");
        assert_eq!(format_f64(f64::NEG_INFINITY, 2), "-Infinity");
        assert_eq!(format_f32(f32::NAN, 2), "NaN");
        assert_eq!(format_f32(f32::NEG_INFINITY, 2), "-Infinity");
    }
}
