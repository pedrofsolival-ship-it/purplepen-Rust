//! `MainWindowViewModel_IUserInterface.cs` (phase 5, batch 5.2c-1): the user interface that the controller
//! calls ([`pp_core::controller::UserInterface`]).
//!
//! In C# the main window view model is itself the `IUserInterface` of its controller. In Rust the controller
//! owns its user interface (`Box<dyn UserInterface>`) and the main window owns the controller, so the user
//! interface is a separate structure, [`MainWindowUserInterface`], which shares with the main window the state
//! that both need ([`UiShared`]: the mouse location, the requests to show the topology view, to run idle
//! processing and delayed actions). The message boxes and dialogs go through the [`DialogService`].

use crate::dialogs::{
    EventFileDialogViewModel, FileOpenSingleViewModel, MessageBoxButton, MessageBoxButtons, MessageBoxDialogViewModel,
    MessageBoxIcon, MoveControlChoice, MoveControlChoiceDialogViewModel, OperationInProgressDialogViewModel,
};
use crate::ui_text;
use pp_core::controller::{DelayedAction, NewMapFile, UserInterface, YesNoCancel};
use pp_core::core_map_util::MapFileValidator;
use pp_core::event_db::MapType;
use pp_core::geometry::PointF;
use pp_core::services::{DialogService, NonModalDialog};
use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The state shared by the main window and its user interface. The main window reads and clears the requests
/// at idle time (`UpdateStateOnIdle`).
#[derive(Default)]
pub struct UiShared {
    /// The mouse location in the map, if the mouse is over it (`MouseLocationInMap`).
    pub mouse_location_in_map: Option<PointF>,
    /// The size of a pixel of the map viewer in map units (`MapViewerPixelSize`).
    pub map_viewer_pixel_size: f32,
    /// The controller asked to show the topology view (`ShowTopologyView`).
    pub show_topology_requested: bool,
    /// The controller asked for idle processing (`QueueIdleEvent`).
    pub idle_event_queued: bool,
    /// The actions posted by the controller, to run on the thread of the interface (`PostDelayedAction`).
    pub delayed_actions: Vec<DelayedAction>,
    /// The map type, scale and resolution of the event, recorded at idle time by the main window: the user
    /// interface cannot ask the controller that calls it (`FindMissingMapFile` reads them from the controller).
    pub map_type: MapType,
    /// The map scale (see `map_type`).
    pub map_scale: f32,
    /// The map resolution (see `map_type`).
    pub map_dpi: f32,
}

/// Locks the shared state, also after a panic of another holder (the state stays usable).
pub fn lock_shared(shared: &Mutex<UiShared>) -> MutexGuard<'_, UiShared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Shows a modal dialog; false when there is no dialog service.
pub fn show_dialog(dialogs: Option<&Arc<dyn DialogService>>, view_model: &mut dyn Any) -> bool {
    match dialogs {
        Some(service) => service.show_dialog(view_model),
        None => false,
    }
}

/// Shows a message box and returns the button chosen.
fn message_box(
    dialogs: Option<&Arc<dyn DialogService>>,
    message: &str,
    buttons: MessageBoxButtons,
    default_button: MessageBoxButton,
    icon: MessageBoxIcon,
) -> MessageBoxButton {
    let mut vm = MessageBoxDialogViewModel {
        message: message.to_string(),
        buttons,
        default_button,
        icon,
        ..MessageBoxDialogViewModel::default()
    };
    show_dialog(dialogs, &mut vm);
    vm.chosen_button
}

/// An information message (`InfoMessage`).
pub fn info_message(dialogs: Option<&Arc<dyn DialogService>>, message: &str) {
    message_box(dialogs, message, MessageBoxButtons::Ok, MessageBoxButton::Ok, MessageBoxIcon::Information);
}

/// A warning message (`WarningMessage`).
pub fn warning_message(dialogs: Option<&Arc<dyn DialogService>>, message: &str) {
    message_box(dialogs, message, MessageBoxButtons::Ok, MessageBoxButton::Ok, MessageBoxIcon::Warning);
}

/// An error message (`ErrorMessage`).
pub fn error_message(dialogs: Option<&Arc<dyn DialogService>>, message: &str) {
    message_box(dialogs, message, MessageBoxButtons::Ok, MessageBoxButton::Ok, MessageBoxIcon::Error);
}

/// An OK / Cancel question; true for OK (`OKCancelMessage`).
pub fn ok_cancel_message(dialogs: Option<&Arc<dyn DialogService>>, message: &str, ok_default: bool) -> bool {
    let default = if ok_default { MessageBoxButton::Ok } else { MessageBoxButton::Cancel };
    message_box(dialogs, message, MessageBoxButtons::OkCancel, default, MessageBoxIcon::Question)
        == MessageBoxButton::Ok
}

