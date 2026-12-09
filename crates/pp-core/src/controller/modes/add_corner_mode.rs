// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `AddCornerMode.cs`: the modes that add a corner (bend) to a special or a leg, and delete one.

use super::{highlights, hit_test_object_handle, report};
use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::{CourseObj, MousePointerShape};
use crate::geometry::PointF;
use crate::highlights::MapViewerHighlight;
use crate::status_bar_text;
use std::sync::Arc;

/// The mode to add a corner to a special or a bend to a leg (`AddCornerMode`).
#[derive(Debug)]
pub struct AddCornerMode {
    /// Adding to a leg (`isLeg`).
    is_leg: bool,
    /// The highlights to display (`highlights`).
    highlights: Vec<CourseObj>,
}

impl AddCornerMode {
    /// The mode for a leg or a special, with its highlights (`new AddCornerMode(...)`).
    pub fn new(is_leg: bool, highlights: Vec<CourseObj>) -> AddCornerMode {
        AddCornerMode { is_leg, highlights }
    }
}

impl CommandMode for AddCornerMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        if self.is_leg { status_bar_text::ADDING_BEND() } else { status_bar_text::ADDING_CORNER() }.to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights(self.highlights.iter().cloned())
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
        // Create the new corner.
        let result = controller.add_corner(location);
        report(controller, result);
        controller.default_command_mode();
        DragAction::SuppressClick
    }
}

/// The mode to delete a corner from a special or a bend from a leg (`DeleteCornerMode`).
#[derive(Debug)]
pub struct DeleteCornerMode {
    /// The object (`courseObject`).
    course_object: CourseObj,
}

impl DeleteCornerMode {
    /// The mode for an object (`new DeleteCornerMode(...)`).
    pub fn new(course_object: CourseObj) -> DeleteCornerMode {
        DeleteCornerMode { course_object }
    }
}

impl CommandMode for DeleteCornerMode {
    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.course_object.clone()])
    }

    fn get_mouse_cursor(
        &mut self,
        _c: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> MousePointerShape {
        if pane == Pane::Map && hit_test_object_handle(&self.course_object, location, pixel_size).is_some() {
            MousePointerShape::DELETE_HANDLE
        } else {
            MousePointerShape::ARROW
        }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        if self.course_object.special_id.is_not_none() {
            status_bar_text::DELETING_CORNER()
        } else {
            status_bar_text::DELETING_BEND()
        }
        .to_string()
    }

    fn left_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane == Pane::Map
            && let Some(handle_location) = hit_test_object_handle(&self.course_object, location, pixel_size)
        {
            let result = controller.delete_corner(handle_location);
            report(controller, result);
            controller.default_command_mode();
        }
        DragAction::SuppressClick
    }
}
