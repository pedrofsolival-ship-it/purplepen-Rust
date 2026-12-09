// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `MoveControlsMode.cs`: the modes of the "move all controls" command: select a control or registration mark
//! ([`SelectControlToMoveMode`]), select its new location ([`SelectNewControlLocationMode`]) and wait for the
//! confirmation ([`ConfirmAllControlsMoveMode`]).

use super::{appearance_and_ratio, highlights, offset_location, report};
use crate::controller::{
    CommandMode, Controller, ControllerError, ControllerResult, DragAction, Pane, convert_text_parts_to_tool_tip,
};
use crate::course_obj::{CourseLayer, CourseObj, CrossHairOptions, PointObjKind};
use crate::event_db::{ControlPoint, ControlPointKind, CourseAppearance, Special, SpecialKind};
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::move_all_computations::MoveAllControlsAction;
use crate::object_store::Id;
use crate::selection_describer;
use crate::status_bar_text;
use std::fmt;
use std::sync::Arc;

/// Called with the control (or none), the special (or none) and the location of the object selected to move all
/// controls by, and the controller (`MoveAllControlSelected`).
pub type MoveAllControlSelected = Box<dyn FnMut(&mut Controller, Id<ControlPoint>, Id<Special>, PointF) + Send>;

/// Called with a location selected for the object, and whether it is the final location (a click) or the mouse
/// position, and the controller (`MoveAllLocationSelected`).
pub type MoveAllLocationSelected = Box<dyn FnMut(&mut Controller, PointF, bool) + Send>;

/// The mode to select the control or registration mark that all controls move by (`SelectControlToMoveMode`).
pub struct SelectControlToMoveMode {
    /// A location that cannot be selected (`blockLocation`).
    block_location: Option<PointF>,
    /// Called when an object is selected (`controlSelected`).
    control_selected: MoveAllControlSelected,
    /// The highlight of the object under the mouse (`highlight`).
    highlight: Option<CourseObj>,
}

impl fmt::Debug for SelectControlToMoveMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SelectControlToMoveMode")
            .field("block_location", &self.block_location)
            .field("highlight", &self.highlight)
            .finish_non_exhaustive()
    }
}

impl SelectControlToMoveMode {
    /// The mode with its callback (`new SelectControlToMoveMode(...)`). The appearance and ratio that the C#
    /// constructor computes are not used.
    pub fn new(block_location: Option<PointF>, control_selected: MoveAllControlSelected) -> SelectControlToMoveMode {
        SelectControlToMoveMode { block_location, control_selected, highlight: None }
    }

    /// The control (start, finish, normal, map exchange) or registration mark under a location, not near the
    /// blocked location (`HitTestPoint`).
    fn hit_test_point(
        &self,
        controller: &mut Controller,
        mouse_location: PointF,
        pixel_size: f32,
    ) -> ControllerResult<Option<CourseObj>> {
        let layout = controller.get_course_layout()?;
        let is_point = |co: &CourseObj| co.as_point().is_some();
        let Some(course_obj) = layout.hit_test(mouse_location, pixel_size, CourseLayer::MAIN_COURSE, Some(&is_point))
        else {
            return Ok(None);
        };
        let location = course_obj.as_point().map(|p| p.location).unwrap_or_default();
        if !not_near(location, self.block_location) {
            return Ok(None);
        }
        if course_obj.control_id.is_not_none() {
            let kind = controller.event_db().get_control(course_obj.control_id)?.kind;
            if matches!(
                kind,
                ControlPointKind::Start
                    | ControlPointKind::Finish
                    | ControlPointKind::Normal
                    | ControlPointKind::MapExchange
            ) {
                return Ok(Some(course_obj.clone()));
            }
        } else if course_obj.special_id.is_not_none()
            && controller.event_db().get_special(course_obj.special_id)?.kind == SpecialKind::RegMark
        {
            return Ok(Some(course_obj.clone()));
        }
        Ok(None)
    }

