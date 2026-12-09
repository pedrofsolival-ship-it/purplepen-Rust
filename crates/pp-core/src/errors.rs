//! The .NET exceptions that the ported code raises, as plain error values.

use std::fmt;

/// `System.ApplicationException`: a violation of the rules of the data core (a command that is already in
/// progress, an object that is not present, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationException {
    /// The message of the exception.
    pub message: String,
}

impl ApplicationException {
    /// Creates the exception with a message.
    pub fn new(message: impl Into<String>) -> ApplicationException {
        ApplicationException { message: message.into() }
    }
}

impl fmt::Display for ApplicationException {
    /// Writes the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ApplicationException {}

/// `MapUsageException` of the map model, defined in `pp-graphics`.
pub use pp_graphics::errors::MapUsageException;
