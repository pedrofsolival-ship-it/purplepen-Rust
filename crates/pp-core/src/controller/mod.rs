// Copyright (c) 2006-2008, Peter Golde
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
// 1. Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright
// notice, this list of conditions and the following disclaimer in the
// documentation and/or other materials provided with the distribution.
//
// 3. Neither the name of Peter Golde, nor "Purple Pen", nor the names
// of its contributors may be used to endorse or promote products
// derived from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
// CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
// WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
// NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
// USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
// OF SUCH DAMAGE.

//! `Controller.cs` (phase 5, batch 5.2a): the controller, which cooperates with the user interface and the
//! selection manager to run the application and carries out its commands.
//!
//! The port is split in three files: this one (state, files, maps, selection, modes, undo and the interfaces
//! `IUserInterface` and `ICommandMode`), [`commands`] (the editing commands) and [`exports`] (printing, PDF and
//! the exports). Each method names the C# member it mirrors.
//!
//! Architecture (see the report of batch 5.2a):
//! - The event, the map display, the symbol database and the file name are kept by an
//!   [`ExportController`] (phase 3, batch 16c), the document of the controller; the exports and printing of
//!   phases 3 and 4 work on it unchanged.
//! - The user interface is the trait [`UserInterface`]; the other services (PDF writer, printing, dialogs,
//!   theme, language, web browser) come in [`Services`].
//! - The asynchronous methods of C# are synchronous: the user interface answers questions before returning
//!   (an egui interface runs the controller on a worker thread that waits for the answer, or uses blocking
//!   message boxes). Progress and cancellation go through `ShowProgressDialog`/`UpdateProgressDialog`.
//! - The commands that C# reports with `HandleExceptions` return `bool` and post the message box, as in C#.
//!   The other commands return a [`ControllerResult`]: their errors are the exceptions that the C# lets escape.
//! - The command modes are `Box<dyn CommandMode>` ([`CommandMode`]). A mode receives the controller in each call
//!   instead of keeping a reference to it; while it handles a call it is taken out of the controller, and a mode
//!   change it asks for takes effect when the call returns (C#: at once). The modes and the `Begin...Mode`
//!   commands that create them are in [`modes`] (batch 5.2b).
//!
//! Deviations:
//! - `FindMissingMapFile` of the user interface returns the new map file instead of calling `ChangeMapFile` on
//!   the controller itself (no reference from the interface to the controller).
//! - The undoable change of the description standard of the symbol database (`DescriptionStandardChange`) is
//!   replaced by setting the standard of the symbol database from the event after each undo and redo; the
//!   standard of the event changes with the descriptions in the same command.
//! - `Debug.Assert` and the `eventDB.Validate()` of debug builds are not reproduced.
//! - The user settings are saved best effort: a failed save does not abort loading (C#: the exception escapes).

pub mod align;
pub mod clipboard;
pub mod commands;
pub mod exports;
pub mod item_geometry;
pub mod map_crop;
pub mod modes;
pub mod multi_select;
pub mod route_choices;
pub mod smart_guides;

pub use modes::DefaultMode;

use crate::change_event::{self, ChangeResult};
use crate::course_layout::CourseLayout;
use crate::course_obj::MousePointerShape;
use crate::course_view::CourseViewKind;
use crate::description_formatter::DescriptionLine;
use crate::event_db::{
    ControlPointKind, Course, CourseDesignator, Event, EventDB, EventStores, ItemScaling, MapType, PartOptions,
    PrintArea, PurpleColorBlend, Special, VariationInfo,
};
use crate::export_driver::ExportController;
use crate::geometry::{PointF, RectangleF};
use crate::highlights::MapViewerHighlight;
use crate::map_display::MapDisplay;
use crate::misc_text;
use crate::object_store::Id;
use crate::query_event;
use crate::selection_describer::{self, TextFormat, TextPart};
use crate::selection_info::SelectionInfo;
use crate::selection_mgr::{SelectionMgr, SelectionMgrRef};
use crate::event_db::rust_only::{self, RustOnlyData};
use crate::services::Services;
use crate::symbol_db::SymbolDB;
use crate::undo::UndoMgr;
use crate::user_settings::UserSettings;
use crate::util;
use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::SystemTime;

pub use crate::command_name_text;

/// The maximum total number of variations of a course (`maxTotalVariationsAllowed`).
const MAX_TOTAL_VARIATIONS_ALLOWED: i32 = 3000;

// ---------------------------------------------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------------------------------------------

/// An error of the controller: the message of the exception that the C# lets escape.
///
/// Any error of the data core converts into it with `?`. It does not implement [`std::error::Error`] itself, so
/// that the conversion can be generic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerError(pub String);

impl fmt::Display for ControllerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<E: std::error::Error> From<E> for ControllerError {
    fn from(e: E) -> ControllerError {
        ControllerError(e.to_string())
    }
}

impl ControllerError {
    /// `ArgumentOutOfRangeException` of a parameter.
    pub fn argument_out_of_range(parameter: &str) -> ControllerError {
        ControllerError(format!("Specified argument was out of the range of valid values. (Parameter '{parameter}')"))
    }

    /// `IndexOutOfRangeException`.
    pub fn index_out_of_range() -> ControllerError {
        ControllerError("Index was outside the bounds of the array.".to_string())
    }

    /// `InvalidCastException`.
    pub fn invalid_cast() -> ControllerError {
        ControllerError("Specified cast is not valid.".to_string())
    }

    /// `NullReferenceException`.
    pub fn null_reference() -> ControllerError {
        ControllerError("Object reference not set to an instance of an object.".to_string())
    }

    /// `InvalidOperationException` with a message.
    pub fn invalid_operation(message: &str) -> ControllerError {
        ControllerError(message.to_string())
    }
}

/// The result of a controller command.
pub type ControllerResult<T> = Result<T, ControllerError>;

// ---------------------------------------------------------------------------------------------------------------
// The interfaces and small types of Controller.cs
// ---------------------------------------------------------------------------------------------------------------

/// Which pane the user interacts in (`Pane`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pane {
    /// The map.
    Map,
    /// The topology.
    Topology,
}

/// The answer to a question (`YesNoCancel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum YesNoCancel {
    /// No answer (the default answer in the test interface).
    #[default]
    None,
    /// Yes.
    Yes,
    /// No.
    No,
    /// Cancel.
    Cancel,
}

impl YesNoCancel {
    /// The name in lower case (`ToString().ToLower()`).
    pub fn lower_name(self) -> &'static str {
        match self {
            YesNoCancel::None => "none",
            YesNoCancel::Yes => "yes",
            YesNoCancel::No => "no",
            YesNoCancel::Cancel => "cancel",
        }
    }
}

/// The status of a contextual command (`CommandStatus`); ordered as in C#.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CommandStatus {
    /// Don't show the command.
    Hidden,
    /// Show the command as disabled.
    Disabled,
    /// Show the command as enabled.
    Enabled,
}

impl CommandStatus {
    /// The larger of two statuses (`CommandStatusExtensions.Combine`).
    pub fn combine(self, other: CommandStatus) -> CommandStatus {
        self.max(other)
    }
}

/// What a mouse button press starts (`DragAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DragAction {
    /// Nothing.
    None,
    /// Suppress the click.
    SuppressClick,
    /// Pan the map.
    MapPan,
    /// Drag at once.
    ImmediateDrag,
    /// Drag after a small move.
    DelayedDrag,
    /// Pan the map after a small move.
    DelayedMapPan,
}

/// A mouse button (`PointerButton`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerButton {
    /// Left.
    Left,
    /// Right.
    Right,
    /// Middle.
    Middle,
}

/// The kinds of mouse actions (`PointerAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerAction {
    /// A mouse button pressed down.
    Down,
    /// The mouse moved.
    Move,
    /// The mouse dragged with a button down (with and after `Move`, if dragging is enabled).
    Drag,
    /// The button released (dragging disabled).
    Up,
    /// The button released (dragging enabled).
    DragEnd,
    /// The button released after little or no movement.
    Click,
    /// A drag started but the mouse was taken away before it finished.
    DragCancel,
    /// The mouse hovers some time without moving.
    Hover,
}

/// The file type of the export of relay variations (`VariationExportFileType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariationExportFileType {
    /// IOF XML.
    Xml,
    /// Comma-separated values.
    Csv,
}

/// What was changed in the description panel (`DescriptionChangeKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DescriptionChangeKind {
    /// Nothing.
    None,
    /// The primary title.
    Title,
    /// The secondary title.
    SecondaryTitle,
    /// The course name.
    CourseName,
    /// The climb box of the course.
    Climb,
    /// The length box of the course.
    Length,
    /// The score box of a control (column A on a score course).
    Score,
    /// The code box of a control (column B).
    Code,
    /// Another box (C to H) of a control.
    DescriptionBox,
    /// A directive.
    Directive,
    /// A line of the symbol key.
    Key,
    /// A text line.
    TextLine,
}

/// The new value of a box of the description (`object newValue` of `DescriptionChange`).
#[derive(Debug, Clone)]
pub enum DescriptionValue {
    /// `null`.
    Null,
    /// A text.
    Text(String),
    /// A symbol.
    Symbol(Arc<crate::symbol_db::Symbol>),
}

/// Which print area (`PrintAreaKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrintAreaKind {
    /// All courses.
    AllCourses,
    /// One course.
    OneCourse,
    /// One part of a course.
    OnePart,
}

/// The status of undo and redo (`UndoStatus`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UndoStatus {
    /// There is a command to undo (`CanUndo`).
    pub can_undo: bool,
    /// There is a command to redo (`CanRedo`).
    pub can_redo: bool,
    /// The name of the command to undo (`UndoName`).
    pub undo_name: Option<String>,
    /// The name of the command to redo (`RedoName`).
    pub redo_name: Option<String>,
}

