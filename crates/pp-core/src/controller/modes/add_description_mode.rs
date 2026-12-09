// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `AddDescriptionMode.cs`: the mode that adds a control description block to a course by dragging it out.

use super::{highlights, report};
use crate::change_event;
use crate::controller::{CommandMode, Controller, ControllerResult, DragAction, Pane, command_name_text};
use crate::course_obj::{CourseObj, DescriptionRendererSeam, MousePointerShape};
use crate::event_db::CourseDesignator;
use crate::geometry::PointF;
use crate::highlights::MapViewerHighlight;
use crate::object_store::Id;
use crate::status_bar_text;
use std::sync::Arc;

/// The mode to add a description block (`AddDescriptionMode`). The C# description lines and kind are held by
/// the description renderer.
#[derive(Debug)]
pub struct AddDescriptionMode {
    /// The course the description is added to (`courseDesignator`).
    course_designator: CourseDesignator,
    /// The renderer of the description being dragged out (`description`, `kind`, `symbolDB`).
    renderer: Box<dyn DescriptionRendererSeam>,
    /// The object being dragged out, from which the current one is made (`startingObj`).
    starting_obj: Option<CourseObj>,
    /// The object being dragged out (`currentObj`).
    current_obj: Option<CourseObj>,
    /// Where the drag began (`startLocation`).
    start_location: PointF,
    /// The handle being dragged (`handleDragging`).
    handle_dragging: PointF,
}

impl AddDescriptionMode {
    /// The mode for a course and the renderer of its description (`new AddDescriptionMode(...)`).
    pub fn new(course_designator: CourseDesignator, renderer: Box<dyn DescriptionRendererSeam>) -> AddDescriptionMode {
        AddDescriptionMode {
            course_designator,
            renderer,
            starting_obj: None,
            current_obj: None,
            start_location: PointF::default(),
            handle_dragging: PointF::default(),
        }
    }

    /// Updates the current object for a drag to a location (`DragTo`).
    fn drag_to(&mut self, location: PointF) {
        if let Some(starting_obj) = &self.starting_obj {
            let mut current = starting_obj.clone();
            current.move_handle(self.handle_dragging, location);
            self.current_obj = Some(current);
        }
    }

    /// Creates the description, unless it is ridiculously small, as one undo command, and selects it.
    fn create_description(&self, controller: &mut Controller) -> ControllerResult<()> {
        let Some(current) = self.current_obj.as_ref().and_then(|o| o.as_rect()) else { return Ok(()) };
        let upper_left = PointF::new(current.rect.left(), current.rect.bottom());
        let cell_size = current.cell_size();
        let num_columns = current.number_of_columns();
        if cell_size > 0.5 {
            let courses = [self.course_designator.with_all_variations()];
            let special_id = controller.command(1522, command_name_text::ADD_OBJECT(), |db| {
                change_event::add_description(db, false, Some(&courses), upper_left, cell_size, num_columns)
            })?;
            controller.selection_mgr().select_special(special_id)?;
        }
        Ok(())
    }
}

impl CommandMode for AddDescriptionMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_DESCRIPTION().to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.current_obj.clone()?])
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        // Begin dragging out the description block; start at 1 column.
        self.start_location = location;
        let starting = CourseObj::description(Id::none(), location, 1.0, self.renderer.clone_box(), 1);
        if let Some(rect) = starting.as_rect() {
            self.handle_dragging = PointF::new(rect.rect.right(), rect.rect.top());
        }
        self.starting_obj = Some(starting);
        self.drag_to(location);
        *display_update_needed = true;
        DragAction::ImmediateDrag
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
        self.drag_to(location);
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
        self.drag_to(location);
        let result = self.create_description(controller);
        report(controller, result);
        controller.default_command_mode();
        true
    }
}
