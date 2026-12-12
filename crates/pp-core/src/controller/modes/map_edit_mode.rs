//! The modes that edit the objects of the map while a map editing session is open (not in the C# Purple Pen).
//!
//! [`MapEditMode`] selects and moves objects and edits the nodes of a line or an area: a click selects the object
//! under the pointer (a click on the empty map clears the selection) and dragging a selected object moves the
//! selection. With one line or area selected, its nodes show as squares and the middles of its segments as smaller
//! ones: dragging a node moves it, dragging a middle adds a node there, and a right click on a node deletes it.
//!
//! [`MapDrawMode`] draws new objects with a symbol of the map: a click places a point symbol; for a line or an area
//! each click adds a point, and a click on the last point (or, for an area, on the first one) or «Finish» in the
//! map panel ends the object. Every change is one undoable change of the map.

use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::{MousePointerShape, draw_handles, highlight_brush};
use crate::geometry::{self, PointF, RectangleF, transform_point};
use crate::highlights::MapViewerHighlight;
use crate::map_editor::nodes::EditPath;
use crate::map_editor::session::{DrawKind, ObjectOutline};
use crate::matrix::Matrix;
use crate::status_bar_text;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_map::sym_def::SymDefId;
use std::sync::Arc;

/// The distance in pixels within which an object is hit.
const HIT_PIXELS: f32 = 3.0;
/// The distance in pixels within which a node or a point is hit.
const HANDLE_PIXELS: f32 = 4.0;

/// Outlines of objects of the map with square handles.
#[derive(Debug, Clone)]
pub struct MapObjectsHighlight {
    /// The outlines.
    outlines: Vec<ObjectOutline>,
    /// The handles: nodes and middles of segments.
    handles: Vec<PointF>,
    /// The brush of the handles.
    blue_brush_key: GraphicsKey,
}

impl MapObjectsHighlight {
    /// The highlight of outlines moved by an offset, with handles.
    pub fn new(outlines: Vec<ObjectOutline>, offset: PointF, handles: Vec<PointF>) -> MapObjectsHighlight {
        let outlines = outlines
            .into_iter()
            .map(|o| ObjectOutline {
                points: o.points.iter().map(|p| PointF::new(p.x + offset.x, p.y + offset.y)).collect(),
                closed: o.closed,
            })
            .collect();
        MapObjectsHighlight { outlines, handles, blue_brush_key: GraphicsKey::new() }
    }
}

impl MapViewerHighlight for MapObjectsHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        let points: Vec<PointF> =
            self.outlines.iter().flat_map(|o| o.points.iter().copied()).chain(self.handles.iter().copied()).collect();
        crate::event_db::map_crop::bounds_of(&points)
    }

    fn get_border_pixels(&self, layout_scale: f64) -> i32 {
        crate::course_obj::handle_size(layout_scale) / 2 + 3
    }

    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        layout_scale: f64,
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
        draw_handles(g, xform_world_to_pixel, layout_scale, Some(&self.handles), self.blue_brush_key)
    }
}

/// The outline of a path being edited: its curves flattened.
fn path_outline(path: &EditPath) -> Option<ObjectOutline> {
    let sym_path = path.to_sym_path()?;
    let mut points = sym_path.flattened_points().to_vec();
    if path.closed {
        points.pop();
    }
    Some(ObjectOutline { points, closed: path.closed })
}

/// The handles of a path: its nodes and the middles of its segments.
fn path_handles(path: &EditPath) -> Vec<PointF> {
    path.nodes.iter().map(|n| n.point).chain(path.segment_middles().into_iter().map(|(_, m)| m)).collect()
}

/// What is being dragged in [`MapEditMode`].
#[derive(Debug, Clone, Default)]
enum Drag {
    /// Nothing.
    #[default]
    None,
    /// The selected objects, by an offset.
    Objects(PointF),
    /// A node of the selected path, in the path as it is being changed.
    Node { index: usize, path: EditPath },
}

/// The selection and node editing mode of the map.
#[derive(Debug, Default)]
pub struct MapEditMode {
    /// The drag in progress.
    drag: Drag,
}

/// A node or the middle of a segment near a location: (true, node) or (false, segment start).
fn handle_at(path: &EditPath, location: PointF, pixel_size: f32) -> Option<(bool, usize)> {
    let near = |p: PointF| geometry::distance(location, p) <= f64::from(pixel_size * HANDLE_PIXELS);
    if let Some(i) = path.nodes.iter().position(|n| near(n.point)) {
        return Some((true, i));
    }
    path.segment_middles().into_iter().find(|(_, m)| near(*m)).map(|(i, _)| (false, i))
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

    /// The path of the single selected line or area.
    fn selected_path(controller: &Controller) -> Option<EditPath> {
        controller.map_edit.as_ref()?.selected_path().map(|(_, path)| path)
    }
}