/// A Yes / No question; true for Yes (`YesNoQuestion`).
pub fn yes_no_question(dialogs: Option<&Arc<dyn DialogService>>, message: &str, yes_default: bool) -> bool {
    let default = if yes_default { MessageBoxButton::Yes } else { MessageBoxButton::No };
    message_box(dialogs, message, MessageBoxButtons::YesNo, default, MessageBoxIcon::Question) == MessageBoxButton::Yes
}

/// A Yes / No / Cancel question (`YesNoCancelQuestion`).
pub fn yes_no_cancel_question(
    dialogs: Option<&Arc<dyn DialogService>>,
    message: &str,
    yes_default: bool,
) -> YesNoCancel {
    let default = if yes_default { MessageBoxButton::Yes } else { MessageBoxButton::No };
    match message_box(dialogs, message, MessageBoxButtons::YesNoCancel, default, MessageBoxIcon::Question) {
        MessageBoxButton::Yes => YesNoCancel::Yes,
        MessageBoxButton::No => YesNoCancel::No,
        _ => YesNoCancel::Cancel,
    }
}

/// The progress window of a long operation of the controller (batch 5.6, [`UserInterface::progress_sink`]): the
/// same "Operation in Progress" dialog as `ShowProgressDialog`, owned by the operation instead of the user interface,
/// so that the operation can call the controller while it reports. Cancelled when the user closed the dialog.
pub struct DialogProgress {
    dialogs: Option<Arc<dyn DialogService>>,
    dialog: Option<Box<dyn NonModalDialog>>,
}

impl DialogProgress {
    /// A progress shown with a dialog service (nothing is shown without one).
    pub fn new(dialogs: Option<Arc<dyn DialogService>>) -> DialogProgress {
        DialogProgress { dialogs, dialog: None }
    }
}

impl pp_core::progress::ProgressSink for DialogProgress {
    fn show(&mut self, known_duration: bool) {
        self.end();
        let vm = OperationInProgressDialogViewModel {
            information_label: String::new(),
            progress_amount: if known_duration { Some(0.0) } else { None },
        };
        if let Some(service) = &self.dialogs {
            let view_model: Arc<Mutex<dyn Any + Send>> = Arc::new(Mutex::new(vm));
            self.dialog = Some(service.show_owned_dialog(view_model, true));
        }
    }

    fn update(&mut self, info: &str, fraction_done: f64) -> bool {
        let Some(dialog) = &self.dialog else {
            return false; // Nothing shown: nothing to cancel.
        };
        {
            let view_model = dialog.view_model();
            let mut guard = view_model.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(vm) = guard.downcast_mut::<OperationInProgressDialogViewModel>() {
                vm.information_label = info.to_string();
                if !vm.is_indeterminate() {
                    vm.progress_amount = Some(fraction_done);
                }
            }
        }
        dialog.is_closed() && !dialog.closed_programmatically()
    }

    fn cancelled(&mut self) -> bool {
        self.dialog.as_ref().is_some_and(|dialog| dialog.is_closed() && !dialog.closed_programmatically())
    }

    fn end(&mut self) {
        if let Some(mut dialog) = self.dialog.take() {
            dialog.close();
        }
    }
}

impl Drop for DialogProgress {
    fn drop(&mut self) {
        pp_core::progress::ProgressSink::end(self);
    }
}

/// The user interface of the controller of the main window (the `IUserInterface` part of `MainWindowViewModel`).
pub struct MainWindowUserInterface {
    dialogs: Option<Arc<dyn DialogService>>,
    validator: MapFileValidator,
    shared: Arc<Mutex<UiShared>>,
    progress_dialog: Option<Box<dyn NonModalDialog>>,
    on_cancel_pressed: Option<Box<dyn FnMut() + Send>>,
}

impl MainWindowUserInterface {
    /// A user interface that shows its dialogs with a dialog service, reads map files with a validator (for
    /// `FindMissingMapFile`) and shares its state with the main window.
    pub fn new(
        dialogs: Option<Arc<dyn DialogService>>,
        validator: MapFileValidator,
        shared: Arc<Mutex<UiShared>>,
    ) -> MainWindowUserInterface {
        MainWindowUserInterface { dialogs, validator, shared, progress_dialog: None, on_cancel_pressed: None }
    }

    fn dialogs(&self) -> Option<&Arc<dyn DialogService>> {
        self.dialogs.as_ref()
    }

    /// The progress dialog was closed by the user: runs the cancel action once (the continuation of
    /// `ClosedTask` in C#, polled here).
    fn poll_progress_cancel(&mut self) -> bool {
        let cancelled =
            self.progress_dialog.as_ref().is_some_and(|dialog| dialog.is_closed() && !dialog.closed_programmatically());
        if cancelled && let Some(mut on_cancel) = self.on_cancel_pressed.take() {
            on_cancel();
        }
        cancelled
    }
}

impl UserInterface for MainWindowUserInterface {
    fn queue_idle_event(&mut self) {
        lock_shared(&self.shared).idle_event_queued = true;
    }

    fn post_delayed_action(&mut self, action: DelayedAction) {
        lock_shared(&self.shared).delayed_actions.push(action);
    }

