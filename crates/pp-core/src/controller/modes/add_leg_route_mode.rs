// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `AddLegRouteMode.cs`: the mode in which the course setter draws an alternative route option for the selected
//! leg. The route is always shown complete, from the center of the start control of the leg to the center of its
//! end control; the course setter only adds vertices. Every left click adds a vertex exactly where it is clicked.
//! A double click of the middle button (mouse wheel), or a second left click on the last vertex, saves the route.
//! Esc cancels (through the normal cancel of the controller). This is a separate tool from "Add Bend": bends
//! change the drawn leg, while routes only measure the leg along the possible route choices.

use super::{appearance_and_ratio, report};
use crate::appearance::normal_course_appearance as nca;
use crate::color::{CmykColor, Color};
use crate::controller::{CommandMode, Controller, ControllerResult, DragAction, Pane};
use crate::course_obj::MousePointerShape;
use crate::event_db::ControlPoint;
use crate::geometry::{self, PointF, RectangleF};
use crate::highlights::MapViewerHighlight;
use crate::matrix::Matrix;
use crate::object_store::Id;
use crate::query_event;
use crate::status_bar_text;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A second left press within this time of the previous one is a double click (`DoubleClickMilliseconds`).
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
/// ... and within this distance in pixels of the last vertex (`DoubleClickPixels`).
const DOUBLE_CLICK_PIXELS: f32 = 5.0;
/// A click this close, in pixels, to the center of the end control of the leg saves the route (not in the C#).
const END_CLICK_PIXELS: f32 = 8.0;

/// The mode to draw a route option on a leg by successive clicks (`AddLegRouteMode`).
#[derive(Debug)]
pub struct AddLegRouteMode {
    /// The start control of the leg (`controlId1`).
    control_id1: Id<ControlPoint>,
    /// The end control of the leg (`controlId2`).
    control_id2: Id<ControlPoint>,
    /// The center of the end control (`endLocation`).
    end_location: PointF,
    /// The width of the purple leg line, in map mm (`lineWidth`).
    line_width: f32,
    /// The fixed points: the start center and the vertices clicked so far (`points`).
    points: Vec<PointF>,
    /// The current mouse location, for the rubber band (`mouseLocation`).
    mouse_location: Option<PointF>,
    /// The preview of the route being drawn (`highlight`).
    highlight: Option<RouteDrawingHighlight>,
    /// The time of the last left press (`lastLeftDownTime`).
    last_left_down_time: Option<Instant>,
}

impl AddLegRouteMode {
    /// The mode for the leg between two controls (`new AddLegRouteMode(...)`).
    pub fn new(
        controller: &mut Controller,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
    ) -> ControllerResult<AddLegRouteMode> {
        // The same width as the purple leg line (see LegCourseObj).
        let (appearance, ratio) = appearance_and_ratio(controller)?;
        let line_width = nca::LINE_THICKNESS * ratio * appearance.line_width;
        let end_location = controller.event_db().get_control(control_id2)?.location;
        let start_location = controller.event_db().get_control(control_id1)?.location;
        let mut mode = AddLegRouteMode {
            control_id1,
            control_id2,
            end_location,
            line_width,
            points: vec![start_location],
            mouse_location: None,
            highlight: None,
            last_left_down_time: None,
        };
        mode.update_highlight(); // the route starts connected straight to the end control.
        Ok(mode)
    }

    /// Saves the route drawn so far (it ends at the center of the end control) and leaves the mode (`Finish`).
    pub fn finish(&mut self, controller: &mut Controller) {
        let intermediate = &self.points[1..];
        let result = controller.add_leg_route(self.control_id1, self.control_id2, intermediate);
        let saved = result.is_ok();
        report(controller, result);
        controller.default_command_mode();
        if saved {
            // The new route is the last one of the leg: it stays selected, so that the course setter sees which one it
            // is in the route choice panel (not in the C#).
            let routes = query_event::get_leg_routes(controller.event_db(), self.control_id1, self.control_id2);
            if let Ok(routes) = routes
                && !routes.is_empty()
            {
                controller.set_selected_route(Some((self.control_id1, self.control_id2, routes.len() - 1)));
            }
        }
    }

