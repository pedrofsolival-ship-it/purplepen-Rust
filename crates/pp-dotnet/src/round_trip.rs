//! The .NET "R" (round-trip) format for `float` and `double` with the invariant culture, which is also what
//! `XmlConvert.ToString` uses for finite values.
//!
//! The digits are the shortest that read back as the same value. The notation is scientific when the decimal
//! exponent is too large for the type (more than 9 integer digits for `float`, more than 17 for `double`) or
//! below -3 (values under 0.0001), written as `1.5E-05` and `1E+15` (sign always present, at least two exponent
//! digits). Verified against .NET 10 (SDK 10.0.403) in the unit tests of this module.

/// Shortest round-trip digits and decimal exponent of a finite, non-zero positive value: `0.DIGITS x 10^scale`.
fn shortest_digits(lower_exp: &str) -> (Vec<u8>, i32) {
    // `lower_exp` is Rust's `{:e}` output, for example `1.2345e-5`.
    let (mantissa, exponent) = lower_exp.split_once('e').unwrap_or((lower_exp, "0"));
    let digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
    let exp10: i32 = exponent.parse().unwrap_or(0);
    (digits, exp10 + 1)
}

/// Lays out the digits `0.DIGITS x 10^scale` the way .NET does for the "R" format; `max_scale` is the largest
/// number of integer digits that is still written without an exponent.
fn layout(negative: bool, digits: &[u8], scale: i32, max_scale: i32) -> String {
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    let digit_text = |range: &[u8]| -> String { range.iter().map(|&d| char::from(d)).collect() };
    if scale > max_scale || scale < -3 {
        // Scientific notation: d[.ddd]E+XX
        out.push(char::from(digits.first().copied().unwrap_or(b'0')));
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digit_text(&digits[1..]));
        }
        let exp = scale - 1;
        out.push('E');
        out.push(if exp < 0 { '-' } else { '+' });
        out.push_str(&format!("{:02}", exp.abs()));
    } else if scale <= 0 {
        out.push_str("0.");
        for _ in 0..(-scale) {
            out.push('0');
        }
        out.push_str(&digit_text(digits));
    } else {
        let int_len = usize::try_from(scale).unwrap_or(0);
        if digits.len() <= int_len {
            out.push_str(&digit_text(digits));
            for _ in 0..(int_len - digits.len()) {
                out.push('0');
            }
        } else {
            out.push_str(&digit_text(&digits[..int_len]));
            out.push('.');
            out.push_str(&digit_text(&digits[int_len..]));
        }
    }
    out
}

/// Formats a `float` like `value.ToString("R", CultureInfo.InvariantCulture)`: `NaN`, `Infinity`, `-Infinity`,
/// `0` and `-0` for the special values.
pub fn format_f32(value: f32) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-Infinity" } else { "Infinity" }.to_string();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let magnitude = value.abs();
    let shortest = format!("{magnitude:e}");
    let digit_count = shortest.bytes().take_while(|&b| b != b'e').filter(u8::is_ascii_digit).count();
    // .NET breaks an exact tie between two shortest candidates towards the even digit (Rust rounds up).
    let even = format!("{:.*e}", digit_count.saturating_sub(1), magnitude);
    let chosen = if even.parse::<f32>().ok() == Some(magnitude) { even } else { shortest };
    let (digits, scale) = shortest_digits(&chosen);
    layout(value < 0.0, &digits, scale, 9)
}

/// Formats a `double` like `value.ToString("R", CultureInfo.InvariantCulture)`: `NaN`, `Infinity`, `-Infinity`,
/// `0` and `-0` for the special values.
pub fn format_f64(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-Infinity" } else { "Infinity" }.to_string();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let magnitude = value.abs();
    let shortest = format!("{magnitude:e}");
    let digit_count = shortest.bytes().take_while(|&b| b != b'e').filter(u8::is_ascii_digit).count();
    // .NET breaks an exact tie between two shortest candidates towards the even digit (Rust rounds up).
    let even = format!("{:.*e}", digit_count.saturating_sub(1), magnitude);
    let chosen = if even.parse::<f64>().ok() == Some(magnitude) { even } else { shortest };
    let (digits, scale) = shortest_digits(&chosen);
    layout(value < 0.0, &digits, scale, 17)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pair is (value, text printed by .NET 10).
    #[test]
    fn float_values_match_dotnet() {
        let cases: [(f32, &str); 23] = [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.0, "1"),
            (-1.0, "-1"),
            (0.1, "0.1"),
            (5.4, "5.4"),
            (1e-5, "1E-05"),
            (1.5e-5, "1.5E-05"),
            (0.0001, "0.0001"),
            (1.234e-5, "1.234E-05"),
            (123456.7, "123456.7"),
            (1e7, "10000000"),
            (1e15, "1E+15"),
            (1.2345678e16, "1.2345678E+16"),
            (f32::MAX, "3.4028235E+38"),
            (f32::from_bits(1), "1E-45"),
            (f32::MIN_POSITIVE, "1.1754944E-38"),
            (16_777_216.0, "16777216"),
            (1.0 / 3.0, "0.33333334"),
            (123_456_790.0, "123456790"),
            (9.9e8, "990000000"),
            (1e9, "1E+09"),
            (1_234_567_890.0, "1.234568E+09"),
        ];
        for (value, expected) in cases {
            assert_eq!(format_f32(value), expected, "value bits {:08X}", value.to_bits());
        }
        assert_eq!(format_f32(f32::NAN), "NaN");
        assert_eq!(format_f32(f32::INFINITY), "Infinity");
        assert_eq!(format_f32(f32::NEG_INFINITY), "-Infinity");
    }

    /// Double values, including the threshold of 17 integer digits and E notation of tiny numbers.
    #[test]
    fn double_values_match_dotnet() {
        let cases: [(f64, &str); 16] = [
            (0.0, "0"),
            (-0.0, "-0"),
            (0.1, "0.1"),
            (1e-5, "1E-05"),
            (1.5e-5, "1.5E-05"),
            (0.00012345, "0.00012345"),
            (1e15, "1000000000000000"),
            (1e16, "10000000000000000"),
            (12_345_678_901_234_568.0, "12345678901234568"),
            (1.2345678901234568e17, "1.2345678901234568E+17"),
            (1e17, "1E+17"),
            (1e21, "1E+21"),
            (f64::MAX, "1.7976931348623157E+308"),
            (f64::from_bits(1), "5E-324"),
            (1.0 / 3.0, "0.3333333333333333"),
            (1e300, "1E+300"),
        ];
        for (value, expected) in cases {
            assert_eq!(format_f64(value), expected, "value bits {:016X}", value.to_bits());
        }
        // An exact tie between two shortest candidates goes to the even digit (Rust alone would print ...745.3).
        assert_eq!(format_f64(f64::from_bits(4_829_670_703_340_535_178)), "789437803341745.2");
        assert_eq!(format_f32(f32::from_bits(1_242_658_621)), "2383311.2");
        assert_eq!(format_f64(f64::NAN), "NaN");
        assert_eq!(format_f64(f64::INFINITY), "Infinity");
        assert_eq!(format_f64(f64::NEG_INFINITY), "-Infinity");
    }
}
