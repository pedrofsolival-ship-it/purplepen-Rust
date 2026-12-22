//! `MainWindowViewModel_Commands.cs` (phase 5, batch 5.2c-1): the commands of the menus and toolbar of the main
//! window and the state of their menu items.
//!
//! Each `[RelayCommand]` of C# is a method of [`MainWindowViewModel`]; each `CanExecute` condition is a field of
//! [`MenuState`], computed at idle time by [`MainWindowViewModel::update_menus_toolbar_buttons`] as
//! `UpdateMenusToolbarButtons` does. [`COMMANDS`] lists the 124 commands of the main window with their method,
//! condition and visibility (the contract of `rust/fase5-inventario.md`), and
//! [`MainWindowViewModel::execute_command`] runs one by its name, as the bindings of the views do.
//!
//! The asynchronous commands of C# are synchronous: a dialog returns when it is closed. The main window does
//! not hold the lock of the controller while it shows its own dialogs (see [`crate`]).

use crate::dialogs::{
    AboutDialogViewModel, AddCourseDialogViewModel, AddTextLineDialogViewModel, AddVariationDialogViewModel,
    AllControlsPropertiesDialogViewModel, AutoNumberingDialogViewModel, ChangeAllCodesDialogViewModel,
    ChangeCourseOrderDialogViewModel, ChangeSpecialCoursesDialogViewModel, CourseAppearanceDialogViewModel,
    CourseLoadDialogViewModel, CreateGpxDialogViewModel, CreateImageFilesDialogViewModel,
    CreateKmlFilesDialogViewModel, CreateLiveloxDialogViewModel, CreateOcadFilesDialogViewModel,
    CreatePdfCoursesDialogViewModel, CreateRouteGadgetDialogViewModel, CustomSymbolTextDialogViewModel,
    EventFileDialogViewModel, FileOpenSingleViewModel, FileSaveViewModel, LinePropertiesDialogViewModel,
    MapIssueChoiceDialogViewModel, MissingFontsDialogViewModel, MoveAllControlsDialogViewModel,
    NewEventWizardViewModel, NonPrintableObjectsDialogViewModel, OverwritingFilesDialogViewModel,
    PrintCoursesDialogViewModel, PrintDescriptionsDialogViewModel, PrintPunchesDialogViewModel,
    PunchPatternDialogViewModel, ReportDialogViewModel, SelectLocationsForMoveDialogViewModel,
    SetPrintAreaDialogViewModel, SwitchLanguageDialogViewModel, TeamVariationsDialogViewModel,
    TextPropertiesDialogViewModel, UnusedControlsDialogViewModel, ViewAdditionalCoursesDialogViewModel,
};
use crate::main_window::MainWindowViewModel;
use crate::ui_text;
use crate::user_interface::{
    error_message, info_message, show_dialog, warning_message, yes_no_cancel_question, yes_no_question,
};
use crate::{SharedController, lock_controller};

/// Runs a function with the event database of the controller (the `EventDB` that the dialogs of printing and
/// export read through their `settings` methods). The lock is released when it returns.
fn with_event_db<R>(shared: &SharedController, f: impl FnOnce(&pp_core::event_db::EventDB) -> R) -> R {
    f(lock_controller(shared).event_db())
}
use pp_core::change_event::MapExchangeType;
use pp_core::controller::commands::{CourseProperties, LineProperties, TextProperties};
use pp_core::controller::route_choices::RouteShowMode;
use pp_core::controller::{CommandStatus, Controller, ControllerError, ControllerResult, PrintAreaKind, YesNoCancel};
use pp_core::core_map_util::MapFileValidator;
use pp_core::course_pdf::CoursePdfSettings;
use pp_core::event_db::{ControlPointKind, FlaggingKind, LineKind, MapType, PurpleColorBlend, SpecialKind};
use pp_core::map_display::ColorModel;
use pp_core::map_quality::{self, MapQualityLevel};
use pp_core::map_util::find_purple;
use pp_core::ocad_creation::OcadCreationSettings;
use pp_core::printing_abstractions::{PrintingMarginSize, PrintingPaperSizeWithMargins, printing_standards};
use pp_core::reports::Reports;
use pp_core::services::{DialogService, THEME_DARK, THEME_FOLLOW_SYSTEM, THEME_LIGHT};
use pp_core::special_color::SpecialColor;
use pp_core::user_settings::UserSettings;
use pp_graphics::cmyk_color::CmykColor;
use pp_map::ocad::io::{MapFileFormat, MapFileFormatKind};
use std::any::Any;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The state of the menu items and toolbar buttons (the observable properties of `MainWindowViewModel_Commands`).
#[derive(Debug, Clone, PartialEq)]
pub struct MenuState {
    /// `CanCancelMode`.
    pub can_cancel_mode: bool,
    /// `CanClearSelection`.
    pub can_clear_selection: bool,
    /// `CanUndo`.
    pub can_undo: bool,
    /// `CanRedo`.
    pub can_redo: bool,
    /// `CanDeleteSelection`.
    pub can_delete_selection: bool,
    /// The selected item can be copied (not in the C#).
    pub can_copy: bool,
    /// An item has been copied (not in the C#).
    pub can_paste: bool,
    /// The active course has items to select together (not in the C#).
    pub can_select_all_items: bool,
    /// Several items are selected together (not in the C#).
    pub can_align_items: bool,
    /// Three items or more are selected together (not in the C#).
    pub can_distribute_items: bool,
    /// `CanDeleteFork`.
    pub can_delete_fork: bool,
    /// `CanDeleteCourse`.
    pub can_delete_course: bool,
    /// `CanDuplicateCourse`.
    pub can_duplicate_course: bool,
    /// `CanAddBend`.
    pub can_add_bend: bool,
    /// `CanRemoveBend`.
    pub can_remove_bend: bool,
    /// A route choice line can be drawn on the selected leg.
    pub can_add_route_choice: bool,
    /// A route choice line is selected (it can be deleted or marked as the best route).
    pub can_change_selected_route: bool,
    /// The route choice lines are shown over the course.
    pub show_route_choices_checked: bool,
    /// What is shown of the route choice lines: all, the selected leg, or the selected leg and its neighbors.
    pub route_show_mode: u8,
    /// The route choice lines are being selected and edited.
    pub select_route_choice_checked: bool,
    /// A route choice line is being drawn on a leg.
    pub add_route_choice_checked: bool,
    /// The selected route choice line is marked as the best route of its leg.
    pub best_route_choice_checked: bool,
    /// The active course can be measured along the route choices.
    pub can_change_route_choice_length: bool,
    /// The active course is measured along the best route choices.
    pub route_choice_length_checked: bool,
    /// `CanAddGap`.
    pub can_add_gap: bool,
    /// `CanRemoveGap`.
    pub can_remove_gap: bool,
    /// `CanRotate`.
    pub can_rotate: bool,
    /// `CanStretch`.
    pub can_stretch: bool,
    /// `CanChangeText`.
    pub can_change_text: bool,
    /// `CanChangeLineAppearance`.
    pub can_change_line_appearance: bool,
    /// `CanAddTextLine`.
    pub can_add_text_line: bool,
    /// `CanAddMapFlip`.
    pub can_add_map_flip: bool,
    /// `CanAddMapExchangeSeparate`.
    pub can_add_map_exchange_separate: bool,
    /// `CanAddMapExchangeControl`.
    pub can_add_map_exchange_control: bool,
    /// `CanAddMapExchangeAny`.
    pub can_add_map_exchange_any: bool,
    /// `CanShowCourseVariationReport`.
    pub can_show_course_variation_report: bool,
    /// `CanShowOtherCourses`.
    pub can_show_other_courses: bool,
    /// `CanClearOtherCourses`.
    pub can_clear_other_courses: bool,
    /// `CanChangeDisplayedCourses`.
    pub can_change_displayed_courses: bool,
    /// `IsVisibleClearOtherCourses`.
    pub is_visible_clear_other_courses: bool,
    /// `IsVisibleTranslatedWebSite`.
    pub is_visible_translated_web_site: bool,
    /// `IsVisibleSetPrintAreaThisPart`.
    pub is_visible_set_print_area_this_part: bool,
    /// `SettingPrintArea` (the print area commands are enabled when it is false).
    pub setting_print_area: bool,
    /// `DescriptionStd2004Checked`.
    pub description_std_2004_checked: bool,
    /// `DescriptionStd2018Checked`.
    pub description_std_2018_checked: bool,
    /// `MapStd2000Checked`.
    pub map_std_2000_checked: bool,
    /// `MapStd2017Checked`.
    pub map_std_2017_checked: bool,
    /// `MapStdSpr2019Checked`.
    pub map_std_spr_2019_checked: bool,
    /// `IsVisibleDangerousArea`.
    pub is_visible_dangerous_area: bool,
    /// `AddOutOfBoundsUsesDangerousIcon`.
    pub add_out_of_bounds_uses_dangerous_icon: bool,
    /// `CanSetLegFlagging`.
    pub can_set_leg_flagging: bool,
    /// `NoFlaggingChecked`.
    pub no_flagging_checked: bool,
    /// `EntireFlaggingChecked`.
    pub entire_flagging_checked: bool,
    /// `BeginFlaggingChecked`.
    pub begin_flagging_checked: bool,
    /// `EndFlaggingChecked`.
    pub end_flagging_checked: bool,
    /// `Zoom50Checked` to `Zoom1000Checked`, for 0.5, 1, 1.5, 2, 3, 5 and 10.
    pub zoom_checked: [bool; 7],
    /// `IntensityVeryLowChecked` to `IntensityFullChecked`, for 0.4, 0.55, 0.7, 0.85 and 1.
    pub intensity_checked: [bool; 5],
    /// `ThemeLightChecked`.
    pub theme_light_checked: bool,
    /// `ThemeDarkChecked`.
    pub theme_dark_checked: bool,
    /// `ThemeSystemChecked`.
    pub theme_system_checked: bool,
    /// `ShowToolTips`.
    pub show_tool_tips: bool,
    /// `SendStatisticsChecked`.
    pub send_statistics_checked: bool,
    /// `ShowPrintArea`.
    pub show_print_area: bool,
    /// `MapRenderScale`.
    pub map_render_scale: f64,
    /// `QualityMinimumChecked`.
    pub quality_minimum_checked: bool,
    /// `QualityLowChecked`.
    pub quality_low_checked: bool,
    /// `QualityMediumChecked`.
    pub quality_medium_checked: bool,
    /// `QualityHighChecked`.
    pub quality_high_checked: bool,
    /// `QualityUltraChecked`.
    pub quality_ultra_checked: bool,
    /// `ViewAllControlsChecked`.
    pub view_all_controls_checked: bool,
    /// `ShowHiddenHelpMenus`.
    pub show_hidden_help_menus: bool,
}

/// The zoom values of the zoom menu.
pub const ZOOM_VALUES: [f32; 7] = [0.5, 1.0, 1.5, 2.0, 3.0, 5.0, 10.0];
/// The intensity values of the map intensity menu.
pub const INTENSITY_VALUES: [f32; 5] = [0.4, 0.55, 0.7, 0.85, 1.0];

impl MenuState {
    /// The state before the first update: the initial values of the C# fields.
    pub fn new() -> MenuState {
        let settings = UserSettings::current();
        MenuState {
            can_cancel_mode: false,
            can_clear_selection: false,
            can_undo: false,
            can_redo: false,
            can_delete_selection: false,
            can_copy: false,
            can_paste: false,
            can_select_all_items: false,
            can_align_items: false,
            can_distribute_items: false,
            can_delete_fork: false,
            can_delete_course: false,
            can_duplicate_course: false,
            can_add_bend: false,
            can_remove_bend: false,
            can_add_route_choice: false,
            can_change_selected_route: false,
            show_route_choices_checked: false,
            route_show_mode: 0,
            select_route_choice_checked: false,
            add_route_choice_checked: false,
            best_route_choice_checked: false,
            can_change_route_choice_length: false,
            route_choice_length_checked: false,
            can_add_gap: false,
            can_remove_gap: false,
            can_rotate: false,
            can_stretch: false,
            can_change_text: false,
            can_change_line_appearance: false,
            can_add_text_line: false,
            can_add_map_flip: false,
            can_add_map_exchange_separate: false,
            can_add_map_exchange_control: false,
            can_add_map_exchange_any: false,
            can_show_course_variation_report: false,
            can_show_other_courses: false,
            can_clear_other_courses: false,
            can_change_displayed_courses: false,
            is_visible_clear_other_courses: false,
            is_visible_translated_web_site: false,
            is_visible_set_print_area_this_part: true,
            setting_print_area: false,
            description_std_2004_checked: false,
            description_std_2018_checked: false,
            map_std_2000_checked: false,
            map_std_2017_checked: false,
            map_std_spr_2019_checked: false,
            is_visible_dangerous_area: false,
            add_out_of_bounds_uses_dangerous_icon: false,
            can_set_leg_flagging: false,
            no_flagging_checked: false,
            entire_flagging_checked: false,
            begin_flagging_checked: false,
            end_flagging_checked: false,
            zoom_checked: [false; 7],
            intensity_checked: [false; 5],
            theme_light_checked: false,
            theme_dark_checked: false,
            theme_system_checked: false,
            show_tool_tips: settings.show_popup_info,
            send_statistics_checked: settings.send_statistics,
            show_print_area: settings.show_print_area,
            map_render_scale: map_quality::render_scale(map_quality::from_settings(&settings)),
            quality_minimum_checked: false,
            quality_low_checked: false,
            quality_medium_checked: false,
            quality_high_checked: true,
            quality_ultra_checked: false,
            view_all_controls_checked: false,
            show_hidden_help_menus: false,
        }
    }

    /// The print area commands are enabled (`CanSetPrintArea`).
    pub fn can_set_print_area(&self) -> bool {
        !self.setting_print_area
    }
}

impl Default for MenuState {
    fn default() -> Self {
        MenuState::new()
    }
}

/// A condition of a command: enabled (`CanExecute`) or visible (`IsVisible`).
pub type CommandCondition = fn(&MainWindowViewModel) -> bool;

/// A command of the main window (one line of the command list of `rust/fase5-inventario.md`).
#[derive(Clone, Copy)]
pub struct CommandInfo {
    /// The name of the command in C# (`AddBendCommand`).
    pub name: &'static str,
    /// The method of [`MainWindowViewModel`] that runs it.
    pub method: &'static str,
    /// The name of the C# condition of `CanExecute`, if any.
    pub can_execute_name: Option<&'static str>,
    /// The condition of `CanExecute`, if any.
    pub can_execute: Option<CommandCondition>,
    /// The name of the C# visibility condition, if any.
    pub visible_name: Option<&'static str>,
    /// The visibility condition, if any.
    pub visible: Option<CommandCondition>,
    /// The command takes a parameter (`CommandParameter`).
    pub has_parameter: bool,
}