    /// A click here saves the route: it is on the center of the end control, and at least one vertex was placed.
    fn clicked_end_control(&self, location: PointF, pixel_size: f32) -> bool {
        self.points.len() > 1
            && geometry::distance(location, self.end_location) <= f64::from(pixel_size * END_CLICK_PIXELS)
    }

    /// Removes the last vertex placed, if any; the start center is never removed.
    pub fn remove_last_vertex(&mut self) -> bool {
        if self.points.len() <= 1 {
            return false;
        }
        self.points.pop();
        self.update_highlight();
        true
    }

    /// Rebuilds the preview: from the start center through the vertices and the mouse position to the end center
    /// (`UpdateHighlight`).
    fn update_highlight(&mut self) {
        let mut path = self.points.clone();
        if let Some(mouse_location) = self.mouse_location {
            path.push(mouse_location);
        }
        path.push(self.end_location);
        self.highlight = Some(RouteDrawingHighlight::new(path, self.points.len() - 1, self.line_width));
    }
}

impl CommandMode for AddLegRouteMode {
    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_LEG_ROUTE().to_string()
    }

    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let highlight = self.highlight.clone()?;
        Some(vec![Arc::new(highlight)])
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
        self.mouse_location = Some(location);
        self.update_highlight();
        *display_update_needed = true;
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
        let now = Instant::now();
        let double_click = self.points.len() > 1
            && self.last_left_down_time.is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME)
            && self
                .points
                .last()
                .is_some_and(|last| geometry::distance(location, *last) <= f64::from(pixel_size * DOUBLE_CLICK_PIXELS));
        self.last_left_down_time = Some(now);

        // A click on the end control, after at least one vertex, saves the route (no vertex is added).
        let on_end_control = self.clicked_end_control(location, pixel_size);

        if double_click || on_end_control {
            // A double click on the last point saves the route (the second press adds no vertex).
            self.finish(controller);
        } else {
            // Every click adds a vertex exactly where it is, even very close to the previous one.
            self.points.push(location);
            self.mouse_location = None;
            self.update_highlight();
        }
        *display_update_needed = true;
        // The vertex is placed on the press; the release must not count as a second click.
        DragAction::SuppressClick
    }

    fn middle_button_double_click(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        self.finish(controller);
        *display_update_needed = true;
    }

    fn is_add_leg_route_mode(&self) -> bool {
        true
    }

    fn finish_leg_route(&mut self, controller: &mut Controller) {
        self.finish(controller);
    }

    fn remove_last_route_vertex(&mut self, _controller: &mut Controller) -> bool {
        self.remove_last_vertex()
    }
}

/// The side of the vertex squares, in logical pixels (`VertexSizePixels`).
const VERTEX_SIZE_PIXELS: f32 = 5.0;
/// The thinnest line on screen, in logical pixels (`MinLineWidthPixels`).
const MIN_LINE_WIDTH_PIXELS: f32 = 1.0;

/// The preview of a route being drawn: a line as wide as the purple leg line, with a small square on each placed
/// vertex. It inverts the colours of the map below it: drawn in a dark yellow, it shows blue over white paper and
/// stays visible over any colour (`RouteDrawingHighlight`, an `IInvertingHighlight`).
#[derive(Debug, Clone)]
pub struct RouteDrawingHighlight {
    /// The whole route, from start center to end center, in map coordinates (`path`).
    path: Vec<PointF>,
    /// The number of placed vertices: `path[1]` to `path[vertex_count]` (`vertexCount`).
    vertex_count: usize,
    /// The width of the line, in map mm (`lineWidth`).
    line_width: f32,
    /// The pen (`penKey`).
    pen_key: GraphicsKey,
    /// The brush of the vertices (`brushKey`).
    brush_key: GraphicsKey,
}

impl RouteDrawingHighlight {
    /// The preview of a route (`new RouteDrawingHighlight(path, vertexCount, lineWidth)`).
    pub fn new(path: Vec<PointF>, vertex_count: usize, line_width: f32) -> RouteDrawingHighlight {
        RouteDrawingHighlight {
            path,
            vertex_count,
            line_width,
            pen_key: GraphicsKey::new(),
            brush_key: GraphicsKey::new(),
        }
    }

    /// The drawn colour: with the difference blending, white paper (1, 1, 1) shows as (0.2, 0.4, 1), blue
    /// (`drawColor`).
    fn draw_color() -> CmykColor {
        CmykColor::from_color(Color::from_rgb(204, 153, 0))
    }
}

