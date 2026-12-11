//! `CrashDialogViewModel`: the dialog shown when an unhandled error occurs (`AvPurplePen/ViewModels`). It holds what the
//! dialog shows and collects. The report is not sent from here (`SendReportAsync`, `StatisticsReporter`): the view
//! model records what the user chose (`send_error_report`, the description and the [`CrashDialogResult`]), and the
//! program saves the report and opens a filled-in issue on GitHub (`pp_app::relatorio_erro`).

/// `CrashDialogResult`: what the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrashDialogResult {
    /// `ContinueWithoutSending`: keep running without sending a report. Also what closing the dialog without a
    /// choice gives, even if the "Send error report" box was checked.
    #[default]
    ContinueWithoutSending,
    /// `Continue`: keep running, and send an error report.
    Continue,
    /// `Restart`: restart Purple Pen, restoring the unsaved work.
    Restart,
}

/// `CrashDialogViewModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashDialogViewModel {
    /// `SendErrorReport` (true by default).
    pub send_error_report: bool,
    /// `UserDescription`.
    pub user_description: String,
    /// `IsSending`: true while a report is being sent (never, in this program).
    pub is_sending: bool,
    /// `CanContinue`: false for the errors after which the program cannot keep running.
    pub can_continue: bool,
    /// `HasRecoverableChanges`: a recovery copy of the unsaved work was written.
    pub has_recoverable_changes: bool,
    exception_text: String,
    /// `Result`: read by the crash handler after the dialog closes.
    pub result: CrashDialogResult,
}

impl Default for CrashDialogViewModel {
    /// The parameterless constructor of C#: sending checked, the program can continue, nothing to recover.
    fn default() -> Self {
        CrashDialogViewModel {
            send_error_report: true,
            user_description: String::new(),
            is_sending: false,
            can_continue: true,
            has_recoverable_changes: false,
            exception_text: String::new(),
            result: CrashDialogResult::ContinueWithoutSending,
        }
    }
}

impl CrashDialogViewModel {
    /// `new CrashDialogViewModel(exception, canContinue, hasRecoverableChanges)`; the text of the error is the
    /// `ToString()` of the exception (computed by the caller).
    pub fn new(exception_text: &str, can_continue: bool, has_recoverable_changes: bool) -> CrashDialogViewModel {
        CrashDialogViewModel {
            can_continue,
            has_recoverable_changes,
            exception_text: exception_text.to_string(),
            ..CrashDialogViewModel::default()
        }
    }

    /// `ExceptionText`.
    pub fn exception_text(&self) -> &str {
        &self.exception_text
    }

    /// `DescriptionOpacity`: the description is faded out, not hidden, when the check box is cleared (so the dialog does
    /// not change size).
    pub fn description_opacity(&self) -> f64 {
        if self.send_error_report { 1.0 } else { 0.0 }
    }

    /// `ContinueButton_Click`: the result is `Continue` when a report is to be sent, else `ContinueWithoutSending`.
    pub fn continue_working(&mut self) {
        self.result = if self.send_error_report {
            CrashDialogResult::Continue
        } else {
            CrashDialogResult::ContinueWithoutSending
        };
    }

    /// `RestartButton_Click` without the wait for the report: the result is `Restart`; `send_error_report` tells the
    /// caller whether the user wants a report.
    pub fn restart(&mut self) {
        self.result = CrashDialogResult::Restart;
    }

    /// `CrashDialog_Closing`: the dialog cannot be closed while a report is being sent.
    pub fn can_close(&self) -> bool {
        !self.is_sending
    }
}
