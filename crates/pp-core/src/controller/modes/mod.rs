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

//! The command modes of the controller (phase 5, batch 5.2b): the thirteen mode files of `PurplePenCore`
//! (`DefaultMode.cs`, `AddControlMode.cs`, `RectangleSelectMode.cs`, `MoveControlsMode.cs`, `AddRemoveGapMode.cs`,
//! `AddLegRouteMode.cs`, `AddTextMode.cs`, `AddImageMode.cs`, `AddCornerMode.cs`, `AddDescriptionMode.cs`,
//! `TopologyDragControlMode.cs`, `StretchMode.cs`, `RotateMode.cs`) and the members of `Controller.cs` that only
//! create a mode (`Begin...`, `MoveAllControls...`).
//!
//! Each mode implements [`CommandMode`]; the controller is passed to each call instead of being kept by the mode,
//! and the event database, selection manager and undo manager are reached through it. The C# lambdas that create
//! objects and specials are boxed closures; the delegates of "move all controls" receive the controller too.
//!
//! Deviations:
//! - An error that the C# lets escape from a mouse handler (an exception of a command or a query) is posted as an
//!   error message and the handler goes on as if nothing had been done ([`report`]).
//! - `IDisposable disposeOnEndMode` of the print area mode is a closure called once when the mode ends.
//! - The double click of the route mode is timed with [`std::time::Instant`] (`Environment.TickCount64`).

mod add_control_mode;
mod add_corner_mode;
mod add_description_mode;
mod add_image_mode;
mod add_leg_route_mode;
mod add_remove_gap_mode;
mod add_text_mode;
mod crop_select_mode;
mod default_mode;
mod move_controls_mode;
mod rectangle_select_mode;
mod rotate_mode;
mod select_route_choice_mode;
mod stretch_mode;
mod topology_drag_control_mode;

pub use add_control_mode::{AddControlMode, AddLineAreaSpecialMode, AddPointSpecialMode};
pub use add_corner_mode::{AddCornerMode, DeleteCornerMode};
pub use add_description_mode::AddDescriptionMode;
pub use add_image_mode::AddRectangleMode;
pub use add_leg_route_mode::{AddLegRouteMode, RouteDrawingHighlight};
pub use add_remove_gap_mode::{AddControlGapMode, AddLegGapMode, RemoveControlGapMode, RemoveLegGapMode};
pub use add_text_mode::AddTextMode;
pub use crop_select_mode::CropSelectMode;
pub use default_mode::{DefaultMode, DragHandleMode, DragObjectMode};
pub use move_controls_mode::{
    ConfirmAllControlsMoveMode, MoveAllControlSelected, MoveAllLocationSelected, SelectControlToMoveMode,
    SelectNewControlLocationMode,
};
pub use rectangle_select_mode::{RectangleSelectMode, SelectingRectangleCourseObj};
pub use rotate_mode::RotateMode;
pub use select_route_choice_mode::SelectRouteChoiceMode;
pub use stretch_mode::StretchMode;
pub use topology_drag_control_mode::TopologyDragControlMode;

use super::{CommandStatus, Controller, ControllerError, ControllerResult, PrintAreaKind, command_name_text};
use crate::change_event::{self, MapExchangeType};
use crate::course_obj::{CourseObj, TextKind};
use crate::event_db::{
    ControlPoint, ControlPointKind, CourseAppearance, EmbeddedImage, LineKind, MapIssueKind, Special, SpecialKind,
};
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::misc_text;
use crate::move_all_computations::{MoveAllComputations, MoveAllControlsAction};
use crate::object_store::Id;
use crate::selection_info::SelectionKind;
use crate::special_color::SpecialColor;
use std::sync::Arc;

/// The offset in pixels from the mouse pointer to the cross-hairs of a control or special to place
/// (`PIXELOFFSETX`, `PIXELOFFSETY`).
const PIXEL_OFFSET_X: f32 = -7.0;
/// See [`PIXEL_OFFSET_X`].
const PIXEL_OFFSET_Y: f32 = 7.0;

/// The location of an object placed with the mouse: offset from the pointer by a few pixels.
fn offset_location(location: PointF, pixel_size: f32) -> PointF {
    PointF::new(location.x + PIXEL_OFFSET_X * pixel_size, location.y + PIXEL_OFFSET_Y * pixel_size)
}

