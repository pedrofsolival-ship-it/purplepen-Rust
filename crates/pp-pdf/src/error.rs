//! The error type of the PDF back end.

use std::fmt;

/// An error of PDF writing or reading.
#[derive(Debug)]
pub enum PdfError {
    /// A file could not be read or written.
    Io(std::io::Error),
    /// The font data could not be parsed or lacks a table the PDF needs.
    Font(String),
    /// The PDFium library could not be loaded, or it failed on a document or page.
    Pdfium(String),
    /// An argument is out of range (page index, resolution, page size).
    InvalidArgument(String),
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfError::Io(e) => write!(f, "I/O error: {e}"),
            PdfError::Font(m) => write!(f, "font error: {m}"),
            PdfError::Pdfium(m) => write!(f, "PDFium error: {m}"),
            PdfError::InvalidArgument(m) => write!(f, "invalid argument: {m}"),
        }
    }
}

impl std::error::Error for PdfError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PdfError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for PdfError {
    fn from(e: std::io::Error) -> Self {
        PdfError::Io(e)
    }
}

/// The result of the PDF back end.
pub type PdfResult<T> = Result<T, PdfError>;
