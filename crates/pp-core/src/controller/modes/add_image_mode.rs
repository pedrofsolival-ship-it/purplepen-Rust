// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `AddImageMode.cs`: the mode that adds an image or a rectangle special, by dragging out its rectangle or
//! clicking (`AddRectangleMode`).

use super::{highlights, report};
use crate::change_event::ChangeResult;
use crate::controller::{CommandMode, Controller, ControllerResult, DragAction, Pane, command_name_text};
use crate::course_obj::{CourseObj, MousePointerShape};
use crate::event_db::{CourseAppearance, EventDB, Special};
use crate::geometry::{PointF, RectangleF};
use crate::highlights::MapViewerHighlight;
use crate::object_store::Id;
use crate::status_bar_text;
use std::fmt;
use std::sync::Arc;

/// Creates the course object shown while the rectangle is dragged out, with the appearance of the course
/// (`Func<RectangleF, CourseObj>`).
pub type CreateRectCourseObj = Box<dyn Fn(&CourseAppearance, RectangleF) -> CourseObj + Send>;

/// Creates the special of a rectangle (`Func<RectangleF, Id<Special>>`).
pub type CreateRectSpecial = Box<dyn Fn(&mut EventDB, RectangleF) -> ChangeResult<Id<Special>> + Send>;

/// The mode to add an image or a rectangle special (`AddRectangleMode`).
pub struct AddRectangleMode {
    /// The aspect ratio, height / width (`aspectRatio`).
    aspect_ratio: f32,
    /// Creates the course object (`createCourseObj`).
    create_course_obj: CreateRectCourseObj,
    /// Creates the special (`createSpecial`).
    create_special: CreateRectSpecial,
    /// The object being dragged out, from which the current one is made (`startingObj`).
    starting_obj: Option<CourseObj>,
    /// The object being dragged out (`currentObj`).
    current_obj: Option<CourseObj>,
    /// Where the drag began (`startLocation`).
    start_location: PointF,
    /// The handle being dragged (`handleDragging`).
    handle_dragging: PointF,
}

impl fmt::Debug for AddRectangleMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddRectangleMode")
            .field("aspect_ratio", &self.aspect_ratio)
            .field("current_obj", &self.current_obj)
            .finish_non_exhaustive()
    }
}

impl AddRectangleMode {
    /// The mode with an aspect ratio and the functions that create the object and the special
    /// (`new AddRectangleMode(...)`).
    pub fn new(
        aspect_ratio: f32,
        create_course_obj: CreateRectCourseObj,
        create_special: CreateRectSpecial,
    ) -> AddRectangleMode {
        AddRectangleMode {
            aspect_ratio,
            create_course_obj,
            create_special,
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

    /// The rectangle of a default size at a clicked location (`LeftButtonClick`).
    fn click(&self, controller: &mut Controller, location: PointF) -> ControllerResult<()> {
        // The user just clicked. Create a rectangle of a default size.
        let aspect = self.aspect_ratio;
        let (width, height) = if aspect < 1.0 { (60.0, 60.0 * aspect) } else { (60.0 / aspect, 60.0) };
        self.create_image_special(controller, RectangleF::new(location.x, location.y, width, height))
    }

    /// Creates the special as one undo command and selects it (`CreateImageSpecial`).
    fn create_image_special(&self, controller: &mut Controller, bounding_rect: RectangleF) -> ControllerResult<()> {
        let special_id =
            controller.command(1851, command_name_text::ADD_OBJECT(), |db| (self.create_special)(db, bounding_rect))?;
        controller.selection_mgr().select_special(special_id)?;
        Ok(())
    }
}

impl CommandMode for AddRectangleMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_RECTANGLE().to_string()
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.current_obj.clone()?])
    }

    fn left_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        // Begin dragging out the image.
        self.start_location = location;
        let appearance = controller.get_course_appearance();
        self.starting_obj = Some((self.create_course_obj)(
            &appearance,
            RectangleF::new(location.x, location.y, 0.1, 0.1 * self.aspect_ratio),
        ));
        self.handle_dragging = location;
        self.drag_to(location);
        *display_update_needed = true;
        DragAction::DelayedDrag // also allow a click.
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
        let result = self.click(controller, location);
        report(controller, result);
        controller.default_command_mode();
        true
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
        let rect = self.current_obj.as_ref().and_then(|o| o.as_rect()).map(|r| r.rect).unwrap_or_default();
        let result = if rect.height < 1.0 || rect.width < 1.0 {
            // Too small. Use the click action.
            self.click(controller, location)
        } else {
            self.create_image_special(controller, rect)
        };
        report(controller, result);
        controller.default_command_mode();
        true
    }
}
