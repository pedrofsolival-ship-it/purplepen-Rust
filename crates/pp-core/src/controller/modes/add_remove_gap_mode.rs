// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `AddRemoveGapMode.cs`: the modes that add or remove a gap in a control circle or a leg.

use super::{highlights, report};
use crate::circle_gap::CircleGap;
use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::{CourseObj, MousePointerShape, Shape};
use crate::geometry::PointF;
use crate::highlights::MapViewerHighlight;
use crate::leg_gap::LegGap;
use crate::status_bar_text;
use std::sync::Arc;

/// The cursor of the gap modes: a cross over the map.
fn cross_cursor(pane: Pane) -> MousePointerShape {
    if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
}

/// The highlight of the map pane alone.
fn map_highlight(pane: Pane, course_obj: &CourseObj) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
    if pane != Pane::Map {
        return None;
    }
    highlights([course_obj.clone()])
}

/// The mode to add a gap to a control (`AddControlGapMode`).
#[derive(Debug)]
pub struct AddControlGapMode {
    /// The object to change (`courseObjStart`).
    course_obj_start: CourseObj,
    /// The object being dragged on (`courseObjDrag`).
    course_obj_drag: CourseObj,
    /// Where the drag began (`startDrag`).
    start_drag: PointF,
}

impl AddControlGapMode {
    /// The mode for a control (`new AddControlGapMode(...)`).
    pub fn new(course_obj: CourseObj) -> AddControlGapMode {
        AddControlGapMode {
            course_obj_drag: course_obj.clone(),
            course_obj_start: course_obj,
            start_drag: PointF::default(),
        }
    }
}

impl CommandMode for AddControlGapMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        cross_cursor(pane)
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_CONTROL_GAP().to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        map_highlight(pane, &self.course_obj_drag)
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        self.start_drag = location;
        DragAction::DelayedDrag
    }

    fn left_button_drag(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        // Put the new set of gaps into the highlight.
        self.course_obj_drag = self.course_obj_start.clone();
        if let (Some(start), Shape::Point(drag)) = (self.course_obj_start.as_point(), &mut self.course_obj_drag.shape) {
            drag.gaps = CircleGap::add_gap_points(start.location, start.gaps.as_deref(), self.start_drag, location);
            drag.movable_gaps =
                CircleGap::add_gap_points(start.location, start.movable_gaps.as_deref(), self.start_drag, location);
        }
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
    ) -> bool {
        let result = controller.add_control_gap_between(self.start_drag, location);
        report(controller, result);
        controller.default_command_mode();
        true
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        // Create the new gap.
        let result = controller.add_control_gap(location);
        report(controller, result);
        controller.default_command_mode();
        true
    }

    fn left_button_cancel_drag(&mut self, controller: &mut Controller, _pane: Pane, display_update_needed: &mut bool) {
        // Drag was cancelled. Go back to normal mode.
        controller.default_command_mode();
        *display_update_needed = true;
    }
}

/// The mode to remove a gap from a control (`RemoveControlGapMode`).
#[derive(Debug)]
pub struct RemoveControlGapMode {
    /// The object to change (`courseObj`).
    course_obj: CourseObj,
}

impl RemoveControlGapMode {
    /// The mode for a control (`new RemoveControlGapMode(...)`).
    pub fn new(course_obj: CourseObj) -> RemoveControlGapMode {
        RemoveControlGapMode { course_obj }
    }
}

impl CommandMode for RemoveControlGapMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        cross_cursor(pane)
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::REMOVING_CONTROL_GAP().to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        map_highlight(pane, &self.course_obj)
    }

    fn left_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        let result = controller.remove_control_gap(location);
        report(controller, result);
        controller.default_command_mode();
        DragAction::SuppressClick
    }
}

/// The mode to remove a gap from a leg (`RemoveLegGapMode`).
#[derive(Debug)]
pub struct RemoveLegGapMode {
    /// The object to change (`courseObj`).
    course_obj: CourseObj,
}

impl RemoveLegGapMode {
    /// The mode for a leg (`new RemoveLegGapMode(...)`).
    pub fn new(course_obj: CourseObj) -> RemoveLegGapMode {
        RemoveLegGapMode { course_obj }
    }
}

impl CommandMode for RemoveLegGapMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        cross_cursor(pane)
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::REMOVING_LEG_GAP().to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        map_highlight(pane, &self.course_obj)
    }

    fn left_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        // Remove the gap.
        let result = controller.remove_leg_gap(location);
        report(controller, result);
        controller.default_command_mode();
        DragAction::SuppressClick
    }
}

/// The mode to add a gap to a leg (`AddLegGapMode`).
#[derive(Debug)]
pub struct AddLegGapMode {
    /// The object to change (`courseObjStart`).
    course_obj_start: CourseObj,
    /// The highlight, possibly with a gap being dragged out (`courseObjDrag`).
    course_obj_drag: CourseObj,
    /// Where the drag began (`startDrag`).
    start_drag: PointF,
}

impl AddLegGapMode {
    /// The mode for a leg (`new AddLegGapMode(...)`).
    pub fn new(course_object: CourseObj) -> AddLegGapMode {
        AddLegGapMode {
            course_obj_drag: course_object.clone(),
            course_obj_start: course_object,
            start_drag: PointF::default(),
        }
    }
}

impl CommandMode for AddLegGapMode {
    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        map_highlight(pane, &self.course_obj_drag)
    }

    fn get_mouse_cursor(&mut self, _c: &mut Controller, _pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        MousePointerShape::CROSS
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_LEG_GAP().to_string()
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        self.start_drag = location;
        DragAction::DelayedDrag
    }

    fn left_button_drag(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        // Put the new set of gaps into the highlight.
        let start = &self.course_obj_start;
        if let Some(line) = start.as_line() {
            let new_gaps = LegGap::add_gap(&line.path, line.gaps.as_deref(), self.start_drag, location);
            self.course_obj_drag = CourseObj::leg(
                start.control_id,
                start.course_control_id,
                line.course_control_id2,
                start.course_obj_ratio,
                &start.appearance,
                line.path.clone(),
                new_gaps,
            );
        }
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
    ) -> bool {
        // The current selection gives the leg that gets the gap.
        let result = controller.add_leg_gap(self.start_drag, location);
        report(controller, result);
        controller.default_command_mode();
        true
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        // The current selection gives the leg that gets the gap.
        let result = controller.add_leg_gap_at(location);
        report(controller, result);
        controller.default_command_mode();
        true
    }

    fn left_button_cancel_drag(&mut self, controller: &mut Controller, _pane: Pane, display_update_needed: &mut bool) {
        // Drag was cancelled. Go back to normal mode.
        controller.default_command_mode();
        *display_update_needed = true;
    }
}
