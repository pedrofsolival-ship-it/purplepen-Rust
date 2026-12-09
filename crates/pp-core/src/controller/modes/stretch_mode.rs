// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `StretchMode.cs`: the mode that stretches a crossing point by dragging.

use super::{highlights, report};
use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::{CourseObj, MousePointerShape};
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::status_bar_text;
use std::sync::Arc;

/// The mode to stretch a crossing point (`StretchMode`).
#[derive(Debug)]
pub struct StretchMode {
    /// The crossing point being changed (`courseObj`).
    course_obj: CourseObj,
    /// The stretch when the mode began (`originalStretch`).
    original_stretch: f32,
    /// Where the drag began (`mouseDown`).
    mouse_down: PointF,
}

impl StretchMode {
    /// The mode for a crossing point (`new StretchMode(...)`).
    pub fn new(course_obj: CourseObj) -> StretchMode {
        let original_stretch = course_obj.as_point().map_or(0.0, |p| p.stretch());
        StretchMode { course_obj, original_stretch, mouse_down: PointF::default() }
    }

    /// Changes the stretch of the crossing point by the distance of a point from the center, compared with the
    /// start of the drag (`UpdateStretch`).
    fn update_stretch(&mut self, point: PointF) {
        let Some(p) = self.course_obj.as_point() else { return };
        let dist_from_center_of_obj = geometry::distance_f(p.location, point);
        let dist_drag_start_from_center_of_obj = geometry::distance_f(p.location, self.mouse_down);
        let new_stretch_distance =
            (self.original_stretch + (dist_from_center_of_obj - dist_drag_start_from_center_of_obj)).max(0.0);
        let o = &self.course_obj;
        self.course_obj = CourseObj::crossing(
            o.control_id,
            o.course_control_id,
            o.special_id,
            o.course_obj_ratio,
            &o.appearance,
            p.orientation,
            new_stretch_distance,
            p.location,
        );
    }

    /// The stretch of the crossing point.
    fn stretch(&self) -> f32 {
        self.course_obj.as_point().map_or(0.0, |p| p.stretch())
    }
}

impl CommandMode for StretchMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::STRETCHING_OBJECT().to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.course_obj.clone()])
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
        // The start point of the drag.
        self.mouse_down = location;
        DragAction::ImmediateDrag
    }

    fn left_button_drag(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if pane != Pane::Map {
            return;
        }
        self.update_stretch(location);
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        self.update_stretch(location);
        let result = controller.stretch(self.stretch());
        report(controller, result);
        controller.default_command_mode();
        true
    }
}
