//! The state of the application windows of Purple Pen without user interface (phase 5): the view models of
//! `PurplePenViewModels` (C#), read at each frame by the interface (egui, decision D5) and changed by its events.
//!
//! Batch 5.2c-1: the main window ([`main_window`], [`main_window_commands`]), the user interface that the
//! controller calls ([`user_interface`]), the description viewer and its popup ([`description_viewer`],
//! [`description_popup`]), the Distance/Climb view ([`distance_climb`]) and the course part banner
//! ([`course_part_banner`]); the data that the main window exchanges with its dialogs ([`dialogs`]), whose view
//! models are batches 5.2c-2 and 5.2c-3.
//!
//! Decision D13: the state is `Send + Sync`, without `Rc` or `RefCell`. The controller is shared behind a mutex
//! ([`SharedController`]). The main window does not hold its lock while it shows a dialog of its own; the
//! dialogs opened by the controller itself (through [`user_interface`]) run with the lock held, so the dialog
//! service of the interface must never lock the controller inside `show_dialog` or `close`.

pub mod course_part_banner;
pub mod description_popup;
pub mod description_viewer;
pub mod dialogs;
pub mod distance_climb;
pub mod main_window;
pub mod main_window_commands;
pub mod pdf_loading_ui;
pub mod ui_text;
pub mod updater;
pub mod user_interface;

use pp_core::controller::Controller;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The controller of the main window, shared with the dialogs that need it while they are open.
pub type SharedController = Arc<Mutex<Controller>>;

/// Locks the controller, also after a panic of another holder.
pub fn lock_controller(controller: &Mutex<Controller>) -> MutexGuard<'_, Controller> {
    controller.lock().unwrap_or_else(PoisonError::into_inner)
}

#[allow(dead_code)]
const fn assert_send_sync() {
    const fn check<T: Send + Sync>() {}
    check::<main_window::MainWindowViewModel>();
    check::<description_viewer::DescriptionViewerViewModel>();
    check::<distance_climb::DistanceClimbViewModel>();
    check::<course_part_banner::CoursePartBannerViewModel>();
    check::<description_popup::DescriptionPopupViewModel>();
    check::<dialogs::AddCourseDialogViewModel>();
    check::<dialogs::AllControlsPropertiesDialogViewModel>();
    check::<dialogs::NewEventWizardViewModel>();
    check::<dialogs::AddVariationDialogViewModel>();
    check::<dialogs::ChangeCourseOrderDialogViewModel>();
    check::<dialogs::CourseLoadDialogViewModel>();
    check::<dialogs::ChangeAllCodesDialogViewModel>();
    check::<dialogs::TeamVariationsDialogViewModel>();
    check::<dialogs::LegAssignmentsDialogViewModel>();
    check::<dialogs::SelectVariationsDialogViewModel>();
    check::<dialogs::SelectLocationsForMoveDialogViewModel>();
    check::<dialogs::CourseAppearanceDialogViewModel>();
    check::<dialogs::EventFileDialogViewModel>();
    check::<dialogs::InitialScreenViewModel>();
    check::<dialogs::MessageBoxDialogViewModel>();
    check::<dialogs::PrintPreviewDialogViewModel>();
    check::<dialogs::PageSetupDialogViewModel>();
    check::<dialogs::PdfConversionInProgressDialogViewModel>();
    check::<dialogs::ChangePrinterDialogViewModel>();
    check::<dialogs::PunchCardLayoutDialogViewModel>();
    check::<dialogs::AddTextLineDialogViewModel>();
    check::<dialogs::UpdateAvailableDialogViewModel>();
    check::<dialogs::SwitchLanguageDialogViewModel>();
    check::<dialogs::EnterSymbolTextDialogViewModel>();
    check::<dialogs::CreateOcadFilesDialogViewModel>();
    check::<dialogs::CreateImageFilesDialogViewModel>();
    check::<dialogs::CreateKmlFilesDialogViewModel>();
    check::<dialogs::CreateGpxDialogViewModel>();
    check::<dialogs::CreateRouteGadgetDialogViewModel>();
    check::<dialogs::CreatePdfCoursesDialogViewModel>();
    check::<dialogs::PrintCoursesDialogViewModel>();
    check::<dialogs::PrintDescriptionsDialogViewModel>();
    check::<dialogs::PrintPunchesDialogViewModel>();
    check::<dialogs::TextPropertiesDialogViewModel>();
    check::<dialogs::LinePropertiesDialogViewModel>();
    check::<dialogs::TerrainSettingsDialogViewModel>();
    check::<dialogs::TerrainViewDialogViewModel>();
    check::<dialogs::PunchPatternDialogViewModel>();
    check::<dialogs::CustomSymbolTextDialogViewModel>();
    check::<dialogs::SetPrintAreaDialogViewModel>();
}
const _: () = assert_send_sync();
