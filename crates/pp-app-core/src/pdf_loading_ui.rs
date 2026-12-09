//! `PdfLoadingUI.cs` (batch 5.6): the [`PdfLoadingStatus`] of the program, which shows the "Reading PDF" dialog
//! ([`PdfConversionInProgressDialogViewModel`]) while the PDF converter reads a PDF map on its background thread.
//!
//! `show_loading_status` runs on the thread that loads the map (the worker of the main window, never the thread of
//! the interface, which keeps drawing the dialog) and waits until the dialog closes: closed by
//! [`PdfLoadingStatus::loading_complete`] after a success (true), or by the user with Cancel (false). After a failure
//! the dialog shows the error and `loading_complete` waits, on the thread of the conversion, until the user closes it.
//!
//! Differences from C#: the C# pumps the messages of the interface on the thread of the interface; here the waiting
//! thread is not the one of the interface, so it only waits. The dialog cannot signal its closing, so the waits look
//! at it every [`PdfLoadingUi::with_poll_interval`] (15 ms and 50 ms in C#); the tests use their own dialog service
//! and do not depend on the time.

use crate::dialogs::PdfConversionInProgressDialogViewModel;
use pp_core::pdf_map_file::PdfLoadingStatus;
use pp_core::services::{DialogService, NonModalDialog};
use std::any::Any;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How often the waiting thread looks at the dialog when nothing wakes it (`PumpIntervalMs` of C#).
const POLL_INTERVAL: Duration = Duration::from_millis(15);

/// What the two threads share.
#[derive(Default)]
struct State {
    /// The conversion ended (`complete`).
    complete: bool,
    /// It succeeded (`success`).
    success: bool,
    /// Its error output (`errorMessage`).
    error_message: String,
    /// The dialog, while it is shown (`dialog`).
    dialog: Option<Box<dyn NonModalDialog>>,
}

/// The "Reading PDF" dialog of one conversion (`PdfLoadingUI`).
pub struct PdfLoadingUi {
    dialogs: Option<Arc<dyn DialogService>>,
    state: Mutex<State>,
    changed: Condvar,
    poll_interval: Duration,
}

impl PdfLoadingUi {
    /// The loading dialog shown with a dialog service; without one nothing is shown and the call waits for the end
    /// of the conversion.
    pub fn new(dialogs: Option<Arc<dyn DialogService>>) -> PdfLoadingUi {
        PdfLoadingUi {
            dialogs,
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            poll_interval: POLL_INTERVAL,
        }
    }

    /// The same with another interval between two looks at the dialog.
    pub fn with_poll_interval(mut self, poll_interval: Duration) -> PdfLoadingUi {
        self.poll_interval = poll_interval;
        self
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The dialog is closed (or was never shown).
    fn dialog_closed(state: &State) -> bool {
        state.dialog.as_ref().is_none_or(|d| d.is_closed())
    }
}

impl PdfLoadingStatus for PdfLoadingUi {
    fn show_loading_status(&self, _file_name: &str) -> bool {
        let mut state = self.lock();
        // The conversion may have finished before we got here.
        if state.complete && state.success {
            return true; // Nothing to show.
        }
        let Some(service) = &self.dialogs else {
            // No dialog: wait for the end of the conversion.
            let state = self.changed.wait_while(state, |s| !s.complete).unwrap_or_else(PoisonError::into_inner);
            return state.success;
        };
        let mut vm = PdfConversionInProgressDialogViewModel::default();
        if state.complete && !state.success {
            vm.show_error_message(&state.error_message); // Open straight into the error state.
        }
        let view_model: Arc<Mutex<dyn Any + Send>> = Arc::new(Mutex::new(vm));
        state.dialog = Some(service.show_owned_dialog(view_model, true));

        // Wait until the dialog closes: closed by loading_complete (success) or by the user (Cancel).
        loop {
            if Self::dialog_closed(&state) {
                break;
            }
            state = self.changed.wait_timeout(state, self.poll_interval).unwrap_or_else(PoisonError::into_inner).0;
        }
        // Success: loading_complete closed it. Cancel or failure: the user closed it.
        let closed_programmatically = state.dialog.as_ref().is_some_and(|d| d.closed_programmatically());
        state.dialog = None;
        self.changed.notify_all();
        closed_programmatically
    }

    fn loading_complete(&self, success: bool, error_message: &str) {
        let mut state = self.lock();
        state.complete = true;
        state.success = success;
        state.error_message = error_message.to_string();
        self.changed.notify_all();
        // Dialog not shown yet (or already closed): show_loading_status sees the completion state.
        if Self::dialog_closed(&state) {
            return;
        }
        if success {
            if let Some(dialog) = state.dialog.as_mut() {
                dialog.close();
            }
            self.changed.notify_all();
        } else {
            // Show the failure, then wait here (on the thread of the conversion) until the user closes the dialog.
            if let Some(dialog) = state.dialog.as_ref() {
                let view_model = dialog.view_model();
                let mut guard = view_model.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(vm) = guard.downcast_mut::<PdfConversionInProgressDialogViewModel>() {
                    vm.show_error_message(error_message);
                }
            }
            while !Self::dialog_closed(&state) {
                state = self.changed.wait_timeout(state, self.poll_interval).unwrap_or_else(PoisonError::into_inner).0;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A dialog that the test closes as the user would (or that `close` closes).
    struct Dialog {
        vm: Arc<Mutex<dyn Any + Send>>,
        user_closed: Arc<AtomicBool>,
        closed: bool,
    }

    impl NonModalDialog for Dialog {
        fn view_model(&self) -> Arc<Mutex<dyn Any + Send>> {
            Arc::clone(&self.vm)
        }
        fn is_closed(&self) -> bool {
            self.closed || self.user_closed.load(Ordering::SeqCst)
        }
        fn closed_programmatically(&self) -> bool {
            self.closed
        }
        fn result(&self) -> bool {
            false
        }
        fn close(&mut self) {
            self.closed = true;
        }
    }

    /// A dialog service that keeps the view model of the owned dialog and its "Cancel" switch.
    #[derive(Default)]
    struct Service {
        vm: Mutex<Option<Arc<Mutex<dyn Any + Send>>>>,
        user_closed: Arc<AtomicBool>,
        shown: AtomicBool,
    }

    impl DialogService for Service {
        fn show_dialog(&self, _view_model: &mut dyn Any) -> bool {
            false
        }
        fn show_owned_dialog(
            &self,
            view_model: Arc<Mutex<dyn Any + Send>>,
            _disable_owner: bool,
        ) -> Box<dyn NonModalDialog> {
            *self.vm.lock().unwrap() = Some(Arc::clone(&view_model));
            self.shown.store(true, Ordering::SeqCst);
            Box::new(Dialog { vm: view_model, user_closed: Arc::clone(&self.user_closed), closed: false })
        }
    }

    fn error_of(service: &Service) -> Option<String> {
        let vm = service.vm.lock().unwrap().clone()?;
        let guard = vm.lock().unwrap();
        guard
            .downcast_ref::<PdfConversionInProgressDialogViewModel>()
            .filter(|v| v.has_error())
            .map(|v| v.error_message().to_string())
    }

    fn loading(service: &Arc<Service>) -> Arc<PdfLoadingUi> {
        Arc::new(
            PdfLoadingUi::new(Some(Arc::clone(service) as Arc<dyn DialogService>))
                .with_poll_interval(Duration::from_millis(1)),
        )
    }

    /// Waits for a condition set by another thread (no fixed duration: only the end of the condition matters).
    fn until(condition: impl Fn() -> bool) {
        while !condition() {
            std::thread::yield_now();
        }
    }

    #[test]
    fn a_conversion_done_before_the_dialog_shows_nothing() {
        let service = Arc::new(Service::default());
        let ui = loading(&service);
        ui.loading_complete(true, "");
        assert!(ui.show_loading_status("map.pdf"));
        assert!(!service.shown.load(Ordering::SeqCst));
    }

    #[test]
    fn a_success_closes_the_dialog_and_returns_true() {
        let service = Arc::new(Service::default());
        let ui = loading(&service);
        let waiting = {
            let ui = Arc::clone(&ui);
            std::thread::spawn(move || ui.show_loading_status("map.pdf"))
        };
        until(|| service.shown.load(Ordering::SeqCst));
        ui.loading_complete(true, "");
        assert!(waiting.join().unwrap());
    }

    #[test]
    fn cancel_returns_false() {
        let service = Arc::new(Service::default());
        let ui = loading(&service);
        let waiting = {
            let ui = Arc::clone(&ui);
            std::thread::spawn(move || ui.show_loading_status("map.pdf"))
        };
        until(|| service.shown.load(Ordering::SeqCst));
        service.user_closed.store(true, Ordering::SeqCst);
        assert!(!waiting.join().unwrap());
        // The conversion that ends later finds the dialog closed and does not wait.
        ui.loading_complete(true, "");
    }

    #[test]
    fn a_failure_shows_the_error_and_waits_for_the_user() {
        let service = Arc::new(Service::default());
        let ui = loading(&service);
        let waiting = {
            let ui = Arc::clone(&ui);
            std::thread::spawn(move || ui.show_loading_status("map.pdf"))
        };
        until(|| service.shown.load(Ordering::SeqCst));
        let completing = {
            let ui = Arc::clone(&ui);
            std::thread::spawn(move || ui.loading_complete(false, "not a PDF"))
        };
        until(|| error_of(&service).is_some());
        assert_eq!(Some("not a PDF".to_string()), error_of(&service));
        service.user_closed.store(true, Ordering::SeqCst);
        completing.join().unwrap();
        assert!(!waiting.join().unwrap());
    }

    #[test]
    fn a_failure_before_the_dialog_opens_it_in_the_error_state() {
        let service = Arc::new(Service::default());
        let ui = loading(&service);
        ui.loading_complete(false, "bad");
        let waiting = {
            let ui = Arc::clone(&ui);
            std::thread::spawn(move || ui.show_loading_status("map.pdf"))
        };
        until(|| error_of(&service).is_some());
        assert_eq!(Some("bad".to_string()), error_of(&service));
        service.user_closed.store(true, Ordering::SeqCst);
        assert!(!waiting.join().unwrap());
    }
}
