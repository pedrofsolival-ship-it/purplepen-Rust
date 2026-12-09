//! The conversions of `System.Xml.XmlConvert` that Purple Pen uses (`ToString` for `float`, `double`, `int` and
//! `bool`; `ToSingle`, `ToDouble`, `ToInt32` and `ToBoolean`), and the invariant `float.Parse`/`double.Parse`
//! of `SpecialColor.Parse`.
//!
//! The text of finite floating-point values is the "R" format of [`crate::round_trip`]; non-finite values are
//! `NaN`, `INF` and `-INF`. On reading, the four XML whitespace characters around the text are ignored. Verified
//! against .NET 10 (SDK 10.0.403) in the unit tests of this module.

use crate::error::DotNetError;
use crate::round_trip;

/// Characters trimmed by `XmlConvert.TrimString`: space, tab, line feed and carriage return.
fn is_xml_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Characters that `float.Parse` accepts around a number (`char.IsWhiteSpace` restricted to the leading and
/// trailing white of `NumberStyles`: U+0009 to U+000D and U+0020).
fn is_number_whitespace(c: char) -> bool {
    matches!(c, '\u{09}'..='\u{0D}' | ' ')
}

/// `XmlConvert.ToString(float)`.
pub fn to_string_f32(value: f32) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value == f32::INFINITY {
        "INF".to_string()
    } else if value == f32::NEG_INFINITY {
        "-INF".to_string()
    } else {
        round_trip::format_f32(value)
    }
}

/// `XmlConvert.ToString(double)`.
pub fn to_string_f64(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value == f64::INFINITY {
        "INF".to_string()
    } else if value == f64::NEG_INFINITY {
        "-INF".to_string()
    } else {
        round_trip::format_f64(value)
    }
}

/// `XmlConvert.ToString(int)`.
pub fn to_string_i32(value: i32) -> String {
    value.to_string()
}

/// `XmlConvert.ToString(bool)`: `true` or `false`.
pub fn to_string_bool(value: bool) -> String {
    if value { "true" } else { "false" }.to_string()
}

/// What the text of a floating-point number turned out to be.
enum FloatText {
    /// A number in the syntax of `NumberStyles.Float`, ready for the Rust parser.
    Number,
    /// `Infinity` with its sign (negative when true).
    Infinity(bool),
    /// `NaN`.
    NotANumber,
}

/// Checks the text (already trimmed) against the syntax accepted by `float.Parse(s, NumberStyles.Float,
/// CultureInfo.InvariantCulture)`: an optional sign, digits with at most one decimal point, an optional
/// exponent, or the words `Infinity` and `NaN` (any case) with an optional sign.
fn classify_float_text(text: &str) -> Option<FloatText> {
    let (negative, unsigned) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    if unsigned.eq_ignore_ascii_case("infinity") {
        return Some(FloatText::Infinity(negative));
    }
    if unsigned.eq_ignore_ascii_case("nan") {
        return Some(FloatText::NotANumber);
    }
    let bytes = unsigned.as_bytes();
    let mut i = 0;
    let mut digits = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exponent_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exponent_start {
            return None;
        }
    }
    if i == bytes.len() { Some(FloatText::Number) } else { None }
}

/// `float.Parse(text, CultureInfo.InvariantCulture)` (`NumberStyles.Float`). Values out of range become
/// infinity, as in .NET Core 3.0 and later.
pub fn float_parse_invariant(text: &str) -> Result<f32, DotNetError> {
    let trimmed = text.trim_matches(is_number_whitespace);
    match classify_float_text(trimmed) {
        Some(FloatText::Number) => trimmed.parse::<f32>().map_err(|_| DotNetError::bad_number(text)),
        Some(FloatText::Infinity(negative)) => Ok(if negative { f32::NEG_INFINITY } else { f32::INFINITY }),
        Some(FloatText::NotANumber) => Ok(f32::NAN),
        None => Err(DotNetError::bad_number(trimmed)),
    }
}