/// The value of a result; an error is posted as an error message and gives `None` (the exceptions that the C#
/// mode handlers let escape).
pub(crate) fn report<T>(controller: &mut Controller, result: ControllerResult<T>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(e) => {
            controller.post_delayed_error_message(&e.to_string());
            None
        }
    }
}

/// Course objects as highlights.
fn highlights(objects: impl IntoIterator<Item = CourseObj>) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
    Some(objects.into_iter().map(|o| Arc::new(o) as Arc<dyn MapViewerHighlight>).collect())
}

/// The selected objects of the active course, empty without a selection (`selectionMgr.SelectedCourseObjects`).
fn selected_course_objects(controller: &mut Controller) -> ControllerResult<Vec<CourseObj>> {
    Ok(controller.selection_mgr().selected_course_objects()?.map(<[CourseObj]>::to_vec).unwrap_or_default())
}

/// The appearance of the course and the ratio of the course objects of the active course view
/// (`controller.GetCourseAppearance()`, `selectionMgr.ActiveCourseView.CourseObjRatio(appearance)`).
fn appearance_and_ratio(controller: &mut Controller) -> ControllerResult<(CourseAppearance, f32)> {
    let appearance = controller.get_course_appearance();
    let ratio = controller.selection_mgr().active_course_view()?.course_obj_ratio(&appearance);
    Ok((appearance, ratio))
}

/// The handle of an object within 3 pixels of a location: the index of the handle in the handles of the object
/// and its location.
fn hit_test_object_handle(course_obj: &CourseObj, location: PointF, pixel_size: f32) -> Option<PointF> {
    course_obj
        .get_handles()?
        .into_iter()
        .find(|handle| geometry::distance(location, *handle) / f64::from(pixel_size) <= 3.0)
}

/// The object is a rectangle or a text in a rectangle (`is RectCourseObj || is BasicTextCourseObj`).
fn is_rect_or_basic_text(course_obj: &CourseObj) -> bool {
    course_obj.as_rect().is_some() || course_obj.as_text().is_some_and(|t| matches!(t.kind, TextKind::BasicText { .. }))
}

// ---------------------------------------------------------------------------------------------------------------
// The members of Controller.cs that create modes
// ---------------------------------------------------------------------------------------------------------------