macro_rules! cmd {
    ($name:literal, $method:literal) => {
        CommandInfo {
            name: $name,
            method: $method,
            can_execute_name: None,
            can_execute: None,
            visible_name: None,
            visible: None,
            has_parameter: false,
        }
    };
    ($name:literal, $method:literal, param) => {
        CommandInfo {
            name: $name,
            method: $method,
            can_execute_name: None,
            can_execute: None,
            visible_name: None,
            visible: None,
            has_parameter: true,
        }
    };
    ($name:literal, $method:literal, param, can $cn:literal => $c:expr) => {
        CommandInfo {
            name: $name,
            method: $method,
            can_execute_name: Some($cn),
            can_execute: Some($c),
            visible_name: None,
            visible: None,
            has_parameter: true,
        }
    };
    ($name:literal, $method:literal, can $cn:literal => $c:expr) => {
        CommandInfo {
            name: $name,
            method: $method,
            can_execute_name: Some($cn),
            can_execute: Some($c),
            visible_name: None,
            visible: None,
            has_parameter: false,
        }
    };
    ($name:literal, $method:literal, visible $vn:literal => $v:expr) => {
        CommandInfo {
            name: $name,
            method: $method,
            can_execute_name: None,
            can_execute: None,
            visible_name: Some($vn),
            visible: Some($v),
            has_parameter: false,
        }
    };
    ($name:literal, $method:literal, can $cn:literal => $c:expr, visible $vn:literal => $v:expr) => {
        CommandInfo {
            name: $name,
            method: $method,
            can_execute_name: Some($cn),
            can_execute: Some($c),
            visible_name: Some($vn),
            visible: Some($v),
            has_parameter: false,
        }
    };
}

/// The 124 commands of the main window, in the order of the inventory (with `CheckForUpdatesCommand` and the six route
/// choice commands, new in Rust).
pub const COMMANDS: &[CommandInfo] = &[
    cmd!("AddBendCommand", "add_bend", can "CanAddBend" => |vm| vm.menu.can_add_bend),
    cmd!("AddBoundaryCommand", "add_boundary"),
    cmd!("AddConstructionCommand", "add_construction"),
    cmd!("AddControlCommand", "add_control"),
    cmd!("AddDangerousCommand", "add_dangerous", visible "IsVisibleDangerousArea" => |vm| vm.menu.is_visible_dangerous_area),
    // Not ported (compiled out in the C# of the new interface): hidden, as the item would do nothing.
    cmd!("AddDescriptionLanguageCommand", "add_description_language", visible "NotAvailable" => |_| false),
    cmd!("AddDescriptionsCommand", "add_descriptions"),
    cmd!("AddEllipseCommand", "add_ellipse"),
    cmd!("AddFinishCommand", "add_finish"),
    cmd!("AddFirstAidCommand", "add_first_aid"),
    cmd!("AddForbiddenCommand", "add_forbidden"),
    cmd!("AddGapCommand", "add_gap", can "CanAddGap" => |vm| vm.menu.can_add_gap),
    cmd!("AddImageCommand", "add_image"),
    cmd!("AddLineCommand", "add_line"),
    cmd!("AddMandatoryCrossingCommand", "add_mandatory_crossing"),
    cmd!("AddMapExchangeControlCommand", "add_map_exchange_control", can "CanAddMapExchangeControl" => |vm| vm.menu.can_add_map_exchange_control),
    cmd!("AddMapExchangeSeparateCommand", "add_map_exchange_separate", can "CanAddMapExchangeSeparate" => |vm| vm.menu.can_add_map_exchange_separate),
    cmd!("AddMapFlipControlCommand", "add_map_flip_control", can "CanAddMapFlip" => |vm| vm.menu.can_add_map_flip),
    cmd!("AddMapIssueCommand", "add_map_issue"),
    cmd!("AddOptCrossingCommand", "add_opt_crossing"),
    cmd!("AddOutOfBoundsCommand", "add_out_of_bounds"),
    cmd!("AddRectangleCommand", "add_rectangle"),
    cmd!("AddRegMarkCommand", "add_reg_mark"),
    cmd!("AddStartCommand", "add_start"),
    cmd!("AddTextCommand", "add_text"),
    cmd!("AddTextLineCommand", "add_text_line", can "CanAddTextLine" => |vm| vm.menu.can_add_text_line),
    cmd!("AddTranslatedTextsCommand", "add_translated_texts"),
    cmd!("AddVariationCommand", "add_variation"),
    cmd!("AddWaterCommand", "add_water"),
    cmd!("AddWhiteOutCommand", "add_white_out"),
    cmd!("AutoNumberingCommand", "auto_numbering"),
    cmd!("CancelCommand", "cancel", visible "CanCancelMode" => |vm| vm.menu.can_cancel_mode),
    cmd!("ChangeCodesCommand", "change_codes"),
    cmd!("ChangeDisplayedCoursesCommand", "change_displayed_courses", can "CanChangeDisplayedCourses" => |vm| vm.menu.can_change_displayed_courses),
    cmd!("ChangeLineAppearanceCommand", "change_line_appearance", can "CanChangeLineAppearance" => |vm| vm.menu.can_change_line_appearance),
    cmd!("ChangeMapFileCommand", "change_map_file"),
    cmd!("ChangeTextCommand", "change_text", can "CanChangeText" => |vm| vm.menu.can_change_text),
    cmd!("ClearOtherCoursesCommand", "clear_other_courses", can "CanClearOtherCourses" => |vm| vm.menu.can_clear_other_courses, visible "IsVisibleClearOtherCourses" => |vm| vm.menu.is_visible_clear_other_courses),
    cmd!("ClearSelectionCommand", "clear_selection", visible "CanClearSelection" => |vm| vm.menu.can_clear_selection),
    cmd!("CreateCoursePdfCommand", "create_course_pdf"),
    cmd!("CreateDescriptionPdfCommand", "create_description_pdf"),
    cmd!("CreateGpxCommand", "create_gpx"),
    cmd!("CreateImageFilesCommand", "create_image_files"),
    cmd!("CreateKmlFilesCommand", "create_kml_files"),
    cmd!("CreateOcadFilesCommand", "create_ocad_files"),
    cmd!("CreatePunchcardPdfCommand", "create_punchcard_pdf"),
    cmd!("CreateLiveloxFilesCommand", "create_livelox_files"),
    cmd!("CreateRouteGadgetFilesCommand", "create_route_gadget_files"),
    cmd!("CreateXmlCommand", "create_xml"),
    cmd!("CustomizeCourseAppearanceCommand", "customize_course_appearance"),
    cmd!("CustomizeDescriptionsCommand", "customize_descriptions"),
    cmd!("DeleteCourseCommand", "delete_course", can "CanDeleteCourse" => |vm| vm.menu.can_delete_course),
    cmd!("DeleteForkCommand", "delete_fork", can "CanDeleteFork" => |vm| vm.menu.can_delete_fork),
    cmd!("DeleteSelectionCommand", "delete_selection", can "CanDeleteSelection" => |vm| vm.menu.can_delete_selection),
    cmd!("CopyCommand", "copy_selection", can "CanCopy" => |vm| vm.menu.can_copy),
    cmd!("PasteCommand", "paste", can "CanPaste" => |vm| vm.menu.can_paste),
    cmd!("DuplicateCommand", "duplicate_selection", can "CanCopy" => |vm| vm.menu.can_copy),
    cmd!("SelectAllItemsCommand", "select_all_items", can "CanSelectAllItems" => |vm| vm.menu.can_select_all_items),
    cmd!("AlignItemsCommand", "align_items", param, can "CanAlignItems" => |vm| vm.menu.can_align_items),
    cmd!("DistributeItemsCommand", "distribute_items", param, can "CanDistributeItems" => |vm| vm.menu.can_distribute_items),
    cmd!("CheckForUpdatesCommand", "check_for_updates"),
    cmd!("DuplicateCourseCommand", "duplicate_course", can "CanDuplicateCourse" => |vm| vm.menu.can_duplicate_course),
    cmd!("EscapeKeyCommand", "escape_key"),
    cmd!("ExitCommand", "exit", visible "IsNotMacOS" => |vm| vm.is_not_mac_os()),
    cmd!("FileOpenPurplePenFileCommand", "file_open_purple_pen_file"),
    cmd!("HelpContentsCommand", "help_contents"),
    cmd!("HelpTranslatedCommand", "help_translated", visible "IsVisibleTranslatedWebSite" => |vm| vm.menu.is_visible_translated_web_site),
    // Not ported either, see `AddDescriptionLanguageCommand`.
    cmd!("MergeSymbolsCommand", "merge_symbols", visible "NotAvailable" => |_| false),
    cmd!("MoveAllControlsCommand", "move_all_controls"),
    cmd!("NewEventCommand", "new_event"),
    cmd!("OpenDonateWebSiteCommand", "open_donate_web_site"),
    cmd!("OpenMainWebSiteCommand", "open_main_web_site"),
    cmd!("OpenSupportWebSiteCommand", "open_support_web_site"),
    cmd!("PrintCoursesCommand", "print_courses"),
    cmd!("PrintDescriptionsCommand", "print_descriptions"),
    cmd!("PrintPunchCardsCommand", "print_punch_cards"),
    cmd!("PunchPatternsCommand", "punch_patterns"),
    cmd!("RedoCommand", "redo", can "CanRedo" => |vm| vm.menu.can_redo),
    cmd!("RemoveBendCommand", "remove_bend", can "CanRemoveBend" => |vm| vm.menu.can_remove_bend),
    cmd!("AddRouteChoiceCommand", "add_route_choice", can "CanAddRouteChoice" => |vm| vm.menu.can_add_route_choice),
    cmd!("FinishRouteChoiceCommand", "finish_route_choice", can "IsDrawingRouteChoice" => |vm| vm.menu.add_route_choice_checked),
    cmd!("RemoveRouteChoiceVertexCommand", "remove_route_choice_vertex", can "IsDrawingRouteChoice" => |vm| vm.menu.add_route_choice_checked),
    cmd!("SelectRouteChoiceCommand", "select_route_choice"),
    cmd!("DeleteRouteChoiceCommand", "delete_route_choice", can "CanChangeSelectedRoute" => |vm| vm.menu.can_change_selected_route),
    cmd!("SetBestRouteChoiceCommand", "set_best_route_choice", can "CanChangeSelectedRoute" => |vm| vm.menu.can_change_selected_route),
    cmd!("ToggleShowRouteChoicesCommand", "toggle_show_route_choices"),
    cmd!("ShowAllRouteChoicesCommand", "show_all_route_choices"),
    cmd!("ShowSelectedRouteChoicesCommand", "show_selected_route_choices"),
    cmd!("ToggleRouteChoiceLengthCommand", "toggle_route_choice_length", can "CanChangeRouteChoiceLength" => |vm| vm.menu.can_change_route_choice_length),
    cmd!("RemoveGapCommand", "remove_gap", can "CanRemoveGap" => |vm| vm.menu.can_remove_gap),
    cmd!("RemoveUnusedControlsCommand", "remove_unused_controls"),
    cmd!("RotateCommand", "rotate", can "CanRotate" => |vm| vm.menu.can_rotate),
    cmd!("SaveAsCommand", "save_as"),
    cmd!("SaveCommand", "save"),
    cmd!("SetBeginFlaggingCommand", "set_begin_flagging"),
    cmd!("SetDescriptionStd2004Command", "set_description_std_2004"),
    cmd!("SetDescriptionStd2018Command", "set_description_std_2018"),
    cmd!("SetEndFlaggingCommand", "set_end_flagging"),
    cmd!("SetEntireFlaggingCommand", "set_entire_flagging"),
    cmd!("SetMapIntensityCommand", "set_map_intensity", param),
    cmd!("SetMapQualityCommand", "set_map_quality", param),
    cmd!("SetMapStd2000Command", "set_map_std_2000"),
    cmd!("SetMapStd2017Command", "set_map_std_2017"),
    cmd!("SetMapStdSpr2019Command", "set_map_std_spr_2019"),
    cmd!("SetNoFlaggingCommand", "set_no_flagging"),
    cmd!("SetPrintAreaAllCoursesCommand", "set_print_area_all_courses", can "CanSetPrintArea" => |vm| vm.menu.can_set_print_area()),
    cmd!("SetPrintAreaThisCourseCommand", "set_print_area_this_course", can "CanSetPrintArea" => |vm| vm.menu.can_set_print_area()),
    cmd!("SetPrintAreaThisPartCommand", "set_print_area_this_part", can "CanSetPrintArea" => |vm| vm.menu.can_set_print_area(), visible "IsVisibleSetPrintAreaThisPart" => |vm| vm.menu.is_visible_set_print_area_this_part),
    cmd!("SetThemeModeCommand", "set_theme_mode", param),
    cmd!("SetZoomCommand", "set_zoom", param),
    cmd!("ShowAboutDialogCommand", "show_about_dialog", visible "IsNotMacOS" => |vm| vm.is_not_mac_os()),
    cmd!("ShowAddCourseDialogCommand", "show_add_course_dialog"),
    cmd!("ShowControlAndLegLoadCommand", "show_control_and_leg_load", param),
    cmd!("ShowControlCrossrefCommand", "show_control_crossref", param),
    cmd!("ShowCourseLoadCommand", "show_course_load"),
    cmd!("ShowCourseOrderCommand", "show_course_order"),
    cmd!("ShowCoursePropertiesCommand", "show_course_properties"),
    cmd!("ShowCourseSummaryCommand", "show_course_summary", param),
    cmd!("ShowCourseVariationReportCommand", "show_course_variation_report", can "CanShowCourseVariationReport" => |vm| vm.menu.can_show_course_variation_report),
    cmd!("ShowEventAuditCommand", "show_event_audit", param),
    cmd!("ShowLegLengthsCommand", "show_leg_lengths", param),
    cmd!("ShowMissingTranslationsCommand", "show_missing_translations"),
    cmd!("ShowOtherCoursesCommand", "show_other_courses", can "CanShowOtherCourses" => |vm| vm.menu.can_show_other_courses),
    cmd!("ShowSwitchLanguageDialogCommand", "show_switch_language_dialog", visible "IsNotMacOS" => |vm| vm.is_not_mac_os()),
    cmd!("StretchCommand", "stretch", can "CanStretch" => |vm| vm.menu.can_stretch),
    cmd!("ToggleAllControlsCommand", "toggle_all_controls"),
    cmd!("ToggleSendStatisticsCommand", "toggle_send_statistics"),
    cmd!("ToggleShowPopupsCommand", "toggle_show_popups"),
    cmd!("ToggleShowPrintAreaCommand", "toggle_show_print_area"),
    cmd!("TriggerCrashCommand", "trigger_crash"),
    cmd!("UndoCommand", "undo", can "CanUndo" => |vm| vm.menu.can_undo),
    cmd!("ViewEntireCourseCommand", "view_entire_course"),
    cmd!("ViewEntireMapCommand", "view_entire_map"),
];

/// The command of a name (`AddBendCommand`), if the main window has it.
pub fn command_info(name: &str) -> Option<&'static CommandInfo> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// Removes the access key markers of a menu caption: "_Leg Lengths" gives "Leg Lengths" (`RemoveAccessKeyMarker`).
pub fn remove_access_key_marker(caption: Option<&str>) -> String {
    let mut result = String::new();
    let mut chars = caption.unwrap_or("").chars();
    while let Some(c) = chars.next() {
        if c == '_' {
            match chars.next() {
                Some(next) => result.push(next),
                None => result.push('_'),
            }
        } else {
            result.push(c);
        }
    }
    result
}

/// The directory of a file name, as `Path.GetDirectoryName` (`None` without one).
fn directory_name(file_name: Option<&str>) -> Option<String> {
    let file_name = file_name?;
    Path::new(file_name).parent().map(|p| p.to_string_lossy().into_owned()).filter(|s| !s.is_empty())
}