/// `double.Parse(text, CultureInfo.InvariantCulture)` (`NumberStyles.Float`).
pub fn double_parse_invariant(text: &str) -> Result<f64, DotNetError> {
    let trimmed = text.trim_matches(is_number_whitespace);
    match classify_float_text(trimmed) {
        Some(FloatText::Number) => trimmed.parse::<f64>().map_err(|_| DotNetError::bad_number(text)),
        Some(FloatText::Infinity(negative)) => Ok(if negative { f64::NEG_INFINITY } else { f64::INFINITY }),
        Some(FloatText::NotANumber) => Ok(f64::NAN),
        None => Err(DotNetError::bad_number(trimmed)),
    }
}

/// `XmlConvert.ToSingle`: `INF` and `-INF` are accepted, otherwise the rules of [`float_parse_invariant`].
pub fn to_single(text: &str) -> Result<f32, DotNetError> {
    let trimmed = text.trim_matches(is_xml_whitespace);
    match trimmed {
        "-INF" => Ok(f32::NEG_INFINITY),
        "INF" => Ok(f32::INFINITY),
        _ => float_parse_invariant(trimmed),
    }
}

/// `XmlConvert.ToDouble`: `INF` and `-INF` are accepted, otherwise the rules of [`double_parse_invariant`].
pub fn to_double(text: &str) -> Result<f64, DotNetError> {
    let trimmed = text.trim_matches(is_xml_whitespace);
    match trimmed {
        "-INF" => Ok(f64::NEG_INFINITY),
        "INF" => Ok(f64::INFINITY),
        _ => double_parse_invariant(trimmed),
    }
}

/// `XmlConvert.ToInt32`: an optional sign and ASCII digits; a value outside the range of `int` is an
/// `OverflowException`, anything else a `FormatException`.
pub fn to_int32(text: &str) -> Result<i32, DotNetError> {
    let trimmed = text.trim_matches(is_xml_whitespace);
    let (negative, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DotNetError::bad_number(trimmed));
    }
    let mut value: i64 = 0;
    for b in digits.bytes() {
        value = value * 10 + i64::from(b - b'0');
        if value > i64::from(i32::MAX) + 1 {
            return Err(DotNetError::Overflow("Value was either too large or too small for an Int32.".to_string()));
        }
    }
    let signed = if negative { -value } else { value };
    i32::try_from(signed)
        .map_err(|_| DotNetError::Overflow("Value was either too large or too small for an Int32.".to_string()))
}

