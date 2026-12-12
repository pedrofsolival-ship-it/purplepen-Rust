//! The mode that selects and moves the objects of the map while a map editing session is open (not in the C#
//! Purple Pen). A click selects the object under the pointer (a click on the empty map clears the selection), and
//! dragging a selected object moves the selection; the outline follows the pointer during the drag, and the move is
//! one undoable change of the map.

use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::{MousePointerShape, highlight_brush};
use crate::geometry::{PointF, RectangleF, transform_point};
use crate::highlights::MapViewerHighlight;
use crate::map_editor::session::ObjectOutline;
use crate::matrix::Matrix;
use crate::status_bar_text;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use std::sync::Arc;

/// The distance in pixels within which an object is hit.
const HIT_PIXELS: f32 = 3.0;

/// The outlines of the selected objects of the map.
#[derive(Debug, Clone)]
pub struct MapObjectsHighlight {
    /// The outlines.
    outlines: Vec<ObjectOutline>,
}

impl MapObjectsHighlight {
    /// The highlight of outlines moved by an offset.
    pub fn new(outlines: Vec<ObjectOutline>, offset: PointF) -> MapObjectsHighlight {
        let outlines = outlines
            .into_iter()
            .map(|o| ObjectOutline {
                points: o.points.iter().map(|p| PointF::new(p.x + offset.x, p.y + offset.y)).collect(),
                closed: o.closed,
            })
            .collect();
        MapObjectsHighlight { outlines }
    }
}

impl MapViewerHighlight for MapObjectsHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        crate::event_db::map_crop::bounds_of(
            &self.outlines.iter().flat_map(|o| o.points.iter().copied()).collect::<Vec<_>>(),
        )
    }

    fn get_border_pixels(&self, _layout_scale: f64) -> i32 {
        3
    }

    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        _layout_scale: f64,
    ) -> GraphicsResult<()> {
        let brush = highlight_brush(g)?;
        let pen = GraphicsKey::new();
        g.create_pen_brush(pen, brush, 2.0, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
        for outline in &self.outlines {
            let mut pixels: Vec<PointF> =
                outline.points.iter().map(|p| transform_point(*p, xform_world_to_pixel)).collect();
            if outline.closed
                && let Some(first) = pixels.first().copied()
            {
                pixels.push(first);
            }
            if pixels.len() >= 2 {
                g.draw_polyline(pen, &pixels)?;
            }
        }
        Ok(())
    }
}

/// The selection mode of the map.
#[derive(Debug, Default)]
pub struct MapEditMode {
    /// The offset of the drag in progress.
    drag_offset: Option<PointF>,
}

impl MapEditMode {
    /// The object under the pointer is selected.
    fn over_selection(controller: &Controller, location: PointF, pixel_size: f32) -> bool {
        controller
            .map_edit
            .as_ref()
            .and_then(|s| s.hit_test(location, pixel_size * HIT_PIXELS).map(|id| s.selection().contains(&id)))
            .unwrap_or(false)
    }
}

impl CommandMode for MapEditMode {
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let outlines = controller.map_selection_outlines();
        if outlines.is_empty() {
            return None;
        }
        let offset = self.drag_offset.unwrap_or_default();
        Some(vec![Arc::new(MapObjectsHighlight::new(outlines, offset))])
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::EDIT_MAP_OBJECTS().to_string()
    }

    fn get_mouse_cursor(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> MousePointerShape {
        if pane != Pane::Map {
            return MousePointerShape::ARROW;
        }
        if self.drag_offset.is_some() || MapEditMode::over_selection(controller, location, pixel_size) {
            MousePointerShape::SIZE_ALL
        } else {
            MousePointerShape::ARROW
        }
    }

    fn left_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        let Some(session) = controller.map_edit.as_mut() else { return DragAction::None };
        *display_update_needed = true;
        match session.hit_test(location, pixel_size * HIT_PIXELS) {
            Some(id) => {
                if !session.selection().contains(&id) {
                    session.select(&[id], false);
                }
                controller.force_change_update(false);
                DragAction::DelayedDrag
            }
            None => {
                session.clear_selection();
                controller.force_change_update(false);
                DragAction::None
            }
        }
    }

    fn left_button_drag(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        location_start: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        self.drag_offset = Some(PointF::new(location.x - location_start.x, location.y - location_start.y));
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        location_start: PointF,
        _pixel_size: f32,
    ) -> bool {
        self.drag_offset = None;
        let result = controller.move_map_selection(location.x - location_start.x, location.y - location_start.y);
        super::report(controller, result);
        true
    }

    fn left_button_cancel_drag(&mut self, _controller: &mut Controller, _pane: Pane, display_update_needed: &mut bool) {
        self.drag_offset = None;
        *display_update_needed = true;
    }

    fn is_map_edit_mode(&self) -> bool {
        true
    }
}