/// The file name of a path, as `Path.GetFileName`.
fn file_name_of(file_name: Option<&str>) -> Option<String> {
    Path::new(file_name?).file_name().map(|s| s.to_string_lossy().into_owned())
}

/// The file name of a path without its extension, as `Path.GetFileNameWithoutExtension`.
fn file_stem_of(file_name: Option<&str>) -> String {
    file_name.and_then(|f| Path::new(f).file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn status_enabled(status: ControllerResult<CommandStatus>) -> ControllerResult<bool> {
    Ok(status? == CommandStatus::Enabled)
}

fn purple_cmyk(purple: &find_purple::PurpleColor) -> CmykColor {
    CmykColor::from_cmyk(purple.cyan, purple.magenta, purple.yellow, purple.black)
}

impl MainWindowViewModel {
    pub(crate) fn dialogs(&self) -> Option<Arc<dyn DialogService>> {
        self.services.dialog_service.clone()
    }

    fn show(&self, view_model: &mut dyn Any) -> bool {
        show_dialog(self.dialogs().as_ref(), view_model)
    }

    fn shared(&self) -> Option<SharedController> {
        self.controller.clone()
    }

    /// Runs a closure with the locked controller; nothing without a controller.
    fn ctl<R>(&self, f: impl FnOnce(&mut Controller) -> ControllerResult<R>) -> ControllerResult<Option<R>> {
        match &self.controller {
            Some(shared) => f(&mut lock_controller(shared)).map(Some),
            None => Ok(None),
        }
    }

    /// Runs a command of the main window by its name and, for the commands that take one, its parameter (the
    /// `Command` bindings of the views). Returns false when the command is unknown or disabled.
    pub fn execute_command(&mut self, name: &str, parameter: Option<&str>) -> ControllerResult<bool> {
        let Some(info) = command_info(name) else {
            return Ok(false);
        };
        if let Some(can_execute) = info.can_execute
            && !can_execute(self)
        {
            return Ok(false);
        }
        let number = || parameter.and_then(|p| p.parse::<f64>().ok());
        match info.method {
            "add_bend" => self.add_bend()?,
            "add_boundary" => self.add_boundary()?,
            "add_construction" => self.add_construction()?,
            "add_control" => self.add_control()?,
            "add_dangerous" => self.add_dangerous()?,
            "add_description_language" => self.add_description_language(),
            "add_descriptions" => self.add_descriptions()?,
            "add_ellipse" => self.add_ellipse()?,
            "add_finish" => self.add_finish()?,
            "add_first_aid" => self.add_first_aid()?,
            "add_forbidden" => self.add_forbidden()?,
            "add_gap" => self.add_gap()?,
            "add_image" => self.add_image()?,
            "add_line" => self.add_line()?,
            "add_mandatory_crossing" => self.add_mandatory_crossing()?,
            "add_map_exchange_control" => self.add_map_exchange_control()?,
            "add_map_exchange_separate" => self.add_map_exchange_separate()?,
            "add_map_flip_control" => self.add_map_flip_control()?,
            "add_map_issue" => self.add_map_issue()?,
            "add_opt_crossing" => self.add_opt_crossing()?,
            "add_out_of_bounds" => self.add_out_of_bounds()?,
            "add_rectangle" => self.add_rectangle()?,
            "add_reg_mark" => self.add_reg_mark()?,
            "add_start" => self.add_start()?,
            "add_text" => self.add_text()?,
            "add_text_line" => self.add_text_line()?,
            "add_translated_texts" => self.add_translated_texts()?,
            "add_variation" => self.add_variation()?,
            "add_water" => self.add_water()?,
            "add_white_out" => self.add_white_out()?,
            "auto_numbering" => self.auto_numbering()?,
            "cancel" => self.cancel(),
            "change_codes" => self.change_codes()?,
            "change_displayed_courses" => self.change_displayed_courses()?,
            "change_line_appearance" => self.change_line_appearance()?,
            "change_map_file" => self.change_map_file()?,
            "change_text" => self.change_text()?,
            "clear_other_courses" => self.clear_other_courses()?,
            "clear_selection" => self.clear_selection(),
            "create_course_pdf" => self.create_course_pdf()?,
            "create_description_pdf" => self.create_description_pdf(),
            "create_gpx" => self.create_gpx(),
            "create_image_files" => self.create_image_files()?,
            "create_kml_files" => self.create_kml_files()?,
            "create_ocad_files" => self.create_ocad_files()?,
            "create_punchcard_pdf" => self.create_punchcard_pdf()?,
            "create_livelox_files" => self.create_livelox_files()?,
            "create_route_gadget_files" => self.create_route_gadget_files(),
            "create_xml" => self.create_xml()?,
            "customize_course_appearance" => self.customize_course_appearance()?,
            "customize_descriptions" => self.customize_descriptions()?,
            "delete_course" => self.delete_course()?,
            "delete_fork" => self.delete_fork()?,
            "delete_selection" => self.delete_selection()?,
            "copy_selection" => self.copy_selection()?,
            "paste" => self.paste()?,
            "duplicate_selection" => self.duplicate_selection()?,
            "select_all_items" => self.select_all_items()?,
            "align_items" => self.align_items(parameter)?,
            "distribute_items" => self.distribute_items(parameter)?,
            "duplicate_course" => self.duplicate_course()?,
            "escape_key" => self.escape_key(),
            "exit" => self.exit(),
            "file_open_purple_pen_file" => self.file_open_purple_pen_file(),
            "help_contents" => self.help_contents(),
            "help_translated" => self.help_translated(),
            "merge_symbols" => self.merge_symbols(),
            "move_all_controls" => self.move_all_controls()?,
            "new_event" => self.new_event(),
            "open_donate_web_site" => self.open_donate_web_site(),
            "check_for_updates" => self.check_for_updates(),
            "open_main_web_site" => self.open_main_web_site(),
            "open_support_web_site" => self.open_support_web_site(),
            "print_courses" => self.print_courses()?,
            "print_descriptions" => self.print_descriptions(),
            "print_punch_cards" => self.print_punch_cards()?,
            "punch_patterns" => self.punch_patterns()?,
            "redo" => self.redo()?,
            "remove_bend" => self.remove_bend()?,
            "add_route_choice" => self.add_route_choice()?,
            "select_route_choice" => self.select_route_choice()?,
            "finish_route_choice" => self.finish_route_choice()?,
            "remove_route_choice_vertex" => self.remove_route_choice_vertex()?,
            "delete_route_choice" => self.delete_route_choice()?,
            "set_best_route_choice" => self.set_best_route_choice()?,
            "toggle_show_route_choices" => self.toggle_show_route_choices()?,
            "show_all_route_choices" => self.set_route_show_mode(RouteShowMode::All)?,
            "show_selected_route_choices" => self.set_route_show_mode(RouteShowMode::Selected)?,
            "toggle_route_choice_length" => self.toggle_route_choice_length()?,
            "remove_gap" => self.remove_gap()?,
            "remove_unused_controls" => self.remove_unused_controls()?,
            "rotate" => self.rotate()?,
            "save_as" => self.save_as(),
            "save" => self.save(),
            "set_begin_flagging" => self.set_begin_flagging()?,
            "set_description_std_2004" => self.set_description_std_2004()?,
            "set_description_std_2018" => self.set_description_std_2018()?,
            "set_end_flagging" => self.set_end_flagging()?,
            "set_entire_flagging" => self.set_entire_flagging()?,
            "set_map_intensity" => self.set_map_intensity(number().unwrap_or(1.0)),
            "set_map_quality" => self.set_map_quality(parameter.unwrap_or("")),
            "set_map_std_2000" => self.set_map_std_2000()?,
            "set_map_std_2017" => self.set_map_std_2017()?,
            "set_map_std_spr_2019" => self.set_map_std_spr_2019()?,
            "set_no_flagging" => self.set_no_flagging()?,
            "set_print_area_all_courses" => self.set_print_area_all_courses()?,
            "set_print_area_this_course" => self.set_print_area_this_course()?,
            "set_print_area_this_part" => self.set_print_area_this_part()?,
            "set_theme_mode" => self.set_theme_mode(parameter.unwrap_or("")),
            "set_zoom" => self.set_zoom(number().unwrap_or(1.0)),
            "show_about_dialog" => self.show_about_dialog(),
            "show_add_course_dialog" => self.show_add_course_dialog()?,
            "show_control_and_leg_load" => self.show_control_and_leg_load(parameter)?,
            "show_control_crossref" => self.show_control_crossref(parameter)?,
            "show_course_load" => self.show_course_load()?,
            "show_course_order" => self.show_course_order()?,
            "show_course_properties" => self.show_course_properties()?,
            "show_course_summary" => self.show_course_summary(parameter)?,
            "show_course_variation_report" => self.show_course_variation_report()?,
            "show_event_audit" => self.show_event_audit(parameter)?,
            "show_leg_lengths" => self.show_leg_lengths(parameter)?,
            "show_missing_translations" => self.show_missing_translations(),
            "show_other_courses" => self.show_other_courses()?,
            "show_switch_language_dialog" => self.show_switch_language_dialog()?,
            "stretch" => self.stretch()?,
            "toggle_all_controls" => self.toggle_all_controls()?,
            "toggle_send_statistics" => self.toggle_send_statistics(),
            "toggle_show_popups" => self.toggle_show_popups(),
            "toggle_show_print_area" => self.toggle_show_print_area(),
            "trigger_crash" => self.trigger_crash(),
            "undo" => self.undo()?,
            "view_entire_course" => self.view_entire_course()?,
            "view_entire_map" => self.view_entire_map(),
            _ => return Ok(false),
        }
        Ok(true)
    }

    // ---------------------------------------------------------------------------------------------------------
    // Update status of menu and toolbar items
    // ---------------------------------------------------------------------------------------------------------

    /// Computes the state of the menu items and toolbar buttons from the controller (`UpdateMenusToolbarButtons`).
    pub fn update_menus_toolbar_buttons(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let theme_mode = self.services.theme.as_ref().map(|t| t.theme_mode());
        let translated = self.translated_web_site_exists();
        let mut c = lock_controller(&shared);
        let attached = self.map_display_attached();
        let m = &mut self.menu;

        let can_cancel_mode = c.can_cancel_mode();
        m.can_cancel_mode = can_cancel_mode;
        m.can_clear_selection = !can_cancel_mode;
        let undo_status = c.get_undo_status();
        m.can_undo = undo_status.can_undo;
        m.can_redo = undo_status.can_redo;
        m.can_delete_selection = c.can_delete_selection()?;
        m.can_copy = c.can_copy_selection()?;
        m.can_select_all_items = c.can_select_all_items()?;
        m.can_align_items = c.can_align_items();
        m.can_distribute_items = c.can_distribute_items();
        m.can_paste = c.can_paste();
        m.can_delete_course = c.can_delete_current_course()?;
        m.can_duplicate_course = c.can_duplicate_current_course()?;
        m.can_add_bend = status_enabled(c.can_add_bend())?;
        m.can_remove_bend = status_enabled(c.can_remove_bend())?;
        m.can_add_route_choice = status_enabled(c.can_add_leg_route())?;
        m.can_change_selected_route = status_enabled(Ok(c.can_change_selected_route()))?;
        m.show_route_choices_checked = c.show_route_choices();
        m.route_show_mode = c.route_show_mode() as u8;
        m.select_route_choice_checked = c.is_selecting_route_choice();
        m.add_route_choice_checked = c.is_drawing_leg_route();
        m.best_route_choice_checked = c.selected_route_is_marked_best();
        m.can_change_route_choice_length = status_enabled(c.can_change_route_choice_length())?;
        m.route_choice_length_checked = c.route_choice_length()?;
        m.can_add_gap = status_enabled(c.can_add_gap())?;
        m.can_remove_gap = status_enabled(c.can_remove_gap())?;
        m.can_rotate = status_enabled(c.can_rotate())?;
        m.can_stretch = status_enabled(c.can_stretch())?;
        m.can_change_text = status_enabled(c.can_change_text())?;
        m.can_change_line_appearance = status_enabled(c.can_change_line_appearance())?;
        m.can_add_text_line = status_enabled(c.can_add_text_line())?;
        m.can_add_map_flip = status_enabled(c.can_add_map_flip_control())?;
        m.can_add_map_exchange_separate = status_enabled(c.can_add_map_exchange_separate())?;
        m.can_add_map_exchange_control = status_enabled(c.can_add_map_exchange_control())?;
        m.can_add_map_exchange_any = status_enabled(c.can_add_map_exchange_control())?
            || status_enabled(c.can_add_map_exchange_separate())?
            || status_enabled(c.can_add_map_flip_control())?;
        m.can_delete_fork = status_enabled(c.can_delete_fork())?;
        m.can_show_course_variation_report = status_enabled(c.can_get_variation_report())?;
        m.can_show_other_courses = status_enabled(c.can_change_extra_course_display())?;
        m.can_clear_other_courses = c.can_clear_extra_course_display() == CommandStatus::Enabled;
        m.can_change_displayed_courses = c.can_change_displayed_courses()?.0 == CommandStatus::Enabled;
        m.is_visible_clear_other_courses = c.can_clear_extra_course_display() != CommandStatus::Hidden;
        m.is_visible_translated_web_site = translated;
        m.is_visible_set_print_area_this_part = c.number_of_parts()? > 1;

        let description_standard = c.get_description_standard();
        m.description_std_2004_checked = description_standard == "2004";
        m.description_std_2018_checked = description_standard == "2018";
        let map_standard = c.get_map_standard();
        m.map_std_2000_checked = map_standard == "2000";
        m.map_std_2017_checked = map_standard == "2017";
        m.map_std_spr_2019_checked = map_standard == "Spr2019";
        m.is_visible_dangerous_area = map_standard == "2000";
        m.add_out_of_bounds_uses_dangerous_icon = map_standard != "2000";

        if undo_status.can_undo {
            let name = undo_status.undo_name.clone().unwrap_or_default();
            self.undo_command_name = format!("{} {}", ui_text::UNDO_WITH_SHORTCUT(), name);
            self.undo_tool_tip = format!("{} {}", ui_text::UNDO(), name);
        } else {
            self.undo_command_name = ui_text::UNDO_WITH_SHORTCUT().to_string();
            self.undo_tool_tip = ui_text::UNDO().to_string();
        }
        if undo_status.can_redo {
            let name = undo_status.redo_name.clone().unwrap_or_default();
            self.redo_command_name = format!("{} {}", ui_text::REDO_WITH_SHORTCUT(), name);
            self.redo_tool_tip = format!("{} {}", ui_text::REDO(), name);
        } else {
            self.redo_command_name = ui_text::REDO_WITH_SHORTCUT().to_string();
            self.redo_tool_tip = ui_text::REDO().to_string();
        }
        self.create_ocad_files_command_name = format!("{}...", c.create_ocad_files_text(true).replace('&', "_"));

        let (flagging_status, current_flagging) = c.can_set_leg_flagging()?;
        let m = &mut self.menu;
        m.can_set_leg_flagging = flagging_status == CommandStatus::Enabled;
        if flagging_status == CommandStatus::Enabled {
            match current_flagging {
                FlaggingKind::None => {
                    (m.entire_flagging_checked, m.begin_flagging_checked, m.end_flagging_checked) =
                        (false, false, false);
                    m.no_flagging_checked = true;
                }
                FlaggingKind::All => {
                    (m.no_flagging_checked, m.begin_flagging_checked, m.end_flagging_checked) = (false, false, false);
                    m.entire_flagging_checked = true;
                }
                FlaggingKind::Begin => {
                    (m.no_flagging_checked, m.entire_flagging_checked, m.end_flagging_checked) = (false, false, false);
                    m.begin_flagging_checked = true;
                }
                FlaggingKind::End => {
                    (m.no_flagging_checked, m.entire_flagging_checked, m.begin_flagging_checked) =
                        (false, false, false);
                    m.end_flagging_checked = true;
                }
                FlaggingKind::IssuePointMiddle => {}
            }
        }

        let zoom = self.map_zoom_factor;
        for (checked, label) in m.zoom_checked.iter_mut().zip(ZOOM_VALUES) {
            *checked = (zoom / label - 1.0).abs() < 0.05;
        }
        let intensity = if attached { Some(c.map_display().map_intensity()) } else { None };
        for (checked, label) in m.intensity_checked.iter_mut().zip(INTENSITY_VALUES) {
            *checked = intensity.is_some_and(|i| (i / label - 1.0).abs() < 0.01);
        }

        if let Some(theme_mode) = theme_mode {
            m.theme_light_checked = theme_mode == THEME_LIGHT;
            m.theme_dark_checked = theme_mode == THEME_DARK;
            m.theme_system_checked = theme_mode == THEME_FOLLOW_SYSTEM;
        }

        m.view_all_controls_checked = c.show_all_controls();
        drop(c);
        self.apply_map_quality();
        let settings = UserSettings::current();
        self.menu.show_print_area = settings.show_print_area;
        self.menu.show_tool_tips = settings.show_popup_info;
        self.menu.send_statistics_checked = settings.send_statistics;
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Command helpers
    // ---------------------------------------------------------------------------------------------------------

    /// Warns about the map objects that cannot be drawn; false if the user cancelled
    /// (`CheckForNonRenderableObjects`).
    pub(crate) fn check_for_non_renderable_objects(&mut self, only_once: bool, show_cancel_and_continue: bool) -> bool {
        let Some(shared) = self.shared() else {
            return true;
        };
        let (objects, map_file_name) = {
            let mut c = lock_controller(&shared);
            (c.nonrenderable_objects(only_once), c.map_file_name())
        };
        let Some(objects) = objects.filter(|o| !o.is_empty()) else {
            return true;
        };
        let mut vm = NonPrintableObjectsDialogViewModel {
            map_name: file_name_of(map_file_name.as_deref()).unwrap_or_default(),
            bad_objects: objects,
            show_cancel_button: show_cancel_and_continue,
        };
        self.show(&mut vm)
    }

    /// Warns about the fonts of the map that are missing (`CheckForMissingFonts`).
    pub(crate) fn check_for_missing_fonts(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (missing, map_file_name) = {
            let mut c = lock_controller(&shared);
            (c.missing_font_list(), c.map_file_name()) // This only returns missing fonts once!
        };
        let Some(missing) = missing.filter(|m| !m.is_empty()) else {
            return Ok(());
        };
        let mut vm = MissingFontsDialogViewModel {
            map_name: file_name_of(map_file_name.as_deref()).unwrap_or_default(),
            missing_font_list: missing,
            ignore_missing_fonts: false,
        };
        self.show(&mut vm);
        lock_controller(&shared).ignore_missing_fonts_forever(vm.ignore_missing_fonts)
    }

    pub(crate) fn map_display_attached(&self) -> bool {
        self.map_display_attached_flag()
    }

    // ---------------------------------------------------------------------------------------------------------
    // File commands
    // ---------------------------------------------------------------------------------------------------------

    fn reload_initial_screen(&mut self) {
        self.reload_initial_screen_requested = true;
    }

    /// `NewEvent`.
    pub fn new_event(&mut self) {
        let Some(shared) = self.shared() else {
            return;
        };
        if !lock_controller(&shared).try_close_file() {
            return;
        }
        let mut vm = NewEventWizardViewModel::default();
        if self.show(&mut vm)
            && let Some(info) = &vm.create_event_info
            && !lock_controller(&shared).new_event(info)
        {
            self.reload_initial_screen();
        }
    }

    /// `FileOpenPurplePenFile`.
    pub fn file_open_purple_pen_file(&mut self) {
        let Some(shared) = self.shared() else {
            return;
        };
        if lock_controller(&shared).try_close_file() {
            let mut vm = FileOpenSingleViewModel {
                file_filters: ui_text::OPEN_FILE_DIALOG_PURPLE_PEN_FILTER().to_string(),
                initial_file_filter_index: 1,
                ..FileOpenSingleViewModel::default()
            };
            if self.show(&mut vm)
                && let Some(file) = vm.selected_file
            {
                self.load_new_file_after_close(&file);
            }
        }
    }

    /// Opens a file given by the operating system or the recent files (`OpenPurplePenFile`); nothing if it is the
    /// file already open.
    pub fn open_purple_pen_file(&mut self, file_name: &str) {
        let Some(shared) = self.shared() else {
            return;
        };
        let full = std::path::absolute(file_name).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let current = lock_controller(&shared).file_name().map(str::to_lowercase);
        if current.as_deref() == Some(full.to_lowercase().as_str()) {
            return;
        }
        if lock_controller(&shared).try_close_file() {
            self.load_new_file_after_close(file_name);
        }
    }

    fn load_new_file_after_close(&mut self, file_name: &str) {
        let Some(shared) = self.shared() else {
            return;
        };
        let success = lock_controller(&shared).load_new_file(file_name);
        if !success {
            self.reload_initial_screen();
        } else if self.map_display_attached() {
            let bounds = lock_controller(&shared).map_display().map_bounds();
            self.show_map_rectangle(bounds);
        }
    }

    /// `Save`.
    pub fn save(&mut self) {
        if let Some(shared) = self.shared() {
            lock_controller(&shared).save();
        }
    }

    /// `SaveAs`.
    pub fn save_as(&mut self) {
        let Some(shared) = self.shared() else {
            return;
        };
        let file_name = lock_controller(&shared).file_name().map(str::to_string);
        let mut vm = FileSaveViewModel {
            file_filters: ui_text::SAVE_FILE_DIALOG_PURPLE_PEN_FILTER().to_string(),
            file_filter_index: 1,
            default_extension: "ppen".to_string(),
            show_overwrite_prompt: true,
            initial_directory: directory_name(file_name.as_deref()),
            suggested_file_name: file_name_of(file_name.as_deref()),
            ..FileSaveViewModel::default()
        };
        if !self.show(&mut vm) {
            return;
        }
        if let Some(file) = vm.selected_file {
            lock_controller(&shared).save_as(&file);
        }
    }

    /// `Exit`: closes the file, then asks the window to close (`ExitRequested`).
    pub fn exit(&mut self) {
        if let Some(shared) = self.shared()
            && lock_controller(&shared).try_close_file()
        {
            self.exit_requested = true;
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // Edit commands
    // ---------------------------------------------------------------------------------------------------------

    /// `Cancel`.
    pub fn cancel(&mut self) {
        if let Some(shared) = self.shared() {
            let mut c = lock_controller(&shared);
            if c.can_cancel_mode() {
                c.cancel_mode();
            }
        }
    }

    /// `ClearSelection`.
    pub fn clear_selection(&mut self) {
        if let Some(shared) = self.shared() {
            lock_controller(&shared).clear_selection();
        }
    }

    /// `EscapeKey`: cancels the mode, or else clears the selection.
    pub fn escape_key(&mut self) {
        if let Some(shared) = self.shared() {
            let mut c = lock_controller(&shared);
            if c.can_cancel_mode() {
                c.cancel_mode();
            } else {
                c.clear_selection();
            }
        }
    }

    /// `Undo`.
    pub fn undo(&mut self) -> ControllerResult<()> {
        self.ctl(|c| if c.get_undo_status().can_undo { c.undo() } else { Ok(()) })?;
        Ok(())
    }

    /// `Redo`.
    pub fn redo(&mut self) -> ControllerResult<()> {
        self.ctl(|c| if c.get_undo_status().can_redo { c.redo() } else { Ok(()) })?;
        Ok(())
    }

    /// `DeleteSelection`.
    pub fn delete_selection(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.delete_selection())?;
        Ok(())
    }

    /// Copies the selected item (not in the C#).
    pub fn copy_selection(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.copy_selection())?;
        Ok(())
    }

    /// Pastes the copied item (not in the C#).
    pub fn paste(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.paste())?;
        Ok(())
    }

    /// Duplicates the selected item (not in the C#).
    pub fn duplicate_selection(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.duplicate_selection())?;
        Ok(())
    }

    /// Aligns the items selected together: left, center, right, top, middle or bottom (not in the C#).
    pub fn align_items(&mut self, parameter: Option<&str>) -> ControllerResult<()> {
        let Some(kind) = parameter.and_then(pp_core::controller::align::AlignKind::parse) else { return Ok(()) };
        self.ctl(|c| c.align_items(kind))?;
        Ok(())
    }

    /// Distributes the items selected together: horizontal or vertical (not in the C#).
    pub fn distribute_items(&mut self, parameter: Option<&str>) -> ControllerResult<()> {
        let horizontal = parameter != Some("vertical");
        self.ctl(|c| c.distribute_items(horizontal))?;
        Ok(())
    }

    /// Selects all the items of the active course together (not in the C#).
    pub fn select_all_items(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.select_all_items())?;
        Ok(())
    }

    /// `DeleteFork`.
    pub fn delete_fork(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.delete_fork())?;
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // View commands
    // ---------------------------------------------------------------------------------------------------------

    /// `ViewEntireCourse`.
    pub fn view_entire_course(&mut self) -> ControllerResult<()> {
        if let Some(bounds) = self.ctl(|c| c.get_course_bounds())? {
            self.show_map_rectangle(bounds);
        }
        Ok(())
    }

    /// `ViewEntireMap`.
    pub fn view_entire_map(&mut self) {
        if !self.map_display_attached() {
            return;
        }
        if let Some(shared) = self.shared() {
            let bounds = lock_controller(&shared).map_display().map_bounds();
            self.show_map_rectangle(bounds);
        }
    }

    /// `SetZoom`.
    pub fn set_zoom(&mut self, zoom_factor: f64) {
        self.map_zoom_factor = zoom_factor as f32;
    }

    /// `SetMapIntensity`.
    pub fn set_map_intensity(&mut self, intensity: f64) {
        if !self.map_display_attached() {
            return;
        }
        let Some(shared) = self.shared() else {
            return;
        };
        let value = {
            let mut c = lock_controller(&shared);
            c.map_display_mut().set_map_intensity(intensity as f32);
            c.map_display().map_intensity()
        };
        UserSettings::with_current(|s| s.map_intensity = value);
        let _ = UserSettings::save_current();
    }

    /// `SetThemeMode`.
    pub fn set_theme_mode(&mut self, theme_mode: &str) {
        if let Some(theme) = &self.services.theme {
            theme.set_theme_mode(theme_mode);
        }
    }

    /// `ToggleShowPopups`.
    pub fn toggle_show_popups(&mut self) {
        UserSettings::with_current(|s| s.show_popup_info = !s.show_popup_info);
        let _ = UserSettings::save_current();
    }

    /// `ToggleSendStatistics`.
    pub fn toggle_send_statistics(&mut self) {
        UserSettings::with_current(|s| s.send_statistics = !s.send_statistics);
        let _ = UserSettings::save_current();
    }

    /// `ToggleShowPrintArea`.
    pub fn toggle_show_print_area(&mut self) {
        UserSettings::with_current(|s| s.show_print_area = !s.show_print_area);
        let _ = UserSettings::save_current();
        if let Some(shared) = self.shared() {
            lock_controller(&shared).force_change_update(true);
        }
    }

    /// `SetMapQuality`: a level by its name ("Ultra", "High", "Medium", "Low", "Minimum") or number, as
    /// `Enum.TryParse` with `Enum.IsDefined`; nothing for another value.
    pub fn set_map_quality(&mut self, level_name: &str) {
        const LEVELS: [MapQualityLevel; 5] = [
            MapQualityLevel::Minimum,
            MapQualityLevel::Low,
            MapQualityLevel::Medium,
            MapQualityLevel::High,
            MapQualityLevel::Ultra,
        ];
        let trimmed = level_name.trim();
        let level = LEVELS
            .into_iter()
            .find(|l| l.name() == trimmed)
            .or_else(|| trimmed.parse::<usize>().ok().and_then(|i| LEVELS.get(i).copied()));
        let Some(level) = level else {
            return;
        };
        UserSettings::with_current(|s| map_quality::to_settings(s, level));
        let _ = UserSettings::save_current();
        self.apply_map_quality();
    }

    /// Applies the map quality of the user settings to the map and the menu (`ApplyMapQuality`).
    pub(crate) fn apply_map_quality(&mut self) {
        let level = map_quality::from_settings(&UserSettings::current());
        if self.map_display_attached()
            && let Some(shared) = self.shared()
        {
            lock_controller(&shared).map_display_mut().set_anti_alias(map_quality::anti_alias(level));
        }
        let m = &mut self.menu;
        m.map_render_scale = map_quality::render_scale(level);
        m.quality_minimum_checked = level == MapQualityLevel::Minimum;
        m.quality_low_checked = level == MapQualityLevel::Low;
        m.quality_medium_checked = level == MapQualityLevel::Medium;
        m.quality_high_checked = level == MapQualityLevel::High;
        m.quality_ultra_checked = level == MapQualityLevel::Ultra;
    }

    /// `ToggleAllControls`.
    pub fn toggle_all_controls(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let value = {
            let mut c = lock_controller(&shared);
            let value = !c.show_all_controls();
            c.set_show_all_controls(value)?;
            c.show_all_controls()
        };
        UserSettings::with_current(|s| s.view_all_controls = value);
        let _ = UserSettings::save_current();
        Ok(())
    }

    /// `ShowOtherCourses`.
    pub fn show_other_courses(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = {
            let mut c = lock_controller(&shared);
            ViewAdditionalCoursesDialogViewModel {
                controller: Some(Arc::clone(&shared)),
                course_name: c.current_tab_name()?,
                current_course: c.current_course_id()?,
                displayed_courses: c.extra_course_display()?,
            }
        };
        if self.show(&mut vm) {
            lock_controller(&shared).set_extra_course_display(vm.displayed_courses)?;
        }
        Ok(())
    }

    /// `ClearOtherCourses`.
    pub fn clear_other_courses(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.clear_extra_course_display())?;
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Add control commands
    // ---------------------------------------------------------------------------------------------------------

    fn begin_add_control(&mut self, kind: ControlPointKind, exchange: MapExchangeType) -> ControllerResult<()> {
        self.ctl(|c| c.begin_add_control_mode(kind, exchange))?;
        Ok(())
    }

    /// `AddControl`.
    pub fn add_control(&mut self) -> ControllerResult<()> {
        self.begin_add_control(ControlPointKind::Normal, MapExchangeType::None)
    }

    /// `AddStart`.
    pub fn add_start(&mut self) -> ControllerResult<()> {
        self.begin_add_control(ControlPointKind::Start, MapExchangeType::None)
    }

    /// `AddFinish`.
    pub fn add_finish(&mut self) -> ControllerResult<()> {
        self.begin_add_control(ControlPointKind::Finish, MapExchangeType::None)
    }

    /// `AddMapExchangeControl`.
    pub fn add_map_exchange_control(&mut self) -> ControllerResult<()> {
        self.begin_add_control(ControlPointKind::Normal, MapExchangeType::Exchange)
    }

    /// `AddMapFlipControl`.
    pub fn add_map_flip_control(&mut self) -> ControllerResult<()> {
        self.begin_add_control(ControlPointKind::Normal, MapExchangeType::MapFlip)
    }

    /// `AddMapExchangeSeparate`.
    pub fn add_map_exchange_separate(&mut self) -> ControllerResult<()> {
        self.begin_add_control(ControlPointKind::MapExchange, MapExchangeType::None)
    }

    /// `AddDescriptions`.
    pub fn add_descriptions(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_add_description_mode())?;
        Ok(())
    }

    /// `AddVariation`.
    pub fn add_variation(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (status, reason) = lock_controller(&shared).can_add_variation()?;
        if status != CommandStatus::Enabled {
            error_message(self.dialogs().as_ref(), reason);
            return Ok(());
        }
        let mut vm = AddVariationDialogViewModel::default();
        if self.show(&mut vm) {
            lock_controller(&shared).add_variation(vm.is_loop, vm.number_of_branches)?;
        }
        Ok(())
    }

    /// `AddTextLine`.
    pub fn add_text_line(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let info = lock_controller(&shared).can_add_text_line_info()?;
        if let Some(info) = info {
            let mut vm = AddTextLineDialogViewModel {
                object_name: info.object_name,
                enable_this_course: info.enable_this_course,
                ..AddTextLineDialogViewModel::default()
            };
            vm.set_text_line(info.default_text.as_deref());
            vm.set_text_line_kind(info.text_line_kind);
            if self.show(&mut vm) {
                let text = vm.text_line().unwrap_or_default();
                lock_controller(&shared).add_text_line(Some(&text), vm.text_line_kind())?;
            }
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Add special item commands
    // ---------------------------------------------------------------------------------------------------------

    /// `AddMapIssue`.
    pub fn add_map_issue(&mut self) -> ControllerResult<()> {
        let mut vm = MapIssueChoiceDialogViewModel::default();
        if self.controller.is_some() && self.show(&mut vm) {
            self.ctl(|c| c.begin_add_map_issue_point_mode(vm.map_issue_kind))?;
        }
        Ok(())
    }

    /// `AddMandatoryCrossing`.
    pub fn add_mandatory_crossing(&mut self) -> ControllerResult<()> {
        self.begin_add_control(ControlPointKind::CrossingPoint, MapExchangeType::None)
    }

    fn line_or_area(&mut self, kind: SpecialKind, is_area: bool) -> ControllerResult<()> {
        self.ctl(|c| c.begin_add_line_or_area_special_mode(kind, is_area))?;
        Ok(())
    }

    fn point_special(&mut self, kind: SpecialKind) -> ControllerResult<()> {
        self.ctl(|c| c.begin_add_point_special_mode(kind))?;
        Ok(())
    }

    /// `AddOutOfBounds`.
    pub fn add_out_of_bounds(&mut self) -> ControllerResult<()> {
        self.line_or_area(SpecialKind::Oob, true)
    }

    /// `AddDangerous`.
    pub fn add_dangerous(&mut self) -> ControllerResult<()> {
        self.line_or_area(SpecialKind::Dangerous, true)
    }

    /// `AddConstruction`.
    pub fn add_construction(&mut self) -> ControllerResult<()> {
        self.line_or_area(SpecialKind::Construction, true)
    }

    /// `AddBoundary`.
    pub fn add_boundary(&mut self) -> ControllerResult<()> {
        self.line_or_area(SpecialKind::Boundary, false)
    }

    /// `AddOptCrossing`.
    pub fn add_opt_crossing(&mut self) -> ControllerResult<()> {
        self.point_special(SpecialKind::OptCrossing)
    }

    /// `AddWater`.
    pub fn add_water(&mut self) -> ControllerResult<()> {
        self.point_special(SpecialKind::Water)
    }

    /// `AddFirstAid`.
    pub fn add_first_aid(&mut self) -> ControllerResult<()> {
        self.point_special(SpecialKind::FirstAid)
    }

    /// `AddForbidden`.
    pub fn add_forbidden(&mut self) -> ControllerResult<()> {
        self.point_special(SpecialKind::Forbidden)
    }

    /// `AddRegMark`.
    pub fn add_reg_mark(&mut self) -> ControllerResult<()> {
        self.point_special(SpecialKind::RegMark)
    }

    /// `AddWhiteOut`.
    pub fn add_white_out(&mut self) -> ControllerResult<()> {
        self.line_or_area(SpecialKind::WhiteOut, true)
    }

    /// `AddText`.
    pub fn add_text(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = {
            let c = lock_controller(&shared);
            let purple = c.get_purple_color();
            let (props, auto_size) = c.get_add_text_default_properties();
            TextPropertiesDialogViewModel {
                dialog_title: ui_text::ADD_TEXT_SPECIAL_TITLE().to_string(),
                help_topic: "EditAddText.htm".to_string(),
                usage_text: ui_text::ADD_TEXT_SPECIAL_EXPLANATION().to_string(),
                allow_special_text_insert: true,
                controller: Some(Arc::clone(&shared)),
                user_text: String::new(),
                font_name: props.font_name,
                font_bold: props.font_bold,
                font_italic: props.font_italic,
                color: props.color,
                font_size: f64::from(props.font_height),
                font_size_automatic: auto_size,
                purple_color: purple_cmyk(&purple),
            }
        };
        if self.show(&mut vm) {
            let size = if vm.font_size_automatic { -1.0 } else { vm.font_size as f32 };
            let color = vm.color.unwrap_or(SpecialColor::UPPER_PURPLE);
            lock_controller(&shared).begin_add_text_special_mode(
                &vm.user_text,
                &vm.font_name,
                vm.font_bold,
                vm.font_italic,
                color,
                size,
            )?;
        }
        Ok(())
    }

    /// `AddImage`.
    pub fn add_image(&mut self) -> ControllerResult<()> {
        let mut vm = FileOpenSingleViewModel {
            file_filters: ui_text::OPEN_IMAGE_DIALOG_FILTER().to_string(),
            initial_file_filter_index: 1,
            ..FileOpenSingleViewModel::default()
        };
        if self.controller.is_some()
            && self.show(&mut vm)
            && let Some(file) = vm.selected_file
        {
            self.ctl(|c| Ok(c.begin_add_image_special_mode(&file)))?;
        }
        Ok(())
    }

    /// The line properties dialog of a new line, rectangle or ellipse (`AddLine`, `AddRectangle`, `AddEllipse`).
    fn line_properties_vm(
        &self,
        c: &mut Controller,
        kind: SpecialKind,
        title: &str,
        help: &str,
        usage: &str,
    ) -> ControllerResult<LinePropertiesDialogViewModel> {
        let appearance = c.get_course_appearance();
        let purple = c.get_purple_color();
        let props = c.get_line_special_properties(kind, false)?;
        let is_line = kind == SpecialKind::Line;
        let mut vm = LinePropertiesDialogViewModel {
            dialog_title: title.to_string(),
            help_topic: help.to_string(),
            usage_text: usage.to_string(),
            show_radius: kind == SpecialKind::Rectangle,
            show_line_kind: kind != SpecialKind::Rectangle,
            appearance: Some(appearance),
            purple_color: purple_cmyk(&purple),
            color: props.color,
            line_width: f64::from(props.line_width),
            gap_size: f64::from(props.gap_size),
            dash_size: f64::from(props.dash_size),
            corner_radius: if kind == SpecialKind::Rectangle { f64::from(props.corner_radius) } else { 0.0 },
            ..LinePropertiesDialogViewModel::default()
        };
        vm.set_line_kind(if is_line { props.line_kind } else { LineKind::Single });
        Ok(vm)
    }

    fn line_props_of(vm: &LinePropertiesDialogViewModel) -> (SpecialColor, LineKind) {
        (vm.color.unwrap_or(SpecialColor::UPPER_PURPLE), vm.line_kind())
    }

    /// `AddLine`.
    pub fn add_line(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = self.line_properties_vm(
            &mut lock_controller(&shared),
            SpecialKind::Line,
            ui_text::ADD_LINE_TITLE(),
            "EditAddLine.htm",
            ui_text::ADD_LINE_EXPLANATION(),
        )?;
        if self.show(&mut vm) {
            let (color, line_kind) = Self::line_props_of(&vm);
            lock_controller(&shared).begin_add_line_special_mode(
                color,
                line_kind,
                vm.line_width as f32,
                vm.gap_size as f32,
                vm.dash_size as f32,
            )?;
        }
        Ok(())
    }

    /// `AddRectangle`.
    pub fn add_rectangle(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = self.line_properties_vm(
            &mut lock_controller(&shared),
            SpecialKind::Rectangle,
            ui_text::ADD_RECTANGLE_TITLE(),
            "EditAddRectangle.htm",
            ui_text::ADD_RECTANGLE_EXPLANATION(),
        )?;
        if self.show(&mut vm) {
            let (color, line_kind) = Self::line_props_of(&vm);
            lock_controller(&shared).begin_add_rectangle_special_mode(
                false,
                color,
                line_kind,
                vm.line_width as f32,
                vm.gap_size as f32,
                vm.dash_size as f32,
                vm.corner_radius as f32,
            );
        }
        Ok(())
    }

    /// `AddEllipse`.
    pub fn add_ellipse(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = self.line_properties_vm(
            &mut lock_controller(&shared),
            SpecialKind::Ellipse,
            ui_text::ADD_ELLIPSE_TITLE(),
            "EditAddEllipse.htm",
            ui_text::ADD_ELLIPSE_EXPLANATION(),
        )?;
        if self.show(&mut vm) {
            let (color, line_kind) = Self::line_props_of(&vm);
            lock_controller(&shared).begin_add_rectangle_special_mode(
                true,
                color,
                line_kind,
                vm.line_width as f32,
                vm.gap_size as f32,
                vm.dash_size as f32,
                0.0,
            );
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Item modification commands
    // ---------------------------------------------------------------------------------------------------------

    /// `AddBend`.
    pub fn add_bend(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_add_bend())?;
        Ok(())
    }

    /// `RemoveBend`.
    pub fn remove_bend(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_remove_bend())?;
        Ok(())
    }

    /// Draws a route choice line on the selected leg.
    pub fn add_route_choice(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_add_leg_route())?;
        Ok(())
    }

    /// Saves the route choice line being drawn.
    pub fn finish_route_choice(&mut self) -> ControllerResult<()> {
        self.ctl(|c| {
            c.finish_leg_route();
            Ok(())
        })?;
        Ok(())
    }

    /// Removes the last vertex of the route choice line being drawn.
    pub fn remove_route_choice_vertex(&mut self) -> ControllerResult<()> {
        self.ctl(|c| {
            c.remove_last_leg_route_vertex();
            Ok(())
        })?;
        Ok(())
    }

    /// Starts (or ends) selecting and editing route choice lines.
    pub fn select_route_choice(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_select_route_choice())?;
        Ok(())
    }

    /// Deletes the selected route choice line.
    pub fn delete_route_choice(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.delete_selected_route())?;
        Ok(())
    }

    /// Marks the selected route choice line as the best route of its leg, or removes the mark.
    pub fn set_best_route_choice(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.toggle_selected_route_best())?;
        Ok(())
    }

    /// Shows or hides the route choice lines over the course.
    pub fn toggle_show_route_choices(&mut self) -> ControllerResult<()> {
        self.ctl(|c| {
            let value = !c.show_route_choices();
            if !value && c.is_selecting_route_choice() {
                c.default_command_mode();
            }
            c.set_show_route_choices(value);
            Ok(())
        })?;
        Ok(())
    }

    /// Chooses which route choice lines are shown, and shows them.
    pub fn set_route_show_mode(&mut self, mode: RouteShowMode) -> ControllerResult<()> {
        self.ctl(|c| {
            c.set_route_show_mode(mode);
            Ok(())
        })?;
        Ok(())
    }

    /// Measures the active course along the best route choices, or along the leg lines.
    pub fn toggle_route_choice_length(&mut self) -> ControllerResult<()> {
        self.ctl(|c| {
            let value = !c.route_choice_length()?;
            c.set_route_choice_length(value)
        })?;
        Ok(())
    }

    /// `AddGap`.
    pub fn add_gap(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_add_gap())?;
        Ok(())
    }

    /// `RemoveGap`.
    pub fn remove_gap(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_remove_gap())?;
        Ok(())
    }

    /// `Rotate`.
    pub fn rotate(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_rotate())?;
        Ok(())
    }

    /// `Stretch`.
    pub fn stretch(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.begin_stretch())?;
        Ok(())
    }

    /// `ChangeText`.
    pub fn change_text(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = {
            let mut c = lock_controller(&shared);
            if c.can_change_text()? != CommandStatus::Enabled {
                return Ok(());
            }
            let purple = c.get_purple_color();
            let old_text = c.get_changable_text()?.unwrap_or_default();
            let (_, props) = c.get_changable_text_properties()?;
            TextPropertiesDialogViewModel {
                dialog_title: ui_text::CHANGE_TEXT_TITLE().to_string(),
                help_topic: "ItemChangeText.htm".to_string(),
                usage_text: ui_text::CHANGE_TEXT_SPECIAL_EXPLANATION().to_string(),
                allow_special_text_insert: true,
                controller: Some(Arc::clone(&shared)),
                user_text: old_text,
                font_name: props.font_name,
                font_bold: props.font_bold,
                font_italic: props.font_italic,
                color: props.color,
                font_size: if props.font_height < 0.0 { 5.0 } else { f64::from(props.font_height) },
                font_size_automatic: props.font_height < 0.0,
                purple_color: purple_cmyk(&purple),
            }
        };
        if self.show(&mut vm) {
            let props = TextProperties {
                font_name: vm.font_name.clone(),
                font_bold: vm.font_bold,
                font_italic: vm.font_italic,
                color: vm.color,
                font_height: if vm.font_size_automatic { -1.0 } else { vm.font_size as f32 },
            };
            lock_controller(&shared).change_text(&vm.user_text, &props)?;
        }
        Ok(())
    }

    /// `ChangeLineAppearance`.
    pub fn change_line_appearance(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = {
            let mut c = lock_controller(&shared);
            if c.can_change_line_appearance()? != CommandStatus::Enabled {
                return Ok(());
            }
            let appearance = c.get_course_appearance();
            let purple = c.get_purple_color();
            let (_, show_radius, props) = c.get_changable_line_properties()?;
            let mut vm = LinePropertiesDialogViewModel {
                dialog_title: ui_text::CHANGE_LINE_APPEARANCE_TITLE().to_string(),
                help_topic: "ItemChangeLineAppearance.htm".to_string(),
                usage_text: ui_text::CHANGE_LINE_APPEARANCE_EXPLANATION().to_string(),
                show_radius,
                show_line_kind: !show_radius,
                appearance: Some(appearance),
                purple_color: purple_cmyk(&purple),
                color: props.color,
                line_width: f64::from(props.line_width),
                gap_size: f64::from(props.gap_size),
                dash_size: f64::from(props.dash_size),
                corner_radius: f64::from(props.corner_radius),
                ..LinePropertiesDialogViewModel::default()
            };
            vm.set_line_kind(props.line_kind);
            vm
        };
        if self.show(&mut vm) {
            let (color, line_kind) = Self::line_props_of(&vm);
            let props = LineProperties {
                color: Some(color),
                line_kind,
                line_width: vm.line_width as f32,
                gap_size: vm.gap_size as f32,
                dash_size: vm.dash_size as f32,
                corner_radius: vm.corner_radius as f32,
            };
            lock_controller(&shared).change_line_appearance(&props)?;
        }
        Ok(())
    }

    /// `ChangeDisplayedCourses`.
    pub fn change_displayed_courses(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (status, displayed, show_all_controls) = lock_controller(&shared).can_change_displayed_courses()?;
        if status == CommandStatus::Enabled {
            let mut vm = ChangeSpecialCoursesDialogViewModel {
                controller: Some(Arc::clone(&shared)),
                show_all_controls,
                displayed_courses: displayed.unwrap_or_default(),
            };
            if self.show(&mut vm) {
                lock_controller(&shared).change_displayed_courses(&vm.displayed_courses)?;
            }
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Leg flagging commands
    // ---------------------------------------------------------------------------------------------------------

    /// `SetNoFlagging`.
    pub fn set_no_flagging(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.set_leg_flagging(FlaggingKind::None))?;
        Ok(())
    }

    /// `SetEntireFlagging`.
    pub fn set_entire_flagging(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.set_leg_flagging(FlaggingKind::All))?;
        Ok(())
    }

    /// `SetBeginFlagging`.
    pub fn set_begin_flagging(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.set_leg_flagging(FlaggingKind::Begin))?;
        Ok(())
    }

    /// `SetEndFlagging`.
    pub fn set_end_flagging(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.set_leg_flagging(FlaggingKind::End))?;
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Course commands
    // ---------------------------------------------------------------------------------------------------------

    fn course_properties_of(vm: &AddCourseDialogViewModel) -> CourseProperties {
        CourseProperties {
            course_kind: vm.course_kind(),
            course_name: vm.course_name().to_string(),
            label_kind: vm.control_label_kind(),
            score_column: vm.score_column(),
            secondary_title: vm.secondary_title_pipe_delimited(),
            print_scale: vm.print_scale(),
            climb: vm.climb(),
            length: vm.length(),
            desc_kind: vm.desc_kind,
            first_control_ordinal: vm.first_control_ordinal,
            hide_from_reports: vm.hide_from_reports,
        }
    }

    fn course_dialog_of(p: CourseProperties, title: &str, help: &str, map_scale: f32) -> AddCourseDialogViewModel {
        let mut vm = AddCourseDialogViewModel::default();
        vm.dialog_title = Some(title.to_string());
        vm.help_topic = help.to_string();
        vm.can_change_course_kind = true;
        vm.desc_kind = p.desc_kind;
        vm.first_control_ordinal = p.first_control_ordinal;
        vm.hide_from_reports = p.hide_from_reports;
        vm.initialize_print_scales(map_scale);
        vm.set_course_kind(p.course_kind);
        vm.set_course_name(&p.course_name);
        vm.set_control_label_kind(p.label_kind);
        vm.set_score_column(p.score_column);
        vm.set_secondary_title_pipe_delimited(p.secondary_title.as_deref());
        vm.set_print_scale(p.print_scale);
        vm.set_climb(p.climb);
        vm.set_length(p.length);
        vm
    }

    /// `ShowAddCourseDialog`.
    pub fn show_add_course_dialog(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = {
            let c = lock_controller(&shared);
            let (print_scale, _desc_kind) = c.get_all_controls_properties();
            let mut vm = AddCourseDialogViewModel::default();
            vm.initialize_print_scales(c.map_scale());
            vm.set_print_scale(print_scale);
            vm
        };
        if self.show(&mut vm) {
            lock_controller(&shared).new_course(&Self::course_properties_of(&vm))?;
        }
        Ok(())
    }

    /// `DeleteCourse`.
    pub fn delete_course(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.delete_current_course())?;
        Ok(())
    }

    /// `DuplicateCourse`.
    pub fn duplicate_course(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let vm = {
            let mut c = lock_controller(&shared);
            if !c.can_duplicate_current_course()? {
                return Ok(());
            }
            let p = c.get_current_course_properties()?;
            let mut vm =
                Self::course_dialog_of(p, ui_text::DUPLICATE_COURSE_TITLE(), "CourseDuplicate.htm", c.map_scale());
            vm.set_course_name("");
            vm.can_change_course_kind = false;
            vm
        };
        let mut vm = vm;
        if self.show(&mut vm) {
            lock_controller(&shared).duplicate_current_course(&Self::course_properties_of(&vm))?;
        }
        Ok(())
    }

    /// `ShowCourseProperties`: the properties of the current course, or of the all controls view.
    pub fn show_course_properties(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let can_change = lock_controller(&shared).can_change_course_properties()?;
        if can_change {
            let mut vm = {
                let mut c = lock_controller(&shared);
                let p = c.get_current_course_properties()?;
                Self::course_dialog_of(p, ui_text::COURSE_PROPERTIES_TITLE(), "CourseProperties.htm", c.map_scale())
            };
            if self.show(&mut vm) {
                lock_controller(&shared).change_current_course_properties(&Self::course_properties_of(&vm))?;
            }
        } else {
            let mut vm = {
                let c = lock_controller(&shared);
                let (print_scale, desc_kind) = c.get_all_controls_properties();
                let mut vm = AllControlsPropertiesDialogViewModel {
                    desc_kind,
                    ..AllControlsPropertiesDialogViewModel::default()
                };
                vm.initialize_print_scales(c.map_scale());
                vm.set_print_scale(print_scale);
                vm
            };
            if self.show(&mut vm) {
                lock_controller(&shared).change_all_controls_properties(vm.print_scale(), vm.desc_kind)?;
            }
        }
        Ok(())
    }

    /// `ShowCourseLoad`.
    pub fn show_course_load(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = CourseLoadDialogViewModel::default();
        vm.set_course_loads(lock_controller(&shared).get_all_course_loads()?);
        if self.show(&mut vm) {
            lock_controller(&shared).set_all_course_loads(&vm.course_loads())?;
        }
        Ok(())
    }

    /// `ShowCourseOrder`.
    pub fn show_course_order(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = ChangeCourseOrderDialogViewModel::default();
        vm.set_course_orders(lock_controller(&shared).get_all_course_orders()?);
        if self.show(&mut vm) {
            lock_controller(&shared).set_all_course_orders(&vm.course_orders())?;
        }
        Ok(())
    }

    /// `ShowCourseVariationReport`.
    pub fn show_course_variation_report(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (relay_settings, hide_variations_on_map, default_export_file_name) = {
            let mut c = lock_controller(&shared);
            let Some(relay_settings) = c.get_relay_parameters()? else {
                return Ok(());
            };
            (relay_settings, c.get_hide_variations_on_map()?, c.get_default_variation_export_file_name()?)
        };
        let mut vm = TeamVariationsDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            hide_variations_on_map,
            default_export_file_name,
            culture: self.culture.clone(),
            ..TeamVariationsDialogViewModel::default()
        };
        vm.set_relay_settings(&relay_settings);
        self.show(&mut vm);
        let new_settings = vm.relay_settings();
        if relay_settings.first_team_number != new_settings.first_team_number
            || relay_settings.relay_teams != new_settings.relay_teams
            || relay_settings.relay_legs != new_settings.relay_legs
            || hide_variations_on_map != vm.hide_variations_on_map
            || relay_settings.relay_branch_assignments != new_settings.relay_branch_assignments
        {
            lock_controller(&shared).set_relay_parameters(&new_settings, vm.hide_variations_on_map)?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Event and tools commands
    // ---------------------------------------------------------------------------------------------------------

    /// `ChangeMapFile`.
    pub fn change_map_file(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let validator = MapFileValidator::new(self.services.map.clone());
        let mut vm = EventFileDialogViewModel::default();
        {
            let c = lock_controller(&shared);
            vm.set_initial_map_file(&c.map_file_name().unwrap_or_default(), &validator);
            if c.map_type() == MapType::Bitmap {
                vm.set_map_scale(c.map_scale()); // Note: these must be set AFTER set_initial_map_file.
                vm.set_dpi(c.map_dpi()?);
            } else if c.map_type() == MapType::PDF {
                vm.set_map_scale(c.map_scale());
            }
        }
        if self.show(&mut vm) {
            lock_controller(&shared).change_map_file(vm.map_type, &vm.map_file, vm.map_scale(), vm.dpi())?;
        }
        Ok(())
    }

    /// `ChangeCodes`.
    pub fn change_codes(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = ChangeAllCodesDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            ..ChangeAllCodesDialogViewModel::default()
        };
        vm.set_codes(lock_controller(&shared).get_all_control_codes()?);
        if self.show(&mut vm) {
            let codes: Vec<_> = vm.codes().into_iter().map(|(id, code)| (id, code.unwrap_or_default())).collect();
            lock_controller(&shared).set_all_control_codes(&codes)?;
        }
        Ok(())
    }

    /// `AutoNumbering`.
    pub fn auto_numbering(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (first_code, disallow_invertible_codes) = lock_controller(&shared).get_auto_numbering();
        let mut vm = AutoNumberingDialogViewModel { first_code, disallow_invertible_codes, renumber_existing: false };
        if self.show(&mut vm) {
            lock_controller(&shared).auto_numbering(
                vm.first_code,
                vm.disallow_invertible_codes,
                vm.renumber_existing,
            )?;
        }
        Ok(())
    }

    /// `RemoveUnusedControls`.
    pub fn remove_unused_controls(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let unused = lock_controller(&shared).get_unused_controls()?;
        if unused.is_empty() {
            info_message(self.dialogs().as_ref(), ui_text::NO_UNUSED_CONTROLS());
        } else {
            let mut vm = UnusedControlsDialogViewModel { unused_controls: unused, controls_to_delete: Vec::new() };
            if self.show(&mut vm) {
                lock_controller(&shared).remove_controls(&vm.controls_to_delete)?;
            }
        }
        Ok(())
    }

    /// `MoveAllControls`: chooses the action, then opens the owned window that picks the locations.
    pub fn move_all_controls(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut move_vm = MoveAllControlsDialogViewModel::default();
        if !self.show(&mut move_vm) {
            return Ok(());
        }
        lock_controller(&shared).begin_move_all_controls()?;
        let locations_vm = SelectLocationsForMoveDialogViewModel::new(Some(Arc::clone(&shared)), move_vm.action);
        if let Some(service) = self.dialogs() {
            let view_model: Arc<Mutex<dyn Any + Send>> = Arc::new(Mutex::new(locations_vm));
            *self.select_locations_dialog.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(service.show_owned_dialog(view_model, false));
        }
        Ok(())
    }

    /// `PunchPatterns`.
    pub fn punch_patterns(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (all_patterns, punchcard_format) = {
            let c = lock_controller(&shared);
            (c.get_all_punch_patterns()?, c.get_punchcard_format())
        };
        let mut vm = PunchPatternDialogViewModel::default();
        vm.punchcard_format = Some(punchcard_format.clone());
        vm.set_all_punch_patterns(all_patterns);
        if self.show(&mut vm) {
            let mut c = lock_controller(&shared);
            if let Some(format) = &vm.punchcard_format
                && *format != punchcard_format
            {
                c.set_punchcard_format(format)?;
            }
            c.set_all_punch_patterns(&vm.all_punch_patterns())?;
        }
        Ok(())
    }

    /// `CustomizeDescriptions`.
    pub fn customize_descriptions(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = {
            let c = lock_controller(&shared);
            let (custom_symbol_texts, custom_symbol_key) = c.get_custom_symbol_text();
            // The order of the properties as in C#: the database first, then the texts and the language.
            let mut vm = CustomSymbolTextDialogViewModel::default();
            vm.use_as_localize_tool = false;
            vm.set_symbol_db(self.symbol_db.clone());
            vm.set_custom_symbol_texts(custom_symbol_texts);
            vm.set_custom_symbol_key(custom_symbol_key);
            vm.set_lang_id(&c.get_description_language());
            vm
        };
        if self.show(&mut vm) {
            vm.commit_current_edits();
            let lang_id = vm.lang_id();
            let mut c = lock_controller(&shared);
            c.set_custom_symbol_text(vm.custom_symbol_texts(), vm.custom_symbol_key(), &lang_id)?;
            if vm.use_as_default_language {
                c.set_default_description_language(&lang_id);
            }
        }
        Ok(())
    }

    /// `CustomizeCourseAppearance`.
    pub fn customize_course_appearance(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = {
            let mut c = lock_controller(&shared);
            let purple = find_purple::get_purple_color(Some(c.map_display()), None);
            let uses_ocad_map = c.map_display().map_type() == MapType::OCAD;
            let mut appearance = c.get_course_appearance();
            if uses_ocad_map && appearance.purple_color_blend != PurpleColorBlend::UpperLowerPurple {
                appearance.map_layer_for_lower_purple = c.get_default_lower_purple_layer();
            }
            let mut vm = CourseAppearanceDialogViewModel::default();
            vm.default_purple_c = purple.cyan;
            vm.default_purple_m = purple.magenta;
            vm.default_purple_y = purple.yellow;
            vm.default_purple_k = purple.black;
            vm.set_uses_ocad_map(uses_ocad_map);
            vm.set_map_layers(c.get_underlying_map_colors());
            vm.set_settings(&appearance);
            vm
        };
        if self.show(&mut vm) {
            lock_controller(&shared).set_course_appearance(&vm.settings())?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // IOF standards commands
    // ---------------------------------------------------------------------------------------------------------

    /// `SetDescriptionStd2004`.
    pub fn set_description_std_2004(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.change_description_standard("2004"))?;
        Ok(())
    }

    /// `SetDescriptionStd2018`.
    pub fn set_description_std_2018(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.change_description_standard("2018"))?;
        Ok(())
    }

    /// `SetMapStd2000`.
    pub fn set_map_std_2000(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.change_map_standard("2000"))?;
        Ok(())
    }

    /// `SetMapStd2017`.
    pub fn set_map_std_2017(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.change_map_standard("2017"))?;
        Ok(())
    }

    /// `SetMapStdSpr2019`.
    pub fn set_map_std_spr_2019(&mut self) -> ControllerResult<()> {
        self.ctl(|c| c.change_map_standard("Spr2019"))?;
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Print area commands
    // ---------------------------------------------------------------------------------------------------------

    /// Opens the owned window of "set print area" and starts the mode (`SetPrintArea`). The end of C#, after
    /// `await dialog.ClosedTask`, runs at idle time when the window has closed.
    fn set_print_area(&mut self, print_area_kind: PrintAreaKind) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        self.menu.setting_print_area = true;
        let rect = lock_controller(&shared).get_current_print_area_rectangle_of_kind(print_area_kind)?;
        self.scroll_map_rectangle_into_view(rect);
        self.set_hide_print_area(true);

        let mut state = SetPrintAreaDialogViewModel::default();
        state.controller = Some(Arc::clone(&shared));
        state.print_area_kind = Some(print_area_kind);
        let vm = Arc::new(Mutex::new(state));
        let holder: crate::main_window::OwnedDialogSlot = Arc::new(Mutex::new(None));
        if let Some(service) = self.dialogs() {
            let view_model: Arc<Mutex<dyn Any + Send>> = vm.clone();
            *holder.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(service.show_owned_dialog(view_model, false));
        }
        // The controller ends the mode by calling `Dispose`, which marks the view model as finished and closes the
        // window (`RequestClose`). It never locks the view model, which the events of the window lock before the
        // controller.
        let closer = Arc::clone(&holder);
        let close: Box<dyn FnOnce() + Send> =
            vm.lock().unwrap_or_else(std::sync::PoisonError::into_inner).make_dispose(move || {
                if let Some(dialog) = closer.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
                    dialog.close();
                }
            });
        let print_area = {
            let mut c = lock_controller(&shared);
            c.begin_set_print_area(print_area_kind, Some(close))?;
            c.get_current_print_area_of_kind(print_area_kind)?
        };
        vm.lock().unwrap_or_else(std::sync::PoisonError::into_inner).set_print_area(&print_area);
        self.print_area_dialog = Some(holder);
        Ok(())
    }

    /// `SetPrintAreaThisPart`.
    pub fn set_print_area_this_part(&mut self) -> ControllerResult<()> {
        self.set_print_area(PrintAreaKind::OnePart)
    }

    /// `SetPrintAreaThisCourse`.
    pub fn set_print_area_this_course(&mut self) -> ControllerResult<()> {
        self.set_print_area(PrintAreaKind::OneCourse)
    }

    /// `SetPrintAreaAllCourses`.
    pub fn set_print_area_all_courses(&mut self) -> ControllerResult<()> {
        self.set_print_area(PrintAreaKind::AllCourses)
    }

    // ---------------------------------------------------------------------------------------------------------
    // Print and export commands
    // ---------------------------------------------------------------------------------------------------------

    fn show_direct_printing_unavailable(&self) {
        warning_message(self.dialogs().as_ref(), ui_text::DIRECT_PRINTING_UNAVAILABLE);
    }

    /// The default paper and margins of the descriptions and punch cards (`BuildDefaultPaperSizeWithMargins`).
    pub fn build_default_paper_size_with_margins(&self) -> PrintingPaperSizeWithMargins {
        let metric = pp_dotnet::culture::is_culture_metric(&self.culture).unwrap_or(true);
        let sizes = printing_standards::standard_paper_sizes();
        let paper_size = sizes[if metric {
            printing_standards::DEFAULT_METRIC_PAPER_SIZE_INDEX
        } else {
            printing_standards::DEFAULT_ENGLISH_PAPER_SIZE_INDEX
        }]
        .clone();
        let margin = if metric {
            printing_standards::DEFAULT_DESCRIPTIONS_METRIC_MARGIN_IN_HUNDREDTHS
        } else {
            printing_standards::DEFAULT_DESCRIPTIONS_ENGLISH_MARGIN_IN_HUNDREDTHS
        };
        PrintingPaperSizeWithMargins::new(paper_size, PrintingMarginSize::uniform(margin as f32))
    }

    fn pdf_save_vm(file_name: Option<&str>) -> FileSaveViewModel {
        FileSaveViewModel {
            file_filters: ui_text::PDF_FILTER().to_string(),
            file_filter_index: 1,
            default_extension: "pdf".to_string(),
            show_overwrite_prompt: true,
            initial_directory: directory_name(file_name),
            ..FileSaveViewModel::default()
        }
    }

    fn file_name(&self) -> Option<String> {
        self.controller.as_ref().and_then(|s| lock_controller(s).file_name().map(str::to_string))
    }

    /// `PrintDescriptions`.
    pub fn print_descriptions(&mut self) {
        let Some(shared) = self.shared() else {
            return;
        };
        let Some(document_printing) = self.services.document_printing.clone() else {
            self.show_direct_printing_unavailable();
            return;
        };
        let mut vm = PrintDescriptionsDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            is_pdf_creation: false,
            document_printing: Some(Arc::clone(&document_printing)),
            paper_size_with_margins: Some(
                self.desc_paper_size_with_margins
                    .clone()
                    .unwrap_or_else(|| self.build_default_paper_size_with_margins()),
            ),
            culture: self.culture.clone(),
            ..PrintDescriptionsDialogViewModel::default()
        };
        let previous = self.desc_print_settings.clone().unwrap_or_default();
        with_event_db(&shared, |db| vm.set_settings(db, &previous));
        if !self.show(&mut vm) {
            return;
        }
        self.desc_print_settings = Some(with_event_db(&shared, |db| vm.settings(db)));
        self.desc_paper_size_with_margins = vm.paper_size_with_margins;
        let (Some(settings), Some(paper)) =
            (self.desc_print_settings.clone(), self.desc_paper_size_with_margins.clone())
        else {
            return;
        };
        lock_controller(&shared).print_to_printer(&*document_printing, ColorModel::RGB, |c, target| {
            c.print_descriptions(target, &settings, &paper)
        });
    }

    /// `CreateDescriptionPdf`.
    pub fn create_description_pdf(&mut self) {
        let Some(shared) = self.shared() else {
            return;
        };
        let mut vm = PrintDescriptionsDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            is_pdf_creation: true,
            paper_size_with_margins: Some(
                self.desc_paper_size_with_margins
                    .clone()
                    .unwrap_or_else(|| self.build_default_paper_size_with_margins()),
            ),
            culture: self.culture.clone(),
            ..PrintDescriptionsDialogViewModel::default()
        };
        let previous = self.desc_print_settings.clone().unwrap_or_default();
        with_event_db(&shared, |db| vm.set_settings(db, &previous));
        if !self.show(&mut vm) {
            return;
        }
        let mut save_vm = Self::pdf_save_vm(self.file_name().as_deref());
        if !self.show(&mut save_vm) {
            return;
        }
        let Some(file) = save_vm.selected_file else {
            return;
        };
        self.desc_print_settings = Some(with_event_db(&shared, |db| vm.settings(db)));
        self.desc_paper_size_with_margins = vm.paper_size_with_margins;
        if let (Some(settings), Some(paper)) = (&self.desc_print_settings, &self.desc_paper_size_with_margins) {
            lock_controller(&shared).create_descriptions_pdf(settings, paper, &file);
        }
    }

    fn punches_vm(&self, shared: &SharedController, is_pdf_creation: bool) -> PrintPunchesDialogViewModel {
        let mut settings = self.punch_print_settings.clone().unwrap_or_default();
        settings.count = 1;
        let mut vm = PrintPunchesDialogViewModel {
            controller: Some(Arc::clone(shared)),
            is_pdf_creation,
            document_printing: if is_pdf_creation { None } else { self.services.document_printing.clone() },
            paper_size_with_margins: Some(
                self.punch_paper_size_with_margins
                    .clone()
                    .unwrap_or_else(|| self.build_default_paper_size_with_margins()),
            ),
            punchcard_format: Some(lock_controller(shared).get_punchcard_format()),
            culture: self.culture.clone(),
            ..PrintPunchesDialogViewModel::default()
        };
        with_event_db(shared, |db| vm.set_settings(db, &settings));
        vm
    }

    fn apply_punchcard_format(
        shared: &SharedController,
        vm: &PrintPunchesDialogViewModel,
        before: &Option<pp_core::event_db::PunchcardFormat>,
    ) -> ControllerResult<()> {
        if let Some(format) = &vm.punchcard_format
            && Some(format) != before.as_ref()
        {
            lock_controller(shared).set_punchcard_format(format)?;
        }
        Ok(())
    }

    /// `PrintPunchCards`.
    pub fn print_punch_cards(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let Some(document_printing) = self.services.document_printing.clone() else {
            self.show_direct_printing_unavailable();
            return Ok(());
        };
        let mut vm = self.punches_vm(&shared, false);
        let before = vm.punchcard_format.clone();
        if !self.show(&mut vm) {
            return Ok(());
        }
        Self::apply_punchcard_format(&shared, &vm, &before)?;
        self.punch_print_settings = Some(with_event_db(&shared, |db| vm.settings(db)));
        self.punch_paper_size_with_margins = vm.paper_size_with_margins;
        let (Some(settings), Some(paper)) =
            (self.punch_print_settings.clone(), self.punch_paper_size_with_margins.clone())
        else {
            return Ok(());
        };
        lock_controller(&shared).print_to_printer(&*document_printing, ColorModel::RGB, |c, target| {
            c.print_punches(target, &settings, &paper, None)
        });
        Ok(())
    }

    /// `CreatePunchcardPdf`.
    pub fn create_punchcard_pdf(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = self.punches_vm(&shared, true);
        let before = vm.punchcard_format.clone();
        if !self.show(&mut vm) {
            return Ok(());
        }
        Self::apply_punchcard_format(&shared, &vm, &before)?;
        let mut save_vm = Self::pdf_save_vm(self.file_name().as_deref());
        if !self.show(&mut save_vm) {
            return Ok(());
        }
        let Some(file) = save_vm.selected_file else {
            return Ok(());
        };
        self.punch_print_settings = Some(with_event_db(&shared, |db| vm.settings(db)));
        self.punch_paper_size_with_margins = vm.paper_size_with_margins;
        if let (Some(settings), Some(paper)) = (&self.punch_print_settings, &self.punch_paper_size_with_margins) {
            lock_controller(&shared).create_punches_pdf(settings, paper, &file);
        }
        Ok(())
    }

    /// `PrintCourses`.
    pub fn print_courses(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let Some(document_printing) = self.services.document_printing.clone() else {
            self.show_direct_printing_unavailable();
            return Ok(());
        };
        if !self.check_for_non_renderable_objects(false, true) {
            return Ok(());
        }
        let mut settings = self.course_print_settings.clone().unwrap_or_default();
        settings.count = 1;
        let mut vm = PrintCoursesDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            document_printing: Some(Arc::clone(&document_printing)),
            show_merge_parts: lock_controller(&shared).any_multipart(),
            ..PrintCoursesDialogViewModel::default()
        };
        with_event_db(&shared, |db| vm.set_settings(db, &settings));
        if !self.show(&mut vm) {
            return Ok(());
        }
        self.course_print_settings = Some(with_event_db(&shared, |db| vm.settings(db)));
        let Some(settings) = self.course_print_settings.clone() else {
            return Ok(());
        };
        lock_controller(&shared).print_to_printer(&*document_printing, settings.printing_color_model, |c, target| {
            c.print_courses(target, &settings)
        });
        Ok(())
    }

    /// Shows the overwriting files dialog when needed; false to go back to the settings dialog.
    fn confirm_overwriting(&self, files: Vec<String>) -> bool {
        if files.is_empty() {
            return true;
        }
        let mut vm = OverwritingFilesDialogViewModel { filenames: files };
        self.show(&mut vm)
    }

    /// `CreateCoursePdf`.
    pub fn create_course_pdf(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        if !self.check_for_non_renderable_objects(false, true) {
            return Ok(());
        }
        let (is_pdf_map, file_name, any_multipart) = {
            let c = lock_controller(&shared);
            (c.map_type() == MapType::PDF, c.file_name().map(str::to_string), c.any_multipart())
        };
        let mut settings = match &self.course_pdf_settings {
            Some(previous) => previous.clone(),
            None => CoursePdfSettings {
                file_directory: true,
                map_directory: false,
                output_directory: directory_name(file_name.as_deref()).unwrap_or_default(),
                ..CoursePdfSettings::default()
            },
        };
        if is_pdf_map {
            settings.crop_large_print_area = true;
        }
        let mut vm = CreatePdfCoursesDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            show_merge_parts: any_multipart,
            enable_change_cropping: !is_pdf_map,
            ..CreatePdfCoursesDialogViewModel::default()
        };
        with_event_db(&shared, |db| vm.set_settings(db, &settings));
        while self.show(&mut vm) {
            let mut chosen = with_event_db(&shared, |db| vm.settings(db));
            let overwriting = lock_controller(&shared).overwriting_pdf_files(&mut chosen)?;
            if !self.confirm_overwriting(overwriting) {
                continue;
            }
            self.course_pdf_settings = Some(chosen.clone());
            lock_controller(&shared).create_course_pdfs(&mut chosen);
            break;
        }
        Ok(())
    }

    /// `CreateOcadFiles`.
    pub fn create_ocad_files(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        if !self.map_display_attached() {
            return Ok(());
        }
        let (mut settings, restrict_to_kind, title) = {
            let mut c = lock_controller(&shared);
            let output_directory = directory_name(c.file_name()).unwrap_or_default();
            let appearance = c.get_course_appearance();
            let title = c.create_ocad_files_text(false);
            let display = c.map_display();
            let is_ocad = display.map_type() == MapType::OCAD;
            let restrict_to_kind = if is_ocad { display.map_version().kind } else { MapFileFormatKind::None };
            let mut settings = match &self.ocad_creation_settings_previous {
                Some(previous) => {
                    let mut settings = previous.clone();
                    if restrict_to_kind != MapFileFormatKind::None && restrict_to_kind != previous.file_format.kind {
                        settings.file_format = display.map_version();
                    }
                    settings
                }
                None => OcadCreationSettings {
                    file_directory: true,
                    map_directory: false,
                    output_directory: output_directory.clone(),
                    file_format: if is_ocad {
                        display.map_version()
                    } else {
                        MapFileFormat::new(MapFileFormatKind::Ocad, 8)
                    },
                    ..OcadCreationSettings::default()
                },
            };
            let purple = find_purple::get_purple_color(Some(display), Some(&appearance));
            settings.color_ocad_id = purple.ocad_id;
            settings.cyan = purple.cyan;
            settings.magenta = purple.magenta;
            settings.yellow = purple.yellow;
            settings.black = purple.black;
            settings.purple_overprint = purple.overprint;
            (settings, restrict_to_kind, title)
        };
        let mut vm = CreateOcadFilesDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            restrict_to_format: restrict_to_kind,
            dialog_title: title,
            ..CreateOcadFilesDialogViewModel::default()
        };
        with_event_db(&shared, |db| vm.set_settings(db, &settings));
        while self.show(&mut vm) {
            settings = with_event_db(&shared, |db| vm.settings(db));
            let overwriting = lock_controller(&shared).overwriting_ocad_files(&mut settings)?;
            if !self.confirm_overwriting(overwriting) {
                continue;
            }
            let warnings = lock_controller(&shared).ocad_files_warnings(&mut settings);
            for warning in warnings {
                warning_message(self.dialogs().as_ref(), &warning);
            }
            self.ocad_creation_settings_previous = Some(settings.clone());
            let created = lock_controller(&shared).create_ocad_files(&mut settings);
            // The C# offers to install the fonts (`CheckAndAskToInstallRobotoFonts`); here the user is told, once.
            if created && !self.roboto_fonts_told && lock_controller(&shared).should_install_roboto_fonts() {
                self.roboto_fonts_told = true;
                warning_message(self.dialogs().as_ref(), pp_core::misc_text::ROBOTO_FONTS_MISSING());
            }
            break;
        }
        Ok(())
    }

    /// `CreateImageFiles`.
    pub fn create_image_files(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (file_name, world_file_enabled) = {
            let c = lock_controller(&shared);
            (c.file_name().map(str::to_string), c.bitmap_files_can_create_world_file())
        };
        let mut settings = match &self.bitmap_creation_settings_previous {
            Some(previous) => previous.clone(),
            None => pp_core::bitmap_creation::BitmapCreationSettings {
                file_directory: true,
                map_directory: false,
                output_directory: directory_name(file_name.as_deref()).unwrap_or_default(),
                dpi: 200.0,
                color_model: ColorModel::CMYK,
                exported_bitmap_kind: pp_core::bitmap_creation::BitmapKind::Png,
                ..Default::default()
            },
        };
        if !world_file_enabled {
            settings.world_file = false;
        }
        let mut vm = CreateImageFilesDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            world_file_enabled,
            ..CreateImageFilesDialogViewModel::default()
        };
        with_event_db(&shared, |db| vm.set_settings(db, &settings));
        while self.show(&mut vm) {
            let mut chosen = with_event_db(&shared, |db| vm.settings(db));
            let overwriting = lock_controller(&shared).overwriting_bitmap_files(&mut chosen)?;
            if !self.confirm_overwriting(overwriting) {
                continue;
            }
            self.bitmap_creation_settings_previous = Some(chosen.clone());
            lock_controller(&shared).create_bitmap_files(&mut chosen);
            break;
        }
        Ok(())
    }

    /// `CreateRouteGadgetFiles`.
    pub fn create_route_gadget_files(&mut self) {
        let Some(shared) = self.shared() else {
            return;
        };
        let file_name = lock_controller(&shared).file_name().map(str::to_string);
        let settings = match &self.route_gadget_creation_settings_previous {
            Some(previous) => previous.clone(),
            None => pp_core::dialog_settings::RouteGadgetCreationSettings {
                file_directory: true,
                map_directory: false,
                output_directory: directory_name(file_name.as_deref()).unwrap_or_default(),
                file_base_name: file_stem_of(file_name.as_deref()),
                ..Default::default()
            },
        };
        let mut vm = CreateRouteGadgetDialogViewModel::default();
        vm.set_settings(&settings);
        while self.show(&mut vm) {
            let chosen = vm.settings();
            let overwriting = lock_controller(&shared).overwriting_route_gadget_files(&chosen);
            if !self.confirm_overwriting(overwriting) {
                continue;
            }
            self.route_gadget_creation_settings_previous = Some(chosen.clone());
            lock_controller(&shared).create_route_gadget_files(&chosen);
            break;
        }
    }

    /// Creates the files for Livelox: the image of the map, the courses in IOF XML and a PDF of each course.
    pub fn create_livelox_files(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (file_name, map_scale) = {
            let c = lock_controller(&shared);
            (c.file_name().map(str::to_string), c.map_scale())
        };
        let settings = match &self.livelox_creation_settings_previous {
            Some(previous) => previous.clone(),
            None => pp_core::dialog_settings::LiveloxCreationSettings {
                file_directory: true,
                map_directory: false,
                output_directory: directory_name(file_name.as_deref()).unwrap_or_default(),
                file_base_name: format!("{}-Livelox", file_stem_of(file_name.as_deref())),
                resolution: pp_core::export_livelox::default_resolution(map_scale),
            },
        };
        let mut vm = CreateLiveloxDialogViewModel::default();
        vm.set_settings(&settings);
        while self.show(&mut vm) {
            let chosen = vm.settings();
            let overwriting = lock_controller(&shared).overwriting_livelox_files(&chosen)?;
            if !self.confirm_overwriting(overwriting) {
                continue;
            }
            self.livelox_creation_settings_previous = Some(chosen.clone());
            lock_controller(&shared).create_livelox_files(&chosen);
            break;
        }
        Ok(())
    }

    /// `CreateXml`.
    pub fn create_xml(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        if !self.map_display_attached() {
            return Ok(());
        }
        // Both versions have the extension "xml" and the file dialog of the system does not tell which of its filters
        // was chosen, so the version is asked before (Yes, the default, is 3.0; No is 2.0.3), and the file dialog only
        // shows the filter of that version.
        let filters: Vec<&str> = ui_text::SAVE_XML_FILE_DIALOG_FILTER().split('|').collect();
        let filter_name = |i: usize| filters.get(i).copied().unwrap_or_default();
        let question = format!(
            "{}\n\n{}: {}\n{}: {}",
            pp_core::textos::ui("CreateRouteGadget_labelIofXml_Text", "IOF XML Version:"),
            pp_core::textos::ui("YesButton", "Yes"),
            filter_name(0),
            pp_core::textos::ui("NoButton", "No"),
            filter_name(2),
        );
        let (version, version_name) = match yes_no_cancel_question(self.dialogs().as_ref(), &question, true) {
            YesNoCancel::Yes => (3, filter_name(0)),
            YesNoCancel::No => (2, filter_name(2)),
            YesNoCancel::Cancel | YesNoCancel::None => return Ok(()),
        };
        let file_name = lock_controller(&shared).file_name().map(str::to_string).unwrap_or_default();
        let xml_file_name = Path::new(&file_name).with_extension("xml").to_string_lossy().into_owned();
        let mut vm = FileSaveViewModel {
            title: Some(ui_text::SAVE_XML_FILE_DIALOG_TITLE().to_string()),
            file_filters: format!("{version_name}|*.xml"),
            file_filter_index: 1,
            default_extension: "xml".to_string(),
            show_overwrite_prompt: true,
            initial_directory: directory_name(Some(&xml_file_name)),
            suggested_file_name: file_name_of(Some(&xml_file_name)),
            selected_file: None,
        };
        if !self.show(&mut vm) {
            return Ok(());
        }
        let Some(file) = vm.selected_file else {
            return Ok(());
        };
        let mut c = lock_controller(&shared);
        let bounds = c.map_display().map_bounds();
        c.export_xml(&file, bounds, version)?;
        Ok(())
    }

    /// `CreateGpx`.
    pub fn create_gpx(&mut self) {
        let Some(shared) = self.shared() else {
            return;
        };
        let (ok, message) = lock_controller(&shared).can_export_gpx_or_kml();
        if !ok {
            error_message(self.dialogs().as_ref(), &message);
            return;
        }
        let mut vm =
            CreateGpxDialogViewModel { controller: Some(Arc::clone(&shared)), ..CreateGpxDialogViewModel::default() };
        vm.set_settings(&self.gpx_creation_settings_previous.clone().unwrap_or_default());
        if !self.show(&mut vm) {
            return;
        }
        let gpx_settings = vm.settings();
        let mut save_vm = FileSaveViewModel {
            file_filters: ui_text::GPX_FILTER().to_string(),
            file_filter_index: 1,
            default_extension: "gpx".to_string(),
            show_overwrite_prompt: true,
            initial_directory: directory_name(self.file_name().as_deref()),
            ..FileSaveViewModel::default()
        };
        if !self.show(&mut save_vm) {
            return;
        }
        let Some(file) = save_vm.selected_file else {
            return;
        };
        self.gpx_creation_settings_previous = Some(gpx_settings.clone());
        lock_controller(&shared).export_gpx(&file, &gpx_settings);
    }

    /// `CreateKmlFiles`.
    pub fn create_kml_files(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let (ok, message) = lock_controller(&shared).can_export_gpx_or_kml();
        if !ok {
            error_message(self.dialogs().as_ref(), &message);
            return Ok(());
        }
        let settings = match &self.export_kml_settings_previous {
            Some(previous) => previous.clone(),
            None => pp_core::export_kml::ExportKmlSettings {
                file_directory: true,
                map_directory: false,
                output_directory: directory_name(self.file_name().as_deref()).unwrap_or_default(),
                ..Default::default()
            },
        };
        let mut vm = CreateKmlFilesDialogViewModel {
            controller: Some(Arc::clone(&shared)),
            ..CreateKmlFilesDialogViewModel::default()
        };
        with_event_db(&shared, |db| vm.set_settings(db, &settings));
        while self.show(&mut vm) {
            let mut chosen = with_event_db(&shared, |db| vm.settings(db));
            let overwriting = lock_controller(&shared).overwriting_kml_files(&mut chosen)?;
            if !self.confirm_overwriting(overwriting) {
                continue;
            }
            self.export_kml_settings_previous = Some(chosen.clone());
            lock_controller(&shared).create_kml_files(&mut chosen);
            break;
        }
        Ok(())
    }

    /// `PublishToLivelox`: compiled out in the C# of the new interface (PORTING); not in the menus.
    pub fn publish_to_livelox(&mut self) {}

    // ---------------------------------------------------------------------------------------------------------
    // Report commands
    // ---------------------------------------------------------------------------------------------------------

    fn show_report(
        &mut self,
        menu_caption: Option<&str>,
        help_page: &str,
        create: impl FnOnce(&mut Reports, &pp_core::event_db::EventDB) -> pp_core::reports::ReportResult<String>,
    ) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let body = {
            let c = lock_controller(&shared);
            let mut reports = Reports::new(&self.culture);
            create(&mut reports, c.event_db()).map_err(|e| ControllerError(e.to_string()))?
        };
        let mut vm = ReportDialogViewModel {
            report_title: remove_access_key_marker(menu_caption),
            report_body: body,
            help_page: help_page.to_string(),
        };
        self.show(&mut vm);
        Ok(())
    }

    /// `ShowCourseSummary`.
    pub fn show_course_summary(&mut self, menu_caption: Option<&str>) -> ControllerResult<()> {
        self.show_report(menu_caption, "ReportsCourseSummary.htm", |r, db| r.create_course_summary_report(db))
    }

    /// `ShowControlCrossref`.
    pub fn show_control_crossref(&mut self, menu_caption: Option<&str>) -> ControllerResult<()> {
        self.show_report(menu_caption, "ReportsControlCrossReference.htm", |r, db| r.create_cross_reference_report(db))
    }

    /// `ShowControlAndLegLoad`.
    pub fn show_control_and_leg_load(&mut self, menu_caption: Option<&str>) -> ControllerResult<()> {
        self.show_report(menu_caption, "ReportsControlAndLegLoad.htm", |r, db| r.create_load_report(db))
    }

    /// `ShowLegLengths`.
    pub fn show_leg_lengths(&mut self, menu_caption: Option<&str>) -> ControllerResult<()> {
        self.show_report(menu_caption, "ReportsLegLengths.htm", |r, db| r.create_leg_length_report(db))
    }

    /// `ShowEventAudit`.
    pub fn show_event_audit(&mut self, menu_caption: Option<&str>) -> ControllerResult<()> {
        self.show_report(menu_caption, "ReportsEventAudit.htm", |r, db| r.create_event_audit_report(db))
    }

    // ---------------------------------------------------------------------------------------------------------
    // Help and web commands
    // ---------------------------------------------------------------------------------------------------------

    /// `HelpContents`.
    pub fn help_contents(&mut self) {
        if let Some(launcher) = &self.services.website_launcher {
            launcher.show_help_topic("index.html");
        }
    }

    /// The translation of the help web site is a URL (`TranslatedWebSiteExists`).
    pub fn translated_web_site_exists(&self) -> bool {
        ui_text::TRANSLATED_HELP_WEB_SITE().starts_with('h')
    }

    /// `HelpTranslated`.
    pub fn help_translated(&mut self) {
        if self.translated_web_site_exists()
            && let Some(launcher) = &self.services.website_launcher
        {
            launcher.show_website(ui_text::TRANSLATED_HELP_WEB_SITE());
        }
    }

    /// `OpenMainWebSite`.
    pub fn open_main_web_site(&mut self) {
        if let Some(launcher) = &self.services.website_launcher {
            launcher.show_website("http://purple-pen.org");
        }
    }

    /// `OpenSupportWebSite`.
    pub fn open_support_web_site(&mut self) {
        if let Some(launcher) = &self.services.website_launcher {
            launcher.show_website("https://discuss.purple-pen.org");
        }
    }

    /// Checks the GitHub releases for a newer version (new in Rust; the C# checked at start only): asks the
    /// application, which runs the check on its own thread ([`MainWindowViewModel::check_for_updates_requested`]).
    pub fn check_for_updates(&mut self) {
        self.check_for_updates_requested = true;
    }

    /// Installs a downloaded update: closes the file (asking whether to save), starts the installation of the file for
    /// the installation of this program ([`crate::installation`]) and asks the window to close; the program starts
    /// again once installed. `Ok(false)` when the user cancelled.
    pub fn install_update(&mut self, installer: &std::path::Path) -> Result<bool, crate::updater::UpdateError> {
        if let Some(shared) = self.shared()
            && !lock_controller(&shared).try_close_file()
        {
            return Ok(false);
        }
        crate::installation::install(&crate::installation::current(), installer)?;
        self.exit_requested = true;
        Ok(true)
    }

    /// `OpenDonateWebSite`.
    pub fn open_donate_web_site(&mut self) {
        if let Some(launcher) = &self.services.website_launcher {
            launcher.show_website("http://purple-pen.org#donate");
        }
    }

    /// Not running on macOS (`IsNotMacOS`): there the application menu has these items.
    pub fn is_not_mac_os(&self) -> bool {
        !cfg!(target_os = "macos")
    }

    /// `ShowAboutDialog`.
    pub fn show_about_dialog(&mut self) {
        let mut vm = AboutDialogViewModel::new();
        self.show(&mut vm);
    }

    /// `ShowSwitchLanguageDialog`. The question about the language of the descriptions names the languages by
    /// their codes (C#: `CultureInfo.NativeName`, which the port does not have).
    pub fn show_switch_language_dialog(&mut self) -> ControllerResult<()> {
        let Some(ui_language) = self.services.ui_language.clone() else {
            return Ok(());
        };
        let mut vm = SwitchLanguageDialogViewModel::new(
            &ui_language.language_code(),
            SwitchLanguageDialogViewModel::create_languages_of_texts(),
        );
        if !self.show(&mut vm) {
            return Ok(());
        }
        let Some(new_culture) = vm.selected_language else {
            return Ok(());
        };
        ui_language.set_language_code(&new_culture);
        if let Some(shared) = self.shared() {
            let (description_language, has_language) = {
                let c = lock_controller(&shared);
                (c.get_description_language(), c.has_description_language(&new_culture))
            };
            if description_language != new_culture && has_language {
                let question = ui_text::CHANGE_DESCRIPTION_LANGUAGE()
                    .replace("{0}", &description_language)
                    .replace("{1}", &new_culture);
                if yes_no_question(self.dialogs().as_ref(), &question, true) {
                    let mut c = lock_controller(&shared);
                    c.set_description_language(&new_culture)?;
                    c.set_default_description_language(&new_culture);
                }
            }
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------------------------
    // Localization and debug commands
    // ---------------------------------------------------------------------------------------------------------

    /// `AddDescriptionLanguage`: compiled out in the C# of the new interface (PORTING).
    pub fn add_description_language(&mut self) {}

    /// `AddTranslatedTexts`: the custom symbol text dialog as localization tool.
    pub fn add_translated_texts(&mut self) -> ControllerResult<()> {
        let Some(shared) = self.shared() else {
            return Ok(());
        };
        let mut vm = CustomSymbolTextDialogViewModel::default();
        vm.use_as_localize_tool = true;
        vm.set_symbol_db(self.symbol_db.clone());
        vm.set_lang_id(&lock_controller(&shared).get_description_language());
        if self.show(&mut vm) {
            vm.commit_current_edits();
            let mut c = lock_controller(&shared);
            c.add_description_texts(&vm.description_texts(), &vm.symbol_name_list())?;
            c.set_description_language(&vm.lang_id())?;
        }
        Ok(())
    }

    /// `MergeSymbols`: compiled out in the C# of the new interface (PORTING).
    pub fn merge_symbols(&mut self) {}

    /// `ShowMissingTranslations`: compiled out in the C# of the new interface (PORTING).
    pub fn show_missing_translations(&mut self) {}

    /// `TriggerCrash`: a deliberate crash, to test the crash report (C#: a division by zero).
    pub fn trigger_crash(&mut self) {
        panic!("Attempted to divide by zero.");
    }
}