/// `XmlConvert.ToBoolean`: `true` and `1` give true, `false` and `0` give false (case sensitive); anything
/// else is a `FormatException`.
pub fn to_boolean(text: &str) -> Result<bool, DotNetError> {
    match text.trim_matches(is_xml_whitespace) {
        "1" | "true" => Ok(true),
        "0" | "false" => Ok(false),
        other => Err(DotNetError::Format(format!("The string '{other}' is not a valid Boolean value."))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writing: finite values use the round-trip format, the others the XML names.
    #[test]
    fn to_string_matches_dotnet() {
        assert_eq!(to_string_f32(0.0), "0");
        assert_eq!(to_string_f32(-0.0), "-0");
        assert_eq!(to_string_f32(5.4), "5.4");
        assert_eq!(to_string_f32(1e-5), "1E-05");
        assert_eq!(to_string_f32(1e15), "1E+15");
        assert_eq!(to_string_f32(f32::NAN), "NaN");
        assert_eq!(to_string_f32(f32::INFINITY), "INF");
        assert_eq!(to_string_f32(f32::NEG_INFINITY), "-INF");
        assert_eq!(to_string_f64(1e21), "1E+21");
        assert_eq!(to_string_f64(f64::INFINITY), "INF");
        assert_eq!(to_string_f64(f64::NEG_INFINITY), "-INF");
        assert_eq!(to_string_f64(f64::NAN), "NaN");
        assert_eq!(to_string_i32(i32::MIN), "-2147483648");
        assert_eq!(to_string_i32(-5), "-5");
        assert_eq!(to_string_bool(true), "true");
        assert_eq!(to_string_bool(false), "false");
    }

    /// Reading floats: the accepted and rejected texts observed on .NET 10.
    #[test]
    fn to_single_matches_dotnet() {
        let ok: [(&str, f32); 17] = [
            ("1", 1.0),
            ("1.5", 1.5),
            (" 1.5 ", 1.5),
            ("1e3", 1000.0),
            ("1E-3", 0.001),
            ("-.5", -0.5),
            ("+.5", 0.5),
            (".5", 0.5),
            ("5.", 5.0),
            ("1e+3", 1000.0),
            ("\t7\n", 7.0),
            ("1e40", f32::INFINITY),
            ("-1e40", f32::NEG_INFINITY),
            ("1e-50", 0.0),
            ("INF", f32::INFINITY),
            ("-INF", f32::NEG_INFINITY),
            ("Infinity", f32::INFINITY),
        ];
        for (text, expected) in ok {
            assert_eq!(to_single(text).unwrap(), expected, "text {text:?}");
        }
        assert_eq!(to_single("-Infinity").unwrap(), f32::NEG_INFINITY);
        assert!(to_single("NaN").unwrap().is_nan());
        assert!(to_single("nan").unwrap().is_nan());
        assert!(to_single("-NaN").unwrap().is_nan());
        assert!(to_single("-0").unwrap().is_sign_negative());
        for bad in [
            "+INF", "inf", "1,5", "", "  ", "abc", "1e", "0x10", "1 2", "1_0", "1.2.3", "--1", "+-1", "1e+", "e3", ".",
            "-",
        ] {
            assert!(matches!(to_single(bad), Err(DotNetError::Format(_))), "text {bad:?}");
        }
        assert_eq!(to_single("3.40282347e38").unwrap(), f32::MAX);
        assert_eq!(to_single("3.4028236e38").unwrap(), f32::INFINITY);
        assert_eq!(to_double("1e40").unwrap(), 1e40);
        assert_eq!(to_double("-INF").unwrap(), f64::NEG_INFINITY);
        assert!(to_double("1,5").is_err());
    }

    /// Reading integers: sign, leading zeros, whitespace, overflow.
    #[test]
    fn to_int32_matches_dotnet() {
        assert_eq!(to_int32("1").unwrap(), 1);
        assert_eq!(to_int32("-1").unwrap(), -1);
        assert_eq!(to_int32("+1").unwrap(), 1);
        assert_eq!(to_int32(" 1 ").unwrap(), 1);
        assert_eq!(to_int32("00012").unwrap(), 12);
        assert_eq!(to_int32("2147483647").unwrap(), i32::MAX);
        assert_eq!(to_int32("-2147483648").unwrap(), i32::MIN);
        assert!(matches!(to_int32("2147483648"), Err(DotNetError::Overflow(_))));
        assert!(matches!(to_int32("-2147483649"), Err(DotNetError::Overflow(_))));
        assert!(matches!(to_int32("99999999999999999999"), Err(DotNetError::Overflow(_))));
        for bad in ["", "abc", "1.0", "0x1", "- 1", "+-1", "1_000", "\u{663}"] {
            assert!(matches!(to_int32(bad), Err(DotNetError::Format(_))), "text {bad:?}");
        }
    }

    /// Reading booleans: only `true`, `false`, `1` and `0`, lower case, whitespace ignored.
    #[test]
    fn to_boolean_matches_dotnet() {
        assert!(to_boolean("true").unwrap());
        assert!(to_boolean("1").unwrap());
        assert!(to_boolean(" true ").unwrap());
        assert!(to_boolean("\ttrue\n").unwrap());
        assert!(!to_boolean("false").unwrap());
        assert!(!to_boolean("0").unwrap());
        for bad in ["True", "TRUE", "yes", "", "2"] {
            assert!(to_boolean(bad).is_err(), "text {bad:?}");
        }
    }

    /// Round trip of the values that the .ppen files contain.
    #[test]
    fn round_trip_of_floats() {
        for value in [0.1f32, 5.4, 9.9, 1e-5, 123_456.7, 3.4e38, 1e-45, 0.333_333_34] {
            assert_eq!(to_single(&to_string_f32(value)).unwrap(), value);
        }
        for value in [0.1f64, 1e-5, 1e300, 5e-324, 1.0 / 3.0] {
            assert_eq!(to_double(&to_string_f64(value)).unwrap(), value);
        }
    }
}
