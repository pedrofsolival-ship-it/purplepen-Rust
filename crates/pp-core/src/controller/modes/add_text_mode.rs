// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `AddTextMode.cs`: the mode that adds a text special, by dragging out its rectangle or clicking.

use super::{highlights, report};
use crate::appearance::normal_course_appearance as nca;
use crate::change_event;
use crate::controller::{
    CommandMode, Controller, ControllerError, ControllerResult, DragAction, Pane, command_name_text,
};
use crate::course_formatter;
use crate::course_obj::{CourseObj, MousePointerShape, TextKind};
use crate::geometry::{PointF, RectangleF};
use crate::highlights::MapViewerHighlight;
use crate::object_store::Id;
use crate::special_color::SpecialColor;
use crate::status_bar_text;
use pp_graphics::graphics_target::{TextEffects, TextMetrics};
use std::fmt;
use std::sync::Arc;

/// The mode to add a text special (`AddTextMode`).
pub struct AddTextMode {
    /// The text being added (`text`).
    text: String,
    /// The text to display, expanded for the active course (`displayText`).
    display_text: String,
    /// The font name (`fontName`).
    font_name: String,
    /// Bold (`fontBold`).
    font_bold: bool,
    /// Italic (`fontItalic`).
    font_italic: bool,
    /// The color (`fontColor`).
    font_color: SpecialColor,
    /// The height of a digit, -1 for automatic sizing (`fontHeight`).
    font_height: f32,
    /// The text metrics (`Services.TextMetricsProvider`).
    text_metrics: Arc<dyn TextMetrics>,
    /// The object being dragged out, from which the current one is made (`startingObj`).
    starting_obj: Option<CourseObj>,
    /// The object being dragged out (`currentObj`).
    current_obj: Option<CourseObj>,
    /// Where the drag began (`startLocation`).
    start_location: PointF,
    /// The handle being dragged (`handleDragging`).
    handle_dragging: PointF,
}

impl fmt::Debug for AddTextMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddTextMode")
            .field("text", &self.text)
            .field("display_text", &self.display_text)
            .field("current_obj", &self.current_obj)
            .finish_non_exhaustive()
    }
}

impl AddTextMode {
    /// The mode for a text and its font (`new AddTextMode(...)`).
    pub fn new(
        controller: &mut Controller,
        text: &str,
        font_name: &str,
        font_bold: bool,
        font_italic: bool,
        font_color: SpecialColor,
        font_height: f32,
    ) -> ControllerResult<AddTextMode> {
        let display_text = {
            let course_view = controller.selection_mgr().active_course_view()?;
            course_formatter::expand_text(course_view.event_db(), &course_view, text)?
        };
        Ok(AddTextMode {
            text: text.to_string(),
            display_text,
            font_name: font_name.to_string(),
            font_bold,
            font_italic,
            font_color,
            font_height,
            text_metrics: controller.services().map.text_metrics.clone(),
            starting_obj: None,
            current_obj: None,
            start_location: PointF::default(),
            handle_dragging: PointF::default(),
        })
    }

    /// Updates the current object for a drag to a location (`DragTo`).
    fn drag_to(&mut self, location: PointF) {
        if let Some(starting_obj) = &self.starting_obj {
            let mut current = starting_obj.clone();
            current.move_handle(self.handle_dragging, location);
            self.current_obj = Some(current);
        }
    }

    /// The current object adjusts a bounding rectangle to its font size (`currentObj.AdjustBoundingRect`).
    fn adjust_bounding_rect(&self, rect: RectangleF) -> ControllerResult<RectangleF> {
        match self.current_obj.as_ref().and_then(|o| o.as_text()) {
            Some(text) => Ok(text.adjust_bounding_rect(rect)?),
            None => Ok(rect),
        }
    }

    /// The text of a default size at a clicked location (`LeftButtonClick`).
    fn click(&self, controller: &mut Controller, location: PointF) -> ControllerResult<()> {
        // If the text is empty, use a non-empty text.
        let measure_text = if self.display_text.is_empty() { "000000" } else { self.display_text.as_str() };
        // The user just clicked. Create text of a default size.
        let face = self.text_metrics.get_text_face_metrics(
            nca::FONT_NAME_TEXT_SPECIAL,
            nca::EM_HEIGHT_DEFAULT_TEXT_SPECIAL,
            TextEffects::BOLD,
        )?;
        let size = face.get_text_size(measure_text);
        let bounding_rect = RectangleF::new(location.x, location.y - size.height, size.width, size.height);
        let bounding_rect = self.adjust_bounding_rect(bounding_rect)?;
        self.create_text_special(controller, bounding_rect)
    }

    /// The end of a drag: the dragged rectangle, or a click if it is too small (`LeftButtonEndDrag`).
    fn end_drag(&mut self, controller: &mut Controller, location: PointF) -> ControllerResult<()> {
        self.drag_to(location);
        let rect = self.current_obj.as_ref().map(CourseObj::get_highlight_bounds).unwrap_or_default();
        if rect.height < 1.0 || rect.width < 1.0 {
            // Too small. Use the click action.
            self.click(controller, location)
        } else {
            let rect = self.adjust_bounding_rect(rect)?;
            self.create_text_special(controller, rect)
        }
    }

    /// Creates the text special as one undo command and selects it (`CreateTextSpecial`).
    fn create_text_special(&self, controller: &mut Controller, bounding_rect: RectangleF) -> ControllerResult<()> {
        let current =
            self.current_obj.as_ref().and_then(|o| o.as_text()).ok_or_else(ControllerError::null_reference)?;
        let font_digit_height = match current.kind {
            TextKind::BasicText { font_digit_height, .. } => font_digit_height,
            _ => self.font_height,
        };
        let (font_name, effects, color) = (current.font_name.clone(), current.text_effects, current.font_color);
        let special_id = controller.command(1551, command_name_text::ADD_OBJECT(), |db| {
            change_event::add_text_special(
                db,
                bounding_rect,
                &self.text,
                &font_name,
                (effects.0 & TextEffects::BOLD.0) != 0,
                (effects.0 & TextEffects::ITALIC.0) != 0,
                color,
                font_digit_height,
            )
        })?;
        controller.selection_mgr().select_special(special_id)?;
        Ok(())
    }
}

impl CommandMode for AddTextMode {
    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_TEXT().to_string()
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
        // Begin dragging out the text.
        self.start_location = location;
        let starting = CourseObj::basic_text(
            self.text_metrics.clone(),
            Id::none(),
            &self.display_text,
            RectangleF::new(location.x, location.y, 0.001, 0.001),
            &self.font_name,
            course_formatter::text_effects(self.font_bold, self.font_italic),
            self.font_color,
            self.font_height,
        )
        .map_err(ControllerError::from);
        self.starting_obj = report(controller, starting);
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
        let result = self.end_drag(controller, location);
        report(controller, result);
        controller.default_command_mode();
        true
    }
}
