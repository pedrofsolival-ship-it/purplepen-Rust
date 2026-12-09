//! Tests of the view models of batch 5.5f (`AboutDialog`, `LicenseDialog`, `CrashDialog`, `ErrorDetailsDialog`,
//! `UpdateAvailableDialog`, `SwitchLanguageDialog`). The C# has no tests of these view models, so they check the logic
//! of the sources read line by line (`AboutDialogViewModel.cs`, `LicenseDialogViewModel.cs`, `CrashDialogViewModel.cs`,
//! `ErrorDetailsDialogViewModel.cs`, `UpdateAvailableDialogViewModel.cs`).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::{
    AboutDialogViewModel, CrashDialogResult, CrashDialogViewModel, ErrorDetailsDialogViewModel, LicenseDialogViewModel,
    UpdateAvailableDialogViewModel,
};

#[test]
fn about_has_the_pretty_version_and_the_bitness_of_the_process() {
    let vm = AboutDialogViewModel::new();
    assert_eq!(vm.pretty_version, pp_core::gpx_file::pretty_version_string(pp_graphics::version_number::CURRENT));
    assert!(!vm.pretty_version.is_empty());
    let bits = if cfg!(target_pointer_width = "64") { "64-bit" } else { "32-bit" };
    assert_eq!(vm.bitness_text, format!("{bits} (Standalone Setup)"));
    assert_eq!(vm.version_label(), format!("Version {}", vm.pretty_version));
    assert_eq!(vm, AboutDialogViewModel::default());
}

#[test]
fn license_has_the_bsd_text_and_the_url_of_the_description() {
    let vm = LicenseDialogViewModel::default();
    assert_eq!(vm.bsd_license_url, "http://en.wikipedia.org/wiki/BSD_License");
    let lines: Vec<&str> = vm.license_text.split('\n').collect();
    assert_eq!(lines[0], "Copyright \u{A9} 2007-2026, Peter Golde");
    assert_eq!(lines[1], "All rights reserved.");
    assert_eq!(lines[2], "");
    assert_eq!(lines.len(), 12, "the three clauses, the disclaimer and the blank lines between them");
    assert_eq!(lines.iter().filter(|l| l.starts_with('\u{25cf}')).count(), 3);
    assert!(lines[11].starts_with("THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS"));
    assert!(lines[11].ends_with("EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."));
}

#[test]
fn error_details_carries_the_text_of_the_error() {
    assert_eq!(ErrorDetailsDialogViewModel::default().exception_text, "");
    let vm = ErrorDetailsDialogViewModel::new("Attempted to divide by zero.\n   at Main()");
    assert_eq!(vm.exception_text, "Attempted to divide by zero.\n   at Main()");
}

#[test]
fn crash_defaults_are_the_ones_of_the_parameterless_constructor() {
    let vm = CrashDialogViewModel::default();
    assert!(vm.send_error_report && vm.can_continue);
    assert!(!vm.is_sending && !vm.has_recoverable_changes);
    assert_eq!(vm.user_description, "");
    assert_eq!(vm.exception_text(), "");
    assert_eq!(vm.result, CrashDialogResult::ContinueWithoutSending, "dismissing the dialog sends nothing");
    assert_eq!(CrashDialogResult::default(), CrashDialogResult::ContinueWithoutSending);
}

#[test]
fn crash_for_a_real_error_keeps_the_text_and_the_flags() {
    let vm = CrashDialogViewModel::new("boom", false, true);
    assert_eq!(vm.exception_text(), "boom");
    assert!(!vm.can_continue && vm.has_recoverable_changes);
    assert!(vm.send_error_report, "the report is offered by default");
}

#[test]
fn crash_description_fades_out_with_the_check_box() {
    let mut vm = CrashDialogViewModel::default();
    assert_eq!(vm.description_opacity(), 1.0);
    vm.send_error_report = false;
    assert_eq!(vm.description_opacity(), 0.0);
}

#[test]
fn crash_continue_sends_only_when_the_box_is_checked() {
    let mut vm = CrashDialogViewModel::default();
    vm.continue_working();
    assert_eq!(vm.result, CrashDialogResult::Continue);
    vm.send_error_report = false;
    vm.continue_working();
    assert_eq!(vm.result, CrashDialogResult::ContinueWithoutSending);
}

#[test]
fn crash_restart_records_the_choice_and_the_wish_to_send() {
    let mut vm = CrashDialogViewModel::new("boom", true, false);
    vm.user_description = "I pressed Delete".to_string();
    vm.restart();
    assert_eq!(vm.result, CrashDialogResult::Restart);
    assert!(vm.send_error_report);
    assert_eq!(vm.user_description, "I pressed Delete");
}

#[test]
fn crash_cannot_be_closed_while_a_report_is_being_sent() {
    let mut vm = CrashDialogViewModel::default();
    assert!(vm.can_close());
    vm.is_sending = true;
    assert!(!vm.can_close());
}

#[test]
fn update_available_phases_follow_the_download_flags() {
    let mut vm = UpdateAvailableDialogViewModel::default();
    vm.message = "Version 4.1 is available.".to_string();
    vm.release_message = "Notes".to_string();
    // Release notes only: nothing to download.
    assert!(vm.is_message_only() && !vm.is_asking_to_download() && !vm.can_download());
    vm.download();
    assert!(!vm.take_download_requested(), "there is nothing to download");
    // Asking.
    vm.has_downloadable_file = true;
    assert!(!vm.is_message_only() && vm.is_asking_to_download() && vm.can_download());
    vm.download();
    assert!(vm.take_download_requested());
    assert!(!vm.take_download_requested(), "the request is read once");
    // Downloading.
    vm.is_downloading = true;
    assert!(!vm.is_asking_to_download() && !vm.can_download());
    assert!(vm.is_indeterminate());
    vm.progress_amount = Some(1.5);
    assert!(!vm.is_indeterminate());
    assert_eq!(vm.progress_value(), 1.0);
    vm.progress_amount = Some(-0.5);
    assert_eq!(vm.progress_value(), 0.0);
}
