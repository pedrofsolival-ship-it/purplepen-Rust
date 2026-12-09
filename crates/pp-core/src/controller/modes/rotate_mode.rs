// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `RotateMode.cs`: the mode that rotates a crossing point to follow the pointer.

use super::{highlights, report};
use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::{CourseObj, MousePointerShape};
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::status_bar_text;
use std::sync::Arc;

/// The mode to rotate a crossing point (`RotateMode`).
#[derive(Debug)]
pub struct RotateMode {
    /// The crossing point being changed (`courseObj`).
    course_obj: CourseObj,
}

impl RotateMode {
    /// The mode for a crossing point (`new RotateMode(...)`).
    pub fn new(course_obj: CourseObj) -> RotateMode {
        RotateMode { course_obj }
    }

    /// Turns the crossing point toward a point (`RotateToAngle`).
    fn rotate_to_angle(&mut self, point: PointF) {
        let Some(location) = self.course_obj.as_point().map(|p| p.location) else { return };
        let angle_in_radians = f64::from(point.y - location.y).atan2(f64::from(point.x - location.x));
        let angle_in_degrees = geometry::radians_to_degrees(angle_in_radians) as f32;
        self.course_obj.change_orientation(angle_in_degrees);
    }

    /// The orientation of the crossing point.
    fn orientation(&self) -> f32 {
        self.course_obj.as_point().map_or(0.0, |p| p.orientation)
    }
}

impl CommandMode for RotateMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ROTATING_OBJECT().to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.course_obj.clone()])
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
        self.rotate_to_angle(location);
        let result = controller.rotate(self.orientation());
        report(controller, result);
        controller.default_command_mode();
        DragAction::None
    }

    fn mouse_moved(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if pane != Pane::Map {
            return;
        }
        self.rotate_to_angle(location);
        *display_update_needed = true;
    }
}
