//! The mode «Select route choice line» (as in Condes): the course setter clicks a route choice line of the active
//! course to select it, then edits it:
//!
//! - dragging a vertex moves it;
//! - dragging any other point of the line inserts a vertex there;
//! - a right click on a vertex removes it;
//! - Delete removes the whole route (through `delete_selection`), and the menu marks it as the best route.
//!
//! Esc ends the mode, and so does a click that hits no route: that click then acts as in the normal mode. The
//! selected route is shown with a square on each vertex.

use super::{RouteDrawingHighlight, appearance_and_ratio, report};
use crate::appearance::normal_course_appearance as nca;
use crate::controller::route_choices::RouteRef;
use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::MousePointerShape;
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::query_event;
use crate::route_choice::LegRouteChoices;
use crate::status_bar_text;
use std::sync::Arc;

/// A click this close to a line or a vertex, in pixels, hits it.
const HIT_PIXELS: f32 = 6.0;

/// What a drag changes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum DragTarget {
    /// Moves the intermediate vertex of this index.
    Vertex(usize),
    /// Inserts a vertex before the intermediate vertex of this index (after the segment it was on).
    NewVertex(usize),
}

/// The mode to select and edit route choice lines.
#[derive(Debug, Default)]
pub struct SelectRouteChoiceMode {
    /// The width of the preview line, in map mm.
    line_width: f32,
    /// The drag under way: what it changes and the route's intermediate vertices while dragging.
    drag: Option<(DragTarget, Vec<PointF>)>,
}

impl SelectRouteChoiceMode {
    /// The mode.
    pub fn new(controller: &mut Controller) -> SelectRouteChoiceMode {
        let line_width = appearance_and_ratio(controller)
            .map(|(appearance, ratio)| nca::LINE_THICKNESS * ratio * appearance.line_width)
            .unwrap_or(0.35);
        SelectRouteChoiceMode { line_width, drag: None }
    }

    /// The intermediate vertices of the selected route, as stored.
    fn selected_points(controller: &Controller) -> Option<(RouteRef, Vec<PointF>)> {
        let route = controller.selected_route()?;
        let routes = query_event::get_leg_routes(controller.event_db(), route.0, route.1).ok()?;
        Some((route, routes.get(route.2)?.points.clone()))
    }

    /// The full path of a route from its intermediate vertices.
    fn full_path(controller: &Controller, route: RouteRef, points: &[PointF]) -> Option<Vec<PointF>> {
        let start = controller.event_db().get_control(route.0).ok()?.location;
        let end = controller.event_db().get_control(route.1).ok()?.location;
        let mut path = Vec::with_capacity(points.len() + 2);
        path.push(start);
        path.extend_from_slice(points);
        path.push(end);
        Some(path)
    }