    fn get_current_location(&self) -> Option<(PointF, f32)> {
        let shared = lock_shared(&self.shared);
        shared.mouse_location_in_map.map(|location| (location, shared.map_viewer_pixel_size))
    }

    fn error_message(&mut self, message: &str) {
        error_message(self.dialogs(), message);
    }

    fn warning_message(&mut self, message: &str) {
        warning_message(self.dialogs(), message);
    }

    fn info_message(&mut self, message: &str) {
        info_message(self.dialogs(), message);
    }

    fn ok_cancel_message(&mut self, message: &str, ok_default: bool) -> bool {
        ok_cancel_message(self.dialogs(), message, ok_default)
    }

    fn yes_no_question(&mut self, message: &str, yes_default: bool) -> bool {
        yes_no_question(self.dialogs(), message, yes_default)
    }

    fn yes_no_cancel_question(&mut self, message: &str, yes_default: bool) -> YesNoCancel {
        yes_no_cancel_question(self.dialogs(), message, yes_default)
    }

    fn moving_shared_control(&mut self, control_code: &str, other_courses: &str) -> YesNoCancel {
        let mut vm = MoveControlChoiceDialogViewModel {
            code: control_code.to_string(),
            course_list: other_courses.to_string(),
            ..MoveControlChoiceDialogViewModel::default()
        };
        show_dialog(self.dialogs(), &mut vm);
        match vm.choice {
            MoveControlChoice::Move => YesNoCancel::Yes,
            MoveControlChoice::Duplicate => YesNoCancel::No,
            MoveControlChoice::Cancel => YesNoCancel::Cancel,
        }
    }

    fn find_missing_map_file(&mut self, missing_map_file: &str) -> Option<NewMapFile> {
        let mut vm = EventFileDialogViewModel::default();
        vm.set_initial_map_file(missing_map_file, &self.validator);
        {
            let shared = lock_shared(&self.shared);
            if shared.map_type == MapType::Bitmap {
                vm.set_map_scale(shared.map_scale); // Note: these must be set AFTER set_initial_map_file.
                vm.set_dpi(shared.map_dpi);
            } else if shared.map_type == MapType::PDF {
                vm.set_map_scale(shared.map_scale);
            }
        }

        // Ask for the file first; an OCAD map needs nothing more.
        let mut file_vm = FileOpenSingleViewModel {
            file_filters: ui_text::CHANGE_MAP_FILE_FILE_FILTER().to_string(),
            ..FileOpenSingleViewModel::default()
        };
        let ok = show_dialog(self.dialogs(), &mut file_vm);
        if ok && let Some(selected) = &file_vm.selected_file {
            vm.set_initial_map_file(selected, &self.validator);
            if vm.map_type == MapType::OCAD {
                return Some(NewMapFile {
                    map_type: vm.map_type,
                    map_file_name: vm.map_file.clone(),
                    scale: vm.map_scale(),
                    dpi: vm.dpi(),
                });
            }
        }

        // Otherwise the map file dialog asks for the scale and the resolution.
        if show_dialog(self.dialogs(), &mut vm) {
            return Some(NewMapFile {
                map_type: vm.map_type,
                map_file_name: vm.map_file.clone(),
                scale: vm.map_scale(),
                dpi: vm.dpi(),
            });
        }
        None
    }

    fn show_topology_view(&mut self) {
        lock_shared(&self.shared).show_topology_requested = true;
    }

    fn show_progress_dialog(&mut self, known_duration: bool, on_cancel_pressed: Option<Box<dyn FnMut() + Send>>) {
        if self.progress_dialog.is_some() {
            self.end_progress_dialog();
        }
        let vm = OperationInProgressDialogViewModel {
            information_label: String::new(),
            progress_amount: if known_duration { Some(0.0) } else { None },
        };
        if let Some(service) = &self.dialogs {
            let view_model: Arc<Mutex<dyn Any + Send>> = Arc::new(Mutex::new(vm));
            self.progress_dialog = Some(service.show_owned_dialog(view_model, true));
            self.on_cancel_pressed = on_cancel_pressed;
        }
    }

    fn update_progress_dialog(&mut self, info: &str, fraction_done: f64) -> bool {
        let Some(dialog) = &self.progress_dialog else {
            return true; // No dialog open: treat as cancelled (matches WinForms).
        };
        let view_model = dialog.view_model();
        {
            let mut guard = view_model.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(vm) = guard.downcast_mut::<OperationInProgressDialogViewModel>() {
                vm.information_label = info.to_string();
                if !vm.is_indeterminate() {
                    vm.progress_amount = Some(fraction_done);
                }
            }
        }
        self.poll_progress_cancel()
    }

    fn end_progress_dialog(&mut self) {
        if let Some(mut dialog) = self.progress_dialog.take() {
            dialog.close();
        }
        self.on_cancel_pressed = None;
    }

    fn progress_sink(&mut self) -> Box<dyn pp_core::progress::ProgressSink> {
        Box::new(DialogProgress::new(self.dialogs.clone()))
    }
}