impl CommandMode for MapEditMode {
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let highlight = match &self.drag {
            Drag::Node { path, .. } => MapObjectsHighlight::new(
                path_outline(path).into_iter().collect(),
                PointF::default(),
                path_handles(path),
            ),
            drag => {
                let outlines = controller.map_selection_outlines();
                if outlines.is_empty() {
                    return None;
                }
                let offset = if let Drag::Objects(offset) = drag { *offset } else { PointF::default() };
                let handles = match (drag, MapEditMode::selected_path(controller)) {
                    (Drag::None, Some(path)) => path_handles(&path),
                    _ => Vec::new(),
                };
                MapObjectsHighlight::new(outlines, offset, handles)
            }
        };
        Some(vec![Arc::new(highlight)])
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
        match self.drag {
            Drag::Node { .. } => MousePointerShape::MOVE_HANDLE,
            Drag::Objects(_) => MousePointerShape::SIZE_ALL,
            Drag::None => {
                if MapEditMode::selected_path(controller).is_some_and(|p| handle_at(&p, location, pixel_size).is_some())
                {
                    MousePointerShape::MOVE_HANDLE
                } else if MapEditMode::over_selection(controller, location, pixel_size) {
                    MousePointerShape::SIZE_ALL
                } else {
                    MousePointerShape::ARROW
                }
            }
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
        *display_update_needed = true;
        // A node, or the middle of a segment (a new node), of the selected line or area.
        if let Some(mut path) = MapEditMode::selected_path(controller)
            && let Some((is_node, i)) = handle_at(&path, location, pixel_size)
        {
            let index = if is_node { Some(i) } else { path.insert_node(i) };
            if let Some(index) = index {
                self.drag = Drag::Node { index, path };
                return DragAction::ImmediateDrag;
            }
        }
        let Some(session) = controller.map_edit.as_mut() else { return DragAction::None };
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
        match &mut self.drag {
            Drag::Node { index, path } => path.move_node(*index, location),
            drag => *drag = Drag::Objects(PointF::new(location.x - location_start.x, location.y - location_start.y)),
        }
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
        let result = match std::mem::take(&mut self.drag) {
            Drag::Node { index, mut path } => {
                path.move_node(index, location);
                controller.set_map_selected_path(&path)
            }
            _ => controller.move_map_selection(location.x - location_start.x, location.y - location_start.y),
        };
        super::report(controller, result);
        true
    }

    fn left_button_cancel_drag(&mut self, _controller: &mut Controller, _pane: Pane, display_update_needed: &mut bool) {
        self.drag = Drag::None;
        *display_update_needed = true;
    }

    fn right_button_down(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        // On a node, a click deletes it; elsewhere the right button pans the map.
        if MapEditMode::selected_path(controller)
            .is_some_and(|p| matches!(handle_at(&p, location, pixel_size), Some((true, _))))
        {
            DragAction::DelayedMapPan
        } else {
            DragAction::MapPan
        }
    }

    fn right_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        if let Some(mut path) = MapEditMode::selected_path(controller)
            && let Some((true, i)) = handle_at(&path, location, pixel_size)
        {
            if path.delete_node(i) {
                let result = controller.set_map_selected_path(&path);
                super::report(controller, result);
            }
            return true;
        }
        false
    }

    fn is_map_edit_mode(&self) -> bool {
        true
    }
}

/// The mode that draws new objects of the map with a symbol.
#[derive(Debug)]
pub struct MapDrawMode {
    /// The symbol.
    symdef: SymDefId,
    /// The kind of object.
    kind: DrawKind,
    /// The points placed so far.
    points: Vec<PointF>,
    /// The pointer, for the segment that follows it.
    cursor: Option<PointF>,
}

impl MapDrawMode {
    /// Draws objects of a symbol.
    pub fn new(symdef: SymDefId, kind: DrawKind) -> MapDrawMode {
        MapDrawMode { symdef, kind, points: Vec::new(), cursor: None }
    }

    /// The object can be finished: two points for a line, three for an area.
    fn can_finish(&self) -> bool {
        match self.kind {
            DrawKind::Point => false,
            DrawKind::Line => self.points.len() >= 2,
            DrawKind::Area => self.points.len() >= 3,
        }
    }

    /// Adds the object drawn to the map, then starts a new one.
    fn finish(&mut self, controller: &mut Controller) {
        if self.can_finish() {
            let points = std::mem::take(&mut self.points);
            let result = controller.add_map_object(self.symdef, &points);
            super::report(controller, result);
        }
        self.points.clear();
    }
}

impl CommandMode for MapDrawMode {
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        if self.points.is_empty() {
            // The object drawn last stays outlined until the next one starts.
            let outlines = controller.map_selection_outlines();
            return (!outlines.is_empty())
                .then(|| vec![Arc::new(MapObjectsHighlight::new(outlines, PointF::default(), Vec::new())) as _]);
        }
        let mut points = self.points.clone();
        points.extend(self.cursor);
        let outline = ObjectOutline { points, closed: self.kind == DrawKind::Area };
        Some(vec![Arc::new(MapObjectsHighlight::new(vec![outline], PointF::default(), self.points.clone()))])
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        match self.kind {
            DrawKind::Point => status_bar_text::DRAW_MAP_POINT(),
            DrawKind::Line | DrawKind::Area => status_bar_text::DRAW_MAP_LINE(),
        }
        .to_string()
    }

    fn get_mouse_cursor(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
    ) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn mouse_moved(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if pane == Pane::Map && !self.points.is_empty() {
            self.cursor = Some(location);
            *display_update_needed = true;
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
        *display_update_needed = true;
        if self.kind == DrawKind::Point {
            let result = controller.add_map_object(self.symdef, &[location]);
            super::report(controller, result);
            return DragAction::SuppressClick;
        }
        let near = |p: Option<&PointF>| {
            p.is_some_and(|p| geometry::distance(location, *p) <= f64::from(pixel_size * HANDLE_PIXELS))
        };
        let on_last = near(self.points.last());
        let on_first = self.kind == DrawKind::Area && near(self.points.first());
        if self.can_finish() && (on_last || on_first) {
            self.finish(controller);
        } else if !on_last {
            self.points.push(location);
        }
        DragAction::SuppressClick
    }

    fn finish_map_drawing(&mut self, controller: &mut Controller) {
        self.finish(controller);
    }

    /// Undo, redo and delete apply to the map while drawing too.
    fn is_map_edit_mode(&self) -> bool {
        true
    }

    fn map_drawing(&self) -> Option<(SymDefId, DrawKind, usize)> {
        Some((self.symdef, self.kind, self.points.len()))
    }
}