    /// Highlights the object under a location, if any (`SetHighlightLocation`).
    fn set_highlight_location(
        &mut self,
        controller: &mut Controller,
        highlight_location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> ControllerResult<()> {
        if self.highlight.as_ref().and_then(|h| h.as_point()).is_some_and(|p| p.location == highlight_location) {
            return Ok(());
        }
        match self.hit_test_point(controller, highlight_location, pixel_size)? {
            Some(existing_object) => {
                if self.highlight.as_ref() == Some(&existing_object) {
                    return Ok(());
                }
                self.highlight = Some(existing_object);
                *display_update_needed = true;
            }
            None => {
                if self.highlight.is_some() {
                    self.highlight = None;
                    *display_update_needed = true;
                }
            }
        }
        Ok(())
    }
}

/// The location is more than 1 mm from the blocked location, or there is none (`NotNear`).
fn not_near(location: PointF, block_location: Option<PointF>) -> bool {
    block_location.is_none_or(|block| geometry::distance(location, block) > 1.0)
}

impl CommandMode for SelectControlToMoveMode {
    fn begin_mode(&mut self, controller: &mut Controller) {
        // Create the initial highlight.
        if let Some((location, pixel_size)) = controller.get_current_location() {
            let hit = self.hit_test_point(controller, location, pixel_size);
            let highlight_location =
                report(controller, hit).flatten().and_then(|o| o.as_point().map(|p| p.location)).unwrap_or_default();
            let mut temp = false;
            let result = self.set_highlight_location(controller, highlight_location, pixel_size, &mut temp);
            report(controller, result);
        }
    }

    fn can_cancel(&self) -> bool {
        false
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::CONTROL_FOR_MOVE_ALL_CONTROLS().to_string()
    }

    fn mouse_moved(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if pane == Pane::Map {
            let result = self.set_highlight_location(controller, location, pixel_size, display_update_needed);
            report(controller, result);
        }
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.highlight.clone()?])
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        // Delay to see if click or pan map.
        if pane == Pane::Map { DragAction::DelayedMapPan } else { DragAction::None }
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        // Did we click on a control or special?
        let hit = self.hit_test_point(controller, location, pixel_size);
        if let Some(Some(course_obj)) = report(controller, hit) {
            let highlight_location = course_obj.as_point().map(|p| p.location).unwrap_or_default();
            (self.control_selected)(controller, course_obj.control_id, course_obj.special_id, highlight_location);
        }
        false
    }

    fn get_tool_tip(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> Option<(String, String)> {
        if pane != Pane::Map {
            return None;
        }
        let tip = (|| -> ControllerResult<Option<(String, String)>> {
            let Some(course_obj) = self.hit_test_point(controller, location, pixel_size)? else { return Ok(None) };
            let is_control = course_obj.as_point().is_some_and(|p| matches!(p.kind, PointObjKind::Control { .. }));
            if !is_control || course_obj.control_id.is_none() {
                return Ok(None);
            }
            let parts = selection_describer::describe_control(
                controller.symbol_db(),
                controller.event_db(),
                course_obj.control_id,
            )?;
            Ok(Some(convert_text_parts_to_tool_tip(&parts)))
        })();
        report(controller, tip).flatten()
    }
}

/// The mode to select the new location of the object that all controls move by
/// (`SelectNewControlLocationMode`).
pub struct SelectNewControlLocationMode {
    /// The kind of control being moved (`controlPointKind`).
    control_point_kind: ControlPointKind,
    /// The kind of special being moved, if the kind of control is none (`specialKind`).
    special_kind: SpecialKind,
    /// The initial location (`initialLocation`).
    initial_location: PointF,
    /// The other location, center of a rotation or scale (`otherLocation`).
    other_location: PointF,
    /// The kind of move (`action`).
    action: MoveAllControlsAction,
    /// The ratio of the course objects (`courseObjRatio`).
    course_obj_ratio: f32,
    /// The appearance of the course (`appearance`).
    appearance: CourseAppearance,
    /// Called with the locations (`locationSelected`).
    location_selected: MoveAllLocationSelected,
    /// The highlight at the new location (`highlight`).
    highlight: Option<CourseObj>,
}

impl fmt::Debug for SelectNewControlLocationMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SelectNewControlLocationMode")
            .field("control_point_kind", &self.control_point_kind)
            .field("special_kind", &self.special_kind)
            .field("action", &self.action)
            .field("highlight", &self.highlight)
            .finish_non_exhaustive()
    }
}

impl SelectNewControlLocationMode {
    /// The mode with its callback (`new SelectNewControlLocationMode(...)`).
    pub fn new(
        controller: &mut Controller,
        control_point_kind: ControlPointKind,
        special_kind: SpecialKind,
        initial_location: PointF,
        other_location: PointF,
        action: MoveAllControlsAction,
        location_selected: MoveAllLocationSelected,
    ) -> ControllerResult<SelectNewControlLocationMode> {
        let (appearance, course_obj_ratio) = appearance_and_ratio(controller)?;
        Ok(SelectNewControlLocationMode {
            control_point_kind,
            special_kind,
            initial_location,
            other_location,
            action,
            course_obj_ratio,
            appearance,
            location_selected,
            highlight: None,
        })
    }