/// The new map file chosen by the user for a missing map (the call of `ChangeMapFile` in `FindMissingMapFile`).
#[derive(Debug, Clone, PartialEq)]
pub struct NewMapFile {
    /// The map type.
    pub map_type: MapType,
    /// The map file.
    pub map_file_name: String,
    /// The map scale.
    pub scale: f32,
    /// The resolution of a bitmap map.
    pub dpi: f32,
}

/// An action that the user interface runs later on its thread, with itself (`PostDelayedAction`).
pub type DelayedAction = Box<dyn FnOnce(&mut dyn UserInterface) + Send>;

/// The user interface, which test code can implement to test the application without one (`IUserInterface`).
/// The asynchronous methods of C# are synchronous: they return the answer of the user.
pub trait UserInterface: Send {
    /// Called with the symbol database when the controller is created (`Initialize`; the controller itself is
    /// not passed).
    fn initialize(&mut self, _symbol_db: &Arc<SymbolDB>) {}

    /// Enough state may be changing that an idle event should be queued to check state (`QueueIdleEvent`).
    fn queue_idle_event(&mut self);

    /// Posts an action to the message loop, to run later (`PostDelayedAction`).
    fn post_delayed_action(&mut self, action: DelayedAction);

    /// The pointer location and the size of a pixel, `None` if the mouse is not over the map
    /// (`GetCurrentLocation`).
    fn get_current_location(&self) -> Option<(PointF, f32)>;

    /// Shows an error message (`ErrorMessage`).
    fn error_message(&mut self, message: &str);

    /// Shows a warning message (`WarningMessage`).
    fn warning_message(&mut self, message: &str);

    /// Shows an information message (`InfoMessage`).
    fn info_message(&mut self, message: &str);

    /// Asks OK or cancel (`OKCancelMessage`).
    fn ok_cancel_message(&mut self, message: &str, ok_default: bool) -> bool;

    /// Asks yes or no (`YesNoQuestion`).
    fn yes_no_question(&mut self, message: &str, yes_default: bool) -> bool;

    /// Asks yes, no or cancel (`YesNoCancelQuestion`).
    fn yes_no_cancel_question(&mut self, message: &str, yes_default: bool) -> YesNoCancel;

    /// Asks what to do when moving a control shared with other courses: yes moves the control, no creates a new
    /// control, cancel does nothing (`MovingSharedControl`).
    fn moving_shared_control(&mut self, control_code: &str, other_courses: &str) -> YesNoCancel;

    /// Asks the user for a missing map file; the new map file, or `None` (`FindMissingMapFile`).
    fn find_missing_map_file(&mut self, missing_map_file: &str) -> Option<NewMapFile>;

    /// Switches to the topology display (`ShowTopologyView`).
    fn show_topology_view(&mut self);

    /// Shows a progress dialog for a long operation (`ShowProgressDialog`).
    fn show_progress_dialog(&mut self, known_duration: bool, on_cancel_pressed: Option<Box<dyn FnMut() + Send>>);

    /// Updates the progress dialog; true if the user cancelled (`UpdateProgressDialog`).
    fn update_progress_dialog(&mut self, info: &str, fraction_done: f64) -> bool;

    /// Closes the progress dialog (`EndProgressDialog`).
    fn end_progress_dialog(&mut self);

    /// A progress of its own for a long operation of the controller (batch 5.6): it shows, updates and closes a
    /// progress dialog without borrowing the user interface, so that the operation can call the controller while it
    /// reports its progress. By default nothing is shown and nothing cancels.
    fn progress_sink(&mut self) -> Box<dyn crate::progress::ProgressSink> {
        Box::new(crate::progress::NoProgress)
    }
}

/// The interface of a print area rectangle mode, which the controller reads and changes (`RectangleSelectMode`,
/// batch 5.2b).
pub trait RectangleSelect {
    /// The rectangle (`Rectangle`).
    fn rectangle(&self) -> RectangleF;
    /// Sets the rectangle.
    fn set_rectangle(&mut self, rect: RectangleF);
    /// The rectangle can be dragged (`AllowDragging`).
    fn set_allow_dragging(&mut self, allow: bool);
    /// The rectangle can be resized (`AllowResize`).
    fn set_allow_resize(&mut self, allow: bool);
    /// The rectangle, if its size was changed with the mouse since the last call or the last `set_rectangle`.
    fn take_resized(&mut self) -> Option<RectangleF>;
}

/// A modal, multi-step command (`ICommandMode`). The default methods are those of `BaseMode`. The controller is
/// passed to each call; the mode is taken out of the controller while it runs.
#[allow(unused_variables)]
pub trait CommandMode: Send {
    /// The mode begins (`BeginMode`).
    fn begin_mode(&mut self, controller: &mut Controller) {}

    /// The mode ends (`EndMode`).
    fn end_mode(&mut self, controller: &mut Controller) {}

    /// The user can cancel this mode (`CanCancel`).
    fn can_cancel(&self) -> bool {
        true
    }

    /// The mouse moved (`MouseMoved`).
    fn mouse_moved(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
    }

    /// The left button went down (`LeftButtonDown`).
    fn left_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        DragAction::None
    }

    /// The right button went down; by default it drags the map (`RightButtonDown`).
    fn right_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        if pane == Pane::Map { DragAction::MapPan } else { DragAction::None }
    }

    /// The left button went up, dragging disabled (`LeftButtonUp`).
    fn left_button_up(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
    }

    /// The right button went up, dragging disabled (`RightButtonUp`).
    fn right_button_up(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
    }

    /// The left button was clicked, delayed dragging enabled; true if the display must be updated
    /// (`LeftButtonClick`).
    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        false
    }

    /// The right button was clicked (`RightButtonClick`).
    fn right_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        false
    }

    /// The middle button (mouse wheel) was double clicked; nothing by default (`MiddleButtonDoubleClick`).
    fn middle_button_double_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
    }

    /// The mouse is dragged with the left button (`LeftButtonDrag`).
    #[allow(clippy::too_many_arguments)]
    fn left_button_drag(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        location_start: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
    }

    /// The mouse is dragged with the right button (`RightButtonDrag`).
    #[allow(clippy::too_many_arguments)]
    fn right_button_drag(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        location_start: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
    }

    /// A left drag ends; true if the display must be updated (`LeftButtonEndDrag`).
    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        false
    }

    /// A right drag ends (`RightButtonEndDrag`).
    fn right_button_end_drag(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        false
    }

    /// A left drag was cancelled (`LeftButtonCancelDrag`).
    fn left_button_cancel_drag(&mut self, controller: &mut Controller, pane: Pane, display_update_needed: &mut bool) {}

    /// A right drag was cancelled (`RightButtonCancelDrag`).
    fn right_button_cancel_drag(&mut self, controller: &mut Controller, pane: Pane, display_update_needed: &mut bool) {}

    /// The highlights to display, `None` for none (`GetHighlights`).
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        None
    }

    /// The text of the status line (`StatusText`).
    fn status_text(&mut self, controller: &mut Controller) -> String {
        String::new()
    }

    /// The shape of the mouse pointer (`GetMouseCursor`).
    fn get_mouse_cursor(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> MousePointerShape {
        MousePointerShape::default()
    }

    /// The tooltip text and title of a hover, `None` for none (`GetToolTip`).
    fn get_tool_tip(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> Option<(String, String)> {
        None
    }

    /// The print area mode (`currentMode as RectangleSelectMode`); `None` for other modes.
    fn as_rectangle_select(&mut self) -> Option<&mut dyn RectangleSelect> {
        None
    }

    /// This is the mode that draws a route option on a leg (`currentMode is AddLegRouteMode`).
    fn is_add_leg_route_mode(&self) -> bool {
        false
    }

    /// The items hidden from the course while the mode shows them elsewhere (dragged, resized or turned), so
    /// that only their preview shows (not in the C#).
    fn hidden_specials(&self) -> Vec<Id<Special>> {
        Vec::new()
    }

    /// A short text shown next to the pointer while dragging, such as the size of a resized item (not in the C#).
    fn drag_badge(&mut self, controller: &mut Controller) -> Option<String> {
        None
    }

    /// Saves the route option being drawn (`AddLegRouteMode.Finish`).
    fn finish_leg_route(&mut self, controller: &mut Controller) {}

    /// Removes the last vertex placed on the route option being drawn; false when there is none (not in the C#).
    fn remove_last_route_vertex(&mut self, controller: &mut Controller) -> bool {
        false
    }

    /// This is the mode that selects and edits route choice lines.
    fn is_select_route_choice_mode(&self) -> bool {
        false
    }

    /// The mode that edits the crop of the map; `None` for other modes.
    fn as_crop_select(&mut self) -> Option<&mut modes::CropSelectMode> {
        None
    }
}

/// The tooltip text and title of text parts (`BaseMode.ConvertTextPartsToToolTip`): titles go to the title,
/// headers and new lines start new lines of the text, and a header is followed by a space.
pub fn convert_text_parts_to_tool_tip(text_parts: &[TextPart]) -> (String, String) {
    let nl = if cfg!(windows) { "\r\n" } else { "\n" };
    let mut tip = String::new();
    let mut title = String::new();
    for part in text_parts {
        match part.format {
            TextFormat::NewLine => {
                if !tip.is_empty() {
                    tip.push_str(nl);
                }
                tip.push_str(&part.text);
            }
            TextFormat::SameLine => tip.push_str(&part.text),
            TextFormat::Title => title.push_str(&part.text),
            TextFormat::Header => {
                if !tip.is_empty() {
                    tip.push_str(nl);
                }
                tip.push_str(&part.text);
                tip.push(' ');
            }
        }
    }
    (tip, title)
}

/// The modes of the controller: the current one and the default one.
struct Modes {
    /// The current mode; `None` while it handles a call (it is taken out of the controller).
    current: Option<Box<dyn CommandMode>>,
    /// The default mode, when it is not the current one (`defaultMode`).
    default: Option<Box<dyn CommandMode>>,
    /// The current mode is the default mode.
    current_is_default: bool,
    /// A mode change asked for while the current mode handles a call: `Some(None)` is the default mode.
    pending: Option<Option<Box<dyn CommandMode>>>,
}

impl Modes {
    /// The default mode is current.
    fn new() -> Modes {
        Modes { current: Some(Box::new(DefaultMode)), default: None, current_is_default: true, pending: None }
    }
}

/// The information needed to create a new event (`CreateEventInfo`).
#[derive(Debug, Clone)]
pub struct CreateEventInfo {
    /// The title of the event.
    pub title: String,
    /// The full path of the Purple Pen file.
    pub event_file_name: String,
    /// The map type.
    pub map_type: MapType,
    /// The full path of the map file.
    pub map_file_name: String,
    /// The map scale.
    pub scale: f32,
    /// The scale to print all controls at.
    pub all_controls_print_scale: f32,
    /// The resolution of a bitmap map.
    pub dpi: f32,
    /// The first code used for numbering.
    pub first_code: i32,
    /// Invertible codes cannot be used.
    pub disallow_invertible_codes: bool,
    /// The language of the descriptions; `None` uses the default description language.
    pub description_lang_id: Option<String>,
    /// The default print area.
    pub print_area: PrintArea,
    /// The IOF description standard.
    pub description_standard: String,
    /// The IOF map standard.
    pub map_standard: String,
    /// The purple color blend.
    pub blend: PurpleColorBlend,
    /// The lower purple layer for upper/lower purple blending.
    pub lower_purple_layer: Option<i32>,
}

/// A course name and load, for the course load dialog (`CourseLoadInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseLoadInfo {
    /// The course (`courseId`).
    pub course_id: Id<Course>,
    /// The name of the course (`courseName`).
    pub course_name: String,
    /// The load (`load`).
    pub load: i32,
}