impl Controller {
    /// Starts the mode to add a control of a kind: control, start, finish, crossing point or map exchange
    /// (`BeginAddControlMode`).
    pub fn begin_add_control_mode(
        &mut self,
        control_kind: ControlPointKind,
        map_exchange_type: MapExchangeType,
    ) -> ControllerResult<()> {
        let all_controls = self.selection()?.active_course_designator.course_id().is_none();
        let mode = AddControlMode::new(self, all_controls, control_kind, map_exchange_type, MapIssueKind::None)?;
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to add a map issue point of a kind (`BeginAddMapIssuePointMode`).
    pub fn begin_add_map_issue_point_mode(&mut self, map_issue_kind: MapIssueKind) -> ControllerResult<()> {
        let all_controls = self.selection()?.active_course_designator.course_id().is_none();
        let mode =
            AddControlMode::new(self, all_controls, ControlPointKind::MapIssue, MapExchangeType::None, map_issue_kind)?;
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to add a point special of a kind: water, first aid, ... (`BeginAddPointSpecialMode`).
    pub fn begin_add_point_special_mode(&mut self, special_kind: SpecialKind) -> ControllerResult<()> {
        let mode = AddPointSpecialMode::new(self, special_kind)?;
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to add a line or area special of a kind: out of bounds, boundary, ...
    /// (`BeginAddLineOrAreaSpecialMode`).
    pub fn begin_add_line_or_area_special_mode(
        &mut self,
        special_kind: SpecialKind,
        is_area: bool,
    ) -> ControllerResult<()> {
        let mode = AddLineAreaSpecialMode::new(
            self,
            Box::new(move |db, pts| change_event::add_line_area_special(db, special_kind, pts)),
            is_area,
        )?;
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to add a line special (`BeginAddLineSpecialMode`).
    pub fn begin_add_line_special_mode(
        &mut self,
        color: SpecialColor,
        line_kind: LineKind,
        line_width: f32,
        gap_size: f32,
        dash_size: f32,
    ) -> ControllerResult<()> {
        let mode = AddLineAreaSpecialMode::new(
            self,
            Box::new(move |db, pts| {
                change_event::add_line_special(db, pts, color, line_kind, line_width, gap_size, dash_size)
            }),
            false,
        )?;
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to add a rectangle or ellipse special (`BeginAddRectangleSpecialMode`).
    #[allow(clippy::too_many_arguments)]
    pub fn begin_add_rectangle_special_mode(
        &mut self,
        is_ellipse: bool,
        color: SpecialColor,
        line_kind: LineKind,
        line_width: f32,
        gap_size: f32,
        dash_size: f32,
        corner_radius: f32,
    ) {
        let mode = AddRectangleMode::new(
            1.0,
            Box::new(move |appearance, rect| {
                CourseObj::rect_special(
                    Id::none(),
                    appearance,
                    is_ellipse,
                    color,
                    line_kind,
                    line_width,
                    corner_radius,
                    gap_size,
                    dash_size,
                    rect,
                )
            }),
            Box::new(move |db, rect| {
                change_event::add_rectangle_special(
                    db,
                    rect,
                    is_ellipse,
                    color,
                    line_kind,
                    line_width,
                    gap_size,
                    dash_size,
                    corner_radius,
                )
            }),
        );
        self.set_command_mode(Some(Box::new(mode)));
    }

    /// Starts the mode to add a control description block to the active course (`BeginAddDescriptionMode`).
    pub fn begin_add_description_mode(&mut self) -> ControllerResult<()> {
        let course_designator = self.selection()?.active_course_designator;
        let mut renderer = self.doc.description_source().create_renderer(self.doc.event_db(), &course_designator)?;
        // The description course object of the mode has no H column (`columnHScore` false).
        renderer.set_column_h_score(false);
        self.set_command_mode(Some(Box::new(AddDescriptionMode::new(course_designator, Box::new(renderer)))));
        Ok(())
    }

    /// Starts the mode to add a text special (`BeginAddTextSpecialMode`).
    pub fn begin_add_text_special_mode(
        &mut self,
        text: &str,
        font_name: &str,
        font_bold: bool,
        font_italic: bool,
        font_color: SpecialColor,
        font_height: f32,
    ) -> ControllerResult<()> {
        let mode = AddTextMode::new(self, text, font_name, font_bold, font_italic, font_color, font_height)?;
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to add an image special from an image file; if the file cannot be read, posts the error
    /// and returns false (`BeginAddImageSpecialMode`).
    pub fn begin_add_image_special_mode(&mut self, file_name: &str) -> bool {
        let loaded = (|| -> ControllerResult<_> {
            let bytes = std::fs::read(file_name)?;
            let bitmap = self
                .services()
                .map
                .bitmap_loader
                .read_bitmap_from_stream(&bytes)
                .map_err(|e| match crate::core_map_util::unreadable_image_reason(&bytes) {
                    Some(reason) => ControllerError(reason.to_string()),
                    None => ControllerError::from(e),
                })?
                .ok_or_else(|| ControllerError("The image format is not supported".to_string()))?;
            let image = EmbeddedImage::from_bytes(bytes)
                .ok_or_else(|| ControllerError("The image format is not supported".to_string()))?;
            Ok((Arc::from(bitmap), Arc::new(image)))
        })();
        let (bitmap, image): (Arc<dyn pp_graphics::graphics_target::GraphicsBitmap>, Arc<EmbeddedImage>) = match loaded
        {
            Ok(loaded) => loaded,
            Err(e) => {
                self.handle_error(&e, misc_text::CANNOT_READ_IMAGE_FILE(), &[file_name]);
                return false;
            }
        };
        let file_part = std::path::Path::new(file_name).file_name().map(|f| f.to_string_lossy().into_owned());
        let image_name = crate::query_event::unique_image_name(self.event_db(), &file_part.unwrap_or_default());
        let aspect_ratio = bitmap.pixel_height() as f32 / bitmap.pixel_width() as f32;
        let name_for_obj = image_name.clone();
        let mode = AddRectangleMode::new(
            aspect_ratio,
            Box::new(move |appearance, rect| {
                CourseObj::image(
                    Id::none(),
                    1.0,
                    appearance,
                    [rect.location(), PointF::new(rect.right(), rect.bottom())],
                    &name_for_obj,
                    bitmap.clone(),
                )
            }),
            Box::new(move |db, rect| change_event::add_image_special(db, rect, image.clone(), &image_name)),
        );
        self.set_command_mode(Some(Box::new(mode)));
        true
    }

    /// Starts the mode to set the print area of the current course or all courses; `dispose_on_end_mode` is
    /// called when the mode ends (`BeginSetPrintArea`).
    pub fn begin_set_print_area(
        &mut self,
        print_area: PrintAreaKind,
        dispose_on_end_mode: Option<Box<dyn FnOnce() + Send>>,
    ) -> ControllerResult<()> {
        let initial_print_area = self.get_current_print_area_rectangle_of_kind(print_area)?;
        self.set_command_mode(Some(Box::new(RectangleSelectMode::new(initial_print_area, dispose_on_end_mode))));
        Ok(())
    }

    /// Starts adding a bend to the selected leg or a corner to the selected line or area special (`BeginAddBend`).
    pub fn begin_add_bend(&mut self) -> ControllerResult<()> {
        if self.can_add_leg_bend()? == CommandStatus::Enabled {
            self.begin_add_leg_bend()
        } else if self.can_add_special_corner()? == CommandStatus::Enabled {
            self.begin_add_special_corner()
        } else {
            Ok(())
        }
    }

    /// Starts the mode to remove a bend from the selected leg or a corner from the selected special
    /// (`BeginRemoveBend`).
    pub fn begin_remove_bend(&mut self) -> ControllerResult<()> {
        let selection = self.selection()?;
        if matches!(selection.selection_kind, SelectionKind::Special | SelectionKind::Leg) {
            let course_object = first_selected_course_object(self)?;
            self.set_command_mode(Some(Box::new(DeleteCornerMode::new(course_object))));
        }
        Ok(())
    }

    /// Starts the mode to add a bend to the selected leg (`BeginAddLegBend`).
    pub fn begin_add_leg_bend(&mut self) -> ControllerResult<()> {
        if self.selection()?.selection_kind == SelectionKind::Leg {
            let highlights = selected_course_objects(self)?;
            self.set_command_mode(Some(Box::new(AddCornerMode::new(true, highlights))));
        }
        Ok(())
    }

    /// Starts the mode to add a corner to the selected special (`BeginAddSpecialCorner`).
    pub fn begin_add_special_corner(&mut self) -> ControllerResult<()> {
        if self.selection()?.selection_kind == SelectionKind::Special {
            let highlights = selected_course_objects(self)?;
            self.set_command_mode(Some(Box::new(AddCornerMode::new(false, highlights))));
        }
        Ok(())
    }

    /// Starts the mode to draw a route option on the selected leg (`BeginAddLegRoute`).
    pub fn begin_add_leg_route(&mut self) -> ControllerResult<()> {
        if self.can_add_leg_route()? != CommandStatus::Enabled {
            return Ok(());
        }
        let selection = self.selection()?;
        let control_id1 = self.event_db().get_course_control(selection.selected_course_control)?.control;
        let control_id2 = self.event_db().get_course_control(selection.selected_course_control2)?.control;
        let mode = AddLegRouteMode::new(self, control_id1, control_id2)?;
        self.set_show_route_choices(true);
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to select and edit the route choice lines of the active course; it ends the mode if it is
    /// already active.
    pub fn begin_select_route_choice(&mut self) -> ControllerResult<()> {
        if self.is_selecting_route_choice() {
            self.default_command_mode();
        } else {
            let mode = SelectRouteChoiceMode::new(self);
            self.set_command_mode(Some(Box::new(mode)));
        }
        Ok(())
    }

    /// Starts the mode to add a gap to the selected control or leg (`BeginAddGap`).
    pub fn begin_add_gap(&mut self) -> ControllerResult<()> {
        match self.selection()?.selection_kind {
            SelectionKind::Control => {
                let course_obj = first_selected_course_object(self)?;
                self.set_command_mode(Some(Box::new(AddControlGapMode::new(course_obj))));
            }
            SelectionKind::Leg => {
                let course_obj = first_selected_course_object(self)?;
                self.set_command_mode(Some(Box::new(AddLegGapMode::new(course_obj))));
            }
            _ => {}
        }
        Ok(())
    }

    /// Starts the mode to remove a gap from the selected control or leg (`BeginRemoveGap`).
    pub fn begin_remove_gap(&mut self) -> ControllerResult<()> {
        match self.selection()?.selection_kind {
            SelectionKind::Control => {
                let course_obj = first_selected_course_object(self)?;
                self.set_command_mode(Some(Box::new(RemoveControlGapMode::new(course_obj))));
            }
            SelectionKind::Leg => {
                let course_obj = first_selected_course_object(self)?;
                self.set_command_mode(Some(Box::new(RemoveLegGapMode::new(course_obj))));
            }
            _ => {}
        }
        Ok(())
    }

    /// The selected object is a crossing point, optional (special) or mandatory (control): the objects that can
    /// be rotated and stretched.
    fn selection_is_crossing_point(&mut self) -> ControllerResult<bool> {
        let selection = self.selection()?;
        Ok(match selection.selection_kind {
            SelectionKind::Special => {
                self.event_db().get_special(selection.selected_special)?.kind == SpecialKind::OptCrossing
            }
            SelectionKind::Control => {
                self.event_db().get_control(selection.selected_control)?.kind == ControlPointKind::CrossingPoint
            }
            _ => false,
        })
    }

    /// Starts the mode to rotate the selected crossing point (`BeginRotate`).
    pub fn begin_rotate(&mut self) -> ControllerResult<()> {
        if self.selection_is_crossing_point()? {
            let course_obj = first_selected_course_object(self)?;
            self.set_command_mode(Some(Box::new(RotateMode::new(course_obj))));
        }
        Ok(())
    }

    /// Starts the mode to stretch the selected crossing point (`BeginStretch`).
    pub fn begin_stretch(&mut self) -> ControllerResult<()> {
        if self.selection_is_crossing_point()? {
            let course_obj = first_selected_course_object(self)?;
            self.set_command_mode(Some(Box::new(StretchMode::new(course_obj))));
        }
        Ok(())
    }

    /// Starts the mode to select a control or registration mark to move all controls by; `block_location` is a
    /// location that cannot be selected (`MoveAllControlSelectControl`).
    pub fn move_all_control_select_control(
        &mut self,
        block_location: Option<PointF>,
        control_selected: MoveAllControlSelected,
    ) -> ControllerResult<()> {
        let mode = SelectControlToMoveMode::new(block_location, control_selected);
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Starts the mode to select the new location of the control or registration mark that all controls move
    /// by (`MoveAllControlsSelectNewLocation`).
    #[allow(clippy::too_many_arguments)]
    pub fn move_all_controls_select_new_location(
        &mut self,
        control_id: Id<ControlPoint>,
        special_id: Id<Special>,
        initial_location: PointF,
        other_location: PointF,
        action: MoveAllControlsAction,
        location_selected: MoveAllLocationSelected,
    ) -> ControllerResult<()> {
        let (control_kind, special_kind) = if control_id.is_not_none() {
            (self.event_db().get_control(control_id)?.kind, SpecialKind::default())
        } else {
            (ControlPointKind::None, self.event_db().get_special(special_id)?.kind)
        };
        let mode = SelectNewControlLocationMode::new(
            self,
            control_kind,
            special_kind,
            initial_location,
            other_location,
            action,
            location_selected,
        )?;
        self.set_command_mode(Some(Box::new(mode)));
        Ok(())
    }

    /// Moves all controls and specials by the transform of an action, as one undo command; if they were moved
    /// before, that move is undone first (`MoveAllControlsUpdateMovement`).
    pub fn move_all_controls_update_movement(
        &mut self,
        action: MoveAllControlsAction,
        points: &[PointF],
        already_updated_before: bool,
    ) -> ControllerResult<()> {
        if already_updated_before {
            // Undo the previous move all controls.
            self.undo_previous_move_all_controls()?;
        }
        let computation = MoveAllComputations::new(action, points);
        self.command(94431, command_name_text::MOVE_ALL_CONTROLS(), |db| {
            change_event::change_all_object_locations(db, &computation.matrix())
        })
    }

    /// Waits for the user to confirm the move of all controls (`MoveAllControlsWaitingForConfirmation`).
    pub fn move_all_controls_waiting_for_confirmation(&mut self) {
        self.set_command_mode(Some(Box::new(ConfirmAllControlsMoveMode)));
    }
}

/// The first selected object of the active course (`selectionMgr.SelectedCourseObjects[0]`); an error without
/// one (C#: the index is out of range).
fn first_selected_course_object(controller: &mut Controller) -> ControllerResult<CourseObj> {
    selected_course_objects(controller)?.into_iter().next().ok_or_else(ControllerError::index_out_of_range)
}
