//! The dialogs that the main window opens, as the data that the main window gives to them and reads back from
//! them (phase 5, batch 5.2c-1).
//!
//! In C# the main window creates the view model of each dialog (`AddVariationDialogViewModel` and the others),
//! sets its properties, shows it with `IDialogService.ShowDialogAsync` and reads its properties when the dialog
//! is accepted. The view models of the dialogs are ported in batches 5.2c-2 and 5.2c-3. This module gives them
//! their names and the fields that the main window uses (the contract between the two), so that the commands of
//! the main window can be ported now: the dialog batches complete these structures with the logic of each
//! dialog (validation, lists, the `[RelayCommand]` methods), without changing the fields used here.
//!
//! A dialog is shown with [`pp_core::services::DialogService::show_dialog`], which receives the structure as
//! `&mut dyn Any`; the interface finds the view of its type, as the `ViewLocator` of C#. A dialog that needs the
//! event or the controller while it is open gets the shared controller ([`crate::SharedController`]); the main
//! window does not hold the lock of the controller while it shows one of these dialogs. The dialogs that the
//! controller itself opens (message boxes, `FindMissingMapFile`, `MovingSharedControl`, the questions of
//! `TryCloseFile`) and the closing of the "set print area" window by the controller run while the lock is held:
//! the dialog service of the interface must never lock the controller inside `show_dialog` or `close`.

use crate::SharedController;
use pp_core::event_db::{ControlPoint, CourseDesignator, MapIssueKind, PartOptions};
use pp_core::move_all_computations::MoveAllControlsAction;
use pp_core::object_store::Id;

mod about;
mod add_course;
mod add_text_line;
mod add_variation;
mod all_controls;
mod change_all_codes;
mod change_course_order;
mod change_printer;
mod color_chooser;
mod course_appearance;
mod course_appearance_sample;
mod course_load;
mod crash;
mod create_gpx;
mod create_image_files;
mod create_kml_files;
mod create_ocad_files;
mod create_pdf_courses;
mod create_route_gadget;
mod custom_symbol_text;
mod enter_symbol_text;
mod error_details;
mod event_file;
mod initial_screen;
mod leg_assignments;
mod license;
mod line_properties;
mod new_event_wizard;
mod page_setup;
mod pdf_conversion_in_progress;
mod print_courses;
mod print_descriptions;
mod print_preview;
mod print_punches;
mod punch_card_layout;
mod punch_pattern;
mod select_locations_for_move;
mod select_variations;
mod set_print_area;
pub mod support;
mod switch_language;
mod team_variations;
mod terrain_settings;
mod terrain_view;
mod text_properties;
mod update_available;

pub use about::AboutDialogViewModel;
pub use add_course::AddCourseDialogViewModel;
pub use add_text_line::AddTextLineDialogViewModel;
pub use add_variation::AddVariationDialogViewModel;
pub use all_controls::AllControlsPropertiesDialogViewModel;
pub use change_all_codes::{ChangeAllCodesDialogViewModel, CodeRow};
pub use change_course_order::{ChangeCourseOrderDialogViewModel, CourseOrderRow};
pub use change_printer::ChangePrinterDialogViewModel;
pub use color_chooser::ColorChooserDialogViewModel;
pub use course_appearance::{CourseAppearanceDialogViewModel, decimal_from_f32};
pub use course_load::{CourseLoadDialogViewModel, LoadRow};
pub use crash::{CrashDialogResult, CrashDialogViewModel};
pub use create_gpx::CreateGpxDialogViewModel;
pub use create_image_files::{BitmapKindOption, CreateImageFilesDialogViewModel};
pub use create_kml_files::CreateKmlFilesDialogViewModel;
pub use create_ocad_files::{CreateOcadFilesDialogViewModel, FileFormatOption};
pub use create_pdf_courses::CreatePdfCoursesDialogViewModel;
pub use create_route_gadget::CreateRouteGadgetDialogViewModel;
pub use custom_symbol_text::{CustomSymbolItemViewModel, CustomSymbolTextDialogViewModel, SymbolLanguageItem};
pub use enter_symbol_text::{CaseChoiceItem, EnterSymbolTextDialogViewModel, SymbolTextRow};
pub use error_details::ErrorDetailsDialogViewModel;
pub use event_file::EventFileDialogViewModel;
pub use initial_screen::{InitialScreenAction, InitialScreenViewModel};
pub use leg_assignments::{LegAssignmentRow, LegAssignmentsDialogViewModel, ValidateAssignments};
pub use license::LicenseDialogViewModel;
pub use line_properties::LinePropertiesDialogViewModel;
pub use new_event_wizard::{NewEventWizardViewModel, WizardPage};
pub use page_setup::PageSetupDialogViewModel;
pub use pdf_conversion_in_progress::PdfConversionInProgressDialogViewModel;
pub use print_courses::PrintCoursesDialogViewModel;
pub use print_descriptions::PrintDescriptionsDialogViewModel;
pub use print_preview::PrintPreviewDialogViewModel;
pub use print_punches::PrintPunchesDialogViewModel;
pub use punch_card_layout::PunchCardLayoutDialogViewModel;
pub use punch_pattern::{PunchCodeItem, PunchPatternDialogViewModel};
pub use select_locations_for_move::{DialogStage, SelectLocationsForMoveDialogViewModel, SelectLocationsView};
pub use select_variations::{SelectVariationsDialogViewModel, VariationItem};
pub use set_print_area::SetPrintAreaDialogViewModel;
pub use switch_language::{LanguageItem, SwitchLanguageDialogViewModel};
pub use team_variations::TeamVariationsDialogViewModel;
pub use terrain_settings::{TerrainSettingsDialogViewModel, TerrainSymbolRow};
pub use terrain_view::{TerrainViewDialogViewModel, TerrainViewTab};
pub use text_properties::TextPropertiesDialogViewModel;
pub use update_available::UpdateAvailableDialogViewModel;