/// A course name and sort order, for the course order dialog (`CourseOrderInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseOrderInfo {
    /// The course (`courseId`).
    pub course_id: Id<Course>,
    /// The name of the course (`courseName`).
    pub course_name: String,
    /// The sort order (`sortOrder`).
    pub sort_order: i32,
}

/// A variation as the user interface shows it: its text is the name, followed by the codes when they differ
/// (`VariationDescriber`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VariationDescriber {
    /// The variation (`VariationInfo`).
    pub variation_info: VariationInfo,
}

impl fmt::Display for VariationDescriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.variation_info.name(misc_text::ALL_VARIATIONS());
        if !self.variation_info.code_string.is_empty() && name != self.variation_info.code_string {
            write!(f, "{name}({})", self.variation_info.code_string)
        } else {
            f.write_str(&name)
        }
    }
}

/// The last write time of a file; `None` when it cannot be read (`File.GetLastWriteTime`).
fn last_write_time(path: &str) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

// ---------------------------------------------------------------------------------------------------------------
// The controller
// ---------------------------------------------------------------------------------------------------------------

/// The controller (`Controller`).
pub struct Controller {
    /// The user interface (`ui`).
    ui: Box<dyn UserInterface>,
    /// The services.
    services: Services,
    /// The event, map display, symbol database and file name (`eventDB`, `undoMgr`, `symbolDB`, `fileName`,
    /// `mapDisplay`, `mapCantLoad`).
    doc: ExportController,
    /// The selection manager (`selectionMgr`).
    selection_mgr: SelectionMgr,
    /// The last write time of the map file, if any (`mapFileLastWrite`).
    map_file_last_write: Option<SystemTime>,
    /// The last write time of the files that the map references, in the order found
    /// (`referencedFileTimestamps`).
    referenced_file_timestamps: Vec<(String, Option<SystemTime>)>,
    /// The command modes (`currentMode`, `defaultMode`).
    modes: Modes,
    /// Display all controls in addition to the current course (`showAllControls`).
    show_all_controls: bool,
    /// The temporary view of controls of an add control mode (`temporaryControlView`).
    temporary_control_view: bool,
    /// The kind of control of the temporary view (`temporaryControlViewKind`).
    temporary_control_view_kind: ControlPointKind,
    /// For each course, the additional courses displayed with it (`extraCourses`).
    extra_courses: HashMap<Id<Course>, Option<Vec<Id<Course>>>>,
    /// The user interface should scroll the highlight into view (`scrollHighlightIntoView`).
    scroll_highlight_into_view: bool,
    /// Check for missing fonts once for each map file (`checkForMissingFonts`).
    check_for_missing_fonts: bool,
    /// Check for objects that cannot be rendered once for each map file (`checkForUnrenderableObjects`).
    check_for_unrenderable_objects: bool,
    /// The change number of the state kept in the controller (`changeNum`).
    change_num: Arc<AtomicI64>,
    /// Prevents recursive checks of the map file (`inChangeMapFileCheck`).
    in_change_map_file_check: bool,
    /// The route choice lines are shown over the course.
    show_route_choices: bool,
    /// Which route choice lines are shown while they are shown.
    route_show_mode: route_choices::RouteShowMode,
    /// The selected route choice line (start control, end control, route index).
    selected_route: Option<route_choices::RouteRef>,
    /// The copied item, for Paste and Duplicate (not in the C#).
    clipboard: Option<clipboard::Clipboard>,
    /// Dragging a handle of a rectangle or ellipse keeps its proportions (the «Keep proportions» box).
    keep_proportions: bool,
    /// The Shift key is held (told by the user interface before the mouse events).
    shift_held: bool,
    /// The Alt key is held: no snapping to the guides while dragging.
    alt_held: bool,
    /// The course shown with the dragged items hidden, and what it was made from.
    display_layout: Option<smart_guides::DisplayLayout>,
    /// The items selected with the first selected item.
    multi_selection: Option<multi_select::MultiSelection>,
}

impl Controller {
    /// Creates the controller with an empty event, then initializes the user interface (`new Controller(ui)`).
    /// `culture` is the culture of the default page sizes (the thread culture of C#).
    pub fn new(ui: Box<dyn UserInterface>, services: Services, culture: &str) -> ControllerResult<Controller> {
        let doc = ExportController::new(services.map.clone(), culture)?;
        let change_num = Arc::new(AtomicI64::new(0));
        let mut controller = Controller {
            ui,
            services,
            doc,
            selection_mgr: SelectionMgr::new(),
            map_file_last_write: None,
            referenced_file_timestamps: Vec::new(),
            modes: Modes::new(),
            show_all_controls: false,
            temporary_control_view: false,
            temporary_control_view_kind: ControlPointKind::None,
            extra_courses: HashMap::new(),
            scroll_highlight_into_view: false,
            check_for_missing_fonts: true,
            check_for_unrenderable_objects: true,
            change_num,
            in_change_map_file_check: false,
            show_route_choices: true,
            route_show_mode: route_choices::RouteShowMode::All,
            selected_route: None,
            clipboard: None,
            keep_proportions: false,
            shift_held: false,
            alt_held: false,
            display_layout: None,
            multi_selection: None,
        };
        // Reset state.
        controller.reset_state();
        // Initialize the user interface.
        let symbol_db = controller.doc.symbol_db().clone();
        controller.ui.initialize(&symbol_db);
        Ok(controller)
    }

    /// Resets the state at construction and before loading a new file (`ResetState`).
    fn reset_state(&mut self) {
        self.doc.reset_event();
        self.selection_mgr = SelectionMgr::new();
        self.modes = Modes::new();
        self.show_all_controls = false;
        self.temporary_control_view = false;
        self.temporary_control_view_kind = ControlPointKind::None;
        self.scroll_highlight_into_view = false;
        self.selected_route = None;
    }

    /// The services.
    pub fn services(&self) -> &Services {
        &self.services
    }

    /// The document: the event, map display and symbol database, as the exports of phases 3 and 4 use them.
    pub fn document(&self) -> &ExportController {
        &self.doc
    }

    /// The user interface.
    pub fn ui(&mut self) -> &mut dyn UserInterface {
        &mut *self.ui
    }

    /// The symbol database of the event's standard (`symbolDB`).
    pub fn symbol_db(&self) -> &Arc<SymbolDB> {
        self.doc.symbol_db()
    }

