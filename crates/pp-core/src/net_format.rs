//! `string.Format(format, args)` of .NET (composite formatting) for arguments that are already text, as the
//! description texts of the symbol database use it (`"{0} side of {1}"`).
//!
//! Supported: the format items `{index}`, `{index,alignment}` and `{index:format}` (the format string is ignored,
//! the arguments being text already), and the escapes `{{` and `}}`. As in .NET, an index past the arguments or a
//! badly formed item is an error (`FormatException`).

use std::fmt;

/// A badly formed composite format, or an index past the arguments (`FormatException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    /// The message.
    pub message: String,
}

impl fmt::Display for FormatError {
    /// Writes the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for FormatError {}

/// The error of a badly formed format.
fn bad_format(format: &str) -> FormatError {
    FormatError { message: format!("Input string was not in a correct format: '{format}'") }
}

/// Formats text arguments with a .NET composite format (`string.Format(format, args)`).
pub fn format(format: &str, args: &[&str]) -> Result<String, FormatError> {
    let chars: Vec<char> = format.chars().collect();
    let mut out = String::with_capacity(format.len() + 16);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '}' {
            if chars.get(i + 1) == Some(&'}') {
                out.push('}');
                i += 2;
                continue;
            }
            return Err(bad_format(format));
        }
        if c != '{' {
            out.push(c);
            i += 1;
            continue;
        }
        if chars.get(i + 1) == Some(&'{') {
            out.push('{');
            i += 2;
            continue;
        }
        // A format item: index, optional alignment, optional format string, closing brace.
        i += 1;
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return Err(bad_format(format));
        }
        let index: usize = chars[start..i].iter().collect::<String>().parse().map_err(|_| bad_format(format))?;
        while i < chars.len() && chars[i] == ' ' {
            i += 1;
        }
        let mut alignment: i64 = 0;
        if chars.get(i) == Some(&',') {
            i += 1;
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            let negative = chars.get(i) == Some(&'-');
            if negative {
                i += 1;
            }
            let digits = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i == digits {
                return Err(bad_format(format));
            }
            let value: i64 = chars[digits..i].iter().collect::<String>().parse().map_err(|_| bad_format(format))?;
            alignment = if negative { -value } else { value };
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
        }
        if chars.get(i) == Some(&':') {
            // The format string of the item: ignored for text arguments.
            i += 1;
            while i < chars.len() && chars[i] != '}' {
                if chars[i] == '{' {
                    return Err(bad_format(format));
                }
                i += 1;
            }
        }
        if chars.get(i) != Some(&'}') {
            return Err(bad_format(format));
        }
        i += 1;
        let arg = args.get(index).ok_or_else(|| FormatError {
            message:
                "Index (zero based) must be greater than or equal to zero and less than the size of the argument list."
                    .to_string(),
        })?;
        let width = usize::try_from(alignment.unsigned_abs()).unwrap_or(usize::MAX);
        let len = arg.chars().count();
        if alignment > 0 && len < width {
            out.extend(std::iter::repeat_n(' ', width - len));
            out.push_str(arg);
        } else if alignment < 0 && len < width {
            out.push_str(arg);
            out.extend(std::iter::repeat_n(' ', width - len));
        } else {
            out.push_str(arg);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Items, alignment and escapes as in .NET; bad items are errors.
    #[test]
    fn composite_format() {
        assert_eq!(format("{0} side of {1}", &["N", "pit"]).unwrap(), "N side of pit");
        assert_eq!(format("{1}{0}", &["a", "b"]).unwrap(), "ba");
        assert_eq!(format("[{0,5}|{0,-5}]", &["ab"]).unwrap(), "[   ab|ab   ]");
        assert_eq!(format("{{{0}}}", &["x"]).unwrap(), "{x}");
        assert_eq!(format("{0:N2}", &["x"]).unwrap(), "x");
        assert!(format("{1}", &["x"]).is_err());
        assert!(format("{x}", &["x"]).is_err());
        assert!(format("a } b", &[]).is_err());
        assert!(format("{0", &["x"]).is_err());
    }
}
