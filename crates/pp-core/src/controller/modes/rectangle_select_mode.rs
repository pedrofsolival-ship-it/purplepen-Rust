// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `RectangleSelectMode.cs`: the mode that changes a rectangle on the map (the print area), by dragging it or the
//! handles on its edges, and the highlight of that rectangle. The mode has no user interface to exit itself.
//!
//! Unlike C#, a drag that begins outside the rectangle draws a new one, and the mode remembers that the size was
//! changed with the mouse ([`RectangleSelect::take_resized`]).

use crate::controller::{CommandMode, Controller, DragAction, Pane, RectangleSelect};
use crate::course_obj::{
    MousePointerShape, draw_bordered_rectangle, draw_handles, handle_size, highlight_brush, rect_handle_cursor,
    rect_handles,
};
use crate::geometry::{self, PointF, RectangleF, rect_from_points};
use crate::highlights::MapViewerHighlight;
use crate::matrix::Matrix;
use crate::status_bar_text;
use crate::sym_path::SymPath;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use std::fmt;

/// The highlight of the selecting rectangle: a rectangle course object of scale 1 with the default appearance,
/// whose handles can be hidden (`SelectingRectangleCourseObj`). It is never added to a map.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectingRectangleCourseObj {
    /// The rectangle (`rect`).
    pub rect: RectangleF,
    /// The handles are shown (`showHandles`).
    pub show_handles: bool,
    /// The brush of the handles.
    blue_brush_key: GraphicsKey,
}

impl SelectingRectangleCourseObj {
    /// The highlight of a rectangle, with handles.
    pub fn new(rect: RectangleF) -> SelectingRectangleCourseObj {
        SelectingRectangleCourseObj { rect, show_handles: true, blue_brush_key: GraphicsKey::new() }
    }

    /// The handles: the eight handles of the rectangle, or none (`GetHandles`).
    pub fn get_handles(&self) -> Vec<PointF> {
        if self.show_handles { rect_handles(self.rect) } else { Vec::new() }
    }

    /// The cursor of a handle (`GetHandleCursor`).
    pub fn get_handle_cursor(&self, handle_point: PointF) -> MousePointerShape {
        rect_handle_cursor(&rect_handles(self.rect), handle_point)
    }

    /// The distance of a point from the rectangle, 0 inside (`DistanceFromPoint`).
    pub fn distance_from_point(&self, pt: PointF) -> f64 {
        if self.rect.contains_point(pt) {
            return 0.0;
        }
        let r = self.rect;
        SymPath::new(&[
            PointF::new(r.left(), r.top()),
            PointF::new(r.right(), r.top()),
            PointF::new(r.right(), r.bottom()),
            PointF::new(r.left(), r.bottom()),
            PointF::new(r.left(), r.top()),
        ])
        .map_or(0.0, |path| f64::from(path.distance_from_point(pt).0))
    }

    /// Offsets the rectangle (`Offset`).
    pub fn offset(&mut self, dx: f32, dy: f32) {
        self.rect.offset(dx, dy);
    }

    /// Moves a handle: a corner moves two sides, a middle handle one (`MoveHandle`).
    pub fn move_handle(&mut self, old_handle: PointF, new_handle: PointF) {
        let index = rect_handles(self.rect).iter().position(|h| *h == old_handle);
        let (mut left, mut top, mut right, mut bottom) =
            (self.rect.left(), self.rect.top(), self.rect.right(), self.rect.bottom());
        let (change_left, change_top, change_right, change_bottom) = match index {
            Some(0) => (true, true, false, false),
            Some(1) => (false, true, false, false),
            Some(2) => (false, true, true, false),
            Some(3) => (true, false, false, false),
            Some(4) => (false, false, true, false),
            Some(5) => (true, false, false, true),
            Some(6) => (false, false, false, true),
            Some(7) => (false, false, true, true),
            _ => (false, false, false, false),
        };
        if change_left {
            left = new_handle.x;
        }
        if change_top {
            top = new_handle.y;
        }
        if change_right {
            right = new_handle.x;
        }
        if change_bottom {
            bottom = new_handle.y;
        }
        self.rect = rect_from_points(left, top, right, bottom);
    }
}

impl MapViewerHighlight for SelectingRectangleCourseObj {
    fn get_highlight_bounds(&self) -> RectangleF {
        self.rect
    }

    fn get_border_pixels(&self, layout_scale: f64) -> i32 {
        if self.show_handles { handle_size(layout_scale) / 2 } else { 0 }
    }

    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        layout_scale: f64,
    ) -> GraphicsResult<()> {
        let brush = highlight_brush(g)?;
        draw_bordered_rectangle(g, xform_world_to_pixel, self.rect, brush, false)?;
        draw_handles(g, xform_world_to_pixel, layout_scale, Some(&self.get_handles()), self.blue_brush_key)
    }
}

