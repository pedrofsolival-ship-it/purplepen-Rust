//! `PdfConversionInProgressDialogViewModel`: the "Reading PDF" dialog shown while the PDF converter reads a PDF map
//! file. While the conversion runs the progress bar is a marquee; when it fails, the caller calls
//! [`PdfConversionInProgressDialogViewModel::show_error_message`], which reveals the failure label and the error text
//! and fills the bar. The user then closes the dialog with Cancel. The view model is shared with its caller (an owned
//! dialog), so the caller can change it while the dialog is open.

use super::support::PropertyChanges;

/// `PdfConversionInProgressDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfConversionInProgressDialogViewModel {
    has_error: bool,
    error_message: String,
    changes: PropertyChanges,
}

impl PdfConversionInProgressDialogViewModel {
    /// `HasError`: true once the conversion has failed.
    pub fn has_error(&self) -> bool {
        self.has_error
    }

    /// `ErrorMessage`: the error output of the converter, shown once [`Self::has_error`] is true.
    pub fn error_message(&self) -> &str {
        &self.error_message
    }

    /// `IsIndeterminate`: the bar is a marquee while the conversion is in progress.
    pub fn is_indeterminate(&self) -> bool {
        !self.has_error
    }

    /// `ProgressValue`: the value of the bar in 0 to 1 (ignored while indeterminate; full on failure).
    pub fn progress_value(&self) -> f64 {
        if self.has_error { 1.0 } else { 0.0 }
    }

    /// `ShowErrorMessage`: switches the dialog to its error state.
    pub fn show_error_message(&mut self, message: &str) {
        self.error_message = message.to_string();
        self.changes.raise("ErrorMessage");
        if !self.has_error {
            self.has_error = true;
            for name in ["HasError", "IsIndeterminate", "ProgressValue"] {
                self.changes.raise(name);
            }
        }
    }

    /// The names of the properties raised since the last call (`PropertyChanged`).
    pub fn take_property_changes(&mut self) -> Vec<&'static str> {
        self.changes.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_as_a_marquee_without_error() {
        let vm = PdfConversionInProgressDialogViewModel::default();
        assert!(!vm.has_error());
        assert!(vm.is_indeterminate());
        assert_eq!(0.0, vm.progress_value());
        assert_eq!("", vm.error_message());
    }

    #[test]
    fn show_error_message_fills_the_bar_and_reveals_the_error() {
        let mut vm = PdfConversionInProgressDialogViewModel::default();
        vm.show_error_message("bad pdf");
        assert!(vm.has_error());
        assert!(!vm.is_indeterminate());
        assert_eq!(1.0, vm.progress_value());
        assert_eq!("bad pdf", vm.error_message());
        assert_eq!(vec!["ErrorMessage", "HasError", "IsIndeterminate", "ProgressValue"], vm.take_property_changes());
        // A second message changes only the text.
        vm.show_error_message("worse");
        assert_eq!(vec!["ErrorMessage"], vm.take_property_changes());
    }
}