    /// The intermediate vertex of the selected route near a location, if any.
    fn vertex_at(controller: &Controller, location: PointF, pixel_size: f32) -> Option<(RouteRef, usize)> {
        let (route, points) = SelectRouteChoiceMode::selected_points(controller)?;
        let tolerance = f64::from(pixel_size * HIT_PIXELS);
        points
            .iter()
            .enumerate()
            .map(|(i, p)| (i, geometry::distance(*p, location)))
            .filter(|(_, d)| *d <= tolerance)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| (route, i))
    }

    /// What a drag that starts at a location of the selected route changes: the vertex there, or else a new vertex on
    /// the segment hit. The route may have been selected by this very press, so its vertices are looked up here.
    fn drag_of_selected(
        controller: &Controller,
        segment: usize,
        location: PointF,
        pixel_size: f32,
    ) -> Option<(DragTarget, Vec<PointF>)> {
        let (_, points) = SelectRouteChoiceMode::selected_points(controller)?;
        let target = match SelectRouteChoiceMode::vertex_at(controller, location, pixel_size) {
            Some((_, vertex)) => DragTarget::Vertex(vertex),
            None => DragTarget::NewVertex(segment),
        };
        Some((target, points))
    }

    /// The route choice line nearest to a location within the hit distance, and the index of the segment hit.
    fn route_at(
        legs: &[LegRouteChoices],
        selected: Option<RouteRef>,
        location: PointF,
        pixel_size: f32,
    ) -> Option<(RouteRef, usize)> {
        let tolerance = f64::from(pixel_size * HIT_PIXELS);
        let mut best: Option<(RouteRef, usize, f64)> = None;
        for leg in legs {
            for route in &leg.routes {
                let r = (leg.control_id1, leg.control_id2, route.route_index);
                if let Some((segment, d)) = nearest_segment(&route.path, location) {
                    // The selected route wins over another route equally close.
                    let d = if Some(r) == selected { d * 0.5 } else { d };
                    if d <= tolerance && best.is_none_or(|b| d < b.2) {
                        best = Some((r, segment, d));
                    }
                }
            }
        }
        best.map(|(r, segment, _)| (r, segment))
    }

    /// From the normal mode: if a visible route choice line is under the press (the caller has already ruled out the
    /// objects of the course, so the leg wins any tie), starts this mode with that route selected and handles the
    /// press as the mode would. `None` if no route is hit or the routes are hidden.
    pub(super) fn enter_from_press(
        controller: &mut Controller,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> Option<DragAction> {
        if !controller.show_route_choices() {
            return None;
        }
        let legs = controller.visible_route_choices().ok()?;
        let (route, segment) = SelectRouteChoiceMode::route_at(&legs, None, location, pixel_size)?;
        controller.set_selected_route(Some(route));
        let mut mode = SelectRouteChoiceMode::new(controller);
        mode.drag = SelectRouteChoiceMode::drag_of_selected(controller, segment, location, pixel_size);
        // The change of mode takes place when the press returns; the new mode already holds the drag state.
        controller.set_command_mode(Some(Box::new(mode)));
        *display_update_needed = true;
        Some(DragAction::DelayedDrag)
    }

    /// The status text when a route is selected: its number and length, the best route of the leg and the length
    /// of the leg line.
    fn selected_route_text(controller: &mut Controller) -> Option<String> {
        let (leg, index) = controller.selected_route_leg().ok()??;
        let route = leg.routes.get(index)?;
        let meters = |m: f32| format!("{} m", (f64::from(m)).round() as i64);
        Some(
            status_bar_text::SELECTED_ROUTE_CHOICE()
                .replace("{0}", &(index + 1).to_string())
                .replace("{1}", &leg.routes.len().to_string())
                .replace("{2}", &meters(route.length))
                .replace("{3}", &meters(leg.best().length))
                .replace("{4}", &meters(leg.leg_length)),
        )
    }
}

/// The index of the segment of a path nearest to a location, and the distance to it.
fn nearest_segment(path: &[PointF], location: PointF) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64)> = None;
    for i in 1..path.len() {
        let d = distance_to_segment(location, path[i - 1], path[i]);
        if best.is_none_or(|b| d < b.1) {
            best = Some((i - 1, d));
        }
    }
    best
}

/// The distance from a point to a segment.
fn distance_to_segment(p: PointF, a: PointF, b: PointF) -> f64 {
    let (ax, ay, bx, by, px, py) =
        (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y), f64::from(p.x), f64::from(p.y));
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) };
    let (cx, cy) = (ax + t * dx, ay + t * dy);
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

impl CommandMode for SelectRouteChoiceMode {
    fn begin_mode(&mut self, controller: &mut Controller) {
        controller.set_show_route_choices(true);
    }

    fn end_mode(&mut self, controller: &mut Controller) {
        controller.set_selected_route(None);
    }

    fn status_text(&mut self, controller: &mut Controller) -> String {
        SelectRouteChoiceMode::selected_route_text(controller)
            .unwrap_or_else(|| status_bar_text::SELECTING_ROUTE_CHOICE().to_string())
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
        if self.drag.is_some() || SelectRouteChoiceMode::vertex_at(controller, location, pixel_size).is_some() {
            MousePointerShape::MOVE_HANDLE
        } else {
            MousePointerShape::ARROW
        }
    }

    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let (route, stored) = SelectRouteChoiceMode::selected_points(controller)?;
        let points = match &self.drag {
            Some((_, dragged)) => dragged.clone(),
            None => stored,
        };
        let path = SelectRouteChoiceMode::full_path(controller, route, &points)?;
        let highlight = RouteDrawingHighlight::new(path, points.len(), self.line_width);
        Some(vec![Arc::new(highlight)])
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
        self.drag = None;