/// The mode to change a rectangle by dragging it or its handles (`RectangleSelectMode`). It must be exited by
/// the program.
pub struct RectangleSelectMode {
    /// The rectangle when the mode began (`originalRectangle`).
    original_rectangle: RectangleF,
    /// The highlight of the rectangle (`selectingCourseObj`).
    selecting_course_obj: SelectingRectangleCourseObj,
    /// Called when the mode ends (`disposeOnEndMode`).
    dispose_on_end_mode: Option<Box<dyn FnOnce() + Send>>,
    /// The whole rectangle is dragged (`draggingWhole`).
    dragging_whole: bool,
    /// A handle of the rectangle is dragged (`draggingHandle`).
    dragging_handle: bool,
    /// Where the drag began (`startDrag`).
    start_drag: PointF,
    /// The highlight when the drag began (`dragStartCourseObj`).
    drag_start_course_obj: SelectingRectangleCourseObj,
    /// A new rectangle is being drawn.
    drawing_new: bool,
    /// The size was changed with the mouse and has not been taken yet.
    resized: bool,
    /// The handle being dragged (`handleDrag`).
    handle_drag: PointF,
    /// The cursor of the drag of a handle (`cursorDrag`).
    cursor_drag: MousePointerShape,
    /// The whole rectangle can be dragged (`allowDrag`).
    allow_drag: bool,
    /// The rectangle can be resized with a handle (`allowResize`).
    allow_resize: bool,
}

impl fmt::Debug for RectangleSelectMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RectangleSelectMode")
            .field("original_rectangle", &self.original_rectangle)
            .field("selecting_course_obj", &self.selecting_course_obj)
            .field("allow_drag", &self.allow_drag)
            .field("allow_resize", &self.allow_resize)
            .finish_non_exhaustive()
    }
}

impl RectangleSelectMode {
    /// The mode for a rectangle; `dispose_on_end_mode` is called when it ends (`new RectangleSelectMode(...)`).
    pub fn new(rect: RectangleF, dispose_on_end_mode: Option<Box<dyn FnOnce() + Send>>) -> RectangleSelectMode {
        let selecting_course_obj = SelectingRectangleCourseObj::new(rect);
        RectangleSelectMode {
            original_rectangle: rect,
            drag_start_course_obj: selecting_course_obj.clone(),
            selecting_course_obj,
            dispose_on_end_mode,
            dragging_whole: false,
            dragging_handle: false,
            drawing_new: false,
            resized: false,
            start_drag: PointF::default(),
            handle_drag: PointF::default(),
            cursor_drag: MousePointerShape::DEFAULT,
            allow_drag: true,
            allow_resize: true,
        }
    }

    /// The handle within 3 pixels of a location and its cursor (`HitTestHandle`).
    fn hit_test_handle(&self, location: PointF, pixel_size: f32) -> Option<(PointF, MousePointerShape)> {
        self.selecting_course_obj
            .get_handles()
            .into_iter()
            .find(|handle| geometry::distance(location, *handle) / f64::from(pixel_size) <= 3.0)
            .map(|handle| (handle, self.selecting_course_obj.get_handle_cursor(handle)))
    }

    /// The location is over the rectangle, which can be dragged (`HitTestDraggable`).
    fn hit_test_draggable(&self, location: PointF, pixel_size: f32) -> bool {
        self.allow_drag && self.selecting_course_obj.distance_from_point(location) < f64::from(pixel_size * 3.0)
    }

    /// Updates the rectangle being dragged.
    fn drag_to(&mut self, location: PointF) {
        if self.dragging_whole {
            // Update the rectangle being dragged.
            self.selecting_course_obj = self.drag_start_course_obj.clone();
            self.selecting_course_obj.offset(location.x - self.start_drag.x, location.y - self.start_drag.y);
        } else if self.dragging_handle {
            // Update the rectangle where the handle is being dragged.
            self.selecting_course_obj = self.drag_start_course_obj.clone();
            let new_handle_location = PointF::new(
                self.handle_drag.x + location.x - self.start_drag.x,
                self.handle_drag.y + location.y - self.start_drag.y,
            );
            self.selecting_course_obj.move_handle(self.handle_drag, new_handle_location);
        } else if self.drawing_new {
            self.selecting_course_obj.rect =
                rect_from_points(self.start_drag.x, self.start_drag.y, location.x, location.y);
        }
    }

    /// Ends a resize or a new rectangle: one with a side of 3 pixels or less is undone, and a change of size is
    /// remembered.
    fn end_sizing(&mut self, pixel_size: f32) {
        let (old, new) = (self.drag_start_course_obj.rect, self.selecting_course_obj.rect);
        if new.width <= pixel_size * 3.0 || new.height <= pixel_size * 3.0 {
            self.selecting_course_obj = self.drag_start_course_obj.clone();
        } else if (new.width, new.height) != (old.width, old.height) {
            self.resized = true;
        }
    }
}