    /// Constrains a location to a half line for a scale, to a circle for a rotation (`ConstrainLocation`).
    fn constrain_location(&self, highlight_location: PointF) -> PointF {
        let (initial, other) = (self.initial_location, self.other_location);
        match self.action {
            MoveAllControlsAction::MoveScale => {
                // Constrain to be on a half-line.
                let constrain1 =
                    PointF::new(other.x + (initial.x - other.x) * 0.01, other.y + (initial.y - other.y) * 0.01);
                let constrain2 =
                    PointF::new(other.x + (initial.x - other.x) * 10000.0, other.y + (initial.y - other.y) * 10000.0);
                geometry::closest_point_on_line_segment(constrain1, constrain2, highlight_location)
            }
            MoveAllControlsAction::MoveRotate => {
                // Constrain to be on a circle.
                let radius = geometry::distance(initial, other);
                let angle = f64::from(highlight_location.y - other.y).atan2(f64::from(highlight_location.x - other.x));
                PointF::new((radius * angle.cos()) as f32 + other.x, (radius * angle.sin()) as f32 + other.y)
            }
            // No constraining.
            _ => highlight_location,
        }
    }

    /// Creates the highlight at a location (`SetHighlightLocation`).
    fn set_highlight_location(
        &mut self,
        highlight_location: PointF,
        display_update_needed: &mut bool,
    ) -> ControllerResult<()> {
        if self.highlight.as_ref().and_then(|h| h.as_point()).is_some_and(|p| p.location == highlight_location) {
            return Ok(());
        }
        let (ratio, appearance) = (self.course_obj_ratio, &self.appearance);
        let cross_hair = CrossHairOptions::HighlightCrossHair;
        self.highlight = Some(match self.control_point_kind {
            ControlPointKind::Normal => {
                CourseObj::control(Id::none(), Id::none(), ratio, appearance, None, highlight_location)
            }
            ControlPointKind::Start | ControlPointKind::MapExchange => {
                CourseObj::start(Id::none(), Id::none(), ratio, appearance, 0.0, highlight_location, cross_hair)
            }
            ControlPointKind::Finish => {
                CourseObj::finish(Id::none(), Id::none(), ratio, appearance, None, highlight_location, cross_hair)
            }
            ControlPointKind::None => match self.special_kind {
                SpecialKind::RegMark => CourseObj::reg_mark(Id::none(), ratio, appearance, highlight_location),
                _ => return Err(ControllerError("bad special kind".to_string())),
            },
            _ => return Err(ControllerError("bad control kind".to_string())),
        });
        *display_update_needed = true;
        Ok(())
    }
}

impl CommandMode for SelectNewControlLocationMode {
    fn begin_mode(&mut self, controller: &mut Controller) {
        // Create the initial highlight.
        if let Some((location, pixel_size)) = controller.get_current_location() {
            let mut temp = false;
            let result = self.set_highlight_location(offset_location(location, pixel_size), &mut temp);
            report(controller, result);
        }
    }

    fn can_cancel(&self) -> bool {
        false
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::NEW_LOCATION_FOR_MOVE_ALL_CONTROLS().to_string()
    }

    fn mouse_moved(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if pane != Pane::Map {
            return;
        }
        let highlight_location = self.constrain_location(offset_location(location, pixel_size));
        let result = self.set_highlight_location(highlight_location, display_update_needed);
        report(controller, result);
        (self.location_selected)(controller, highlight_location, false);
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.highlight.clone()?])
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        // Delay to see if click or pan map.
        if pane == Pane::Map { DragAction::DelayedMapPan } else { DragAction::None }
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        let highlight_location = self.constrain_location(offset_location(location, pixel_size));
        (self.location_selected)(controller, highlight_location, true);
        false
    }
}

/// The mode while waiting for the confirmation of the move of all controls: the left button pans the map
/// (`ConfirmAllControlsMoveMode`).
#[derive(Debug, Default)]
pub struct ConfirmAllControlsMoveMode;

impl CommandMode for ConfirmAllControlsMoveMode {
    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane == Pane::Map { DragAction::MapPan } else { DragAction::None }
    }

    fn can_cancel(&self) -> bool {
        false
    }
}