impl MapViewerHighlight for RouteDrawingHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        let first = self.path.first().copied().unwrap_or_default();
        let (mut left, mut right, mut top, mut bottom) = (first.x, first.x, first.y, first.y);
        for pt in &self.path {
            left = left.min(pt.x);
            right = right.max(pt.x);
            top = top.min(pt.y);
            bottom = bottom.max(pt.y);
        }
        let mut bounds = RectangleF::from_ltrb(left, top, right, bottom);
        bounds.inflate(self.line_width, self.line_width);
        bounds
    }

    fn get_border_pixels(&self, layout_scale: f64) -> i32 {
        (f64::from(VERTEX_SIZE_PIXELS) * layout_scale).ceil() as i32 + 2
    }

    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        layout_scale: f64,
    ) -> GraphicsResult<()> {
        let width_pixels = geometry::transform_distance(self.line_width, xform_world_to_pixel)
            .max((f64::from(MIN_LINE_WIDTH_PIXELS) * layout_scale) as f32);
        if !g.has_pen(self.pen_key)? {
            g.create_pen(
                self.pen_key,
                RouteDrawingHighlight::draw_color(),
                width_pixels,
                LineCapMode::Round,
                LineJoinMode::Round,
                5.0,
            )?;
        }
        if !g.has_brush(self.brush_key)? {
            g.create_solid_brush(self.brush_key, RouteDrawingHighlight::draw_color())?;
        }

        let mut pixels = self.path.clone();
        xform_world_to_pixel.transform_points(&mut pixels);

        g.push_anti_aliasing(true)?;
        g.draw_polyline(self.pen_key, &pixels)?;
        let size = (f64::from(VERTEX_SIZE_PIXELS) * layout_scale) as f32;
        for pixel in pixels.iter().take(self.vertex_count + 1).skip(1) {
            g.fill_rectangle(self.brush_key, RectangleF::new(pixel.x - size / 2.0, pixel.y - size / 2.0, size, size))?;
        }
        g.pop_anti_aliasing()
    }

    fn is_inverting(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mode for a leg from (0, 0) to (100, 0), as if just started, with the given vertices already placed.
    fn mode_with(vertices: &[PointF]) -> AddLegRouteMode {
        let mut points = vec![PointF::new(0.0, 0.0)];
        points.extend_from_slice(vertices);
        let mut mode = AddLegRouteMode {
            control_id1: Id::new(1),
            control_id2: Id::new(2),
            end_location: PointF::new(100.0, 0.0),
            line_width: 0.35,
            points,
            mouse_location: None,
            highlight: None,
            last_left_down_time: None,
        };
        mode.update_highlight();
        mode
    }

    /// Backspace takes the vertices off one at a time, and never the start of the route.
    #[test]
    fn the_last_vertex_can_be_removed_one_at_a_time() {
        let mut mode = mode_with(&[PointF::new(30.0, 10.0), PointF::new(60.0, -10.0)]);
        assert!(mode.remove_last_vertex());
        assert_eq!(mode.points, vec![PointF::new(0.0, 0.0), PointF::new(30.0, 10.0)]);
        assert!(mode.remove_last_vertex());
        assert_eq!(mode.points, vec![PointF::new(0.0, 0.0)]);
        assert!(!mode.remove_last_vertex(), "nothing is left to remove");
        assert_eq!(mode.points.len(), 1);
    }

    /// A click on the end control saves the route only after a vertex was placed; a click elsewhere does not.
    #[test]
    fn a_click_on_the_end_control_finishes_only_with_a_vertex() {
        let pixel = 0.5; // 0.5 mm per pixel: the hit radius is 4 mm
        let without = mode_with(&[]);
        assert!(!without.clicked_end_control(PointF::new(100.0, 0.0), pixel), "no vertex yet");
        let with = mode_with(&[PointF::new(50.0, 10.0)]);
        assert!(with.clicked_end_control(PointF::new(100.0, 0.0), pixel));
        assert!(with.clicked_end_control(PointF::new(103.0, 2.0), pixel), "within the hit radius");
        assert!(!with.clicked_end_control(PointF::new(110.0, 0.0), pixel), "too far");
        assert!(!with.clicked_end_control(PointF::new(50.0, 10.0), pixel), "the last vertex is not the end control");
    }
}
