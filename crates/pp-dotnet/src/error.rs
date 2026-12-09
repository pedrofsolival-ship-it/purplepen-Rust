//! Error type shared by the .NET compatibility helpers (the exceptions that the reproduced .NET methods throw).

use std::fmt;

/// The failures of the reproduced .NET parsing and formatting methods. Each variant corresponds to the .NET
/// exception of the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DotNetError {
    /// `System.FormatException`: the text is not in the expected format.
    Format(String),
    /// `System.OverflowException`: the number does not fit in the target type.
    Overflow(String),
    /// `System.ArgumentException`: an argument has an invalid value.
    Argument(String),
}

impl fmt::Display for DotNetError {
    /// Writes the message of the underlying .NET exception.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DotNetError::Format(message) => write!(f, "FormatException: {message}"),
            DotNetError::Overflow(message) => write!(f, "OverflowException: {message}"),
            DotNetError::Argument(message) => write!(f, "ArgumentException: {message}"),
        }
    }
}

impl std::error::Error for DotNetError {}

impl DotNetError {
    /// Creates the `FormatException` that .NET raises for a number that cannot be parsed (the message of
    /// `float.Parse`, `int.Parse` and `XmlConvert`).
    pub fn bad_number(text: &str) -> DotNetError {
        DotNetError::Format(format!("The input string '{text}' was not in a correct format."))
    }
}
