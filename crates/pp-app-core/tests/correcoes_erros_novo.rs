//! OM-02: an error of a command that the user asked for is shown each time; the same error of the idle update, which
//! comes back with every input, is shown once.

#![allow(clippy::unwrap_used)]

mod common;

use pp_app_core::main_window::MainWindowViewModel;
use pp_core::controller::ControllerError;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Waits until `count` dialogs have been shown (each is shown from a thread of its own).
fn shown(dialogs: &common::RecordingDialogs, count: usize) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while dialogs.shown.load(Ordering::SeqCst) < count && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    dialogs.shown.load(Ordering::SeqCst) == count
}

#[test]
fn um_erro_de_um_comando_aparece_sempre() {
    let dialogs = Arc::new(common::RecordingDialogs::default());
    let mut vm = MainWindowViewModel::new(common::services_with(Arc::clone(&dialogs)), common::CULTURE).unwrap();
    let error = ControllerError("the same text".to_string());
    assert!(vm.report_error(&error, true));
    assert!(shown(&dialogs, 1));
    // The command fails again: the user must know.
    assert!(!vm.report_error(&error, true), "it was already in the log");
    assert!(shown(&dialogs, 2), "the second failure of the command is not shown");
    // The idle update that follows does not repeat it.
    vm.report_error(&error, false);
    std::thread::sleep(Duration::from_millis(100));
    assert!(shown(&dialogs, 2), "the idle update repeats the message");
}
