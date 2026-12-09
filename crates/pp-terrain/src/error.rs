//! Error type of the terrain model.

use std::fmt;

/// An error while reading or writing terrain data.
#[derive(Debug)]
pub enum Error {
    /// A file could not be read or written.
    Io(std::io::Error),
    /// A JSON document could not be parsed or does not have the expected shape.
    Json(serde_json::Error),
}

impl fmt::Display for Error {
    /// Writes a short description of the error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(error) => write!(f, "input or output error: {error}"),
            Error::Json(error) => write!(f, "JSON error: {error}"),
        }
    }
}

impl std::error::Error for Error {
    /// Returns the underlying error.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(error) => Some(error),
            Error::Json(error) => Some(error),
        }
    }
}

impl From<std::io::Error> for Error {
    /// Wraps an input or output error.
    fn from(error: std::io::Error) -> Self {
        Error::Io(error)
    }
}

impl From<serde_json::Error> for Error {
    /// Wraps a JSON error.
    fn from(error: serde_json::Error) -> Self {
        Error::Json(error)
    }
}

/// Reads a JSON file into a value of type `T`.
pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Result<T, Error> {
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}