/// The buttons of a message box (`MessageBoxButtons`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MessageBoxButtons {
    /// OK (`Ok`).
    #[default]
    Ok,
    /// OK and Cancel (`OkCancel`).
    OkCancel,
    /// Yes and No (`YesNo`).
    YesNo,
    /// Yes, No and Cancel (`YesNoCancel`).
    YesNoCancel,
}

/// One button of a message box (`MessageBoxButton`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MessageBoxButton {
    /// No button: the window was closed (`None`).
    #[default]
    None,
    /// OK.
    Ok,
    /// Cancel.
    Cancel,
    /// Yes.
    Yes,
    /// No.
    No,
}

/// The icon of a message box (`MessageBoxIcon`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MessageBoxIcon {
    /// No icon.
    #[default]
    None,
    /// Information.
    Information,
    /// Warning.
    Warning,
    /// Error.
    Error,
    /// Question.
    Question,
}

/// A message box (`MessageBoxDialogViewModel`): the interface sets `chosen_button` when it closes.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageBoxDialogViewModel {
    /// The message.
    pub message: String,
    /// The title; `None` for the title of the program.
    pub title: Option<String>,
    /// The buttons.
    pub buttons: MessageBoxButtons,
    /// The default button.
    pub default_button: MessageBoxButton,
    /// The icon.
    pub icon: MessageBoxIcon,
    /// The button the user chose (`ChosenButton`).
    pub chosen_button: MessageBoxButton,
}

impl Default for MessageBoxDialogViewModel {
    /// The defaults of C#: OK button, default button OK, no icon, no button chosen.
    fn default() -> Self {
        MessageBoxDialogViewModel {
            message: String::new(),
            title: None,
            buttons: MessageBoxButtons::Ok,
            default_button: MessageBoxButton::Ok,
            icon: MessageBoxIcon::None,
            chosen_button: MessageBoxButton::None,
        }
    }
}

/// The choice of a moved control shared by other courses (`MoveControlChoice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoveControlChoice {
    /// Cancel (`Cancel`).
    #[default]
    Cancel,
    /// Move the control in every course (`Move`).
    Move,
    /// Make a new control for this course only (`Duplicate`).
    Duplicate,
}

/// `MoveControlChoiceDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MoveControlChoiceDialogViewModel {
    /// The code of the control (`Code`).
    pub code: String,
    /// The other courses that use it (`CourseList`).
    pub course_list: String,
    /// The choice (`Choice`).
    pub choice: MoveControlChoice,
}

/// The progress window of a long operation (`OperationInProgressDialogViewModel`), shown as an owned dialog.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OperationInProgressDialogViewModel {
    /// The text under the bar (`InformationLabel`).
    pub information_label: String,
    /// The fraction done; `None` when the duration is not known (`ProgressAmount`).
    pub progress_amount: Option<f64>,
}

impl OperationInProgressDialogViewModel {
    /// The bar does not show a fraction (`IsIndeterminate`).
    pub fn is_indeterminate(&self) -> bool {
        self.progress_amount.is_none()
    }
}