impl RectangleSelect for RectangleSelectMode {
    fn rectangle(&self) -> RectangleF {
        self.selecting_course_obj.rect
    }

    fn set_rectangle(&mut self, rect: RectangleF) {
        self.selecting_course_obj.rect = rect;
        self.resized = false;
    }

    fn take_resized(&mut self) -> Option<RectangleF> {
        std::mem::take(&mut self.resized).then_some(self.selecting_course_obj.rect)
    }

    fn set_allow_dragging(&mut self, allow: bool) {
        self.allow_drag = allow;
    }

    fn set_allow_resize(&mut self, allow: bool) {
        if self.allow_resize != allow {
            self.allow_resize = allow;
            self.selecting_course_obj.show_handles = allow;
        }
    }
}

impl CommandMode for RectangleSelectMode {
    fn end_mode(&mut self, _controller: &mut Controller) {
        if let Some(dispose) = self.dispose_on_end_mode.take() {
            dispose();
        }
    }

    fn get_highlights(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
    ) -> Option<Vec<std::sync::Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        Some(vec![std::sync::Arc::new(self.selecting_course_obj.clone())])
    }

    fn status_text(&mut self, controller: &mut Controller) -> String {
        let location = controller.get_current_location();
        let text = if self.drawing_new {
            status_bar_text::SIZING_RECTANGLE()
        } else if self.dragging_whole {
            status_bar_text::DRAGGING_OBJECT()
        } else if self.dragging_handle {
            status_bar_text::SIZING_RECTANGLE()
        } else if location.is_some_and(|(l, p)| self.hit_test_handle(l, p).is_some()) {
            status_bar_text::SIZE_RECTANGLE()
        } else if location.is_some_and(|(l, p)| self.hit_test_draggable(l, p)) {
            status_bar_text::DRAG_OBJECT()
        } else {
            status_bar_text::DEFAULT_RECTANGLE()
        };
        text.to_string()
    }

    fn get_mouse_cursor(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> MousePointerShape {
        if pane != Pane::Map {
            return MousePointerShape::ARROW;
        }
        if self.dragging_whole {
            MousePointerShape::SIZE_ALL
        } else if self.dragging_handle {
            self.cursor_drag
        } else if let Some((_, handle_cursor)) = self.hit_test_handle(location, pixel_size) {
            handle_cursor
        } else if self.hit_test_draggable(location, pixel_size) {
            MousePointerShape::SIZE_ALL
        } else if self.allow_resize {
            MousePointerShape::CROSS
        } else {
            MousePointerShape::DEFAULT
        }
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        // Are we initiating a drag of a corner or side?
        if let Some((handle_location, cursor)) = self.hit_test_handle(location, pixel_size) {
            self.cursor_drag = cursor;
            self.dragging_handle = true;
            self.start_drag = location;
            self.handle_drag = handle_location;
            self.drag_start_course_obj = self.selecting_course_obj.clone();
            *display_update_needed = true;
            return DragAction::ImmediateDrag;
        }
        // Are we initiating a drag of the whole object?
        if self.hit_test_draggable(location, pixel_size) {
            self.dragging_whole = true;
            self.start_drag = location;
            self.drag_start_course_obj = self.selecting_course_obj.clone();
            *display_update_needed = true;
            return DragAction::ImmediateDrag;
        }
        // Outside the rectangle: a drag draws a new one; a click does nothing.
        if self.allow_resize {
            self.drawing_new = true;
            self.start_drag = location;
            self.drag_start_course_obj = self.selecting_course_obj.clone();
            return DragAction::DelayedDrag;
        }
        DragAction::None
    }

    fn left_button_up(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) {
        self.drawing_new = false;
    }

    fn left_button_click(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
    ) -> bool {
        self.drawing_new = false;
        false
    }

    fn left_button_cancel_drag(&mut self, _controller: &mut Controller, _pane: Pane, display_update_needed: &mut bool) {
        if self.dragging_whole || self.dragging_handle || self.drawing_new {
            self.selecting_course_obj = self.drag_start_course_obj.clone();
            *display_update_needed = true;
        }
        self.dragging_whole = false;
        self.dragging_handle = false;
        self.drawing_new = false;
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
        _controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        self.drag_to(location);
        if self.dragging_handle || self.drawing_new {
            self.end_sizing(pixel_size);
        }
        self.drawing_new = false;
        self.dragging_whole = false;
        self.dragging_handle = false;
        true
    }

    fn as_rectangle_select(&mut self) -> Option<&mut dyn RectangleSelect> {
        Some(self)
    }
}
