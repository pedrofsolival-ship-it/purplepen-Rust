//! `ErrorDetailsDialogViewModel`: the raw text of an unhandled exception, opened from the crash dialog.

/// `ErrorDetailsDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ErrorDetailsDialogViewModel {
    /// `ExceptionText`: the full text of the error (the message, the stack trace and the chain of causes).
    pub exception_text: String,
}

impl ErrorDetailsDialogViewModel {
    /// `new ErrorDetailsDialogViewModel { ExceptionText = text }`.
    pub fn new(exception_text: &str) -> ErrorDetailsDialogViewModel {
        ErrorDetailsDialogViewModel { exception_text: exception_text.to_string() }
    }
}