/// Choosing one file to open (`FileOpenSingleViewModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileOpenSingleViewModel {
    /// The filters, "name|pattern|name|pattern" (`FileFilters`).
    pub file_filters: String,
    /// The first filter selected, from 1 (`InitialFileFilterIndex`).
    pub initial_file_filter_index: i32,
    /// The chosen file (`SelectedFile`).
    pub selected_file: Option<String>,
}

/// Choosing a file to save (`FileSaveViewModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileSaveViewModel {
    /// The title; `None` for the default title (`Title`).
    pub title: Option<String>,
    /// The filters (`FileFilters`).
    pub file_filters: String,
    /// The filter selected, from 1; the interface sets the filter chosen (`FileFilterIndex`).
    pub file_filter_index: i32,
    /// The default extension, without the dot (`DefaultExtension`).
    pub default_extension: String,
    /// Ask before overwriting a file (`ShowOverwritePrompt`).
    pub show_overwrite_prompt: bool,
    /// The initial folder (`InitialDirectory`).
    pub initial_directory: Option<String>,
    /// The suggested file name (`SuggestedFileName`).
    pub suggested_file_name: Option<String>,
    /// The chosen file (`SelectedFile`).
    pub selected_file: Option<String>,
}

/// The warning of map objects that cannot be drawn (`NonPrintableObjectsDialogViewModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NonPrintableObjectsDialogViewModel {
    /// The name of the map file (`MapName`).
    pub map_name: String,
    /// The objects (`BadObjects`).
    pub bad_objects: Vec<String>,
    /// Show Cancel and Continue instead of OK (`ShowCancelButton`).
    pub show_cancel_button: bool,
}

/// The warning of missing fonts (`MissingFontsDialogViewModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MissingFontsDialogViewModel {
    /// The name of the map file (`MapName`).
    pub map_name: String,
    /// The fonts (`MissingFontList`).
    pub missing_font_list: Vec<String>,
    /// Do not warn again (`IgnoreMissingFonts`).
    pub ignore_missing_fonts: bool,
}

/// Other courses shown with the current one (`ViewAdditionalCoursesDialogViewModel`).
#[derive(Clone, Default)]
pub struct ViewAdditionalCoursesDialogViewModel {
    /// The controller, for the event (`EventDB`).
    pub controller: Option<SharedController>,
    /// The name of the current course (`CourseName`).
    pub course_name: String,
    /// The current course (`CurrentCourse`).
    pub current_course: Id<pp_core::event_db::Course>,
    /// The courses shown (`DisplayedCourses`).
    pub displayed_courses: Option<Vec<Id<pp_core::event_db::Course>>>,
}

/// `MapIssueChoiceDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapIssueChoiceDialogViewModel {
    /// The kind of map issue point (`MapIssueKind`).
    pub map_issue_kind: MapIssueKind,
}

/// The courses shown with a special object (`ChangeSpecialCoursesDialogViewModel`).
#[derive(Clone, Default)]
pub struct ChangeSpecialCoursesDialogViewModel {
    /// The controller, for the event (`EventDB`).
    pub controller: Option<SharedController>,
    /// `ShowAllControls`.
    pub show_all_controls: bool,
    /// `DisplayedCourses`.
    pub displayed_courses: Vec<CourseDesignator>,
}

/// `AutoNumberingDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoNumberingDialogViewModel {
    /// `FirstCode`.
    pub first_code: i32,
    /// `DisallowInvertibleCodes`.
    pub disallow_invertible_codes: bool,
    /// `RenumberExisting`.
    pub renumber_existing: bool,
}

/// `UnusedControlsDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnusedControlsDialogViewModel {
    /// The unused controls (`SetControlsToDelete`).
    pub unused_controls: Vec<(Id<ControlPoint>, String)>,
    /// The controls chosen (`ControlsToDelete`).
    pub controls_to_delete: Vec<Id<ControlPoint>>,
}

/// `MoveAllControlsDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MoveAllControlsDialogViewModel {
    /// `Action`.
    pub action: MoveAllControlsAction,
}

/// `OverwritingFilesDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OverwritingFilesDialogViewModel {
    /// `Filenames`.
    pub filenames: Vec<String>,
}

/// A report (`ReportDialogViewModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReportDialogViewModel {
    /// `ReportTitle`.
    pub report_title: String,
    /// `ReportBody`.
    pub report_body: String,
    /// `HelpPage`.
    pub help_page: String,
}

/// `CoursePartPropertiesDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoursePartPropertiesDialogViewModel {
    /// `PartOptions`.
    pub part_options: Option<PartOptions>,
    /// `ShowFinishCircleEnabled`.
    pub show_finish_circle_enabled: bool,
}