    /// The selection manager, with the document and the user interface it reads (`GetSelectionMgr`).
    pub fn selection_mgr(&mut self) -> SelectionMgrRef<'_> {
        SelectionMgrRef {
            mgr: &mut self.selection_mgr,
            doc: &self.doc,
            ui: &mut *self.ui,
            scroll_highlight_into_view: &mut self.scroll_highlight_into_view,
        }
    }

    /// The designator of the active course view, the state brought up to date first; the course view is made
    /// with it over the event alone, so that it does not borrow the whole controller.
    pub(crate) fn active_designator(&mut self) -> ControllerResult<CourseDesignator> {
        self.selection_mgr().update_state()?;
        Ok(self.selection_mgr.active_course_designator().clone())
    }

    /// The current selection (`selectionMgr.Selection`).
    pub(crate) fn selection(&mut self) -> ControllerResult<SelectionInfo> {
        self.selection_mgr().selection()
    }

    /// The event database (`GetEventDB`); the user interface should not change it directly.
    pub fn event_db(&self) -> &EventDB {
        self.doc.event_db()
    }

    /// The event database, to change (test support, as `GetEventDB` in C#).
    pub fn event_db_mut(&mut self) -> &mut EventDB {
        self.doc.event_db_mut()
    }

    /// The undo manager (`GetUndoMgr`).
    pub fn undo_mgr(&self) -> &UndoMgr<EventStores> {
        self.doc.event_db().undo_mgr()
    }

    /// The full file name of the loaded event (`FileName`).
    pub fn file_name(&self) -> Option<&str> {
        self.doc.file_name()
    }

    /// The loaded file has unsaved changes (`IsDirty`).
    pub fn is_dirty(&self) -> bool {
        self.undo_mgr().is_dirty()
    }

    /// A change number of the controller, the selection and the event (`ChangeNum`).
    pub fn change_num(&self) -> i64 {
        self.change_num.load(Ordering::SeqCst)
            + self.selection_mgr.selection_change_num()
            + self.doc.event_db().change_num()
    }

    /// Updates a change number with the current one; true if it changed (`HasStateChanged`).
    pub fn has_state_changed(&self, change_num: &mut i64) -> bool {
        let new_change_num = self.change_num();
        let changed = new_change_num != *change_num;
        *change_num = new_change_num;
        changed
    }

    /// Changes the change number, and that of the selection manager if asked (`ForceChangeUpdate`).
    pub fn force_change_update(&mut self, include_selection_mgr: bool) {
        self.change_num.fetch_add(1, Ordering::SeqCst);
        if include_selection_mgr {
            self.selection_mgr().force_change_update();
        }
    }

    /// Asks the user interface for an idle event (`QueueIdleEvent`).
    pub fn queue_idle_event(&mut self) {
        self.ui.queue_idle_event();
    }

    /// True once after the highlight should be scrolled into view, then false (`ScrollHighlightIntoView` getter).
    pub fn scroll_highlight_into_view(&mut self) -> bool {
        std::mem::take(&mut self.scroll_highlight_into_view)
    }

    /// Sets whether the highlight should be scrolled into view (`ScrollHighlightIntoView` setter).
    pub fn set_scroll_highlight_into_view(&mut self, value: bool) {
        self.scroll_highlight_into_view = value;
    }

    // -----------------------------------------------------------------------------------------------------------
    // The map
    // -----------------------------------------------------------------------------------------------------------

    /// The map type (`MapType`).
    pub fn map_type(&self) -> MapType {
        self.doc.map_type()
    }

    /// The map file name; `None` if the map type is none (`MapFileName`).
    pub fn map_file_name(&self) -> Option<String> {
        self.doc.map_file_name()
    }

    /// The real world coordinates of the map (`MapRealWorldCoords`).
    pub fn map_real_world_coords(&mut self) -> pp_map::map::RealWorldCoords {
        self.map_display().real_world_coords()
    }

    /// The resolution of a bitmap map; an error for other maps (`MapDpi`).
    pub fn map_dpi(&self) -> ControllerResult<f32> {
        Ok(self.doc.map_dpi()?)
    }

    /// The map scale recorded in the event (`MapScale` getter).
    pub fn map_scale(&self) -> f32 {
        self.doc.event_db().get_event().map_scale
    }

    /// Changes the recorded map scale when it differs and is not zero, as an undo command (`MapScale` setter).
    pub fn set_map_scale(&mut self, value: f32) -> ControllerResult<()> {
        Ok(self.doc.change_map_scale(value)?)
    }

    /// Changes the map file of the event as an undo command, then loads the map (`ChangeMapFile`).
    pub fn change_map_file(
        &mut self,
        map_type: MapType,
        map_file_name: &str,
        scale: f32,
        dpi: f32,
    ) -> ControllerResult<()> {
        let result = self.command(792, command_name_text::CHANGE_MAP_FILE(), |event_db| {
            let mut ev = (*event_db.get_event()).clone();
            ev.map_file_name = Some(map_file_name.to_string());
            ev.map_type = map_type;
            ev.map_scale = scale;
            ev.map_dpi = dpi;
            ev.ignore_missing_fonts = false; // don't ignore missing fonts on first load of map.
            // Only OCAD/OOM maps support upper/lower purple blending style.
            if map_type != MapType::OCAD
                && ev.course_appearance.purple_color_blend == PurpleColorBlend::UpperLowerPurple
            {
                ev.course_appearance.purple_color_blend = PurpleColorBlend::Blend;
            }
            Ok(event_db.change_event(&ev)?)
        });
        self.new_map_file_loaded();
        result
    }

    /// The map display; the map file is loaded first if the event's map changed (`MapDisplay`).
    pub fn map_display(&mut self) -> &MapDisplay {
        self.check_map_display_file();
        self.doc.map_display()
    }

    /// The map display, to change (for example its course, as `controller.MapDisplay.SetCourse`).
    pub fn map_display_mut(&mut self) -> &mut MapDisplay {
        self.check_map_display_file();
        self.doc.map_display_mut()
    }

    /// The side effect of the `MapDisplay` getter: loads the map file when it changed and did not fail before.
    fn check_map_display_file(&mut self) {
        let map_file_name = self.map_file_name();
        if self.doc.map_display().file_name().map(str::to_string) != map_file_name
            && map_file_name.as_deref() != self.doc.map_cant_load()
        {
            self.new_map_file_loaded();
        }
    }

    /// Like `new_map_file_loaded`, but asks the user about a missing map file (`NewMapFileLoadedWithMissingMapUI`).
    fn new_map_file_loaded_with_missing_map_ui(&mut self) {
        // If the map file can't be found, try to recover.
        if self.map_type() != MapType::None
            && let Some(map_file_name) = self.map_file_name()
            && !Path::new(&map_file_name).exists()
            && self.find_missing_map_file(&map_file_name)
        {
            return; // find_missing_map_file loaded the map file found.
        }
        self.new_map_file_loaded();
    }

    /// The bookkeeping of a new map file (`NewMapFileLoaded`): loads the map (none if it is missing; the error
    /// is posted), records the write times of the map and its referenced files, and checks fonts and objects
    /// once for the new map.
    fn new_map_file_loaded(&mut self) {
        self.force_change_update(true);

        if let Err(e) = self.doc.reload_map() {
            self.post_delayed_error_message(e.message());
        }

        if let Some(map_file_name) = self.map_file_name() {
            self.map_file_last_write = last_write_time(&map_file_name);
            self.referenced_file_timestamps.clear();
            for file in self.doc.map_display().get_referenced_files() {
                if Path::new(&file).exists() {
                    let time = last_write_time(&file);
                    self.referenced_file_timestamps.retain(|(f, _)| *f != file);
                    self.referenced_file_timestamps.push((file, time));
                }
            }
        }

        self.check_for_missing_fonts = true; // Warn about missing fonts once for this map.
        self.check_for_unrenderable_objects = true; // warn about non-renderable objects.
    }

    /// Recovers from a missing map file: a file of the same name in the directory of the event file, else the
    /// user is told and asked for the map file. True if a new map file was found and loaded
    /// (`FindMissingMapFile`).
    fn find_missing_map_file(&mut self, missing_map_file: &str) -> bool {
        let map_type = self.map_type();
        let scale = self.map_scale();
        let dpi = if map_type == MapType::Bitmap { self.map_dpi().unwrap_or(0.0) } else { 0.0 };
        if let Some(local_map_file) = self.doc.local_map_file(missing_map_file) {
            // Success. Found the file in the local directory.
            if let Err(e) = self.change_map_file(map_type, &local_map_file, scale, dpi) {
                self.post_delayed_error_message(&e.0);
            }
            return true;
        }

        // Tell the user the map is missing.
        let file_name =
            Path::new(missing_map_file).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        self.ui.error_message(&misc_text::MISSING_MAP_FILE().replace("{0}", &file_name));

        // Ask the user interface to set a new map file.
        match self.ui.find_missing_map_file(missing_map_file) {
            Some(new) => {
                if let Err(e) = self.change_map_file(new.map_type, &new.map_file_name, new.scale, new.dpi) {
                    self.post_delayed_error_message(&e.0);
                }
                true
            }
            None => false,
        }
    }

    /// Checks whether the map file, or a file it references, changed or was deleted, and reloads the map
    /// (`CheckForChangedMapFile`).
    pub fn check_for_changed_map_file(&mut self) {
        let Some(map_file_name) = self.map_file_name().filter(|_| !self.in_change_map_file_check) else { return };

        if !Path::new(&map_file_name).exists() {
            // The map file has been deleted.
            self.in_change_map_file_check = true;
            self.ui.info_message(&misc_text_map_file_deleted(&map_file_name));
            if Path::new(&map_file_name).exists() {
                self.doc.clear_map_display();
            }
            self.new_map_file_loaded_with_missing_map_ui();
            self.in_change_map_file_check = false;
            return;
        }

        // The map file itself, or a file that it references, that has changed.
        let Some(last_write) = last_write_time(&map_file_name) else { return };
        let changed_referenced_file = if Some(last_write) != self.map_file_last_write {
            Some(map_file_name.clone())
        } else {
            self.referenced_file_timestamps
                .iter()
                .find(|(path, recorded)| {
                    !Path::new(path).exists() || last_write_time(path).is_some_and(|t| Some(t) != *recorded)
                })
                .map(|(path, _)| path.clone())
        };

        // If a file has changed, notify the user and reload the main map.
        if let Some(changed) = changed_referenced_file {
            self.in_change_map_file_check = true;
            self.ui.info_message(&misc_text::MAP_FILE_CHANGED().replace("{0}", &changed));
            // Clear the map display so that new_map_file_loaded sees that it does not match the event and reads the
            // map again, once, reporting any error once.
            self.doc.clear_map_display();
            self.new_map_file_loaded();
            self.in_change_map_file_check = false;
        }
    }

    /// Once each time the map file is loaded, and unless the event says to ignore them, the fonts missing from the
    /// map or the text specials; then `None` until the map is loaded again (`MissingFontList`).
    pub fn missing_font_list(&mut self) -> Option<Vec<String>> {
        if !self.check_for_missing_fonts {
            return None;
        }
        self.check_for_missing_fonts = false; // don't display the list again.
        if self.doc.event_db().get_event().ignore_missing_fonts {
            return None; // Never return a list of missing fonts if the event says so.
        }
        // Return the fonts missing from the map or the text specials (a set, in no particular order in C#).
        let mut missing_fonts: Vec<String> = Vec::new();
        let mut add = |font: String| {
            if !missing_fonts.contains(&font) {
                missing_fonts.push(font);
            }
        };
        for font in self.doc.map_display().missing_fonts().unwrap_or_default() {
            add(font);
        }
        let metrics = self.services.map.text_metrics.clone();
        for font in query_event::get_text_special_fonts(self.doc.event_db()).into_iter().flatten() {
            if !metrics.text_face_is_installed(&font) {
                add(font);
            }
        }
        if missing_fonts.is_empty() { None } else { Some(missing_fonts) }
    }

    /// The objects of the map that cannot be rendered; with `only_once`, only once per map file
    /// (`NonrenderableObjects`).
    pub fn nonrenderable_objects(&mut self, only_once: bool) -> Option<Vec<String>> {
        if only_once {
            if !self.check_for_unrenderable_objects {
                return None;
            }
            self.check_for_unrenderable_objects = false;
        }
        self.doc.map_display().non_renderable_objects()
    }

    /// Sets whether to ignore missing fonts forever, even on reload; otherwise the list of missing fonts is
    /// returned once each time the event is loaded (`IgnoreMissingFontsForever`).
    pub fn ignore_missing_fonts_forever(&mut self, ignore: bool) -> ControllerResult<()> {
        if self.doc.event_db().get_event().ignore_missing_fonts != ignore {
            self.command(797, command_name_text::IGNORE_MISSING_FONTS(), |event_db| {
                let mut ev = (*event_db.get_event()).clone();
                ev.ignore_missing_fonts = ignore;
                Ok(event_db.change_event(&ev)?)
            })?;
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Command modes
    // -----------------------------------------------------------------------------------------------------------

    /// Changes the active command mode; `None` is the default mode (`SetCommandMode`, `DefaultCommandMode`).
    pub fn set_command_mode(&mut self, new_command_mode: Option<Box<dyn CommandMode>>) {
        if new_command_mode.is_none() && self.modes.current_is_default && self.modes.pending.is_none() {
            return; // the same mode
        }
        match self.modes.current.take() {
            // The current mode is handling a call: the change happens when it returns.
            None => self.modes.pending = Some(new_command_mode),
            Some(current) => {
                self.modes.pending = Some(new_command_mode);
                self.restore_mode(current);
            }
        }
    }

    /// Puts a mode back after a call, applying the mode changes asked for meanwhile: the old mode ends, the new
    /// one becomes current and begins.
    fn restore_mode(&mut self, mut mode: Box<dyn CommandMode>) {
        while let Some(next) = self.modes.pending.take() {
            mode.end_mode(self);
            if self.modes.current_is_default {
                self.modes.default = Some(mode);
            }
            mode = match next {
                Some(new_mode) => {
                    self.modes.current_is_default = false;
                    new_mode
                }
                None => {
                    self.modes.current_is_default = true;
                    self.modes.default.take().unwrap_or_else(|| Box::new(DefaultMode))
                }
            };
            self.force_change_update(false);
            mode.begin_mode(self);
        }
        self.modes.current = Some(mode);
    }

    /// Goes back to the default mode when a panic lost the current one, which is out of the controller while it handles
    /// a call (in C# the current mode stays set after an exception); nothing is done otherwise.
    pub fn recover_lost_mode(&mut self) {
        if self.modes.current.is_none() {
            self.modes = Modes::new();
            // What the end of the lost mode would have undone (the selection manager keeps a copy of it).
            if self.temporary_control_view {
                self.temporary_control_view = false;
                self.temporary_control_view_kind = ControlPointKind::None;
                let show = self.show_all_controls;
                self.selection_mgr().set_all_controls_display(show, ControlPointKind::None);
            }
            self.force_change_update(false);
        }
    }

    /// Runs a function on the current mode, taken out of the controller; `default` if a mode is already running.
    fn with_mode<R>(&mut self, default: R, f: impl FnOnce(&mut dyn CommandMode, &mut Controller) -> R) -> R {
        let Some(mut mode) = self.modes.current.take() else { return default };
        let result = f(mode.as_mut(), self);
        self.restore_mode(mode);
        result
    }

    /// The current mode is the default mode (`currentMode == defaultMode`).
    pub fn is_default_mode(&self) -> bool {
        self.modes.current_is_default && self.modes.pending.is_none()
    }

    /// The current mode can be cancelled (`CanCancelMode`).
    pub fn can_cancel_mode(&mut self) -> bool {
        self.with_mode(false, |mode, _| mode.can_cancel())
    }

    /// Cancels the current mode if it can be cancelled (`CancelMode`).
    pub fn cancel_mode(&mut self) {
        if self.can_cancel_mode() {
            self.default_command_mode();
        }
    }

    /// Goes back to the default mode (`DefaultCommandMode`).
    pub fn default_command_mode(&mut self) {
        self.set_command_mode(None);
    }

    /// The pointer location and pixel size from the user interface (`GetCurrentLocation`).
    pub fn get_current_location(&self) -> Option<(PointF, f32)> {
        self.ui.get_current_location()
    }

    /// The print area mode, if it is the current mode (`currentMode as RectangleSelectMode`).
    pub(crate) fn with_rectangle_select<R>(&mut self, f: impl FnOnce(&mut dyn RectangleSelect) -> R) -> Option<R> {
        let mode = self.modes.current.as_mut()?;
        mode.as_rectangle_select().map(f)
    }

    /// A route option is being drawn on a leg (`IsDrawingLegRoute`).
    pub fn is_drawing_leg_route(&self) -> bool {
        self.modes.current.as_ref().is_some_and(|m| m.is_add_leg_route_mode())
    }

    /// Route choice lines are being selected and edited.
    pub fn is_selecting_route_choice(&self) -> bool {
        self.modes.current.as_ref().is_some_and(|m| m.is_select_route_choice_mode())
    }

    /// Saves the route option being drawn, if one is being drawn (`FinishLegRoute`).
    pub fn finish_leg_route(&mut self) {
        if self.is_drawing_leg_route() {
            self.with_mode((), |mode, c| mode.finish_leg_route(c));
        }
    }

    /// Removes the last vertex placed on the route option being drawn, if one is being drawn and has a vertex; the
    /// route is then still drawn from the previous vertex (not in the C#).
    pub fn remove_last_leg_route_vertex(&mut self) -> bool {
        self.is_drawing_leg_route() && self.with_mode(false, |mode, c| mode.remove_last_route_vertex(c))
    }

    /// Runs a mouse event of the current mode and updates the display when it asks to.
    fn mouse_event<R>(
        &mut self,
        default: R,
        f: impl FnOnce(&mut dyn CommandMode, &mut Controller, &mut bool) -> R,
    ) -> R {
        let mut display_update_needed = false;
        let result = self.with_mode(default, |mode, c| f(mode, c, &mut display_update_needed));
        if display_update_needed {
            self.force_change_update(false);
        }
        result
    }

    /// The mouse moved (`MouseMoved`).
    pub fn mouse_moved(&mut self, pane: Pane, location: PointF, pixel_size: f32) {
        self.mouse_event((), |m, c, d| m.mouse_moved(c, pane, location, pixel_size, d));
    }

    /// The left button went down (`LeftButtonDown`).
    pub fn left_button_down(&mut self, pane: Pane, location: PointF, pixel_size: f32) -> DragAction {
        self.mouse_event(DragAction::None, |m, c, d| m.left_button_down(c, pane, location, pixel_size, d))
    }

    /// The middle button (mouse wheel) was double clicked (`MiddleButtonDoubleClick`).
    pub fn middle_button_double_click(&mut self, pane: Pane, location: PointF, pixel_size: f32) {
        self.mouse_event((), |m, c, d| m.middle_button_double_click(c, pane, location, pixel_size, d));
    }

    /// The right button went down (`RightButtonDown`).
    pub fn right_button_down(&mut self, pane: Pane, location: PointF, pixel_size: f32) -> DragAction {
        self.mouse_event(DragAction::None, |m, c, d| m.right_button_down(c, pane, location, pixel_size, d))
    }

    /// The left button went up (`LeftButtonUp`).
    pub fn left_button_up(&mut self, pane: Pane, location: PointF, pixel_size: f32) {
        self.mouse_event((), |m, c, d| m.left_button_up(c, pane, location, pixel_size, d));
    }

    /// The right button went up (`RightButtonUp`).
    pub fn right_button_up(&mut self, pane: Pane, location: PointF, pixel_size: f32) {
        self.mouse_event((), |m, c, d| m.right_button_up(c, pane, location, pixel_size, d));
    }

    /// The left button was clicked (`LeftButtonClick`).
    pub fn left_button_click(&mut self, pane: Pane, location: PointF, pixel_size: f32) {
        if self.with_mode(false, |m, c| m.left_button_click(c, pane, location, pixel_size)) {
            self.force_change_update(false);
        }
    }

    /// The right button was clicked (`RightButtonClick`).
    pub fn right_button_click(&mut self, pane: Pane, location: PointF, pixel_size: f32) {
        if self.with_mode(false, |m, c| m.right_button_click(c, pane, location, pixel_size)) {
            self.force_change_update(false);
        }
    }

    /// The mouse is dragged with the left button (`LeftButtonDrag`).
    pub fn left_button_drag(&mut self, pane: Pane, location: PointF, location_start: PointF, pixel_size: f32) {
        self.mouse_event((), |m, c, d| m.left_button_drag(c, pane, location, location_start, pixel_size, d));
    }

    /// The mouse is dragged with the right button (`RightButtonDrag`).
    pub fn right_button_drag(&mut self, pane: Pane, location: PointF, location_start: PointF, pixel_size: f32) {
        self.mouse_event((), |m, c, d| m.right_button_drag(c, pane, location, location_start, pixel_size, d));
    }

    /// A left drag ends (`LeftButtonEndDrag`).
    pub fn left_button_end_drag(&mut self, pane: Pane, location: PointF, location_start: PointF, pixel_size: f32) {
        if self.with_mode(false, |m, c| m.left_button_end_drag(c, pane, location, location_start, pixel_size)) {
            self.force_change_update(false);
        }
    }

    /// A right drag ends (`RightButtonEndDrag`).
    pub fn right_button_end_drag(&mut self, pane: Pane, location: PointF, location_start: PointF, pixel_size: f32) {
        if self.with_mode(false, |m, c| m.right_button_end_drag(c, pane, location, location_start, pixel_size)) {
            self.force_change_update(false);
        }
    }

    /// A left drag was cancelled (`LeftButtonCancelDrag`).
    pub fn left_button_cancel_drag(&mut self, pane: Pane) {
        self.mouse_event((), |m, c, d| m.left_button_cancel_drag(c, pane, d));
    }

    /// A right drag was cancelled (`RightButtonCancelDrag`).
    pub fn right_button_cancel_drag(&mut self, pane: Pane) {
        self.mouse_event((), |m, c, d| m.right_button_cancel_drag(c, pane, d));
    }

    /// The shape of the mouse pointer (`GetMouseCursor`).
    pub fn get_mouse_cursor(&mut self, pane: Pane, location: PointF, pixel_size: f32) -> MousePointerShape {
        self.with_mode(MousePointerShape::default(), |m, c| m.get_mouse_cursor(c, pane, location, pixel_size))
    }

    /// The tooltip text and title of a hover (`GetToolTip`).
    pub fn get_tool_tip(&mut self, pane: Pane, location: PointF, pixel_size: f32) -> Option<(String, String)> {
        self.with_mode(None, |m, c| m.get_tool_tip(c, pane, location, pixel_size))
    }

    /// The highlights to show in a pane, `None` for none (`GetHighlights`).
    pub fn get_highlights(&mut self, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        self.with_mode(None, |m, c| m.get_highlights(c, pane))
    }

    /// The text of the status line (`StatusText`).
    pub fn status_text(&mut self) -> String {
        self.with_mode(String::new(), |m, c| m.status_text(c))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Files
    // -----------------------------------------------------------------------------------------------------------

    /// Records a file as the last loaded file in the user settings, best effort.
    fn set_last_loaded_file(file_name: &str, only_if_changed: bool) {
        let changed = UserSettings::with_current(|s| {
            let changed = s.last_loaded_file.as_deref() != Some(file_name);
            s.last_loaded_file = Some(file_name.to_string());
            changed
        });
        if changed || !only_if_changed {
            let _ = UserSettings::save_current();
        }
    }

    /// Loads the first file; should only be called before any file has been loaded. False if the file could not
    /// be loaded (the error is posted) (`LoadInitialFile`).
    pub fn load_initial_file(&mut self, file_name: &str, set_as_last_loaded_file: bool) -> bool {
        if let Err(e) = self.doc.load_event_file(file_name) {
            self.post_delayed_error_message(e.message());
            return false;
        }
        let full_path = util::get_full_path(file_name);
        self.doc.set_file_name(Some(full_path.clone()));
        if set_as_last_loaded_file {
            Controller::set_last_loaded_file(&full_path, true);
        }
        let _ = self.doc.event_db_mut().undo_mgr_mut().mark_clean();
        let standard = self.doc.event_db().get_event().description_standard.clone();
        self.doc.set_description_standard(&standard);
        let mut selection_mgr = self.selection_mgr();
        let result = selection_mgr.select_course_view(CourseDesignator::all_controls());
        selection_mgr.clear_selection();
        if let Err(e) = result {
            self.post_delayed_error_message(&e.0);
        }
        self.new_map_file_loaded_with_missing_map_ui();

        // For backward compatibility, update the automatic print areas.
        if let Err(e) = self.update_automatic_print_areas() {
            self.post_delayed_error_message(&e.0);
        }
        self.check_rust_only_data(&full_path);
        true
    }

    /// Loads a new file, when the current file can be closed; if this fails, the old file is gone
    /// (`LoadNewFile`).
    pub fn load_new_file(&mut self, file_name: &str) -> bool {
        self.reset_state();
        self.load_initial_file(file_name, true)
    }

    /// Loads an event from a crash-recovery snapshot but presents it as the original file: saving overwrites the
    /// original file, and the event starts dirty (`LoadRecoveryFile`).
    pub fn load_recovery_file(&mut self, recovery_file_name: &str, original_file_name: &str) -> bool {
        // The snapshot's path in the recovery folder is never recorded as the last loaded file.
        if !self.load_initial_file(recovery_file_name, false) {
            return false;
        }
        // Re-point the controller at the original file.
        let full_path = util::get_full_path(original_file_name);
        self.doc.set_file_name(Some(full_path.clone()));
        Controller::set_last_loaded_file(&full_path, true);
        // Relative to the original file, the document is dirty.
        let _ = self.doc.event_db_mut().undo_mgr_mut().mark_dirty();
        self.force_change_update(false);
        true
    }

    /// Creates a new event; should only be called before any file has been loaded (`InitialNewEvent`).
    #[allow(clippy::field_reassign_with_default)] // the fields of `new Event()` are set one by one, as in C#
    pub fn initial_new_event(&mut self, info: &CreateEventInfo) -> bool {
        let default_lang = self.default_description_language();
        let result = self.command(8112, command_name_text::NEW_EVENT(), |event_db| {
            let mut ev = Event::default();
            ev.map_file_name = Some(info.map_file_name.clone());
            ev.map_type = info.map_type;
            ev.map_scale = info.scale;
            ev.map_dpi = info.dpi;
            ev.all_controls_print_scale = info.all_controls_print_scale;
            ev.all_controls_desc_kind = crate::event_db::DescriptionKind::Symbols;
            ev.title = info.title.clone();
            ev.first_control_code = info.first_code;
            ev.disallow_invertible_codes = info.disallow_invertible_codes;
            ev.ignore_missing_fonts = false;
            ev.notes = None;
            ev.description_lang_id = info.description_lang_id.clone().unwrap_or(default_lang);
            ev.print_area = info.print_area;
            ev.description_standard = info.description_standard.clone();
            ev.course_appearance.map_standard = info.map_standard.clone();
            ev.course_appearance.purple_color_blend = info.blend;
            if let Some(layer) = info.lower_purple_layer {
                ev.course_appearance.map_layer_for_lower_purple = layer;
            }
            ev.course_appearance.item_scaling = if info.map_standard == "2000" {
                ItemScaling::None
            } else if info.map_standard == "Spr2019" {
                ItemScaling::RelativeToMap
            } else if info.all_controls_print_scale >= 9500.0 && info.all_controls_print_scale <= 15500.0 {
                ItemScaling::RelativeTo15000
            } else {
                ItemScaling::RelativeToMap
            };
            Ok(event_db.change_event(&ev)?)
        });
        UserSettings::with_current(|s| {
            s.new_event_map_standard = Some(info.map_standard.clone());
            s.new_event_description_standard = Some(info.description_standard.clone());
        });
        let _ = UserSettings::save_current();
        self.doc.set_description_standard(&info.description_standard);
        if let Err(e) = result {
            self.post_delayed_error_message(&e.0);
        }

        self.new_map_file_loaded_with_missing_map_ui();

        // Save the new event in the given file.
        let success = self.save_as(&info.event_file_name);
        if success {
            let mut selection_mgr = self.selection_mgr();
            let _ = selection_mgr.select_course_view(CourseDesignator::all_controls());
            selection_mgr.clear_selection();
        }
        success
    }

    /// Creates a new event, when the current file can be closed (`NewEvent`).
    pub fn new_event(&mut self, info: &CreateEventInfo) -> bool {
        self.reset_state();
        self.initial_new_event(info)
    }

    /// Saves the event in its file (`Save`).
    pub fn save(&mut self) -> bool {
        let file_name = self.file_name().unwrap_or_default().to_string();
        self.save_as(&file_name)
    }

    /// Saves the event in a (possibly) new file; false if it failed (the error is posted) (`SaveAs`).
    pub fn save_as(&mut self, new_file_name: &str) -> bool {
        self.cancel_mode();
        if let Err(e) = self.doc.event_db_mut().save(new_file_name) {
            self.handle_error(&e, misc_text::CANNOT_SAVE_FILE(), &[new_file_name]);
            return false;
        }
        let full_path = util::get_full_path(new_file_name);
        self.doc.set_file_name(Some(full_path.clone()));
        // We saved, so the file isn't dirty any more, whatever happens to the settings below.
        let _ = self.doc.event_db_mut().undo_mgr_mut().mark_clean();
        // Remembering the last file is a convenience; a failure to write the settings is ignored.
        Controller::set_last_loaded_file(&full_path, false);
        self.force_change_update(false);
        self.protect_rust_only_data(&full_path);
        true
    }

    /// Keeps a copy of a saved event that has data that the C# program would lose (see
    /// [`crate::event_db::rust_only`]), and tells the user the first time (new in Rust).
    fn protect_rust_only_data(&mut self, saved_file: &str) {
        let data = RustOnlyData::of(self.doc.event_db());
        let Some(copy) = rust_only::copy_path(Path::new(saved_file)).filter(|_| !data.is_empty()) else { return };
        let first = !copy.exists();
        match std::fs::copy(saved_file, &copy) {
            Ok(_) if first => {
                let text = misc_text::RUST_ONLY_DATA_WARNING();
                self.post_delayed_info_message(
                    &text.replace("{0}", &data.describe()).replace("{1}", &copy.to_string_lossy()),
                );
            }
            Ok(_) => {}
            Err(e) => {
                let text = misc_text::RUST_ONLY_DATA_COPY_FAILED();
                self.post_delayed_info_message(&text.replace("{0}", &data.describe()).replace("{1}", &e.to_string()));
            }
        }
    }

    /// Tells the user when the data that only this program knows are gone from an event that had them (it was saved
    /// with the C# program), and where the copy that still has them is (new in Rust).
    fn check_rust_only_data(&mut self, loaded_file: &str) {
        if RustOnlyData::of(self.doc.event_db()).is_empty()
            && let Some(copy) = rust_only::set_copy_aside(Path::new(loaded_file))
        {
            self.post_delayed_info_message(
                &misc_text::RUST_ONLY_DATA_LOST().replace("{0}", &copy.to_string_lossy()),
            );
        }
    }

    /// Shows an information message later, as [`Controller::post_delayed_error_message`] does for an error.
    fn post_delayed_info_message(&mut self, message: &str) {
        let message = message.to_string();
        self.ui.post_delayed_action(Box::new(move |ui: &mut dyn UserInterface| ui.info_message(&message)));
    }

    /// Marks the file clean without saving; careful, this can easily lose data (`MarkClean`).
    pub fn mark_clean(&mut self) -> ControllerResult<()> {
        Ok(self.doc.event_db_mut().undo_mgr_mut().mark_clean()?)
    }

    /// Tries to close the current file: if it is dirty, asks whether to save, not save or cancel. True if it can
    /// be closed; false if the user cancelled or the save failed (`TryCloseFile`).
    pub fn try_close_file(&mut self) -> bool {
        self.cancel_mode();
        if !self.is_dirty() {
            return true;
        }
        let name = self
            .file_name()
            .and_then(|f| Path::new(f).file_name())
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut result = self.ui.yes_no_cancel_question(&misc_text::SAVE_CHANGES().replace("{0}", &name), true);
        if result == YesNoCancel::Yes && !self.save() {
            result = YesNoCancel::Cancel; // if the save fails, automatically cancel the exit.
        }
        result != YesNoCancel::Cancel
    }

    // -----------------------------------------------------------------------------------------------------------
    // Undo
    // -----------------------------------------------------------------------------------------------------------

    /// Runs a change as one undo command (`BeginCommand`, the change, `EndCommand`). The command ends even when
    /// the change fails (C#: the exception escapes and the command stays open).
    pub(crate) fn command<T>(
        &mut self,
        cookie: i32,
        name: &str,
        f: impl FnOnce(&mut EventDB) -> ChangeResult<T>,
    ) -> ControllerResult<T> {
        self.doc.event_db_mut().undo_mgr_mut().begin_command(cookie, name)?;
        let result = f(self.doc.event_db_mut());
        self.doc.event_db_mut().undo_mgr_mut().end_command(cookie)?;
        Ok(result?)
    }

    /// The status of undo and redo (`GetUndoStatus`).
    pub fn get_undo_status(&self) -> UndoStatus {
        let undo_mgr = self.undo_mgr();
        let can_undo = undo_mgr.can_undo();
        let can_redo = undo_mgr.can_redo();
        UndoStatus {
            can_undo,
            can_redo,
            undo_name: if can_undo { undo_mgr.undo_name().ok() } else { None },
            redo_name: if can_redo { undo_mgr.redo_name().ok() } else { None },
        }
    }

    /// Undoes one command (`Undo`).
    pub fn undo(&mut self) -> ControllerResult<()> {
        self.cancel_mode();
        self.doc.event_db_mut().undo()?;
        self.sync_description_standard();
        Ok(())
    }

    /// Redoes one command (`Redo`).
    pub fn redo(&mut self) -> ControllerResult<()> {
        self.cancel_mode();
        self.doc.event_db_mut().redo()?;
        self.sync_description_standard();
        Ok(())
    }

    /// The symbol database follows the description standard of the event (the `DescriptionStandardChange` undo
    /// action of C#).
    fn sync_description_standard(&mut self) {
        let standard = self.doc.event_db().get_event().description_standard.clone();
        self.doc.set_description_standard(&standard);
    }

    // -----------------------------------------------------------------------------------------------------------
    // Tabs, parts, variations and the description
    // -----------------------------------------------------------------------------------------------------------

    /// The names of the tabs (`GetTabNames`).
    pub fn get_tab_names(&mut self) -> ControllerResult<Vec<String>> {
        let mut selection_mgr = self.selection_mgr();
        let count = selection_mgr.tab_count()?;
        (0..count).map(|i| selection_mgr.tab_name(i)).collect()
    }

    /// The name of the current tab (`CurrentTabName`).
    pub fn current_tab_name(&mut self) -> ControllerResult<String> {
        let mut selection_mgr = self.selection_mgr();
        let tab = selection_mgr.active_tab()?;
        selection_mgr.tab_name(tab)
    }

    /// The current course; none for all controls (`CurrentCourseId`).
    pub fn current_course_id(&mut self) -> ControllerResult<Id<Course>> {
        Ok(self.selection()?.active_course_designator.course_id())
    }

    /// The description of the description pane, with the kind of view, whether it is a course part and whether
    /// the course has a custom length (`GetDescription`).
    pub fn get_description(&mut self) -> ControllerResult<(Vec<DescriptionLine>, CourseViewKind, bool, bool)> {
        let mut selection_mgr = self.selection_mgr();
        let view = selection_mgr.active_course_view()?;
        let kind = view.kind()?;
        let course_designator = view.course_designator().clone();
        let description = selection_mgr.active_description()?.to_vec();
        let is_course_part = course_designator.is_not_all_controls() && !course_designator.all_parts();
        let has_custom_length = course_designator.is_not_all_controls()
            && self.event_db().get_course(course_designator.course_id())?.override_course_length.is_some();
        Ok((description, kind, is_course_part, has_custom_length))
    }

    /// The score column to use, if any (`GetScoreColumn`).
    pub fn get_score_column(&mut self) -> ControllerResult<i32> {
        Ok(self.selection_mgr().active_course_view()?.score_column())
    }

    /// The first and last description lines to highlight, -1 for none (`GetHighlightedDescriptionLines`).
    pub fn get_highlighted_description_lines(&mut self) -> ControllerResult<(i32, i32)> {
        self.selection_mgr().get_selected_lines()
    }

    /// The course to show in the course pane, with the secondary controls and courses (`GetCourseLayout`).
    pub fn get_course_layout(&mut self) -> ControllerResult<Arc<CourseLayout>> {
        self.selection_mgr().course_layout()
    }

    /// The topology to show; `None` for all controls and score courses (`GetTopologyLayout`).
    pub fn get_topology_layout(&mut self) -> ControllerResult<Option<Arc<CourseLayout>>> {
        self.selection_mgr().topology_layout()
    }

    /// The active tab (`ActiveTab`).
    pub fn active_tab(&mut self) -> ControllerResult<usize> {
        self.selection_mgr().active_tab()
    }

    /// The number of parts of the active course (`NumberOfParts`).
    pub fn number_of_parts(&mut self) -> ControllerResult<i32> {
        let designator = self.selection()?.active_course_designator;
        Ok(query_event::count_course_parts(self.event_db(), &designator)?)
    }

    /// The current part, -1 for all parts (`CurrentPart`).
    pub fn current_part(&mut self) -> ControllerResult<i32> {
        if self.number_of_parts()? == 1 {
            Ok(-1) // all parts
        } else {
            Ok(self.selection()?.active_course_designator.part())
        }
    }

    /// The options of the active part; `None` for all controls (`ActivePartOptions`).
    pub fn active_part_options(&mut self) -> ControllerResult<Option<PartOptions>> {
        let designator = self.selection()?.active_course_designator;
        Ok(query_event::get_part_options(self.event_db(), &designator)?)
    }

    /// Changes the options of the active part (`ChangeActivePartOptions`).
    pub fn change_active_part_options(&mut self, part_options: PartOptions) -> ControllerResult<()> {
        let designator = self.selection()?.active_course_designator;
        if designator.is_not_all_controls() {
            self.command(5107, command_name_text::CHANGE_PART_PROPERTIES(), |db| {
                change_event::change_part_options(db, &designator, part_options)
            })?;
        }
        Ok(())
    }

    /// Selects a part, -1 for all parts (`SelectPart`).
    pub fn select_part(&mut self, new_part: i32) -> ControllerResult<()> {
        let designator = self.selection()?.active_course_designator;
        let new_designator =
            if new_part == -1 { designator.with_all_parts() } else { designator.with_part_of(new_part) };
        self.selection_mgr().select_course_view(new_designator)?;
        self.cancel_mode();
        Ok(())
    }

    /// Some course has several parts (`AnyMultipart`).
    pub fn any_multipart(&self) -> bool {
        query_event::any_multipart_courses(self.event_db())
    }

    /// The active course has variations (`HasVariations`).
    pub fn has_variations(&mut self) -> ControllerResult<bool> {
        let course_id = self.selection()?.active_course_designator.course_id();
        Ok(query_event::has_variations(self.event_db(), course_id)?)
    }

    /// The variation that stands for all variations (`allVariations`).
    fn all_variations() -> VariationDescriber {
        VariationDescriber { variation_info: VariationInfo::new("", None) }
    }

    /// The variations of the active course, all variations first, then sorted by codes (`GetVariations`).
    pub fn get_variations(&mut self) -> ControllerResult<Vec<VariationDescriber>> {
        let course_id = self.selection()?.active_course_designator.course_id();
        let mut variations = query_event::get_all_variations(self.event_db(), course_id)?;
        variations.sort_by(|a, b| pp_dotnet::culture::compare_strings(&a.code_string, &b.code_string).cmp(&0));
        let mut result = vec![Controller::all_variations()];
        result.extend(variations.into_iter().map(|v| VariationDescriber { variation_info: v }));
        Ok(result)
    }

    /// The current variation (`CurrentVariation` getter).
    pub fn current_variation(&mut self) -> ControllerResult<VariationDescriber> {
        let designator = self.selection()?.active_course_designator;
        Ok(match designator.variation_info() {
            None => Controller::all_variations(),
            Some(v) => VariationDescriber { variation_info: v.clone() },
        })
    }

    /// Shows a variation, keeping the current part if the variation has it (`CurrentVariation` setter).
    pub fn set_current_variation(&mut self, value: &VariationDescriber) -> ControllerResult<()> {
        // `allVariations` holds a variation with an empty code string, not null, as in C#.
        let new_variation_info = Some(value.variation_info.clone());
        let current = self.selection()?.active_course_designator;
        let course_id = current.course_id();

        // Don't do anything if changing to the current variation path.
        if current.variation_info() == new_variation_info.as_ref() {
            return Ok(());
        }
        let mut new_designator = CourseDesignator::with_variation(course_id, new_variation_info.clone());
        if !current.all_parts() {
            let current_part = current.part();
            if current_part < query_event::count_course_parts(self.event_db(), &current)? {
                new_designator = CourseDesignator::with_variation_and_part(course_id, new_variation_info, current_part);
            }
        }
        self.selection_mgr().select_course_view(new_designator)?;
        self.cancel_mode();
        Ok(())
    }

    /// The description of the selection for the selection panel (`GetSelectionDescription`).
    pub fn get_selection_description(&mut self) -> ControllerResult<Vec<TextPart>> {
        let selection = self.selection()?;
        let designator = self.active_designator()?;
        let view = crate::course_view::CourseView::create_viewing_course_view(self.doc.event_db(), &designator)?;
        selection_describer::describe_selection(self.doc.symbol_db(), self.doc.event_db(), &view, &selection)
    }

    /// The bounds of the active view (`GetCourseBounds`).
    pub fn get_course_bounds(&mut self) -> ControllerResult<RectangleF> {
        Ok(self.selection_mgr().active_course_view()?.get_view_bounds()?)
    }

    /// Clears the selection (`ClearSelection`).
    pub fn clear_selection(&mut self) {
        self.selection_mgr().clear_selection();
    }

    /// Selects a tab (`SelectTab`).
    pub fn select_tab(&mut self, tab_index: usize) -> ControllerResult<()> {
        self.cancel_mode();
        self.selection_mgr().set_active_tab(tab_index)?;
        self.update_extra_controls_display()
    }

    /// Selects a line of the description pane (`SelectDescriptionLine`).
    pub fn select_description_line(&mut self, line: i32) -> ControllerResult<()> {
        self.cancel_mode();
        self.selection_mgr().select_description_line(line)
    }

    /// Sets the display of all controls and extra courses of the selection manager (`UpdateExtraControlsDisplay`).
    fn update_extra_controls_display(&mut self) -> ControllerResult<()> {
        let (show, kind) = if self.temporary_control_view {
            (true, self.temporary_control_view_kind)
        } else {
            (self.show_all_controls, ControlPointKind::None)
        };
        self.selection_mgr().set_all_controls_display(show, kind);
        let extra = self.extra_course_display()?;
        self.selection_mgr().set_extra_course_display(extra);
        Ok(())
    }

    /// Extra courses can be displayed: not for all controls (`CanChangeExtraCourseDisplay`).
    pub fn can_change_extra_course_display(&mut self) -> ControllerResult<CommandStatus> {
        Ok(if self.selection()?.active_course_designator.is_not_all_controls() {
            CommandStatus::Enabled
        } else {
            CommandStatus::Disabled
        })
    }

    /// The extra courses displayed with the active course (`ExtraCourseDisplay` getter).
    pub fn extra_course_display(&mut self) -> ControllerResult<Option<Vec<Id<Course>>>> {
        let course_id = self.selection()?.active_course_designator.course_id();
        Ok(self.extra_courses.get(&course_id).cloned().flatten())
    }

    /// Sets the extra courses displayed with the active course (`ExtraCourseDisplay` setter).
    pub fn set_extra_course_display(&mut self, value: Option<Vec<Id<Course>>>) -> ControllerResult<()> {
        let course_id = self.selection()?.active_course_designator.course_id();
        self.extra_courses.insert(course_id, value);
        self.update_extra_controls_display()?;
        self.force_change_update(false);
        Ok(())
    }

    /// Extra courses are displayed for some course (`CanClearExtraCourseDisplay`).
    pub fn can_clear_extra_course_display(&self) -> CommandStatus {
        if self.extra_courses.values().any(|v| v.as_ref().is_some_and(|v| !v.is_empty())) {
            CommandStatus::Enabled
        } else {
            CommandStatus::Hidden
        }
    }

    /// Clears the extra courses of all courses (`ClearExtraCourseDisplay`).
    pub fn clear_extra_course_display(&mut self) -> ControllerResult<()> {
        self.extra_courses.clear();
        self.update_extra_controls_display()
    }

    /// Show all controls is active (`ShowAllControls` getter).
    pub fn show_all_controls(&self) -> bool {
        self.show_all_controls
    }

    /// Sets show all controls (`ShowAllControls` setter).
    pub fn set_show_all_controls(&mut self, value: bool) -> ControllerResult<()> {
        if self.show_all_controls != value {
            self.show_all_controls = value;
            self.update_extra_controls_display()?;
            self.force_change_update(false);
        }
        Ok(())
    }

    /// Sets a temporary override of the all controls view, used by modes that add controls; when turned off, the
    /// `ShowAllControls` setting comes back (`SetTemporaryControlView`).
    pub fn set_temporary_control_view(
        &mut self,
        temporary_control_view: bool,
        temporary_control_view_kind: ControlPointKind,
    ) -> ControllerResult<()> {
        if self.temporary_control_view == temporary_control_view
            && self.temporary_control_view_kind == temporary_control_view_kind
        {
            return Ok(()); // no change.
        }
        self.temporary_control_view = temporary_control_view;
        self.temporary_control_view_kind = temporary_control_view_kind;
        self.update_extra_controls_display()?;
        self.force_change_update(false);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Progress, messages and errors
    // -----------------------------------------------------------------------------------------------------------

    /// Shows a progress dialog (`ShowProgressDialog`).
    pub fn show_progress_dialog(&mut self, known_duration: bool, on_cancel_pressed: Option<Box<dyn FnMut() + Send>>) {
        self.ui.show_progress_dialog(known_duration, on_cancel_pressed);
    }

    /// Updates the progress dialog; true if the user cancelled (`UpdateProgressDialog`).
    pub fn update_progress_dialog(&mut self, info: &str, fraction_done: f64) -> bool {
        self.ui.update_progress_dialog(info, fraction_done)
    }

    /// Closes the progress dialog (`EndProgressDialog`).
    pub fn end_progress_dialog(&mut self) {
        self.ui.end_progress_dialog();
    }

    /// Asks OK or cancel (`OkCancelMessage`).
    pub fn ok_cancel_message(&mut self, message: &str, ok_default: bool) -> bool {
        self.ui.ok_cancel_message(message, ok_default)
    }

    /// Shows an error message later, through the message loop of the user interface (`PostDelayedErrorMessage`).
    pub fn post_delayed_error_message(&mut self, message: &str) {
        let message = message.to_string();
        self.ui.post_delayed_action(Box::new(move |ui: &mut dyn UserInterface| ui.error_message(&message)));
    }

    /// Posts the message box of `HandleExceptions(operation, message, fillIns)` for an error: the message with
    /// its fill-ins, two line breaks and the message of the error.
    pub(crate) fn handle_error(&mut self, error: &dyn fmt::Display, message: &str, fill_ins: &[&str]) {
        let text = crate::net_format::format(message, fill_ins).unwrap_or_else(|_| message.to_string());
        self.post_delayed_error_message(&format!("{text}\r\n\r\n{error}"));
    }

    /// `HandleExceptions(operation, message, fillIns)` for the result of an operation: true if it succeeded,
    /// else the message box is posted and false returned.
    pub fn handle_exceptions<T, E: fmt::Display>(
        &mut self,
        result: Result<T, E>,
        message: &str,
        fill_ins: &[&str],
    ) -> bool {
        match result {
            Ok(_) => true,
            Err(e) => {
                self.handle_error(&e, message, fill_ins);
                false
            }
        }
    }

    /// `HandleExceptions(operation)`: the message of the error alone.
    pub fn handle_exceptions_plain<T, E: fmt::Display>(&mut self, result: Result<T, E>) -> bool {
        match result {
            Ok(_) => true,
            Err(e) => {
                self.post_delayed_error_message(&e.to_string());
                false
            }
        }
    }
}

/// The `MapFileDeleted` message for a map file.
fn misc_text_map_file_deleted(map_file_name: &str) -> String {
    misc_text::MAP_FILE_DELETED().replace("{0}", map_file_name)
}