        // A vertex of the selected route: drag it.
        if let Some((_, vertex)) = SelectRouteChoiceMode::vertex_at(controller, location, pixel_size)
            && let Some((_, points)) = SelectRouteChoiceMode::selected_points(controller)
        {
            self.drag = Some((DragTarget::Vertex(vertex), points));
            return DragAction::DelayedDrag;
        }

        // A route choice line: select it; dragging it inserts a vertex.
        let legs = match controller.visible_route_choices() {
            Ok(legs) => legs,
            Err(e) => {
                report(controller, Err::<(), _>(e));
                return DragAction::None;
            }
        };
        match SelectRouteChoiceMode::route_at(&legs, controller.selected_route(), location, pixel_size) {
            Some((route, segment)) => {
                controller.set_selected_route(Some(route));
                self.drag = SelectRouteChoiceMode::drag_of_selected(controller, segment, location, pixel_size);
                *display_update_needed = true;
                DragAction::DelayedDrag
            }
            None => {
                // A press that hits no route leaves the tool (this clears the selected route): a click then selects
                // what is under it (a control, a leg, ...) as in the normal mode, and a drag pans the map, so that
                // the course setter never has to switch the tool off to go on working.
                controller.default_command_mode();
                *display_update_needed = true;
                DragAction::DelayedMapPan
            }
        }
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
        let Some((target, points)) = self.drag.as_mut() else {
            return;
        };
        match *target {
            DragTarget::Vertex(i) => {
                if let Some(p) = points.get_mut(i) {
                    *p = location;
                }
            }
            DragTarget::NewVertex(i) => {
                // The first move inserts the vertex; it is then moved like any other.
                let i = i.min(points.len());
                points.insert(i, location);
                *target = DragTarget::Vertex(i);
            }
        }
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
    ) -> bool {
        let Some((target, points)) = self.drag.take() else {
            return false;
        };
        if let (DragTarget::Vertex(_), Some(route)) = (target, controller.selected_route()) {
            let result = controller.change_leg_route_points(route, &points);
            report(controller, result);
        }
        true
    }

    fn left_button_cancel_drag(&mut self, _controller: &mut Controller, _pane: Pane, display_update_needed: &mut bool) {
        self.drag = None;
        *display_update_needed = true;
    }

    fn left_button_click(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
    ) -> bool {
        // A click without a drag only selects (done on the press).
        self.drag = None;
        true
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
        // On a vertex, a click removes it; elsewhere the right button pans the map.
        if SelectRouteChoiceMode::vertex_at(controller, location, pixel_size).is_some() {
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
        if let Some((route, vertex)) = SelectRouteChoiceMode::vertex_at(controller, location, pixel_size) {
            let result = controller.remove_leg_route_vertex(route, vertex);
            report(controller, result);
            return true;
        }
        false
    }

    fn is_select_route_choice_mode(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distance() {
        let a = PointF::new(0.0, 0.0);
        let b = PointF::new(10.0, 0.0);
        assert!((distance_to_segment(PointF::new(5.0, 3.0), a, b) - 3.0).abs() < 1e-9);
        assert!((distance_to_segment(PointF::new(-4.0, 3.0), a, b) - 5.0).abs() < 1e-9);
        assert!((distance_to_segment(PointF::new(1.0, 1.0), a, a) - 2f64.sqrt()).abs() < 1e-9);
        let path = [a, b, PointF::new(10.0, 10.0)];
        assert_eq!(nearest_segment(&path, PointF::new(9.0, 6.0)).map(|s| s.0), Some(1));
        assert_eq!(nearest_segment(&path, PointF::new(2.0, 1.0)).map(|s| s.0), Some(0));
    }
}
