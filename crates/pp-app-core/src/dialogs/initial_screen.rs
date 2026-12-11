//! `InitialScreenViewModel`: the first window of the program (new event, open, last event, sample event).
//!
//! In C# the `Ok` command creates a `MainWindowViewModel` and a `Controller` and raises
//! `ShowMainWindowRequested`. Here the view model only chooses and asks (the wizard, the file dialog) and returns
//! the [`InitialScreenAction`]; the application creates the main window and runs `initial_new_event` or
//! `load_initial_file` of the controller (the application shell, batch 5.2d), since a view model of a dialog does
//! not build the main window.

use super::{FileOpenSingleViewModel, NewEventWizardViewModel};
use crate::ui_text;
use pp_core::controller::CreateEventInfo;
use pp_core::services::DialogService;
use pp_core::user_settings::UserSettings;
use std::path::{Path, PathBuf};

/// What the application must do after `Ok` (the `ShowMainWindowRequested` of C#, with its precondition).
#[derive(Debug, Clone)]
pub enum InitialScreenAction {
    /// Nothing: the user cancelled or nothing was selected.
    None,
    /// Create the event (`InitialNewEvent`).
    CreateNew(CreateEventInfo),
    /// Open a file (`LoadInitialFile(file, true)`).
    OpenFile(String),
    /// Open the sample event (`LoadInitialFile(file, false)`, then the description language of the culture).
    OpenSample(String),
    /// Open a copy of the unsaved work kept after a failure, presented as the original file and with unsaved changes
    /// (`LoadRecoveryFile(recovery, original)`, the restart of `CrashHandler`).
    OpenRecovery {
        /// The copy (`RecoveryFileName`).
        recovery: String,
        /// The file the user was editing (`FileName`).
        original: String,
    },
}

/// `InitialScreenViewModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct InitialScreenViewModel {
    /// `CreateNewSelected`.
    pub create_new_selected: bool,
    /// `OpenExistingSelected`.
    pub open_existing_selected: bool,
    /// `OpenLastSelected`.
    pub open_last_selected: bool,
    /// `OpenSampleSelected`.
    pub open_sample_selected: bool,
    /// `IsLastEventAvailable`.
    pub is_last_event_available: bool,
    /// `IsSampleEventAvailable`.
    pub is_sample_event_available: bool,
    /// `LastLoadedFileBaseName`.
    pub last_loaded_file_base_name: Option<String>,
    last_loaded_file: String,
    sample_event_file_name: PathBuf,
}

impl Default for InitialScreenViewModel {
    /// A window without last event and without sample event.
    fn default() -> Self {
        InitialScreenViewModel::new(UserSettings::current().last_loaded_file.as_deref().unwrap_or(""), Path::new(""))
    }
}

impl InitialScreenViewModel {
    /// The address of the donation page (`DonationUrl`).
    pub const DONATION_URL: &'static str = "http://purple-pen.org/donate.htm";

    /// The constructor of C#: `last_loaded_file` is `UserSettings.Current.LastLoadedFile` and the sample event
    /// is `Samples/Sample Event.ppen` in `app_directory` (`Util.GetFileInAppDirectory`). The last event is
    /// selected if it exists, otherwise "open existing".
    pub fn new(last_loaded_file: &str, app_directory: &Path) -> Self {
        let sample = app_directory.join("Samples").join("Sample Event.ppen");
        let is_last_event_available = !last_loaded_file.is_empty() && Path::new(last_loaded_file).is_file();
        InitialScreenViewModel {
            create_new_selected: false,
            open_existing_selected: !is_last_event_available,
            open_last_selected: is_last_event_available,
            open_sample_selected: false,
            is_last_event_available,
            is_sample_event_available: sample.is_file(),
            last_loaded_file_base_name: is_last_event_available.then(|| {
                Path::new(last_loaded_file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
            }),
            last_loaded_file: last_loaded_file.to_string(),
            sample_event_file_name: sample,
        }
    }

    /// `SampleEventFileName`.
    pub fn sample_event_file_name(&self) -> String {
        self.sample_event_file_name.to_string_lossy().into_owned()
    }

    /// `OkCommand`: runs the dialog of the selected choice and returns what the application must do.
    pub fn ok(&mut self, dialogs: &dyn DialogService) -> InitialScreenAction {
        if self.create_new_selected {
            self.create_new_event(dialogs)
        } else if self.open_existing_selected {
            self.open_existing_event(dialogs)
        } else if self.open_last_selected {
            InitialScreenAction::OpenFile(self.last_loaded_file.clone())
        } else if self.open_sample_selected {
            InitialScreenAction::OpenSample(self.sample_event_file_name())
        } else {
            InitialScreenAction::None
        }
    }

    fn create_new_event(&mut self, dialogs: &dyn DialogService) -> InitialScreenAction {
        let mut wizard = NewEventWizardViewModel::default();
        if !dialogs.show_dialog(&mut wizard) {
            return InitialScreenAction::None;
        }
        match wizard.create_event_info {
            Some(info) => InitialScreenAction::CreateNew(info),
            None => InitialScreenAction::None,
        }
    }

    fn open_existing_event(&mut self, dialogs: &dyn DialogService) -> InitialScreenAction {
        let mut file_vm = FileOpenSingleViewModel {
            file_filters: ui_text::OPEN_FILE_DIALOG_PURPLE_PEN_FILTER().to_string(),
            initial_file_filter_index: 1,
            ..FileOpenSingleViewModel::default()
        };
        if !dialogs.show_dialog(&mut file_vm) {
            return InitialScreenAction::None;
        }
        match file_vm.selected_file {
            Some(file) => InitialScreenAction::OpenFile(file),
            None => InitialScreenAction::None,
        }
    }
}
