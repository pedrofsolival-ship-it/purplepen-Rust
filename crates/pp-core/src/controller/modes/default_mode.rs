// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `DefaultMode.cs`: the default mode (clicking an object selects it; dragging a selected object or one of its
//! handles moves it) and the two modes it starts, [`DragObjectMode`] and [`DragHandleMode`]. `BaseMode` is the
//! set of default methods of [`CommandMode`].

use super::add_control_mode::create_leg_highlights;
use super::{
    SelectRouteChoiceMode, TopologyDragControlMode, highlights, hit_test_object_handle, is_rect_or_basic_text, report,
    selected_course_objects,
};
use crate::controller::multi_select::{DragItemsMode, ItemHighlight, SelectItemsMode, hit_selected_item};
use crate::controller::smart_guides::{self, DragThreshold, Snapper, drag_highlights};
use crate::controller::{CommandMode, Controller, ControllerResult, DragAction, Pane, convert_text_parts_to_tool_tip};
use crate::course_layout::CourseLayout;
use crate::course_obj::{CourseLayer, CourseObj, LineObjKind, MousePointerShape, PointObjKind, Shape, TextKind};
use crate::course_view::CourseViewKind;
use crate::event_db::{ControlPointKind, Special};
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::object_store::Id;
use crate::selection_describer;
use crate::status_bar_text;
use std::sync::Arc;

/// The default mode (`DefaultMode`): clicking an object selects it; hovering over a selected object gives a move
/// cursor if it can be moved; pressing the button over a selected object or one of its handles starts a drag.
#[derive(Debug, Default)]
pub struct DefaultMode;

/// The object is a leg (`LegCourseObj` or `FlaggedLegCourseObj`).
fn is_leg(course_obj: &CourseObj) -> bool {
    course_obj.as_line().is_some_and(|l| matches!(l.kind, LineObjKind::Leg | LineObjKind::FlaggedLeg))
}

/// The object is a map issue point not attached to a control.
fn is_detached_map_issue(course_obj: &CourseObj) -> bool {
    course_obj.as_point().is_some_and(|p| matches!(p.kind, PointObjKind::MapIssue { .. }))
        && course_obj.control_id.is_none()
}

/// The object is a drop target of the topology view (`TopologyDropTargetCourseObj`).
pub(super) fn is_drop_target(course_obj: &CourseObj) -> bool {
    course_obj.as_point().is_some_and(|p| matches!(p.kind, PointObjKind::TopologyDropTarget { .. }))
}

/// The filter of the objects that can be clicked: drop targets are the only objects of the all variations layer
/// that can be clicked, and map issue points not attached to a control cannot be clicked.
fn clickable(co: &CourseObj) -> bool {
    !(co.layer == CourseLayer::ALL_VARIATIONS && !is_drop_target(co)) && !is_detached_map_issue(co)
}

/// The course object can be dragged: legs and detached map issue points cannot (`DraggableObject`).
fn draggable_object(course_obj: &CourseObj) -> bool {
    !is_leg(course_obj) && !is_detached_map_issue(course_obj)
}

/// The selected object with a handle within 3 pixels of a location, the handle location and its cursor
/// (`HitTestHandle`).
fn hit_test_handle(
    selected: &[CourseObj],
    location: PointF,
    pixel_size: f32,
) -> Option<(CourseObj, PointF, MousePointerShape)> {
    selected.iter().find_map(|course_obj| {
        let handle = hit_test_object_handle(course_obj, location, pixel_size)?;
        Some((course_obj.clone(), handle, course_obj.get_handle_cursor(handle)))
    })
}

/// The selected, draggable object under a location (`HitTestDraggable`).
fn hit_test_draggable(selected: &[CourseObj], location: PointF, pixel_size: f32) -> Option<CourseObj> {
    CourseLayout::hit_test_collection(selected, location, pixel_size, CourseLayer::ALL, None)
        .filter(|o| draggable_object(o))
        .cloned()
}

/// The layout of a pane: the course or the topology (`GetCourseLayout`, `GetTopologyLayout`).
fn pane_layout(controller: &mut Controller, pane: Pane) -> ControllerResult<Option<Arc<CourseLayout>>> {
    match pane {
        Pane::Map => Ok(Some(controller.get_course_layout()?)),
        Pane::Topology => controller.get_topology_layout(),
    }
}

/// The object hit in the main course, then in the descriptions, then (topology) in the all variations layer
/// (`HitTest`).
fn hit_test(
    controller: &mut Controller,
    pane: Pane,
    location: PointF,
    pixel_size: f32,
    filter: &dyn Fn(&CourseObj) -> bool,
) -> ControllerResult<Option<CourseObj>> {
    let Some(layout) = pane_layout(controller, pane)? else { return Ok(None) };
    let mut hit = layout.hit_test(location, pixel_size, CourseLayer::MAIN_COURSE, Some(filter));
    if hit.is_none() {
        hit = layout.hit_test(location, pixel_size, CourseLayer::DESCRIPTIONS, Some(filter));
    }
    if hit.is_none() && pane == Pane::Topology {
        hit = layout.hit_test(location, pixel_size, CourseLayer::ALL_VARIATIONS, Some(filter));
    }
    Ok(hit.cloned())
}

impl DefaultMode {
    /// The selected objects, empty if there are none or they cannot be read, or when several items are selected
    /// (they have no handles and are dragged together).
    fn selected(controller: &mut Controller) -> Vec<CourseObj> {
        if !controller.selected_specials().is_empty() {
            return Vec::new();
        }
        let selected = selected_course_objects(controller);
        report(controller, selected).unwrap_or_default()
    }

    /// The tooltip of the object under a location (`GetToolTip`).
    fn tool_tip(
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> ControllerResult<Option<(String, String)>> {
        let scale_ratio = controller.selection_mgr().active_course_view()?.scale_ratio();
        let Some(layout) = pane_layout(controller, pane)? else { return Ok(None) };
        let not_drop_target = |co: &CourseObj| !is_drop_target(co);
        let mut touched = None;
        for layer in CourseLayer::MAIN_COURSE.0..=CourseLayer::ALL_CONTROLS.0 {
            if touched.is_none() {
                touched = layout.hit_test(location, pixel_size, CourseLayer(layer), Some(&not_drop_target));
            }
        }
        let Some(touched) = touched else { return Ok(None) };
        let parts = selection_describer::describe_course_object(
            controller.symbol_db(),
            controller.event_db(),
            touched,
            scale_ratio,
        )?;
        Ok(parts.map(|parts| convert_text_parts_to_tool_tip(&parts)))
    }
}

impl CommandMode for DefaultMode {
    fn can_cancel(&self) -> bool {
        // The default mode is not cancelable.
        false
    }

    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        // No command in progress. Just return the active selected objects (several items, without handles).
        if pane == Pane::Map
            && let Some(items) = controller.multi_selection_highlights()
        {
            return Some(items);
        }
        let mut selection_mgr = controller.selection_mgr();
        let selected = match pane {
            Pane::Map => selection_mgr.selected_course_objects().ok().flatten(),
            Pane::Topology => selection_mgr.selected_topology_objects().ok().flatten(),
        }?;
        highlights(selected.iter().cloned())
    }

    fn status_text(&mut self, controller: &mut Controller) -> String {
        let location = controller.get_current_location();
        if let Some((location, pixel_size)) = location {
            let selected = DefaultMode::selected(controller);
            if let Some((course_obj, _, _)) = hit_test_handle(&selected, location, pixel_size) {
                return if is_rect_or_basic_text(&course_obj) {
                    status_bar_text::SIZE_RECTANGLE()
                } else {
                    status_bar_text::DRAG_CORNER()
                }
                .to_string();
            }
            if hit_test_draggable(&selected, location, pixel_size).is_some() {
                return status_bar_text::DRAG_OBJECT().to_string();
            }
        }
        status_bar_text::DEFAULT_STATUS().to_string()
    }

    fn get_mouse_cursor(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> MousePointerShape {
        if pane != Pane::Map {
            return MousePointerShape::DEFAULT;
        }
        let items = controller.selected_specials();
        if !items.is_empty()
            && let Ok(objects) = controller.course_objects_of_specials(&items)
            && hit_selected_item(&objects, location, pixel_size)
        {
            return MousePointerShape::SIZE_ALL;
        }
        let selected = DefaultMode::selected(controller);
        if let Some((_, _, handle_cursor)) = hit_test_handle(&selected, location, pixel_size) {
            handle_cursor
        } else if hit_test_draggable(&selected, location, pixel_size).is_some() {
            MousePointerShape::SIZE_ALL
        } else {
            MousePointerShape::DEFAULT
        }
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        let clicked = hit_test(controller, pane, location, pixel_size, &clickable);
        if pane == Pane::Map && controller.shift_held() {
            // Shift and a click adds an item to the selection or takes it out (not in the C#).
            if let Some(Some(item)) = report(controller, clicked)
                && item.special_id.is_not_none()
            {
                let result = controller.toggle_special_in_selection(item.special_id);
                report(controller, result);
            }
            return false;
        }
        controller.clear_multi_selection();
        match report(controller, clicked) {
            Some(Some(clicked_object)) => controller.selection_mgr().select_course_object(&clicked_object),
            Some(None) if pane == Pane::Map => controller.clear_selection(), // clicked on nothing.
            _ => {}
        }
        false
    }

    fn left_button_drag(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        location_start: PointF,
        pixel_size: f32,
        _display_update_needed: &mut bool,
    ) {
        if pane == Pane::Topology {
            let clicked = hit_test(controller, pane, location_start, pixel_size, &clickable);
            if let Some(Some(clicked_object)) = report(controller, clicked) {
                let mode = TopologyDragControlMode::new(clicked_object, location_start, location);
                controller.set_command_mode(Some(Box::new(mode)));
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
        match pane {
            Pane::Map => {
                // Several items selected: a drag on one of them moves them all (not in the C#).
                let items = controller.selected_specials();
                if !items.is_empty() && !controller.shift_held() {
                    let objects = controller.course_objects_of_specials(&items);
                    if let Some(objects) = report(controller, objects)
                        && hit_selected_item(&objects, location, pixel_size)
                    {
                        controller.set_command_mode(Some(Box::new(DragItemsMode::new(items, objects, location))));
                        *display_update_needed = true;
                        return DragAction::ImmediateDrag;
                    }
                }
                // Shift and a drag over an empty part of the map selects the items inside a rectangle.
                if controller.shift_held() {
                    let hit = hit_test(controller, pane, location, pixel_size, &clickable);
                    if let Some(None) = report(controller, hit) {
                        controller.set_command_mode(Some(Box::new(SelectItemsMode::new(location))));
                        *display_update_needed = true;
                        return DragAction::ImmediateDrag;
                    }
                    return DragAction::DelayedMapPan;
                }
                let selected = DefaultMode::selected(controller);
                // Are we initiating a drag of a corner?
                if let Some((clicked_object, handle_location, _)) = hit_test_handle(&selected, location, pixel_size) {
                    let mode = DragHandleMode::new(clicked_object, handle_location, location);
                    controller.set_command_mode(Some(Box::new(mode)));
                    *display_update_needed = true;
                    return DragAction::ImmediateDrag;
                }
                // Are we initiating a drag of an object?
                if let Some(clicked_object) = hit_test_draggable(&selected, location, pixel_size) {
                    let mode = DragObjectMode::new(clicked_object, location);
                    controller.set_command_mode(Some(Box::new(mode)));
                    *display_update_needed = true;
                    return DragAction::ImmediateDrag;
                }
                // A route choice line under the press, where no object of the course is (a leg or a control wins
                // any tie): edit the route as in the tool «Select route».
                let hit = hit_test(controller, pane, location, pixel_size, &clickable);
                if let Some(None) = report(controller, hit)
                    && let Some(action) =
                        SelectRouteChoiceMode::enter_from_press(controller, location, pixel_size, display_update_needed)
                {
                    return action;
                }
                DragAction::DelayedMapPan
            }
            Pane::Topology => {
                let not_drop_target = |co: &CourseObj| !is_drop_target(co);
                let clicked = hit_test(controller, pane, location, pixel_size, &not_drop_target);
                let Some(Some(clicked_object)) = report(controller, clicked) else { return DragAction::None };
                // Can drag control numbers, crossing points, or map exchanges.
                let can_drag = match &clicked_object.shape {
                    Shape::Text(t) => matches!(t.kind, TextKind::ControlNumber { .. }),
                    Shape::Point(p) => match p.kind {
                        PointObjKind::Crossing { .. } => true,
                        PointObjKind::Start { .. } => controller
                            .event_db()
                            .get_control(clicked_object.control_id)
                            .is_ok_and(|c| c.kind == ControlPointKind::MapExchange),
                        _ => false,
                    },
                    _ => false,
                };
                if can_drag {
                    controller.selection_mgr().select_course_object(&clicked_object);
                    *display_update_needed = true;
                    DragAction::DelayedDrag
                } else {
                    DragAction::None
                }
            }
        }
    }

    fn get_tool_tip(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> Option<(String, String)> {
        let tip = DefaultMode::tool_tip(controller, pane, location, pixel_size);
        report(controller, tip).flatten()
    }
}

/// The mode while an object is dragged to a new position (`DragObjectMode`).
#[derive(Debug)]
pub struct DragObjectMode {
    /// The object when the drag began (`courseObjectStart`).
    course_object_start: CourseObj,
    /// The object being dragged (`courseObjectDrag`).
    course_object_drag: CourseObj,
    /// Where the drag began (`startDrag`).
    start_drag: PointF,
    /// The current location (`currentLocation`).
    current_location: PointF,
    /// The legs to and from a dragged control, also highlighted (`additionalHighlights`).
    additional_highlights: Vec<CourseObj>,
    /// The guides of a dragged item (not in the C#).
    snapper: Snapper,
    /// The distance before which nothing moves (not in the C#).
    threshold: DragThreshold,
}

impl DragObjectMode {
    /// Starts dragging an object from a location (`new DragObjectMode(...)`).
    pub fn new(course_object: CourseObj, start_drag: PointF) -> DragObjectMode {
        DragObjectMode {
            course_object_drag: course_object.clone(),
            course_object_start: course_object,
            start_drag,
            current_location: start_drag,
            additional_highlights: Vec::new(),
            snapper: Snapper::default(),
            threshold: DragThreshold::default(),
        }
    }

    /// The object is a control number or code (`ControlNumberCourseObj`, `CodeCourseObj`): its center point.
    fn number_center(&self) -> Option<PointF> {
        match self.course_object_start.as_text()?.kind {
            TextKind::ControlNumber { center_point } | TextKind::Code { center_point } => Some(center_point),
            _ => None,
        }
    }

    /// A control point is dragged, not a special or a number (`AreDraggingControlPoint`).
    fn are_dragging_control_point(&self) -> bool {
        self.course_object_start.special_id.is_none() && self.number_center().is_none()
    }

    /// The legs to and from a dragged control of a course, and the orientation of a dragged start.
    fn update_leg_highlights(&mut self, controller: &mut Controller) -> ControllerResult<()> {
        let start = &self.course_object_start;
        let Some(location) = self.course_object_drag.as_point().map(|p| p.location) else { return Ok(()) };
        let control_kind = controller.event_db().get_control(start.control_id)?.kind;
        let course_view = controller.selection_mgr().active_course_view()?;

        // Find the index of this course control in the course view.
        let Some(index) =
            course_view.control_views().iter().position(|v| v.course_control_ids.contains(&start.course_control_id))
        else {
            return Ok(());
        };

        // Get previous and next controls.
        let first_of = |i: i32| {
            usize::try_from(i)
                .ok()
                .and_then(|i| course_view.control_views().get(i))
                .and_then(|v| v.course_control_ids.first().copied())
                .unwrap_or_else(Id::none)
        };
        let prev_course_control = first_of(course_view.get_prev_control(index));
        let next_course_control = first_of(course_view.get_next_control(index));
        let ratio = course_view.course_obj_ratio(&start.appearance);
        let view_kind = course_view.kind()?;

        // Get additional highlights to and from those controls.
        self.additional_highlights = create_leg_highlights(
            controller.event_db(),
            location,
            self.course_object_drag.control_id,
            control_kind,
            prev_course_control,
            next_course_control,
            ratio,
            &start.appearance,
        )?;

        // If we're dragging the start, update the angle of the start appropriately.
        if matches!(control_kind, ControlPointKind::Start | ControlPointKind::MapExchange | ControlPointKind::MapIssue)
            && matches!(view_kind, CourseViewKind::Normal | CourseViewKind::AllVariations)
            && let Some(path_from_start) = self.additional_highlights.last().and_then(|o| o.as_line())
        {
            let pts = path_from_start.path.flattened_points();
            if pts.len() >= 2 {
                let angle_out = f64::from(pts[1].y - pts[0].y).atan2(f64::from(pts[1].x - pts[0].x));
                if !angle_out.is_nan() {
                    let angle_in_degrees = geometry::radians_to_degrees(angle_out) as f32;
                    self.course_object_drag.change_orientation(angle_in_degrees);
                }
            }
        }
        Ok(())
    }

    /// Moves the dragged object by the drag.
    fn finish_drag(&self, controller: &mut Controller, location: PointF) -> ControllerResult<()> {
        let delta_x = location.x - self.start_drag.x;
        let delta_y = location.y - self.start_drag.y;
        let start = &self.course_object_start;

        if start.special_id.is_not_none() {
            // Moving a special.
            controller.move_special_delta(start.special_id, delta_x, delta_y)
        } else if let Some(original_location) = self.number_center() {
            // Dragging a number around. Update the course control with a new number.
            let new_location = PointF::new(original_location.x + delta_x, original_location.y + delta_y);
            controller.move_control_number(start.control_id, start.course_control_id, new_location)
        } else if let Some(point) = start.as_point() {
            // Move the control to the new location.
            let new_location = PointF::new(point.location.x + delta_x, point.location.y + delta_y);
            controller.move_control_in_current_course(start.control_id, new_location)
        } else {
            Ok(())
        }
    }
}

impl CommandMode for DragObjectMode {
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        if self.course_object_start.special_id.is_not_none() {
            // An item: drawn as it will be, with the guides it meets.
            let outline = Arc::new(ItemHighlight(self.course_object_drag.clone())) as Arc<dyn MapViewerHighlight>;
            let delta = (self.current_location.x - self.start_drag.x, self.current_location.y - self.start_drag.y);
            let start = std::slice::from_ref(&self.course_object_start);
            return Some(self.snapper.move_highlights(controller, start, delta, vec![outline]));
        }
        highlights(std::iter::once(self.course_object_drag.clone()).chain(self.additional_highlights.iter().cloned()))
    }

    fn hidden_specials(&self) -> Vec<Id<Special>> {
        let id = self.course_object_start.special_id;
        if id.is_not_none() { vec![id] } else { Vec::new() }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::DRAGGING_OBJECT().to_string()
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane == Pane::Map { DragAction::ImmediateDrag } else { DragAction::None }
    }

    fn left_button_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if !self.threshold.passed(self.start_drag, location, pixel_size) {
            return;
        }
        let mut location = location;
        let id = self.course_object_start.special_id;
        if id.is_not_none() {
            // An item is drawn to the edges and centres of the other items and of the page (not in the C#).
            let delta = (location.x - self.start_drag.x, location.y - self.start_drag.y);
            let bounds = self.course_object_start.snap_bounds();
            let (dx, dy) = self.snapper.snap_move(controller, &[id], bounds, delta, pixel_size);
            location = PointF::new(self.start_drag.x + dx, self.start_drag.y + dy);
        }
        self.current_location = location;

        // Update the highlight.
        self.course_object_drag = self.course_object_start.clone();
        self.course_object_drag.offset(location.x - self.start_drag.x, location.y - self.start_drag.y);

        // If we're dragging a control in a course (not all controls) then add additional highlights for the
        // leg(s) to/from the control.
        if self.are_dragging_control_point() && self.course_object_start.course_control_id.is_not_none() {
            let result = self.update_leg_highlights(controller);
            report(controller, result);
        }

        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        if self.threshold.passed(self.start_drag, location, pixel_size) {
            // The shift of the guides met by the last move.
            let location = self.snapper.shifted(location);
            let result = self.finish_drag(controller, location);
            report(controller, result);
        }
        controller.default_command_mode();
        false
    }

    fn left_button_cancel_drag(&mut self, controller: &mut Controller, _pane: Pane, _display_update_needed: &mut bool) {
        // Drag was cancelled. Go back to normal mode.
        controller.default_command_mode();
    }

    fn get_mouse_cursor(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
    ) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::SIZE_ALL } else { MousePointerShape::ARROW }
    }
}

/// The mode while a handle of a line, area, leg, rectangle or control is dragged to a new position
/// (`DragHandleMode`).
#[derive(Debug)]
pub struct DragHandleMode {
    /// The object when the drag began (`courseObjectStart`).
    course_object_start: CourseObj,
    /// The object being dragged (`courseObjectDrag`).
    course_object_drag: CourseObj,
    /// The handle being dragged (`handleLocation`).
    handle_location: PointF,
    /// Where the drag began (`startDrag`).
    start_drag: PointF,
    /// The current location (`currentLocation`).
    current_location: PointF,
    /// The cursor of the handle (`handleCursor`).
    handle_cursor: MousePointerShape,
    /// The guides of a resized item (not in the C#).
    snapper: Snapper,
    /// The distance before which nothing moves (not in the C#).
    threshold: DragThreshold,
}

impl DragHandleMode {
    /// Starts dragging a handle of an object (`new DragHandleMode(...)`).
    pub fn new(course_object: CourseObj, handle_location: PointF, start_drag: PointF) -> DragHandleMode {
        DragHandleMode {
            course_object_drag: course_object.clone(),
            handle_cursor: course_object.get_handle_cursor(handle_location),
            course_object_start: course_object,
            handle_location,
            start_drag,
            current_location: start_drag,
            snapper: Snapper::default(),
            threshold: DragThreshold::default(),
        }
    }

    /// The handle turns an item.
    fn is_rotating(&self) -> bool {
        self.course_object_start.special_id.is_not_none()
            && self.course_object_start.is_rotation_handle(self.handle_location)
    }

    /// Changes the event for the moved handle.
    fn finish_drag(&self, controller: &mut Controller, location: PointF) -> ControllerResult<()> {
        let start = &self.course_object_start;
        let handle = self.handle_location;
        let delta_x = location.x - self.start_drag.x;
        let delta_y = location.y - self.start_drag.y;
        let new_handle_location = PointF::new(handle.x + delta_x, handle.y + delta_y);

        let keep = controller.keep_proportions();
        if start.special_id.is_not_none() && start.is_rotation_handle(handle) {
            // Turning a rectangle, ellipse, text or image with its rotation handle (not in the C#).
            controller.turn_special(start.special_id, start.angle_to(new_handle_location))
        } else if start.special_id.is_not_none() {
            // Moving a corner of a special.
            let mut moved = start.clone();
            if let Some(rect_obj) = start.as_rect() {
                moved.move_handle_keeping(handle, location, keep);
                let Some(moved_rect) = moved.as_rect() else { return Ok(()) };
                let rect = moved_rect.rect;
                if matches!(rect_obj.kind, crate::course_obj::RectKind::Description(_)) {
                    // Moving a description. Descriptions are rather special in the way their locations are used.
                    let locations = [
                        PointF::new(rect.left(), rect.bottom()),
                        PointF::new(rect.left() + moved_rect.cell_size(), rect.bottom()),
                    ];
                    controller.move_special_with_columns(start.special_id, &locations, moved_rect.number_of_columns())
                } else {
                    // Moving rectangle handles is sort of special too.
                    let locations = [PointF::new(rect.left(), rect.bottom()), PointF::new(rect.right(), rect.top())];
                    controller.move_special(start.special_id, &locations)
                }
            } else if start.as_text().is_some_and(|t| matches!(t.kind, TextKind::BasicText { .. })) {
                // Moving text handles is sort of special too.
                moved.move_handle(handle, location);
                let mut rect = moved.unturned_highlight_bounds();
                if let Some(moved_text) = moved.as_text() {
                    rect = moved_text.adjust_bounding_rect(rect)?;
                }
                let locations = [PointF::new(rect.left(), rect.bottom()), PointF::new(rect.right(), rect.top())];
                controller.move_special(start.special_id, &locations)
            } else {
                controller.move_special_point(start.special_id, handle, new_handle_location)
            }
        } else if is_leg(start) {
            // Moving a leg bend.
            let course_control_id2 = start.as_line().map_or_else(Id::none, |l| l.course_control_id2);
            controller.move_leg_bend_or_gap(start.course_control_id, course_control_id2, handle, new_handle_location)
        } else if start
            .as_point()
            .is_some_and(|p| matches!(p.kind, PointObjKind::Control { .. } | PointObjKind::Finish { .. }))
        {
            let mut point_obj = start.clone();
            point_obj.move_handle(handle, location);
            let movable_gaps = point_obj.as_point().and_then(|p| p.movable_gaps.clone());
            controller.move_control_gap(start.control_id, movable_gaps.as_deref())
        } else {
            // Unknown situation.
            Ok(())
        }
    }
}

impl CommandMode for DragHandleMode {
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        if self.course_object_start.special_id.is_not_none() {
            // An item: drawn as it will be, with its handles and the guides it meets.
            let outline = Arc::new(self.course_object_drag.clone()) as Arc<dyn MapViewerHighlight>;
            return drag_highlights(
                controller,
                std::slice::from_ref(&self.course_object_drag),
                vec![outline],
                &self.snapper.guides,
            );
        }
        highlights([self.course_object_drag.clone()])
    }

    fn hidden_specials(&self) -> Vec<Id<Special>> {
        let id = self.course_object_start.special_id;
        if id.is_not_none() { vec![id] } else { Vec::new() }
    }

    fn drag_badge(&mut self, _controller: &mut Controller) -> Option<String> {
        if self.course_object_start.special_id.is_none() || self.current_location == self.start_drag {
            return None;
        }
        if self.is_rotating() {
            return Some(smart_guides::angle_badge(self.course_object_drag.rotation));
        }
        let b = self.course_object_drag.unturned_box()?;
        Some(smart_guides::size_badge(b.width, b.height))
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        if self.course_object_start.is_rotation_handle(self.handle_location) {
            status_bar_text::ROTATING_OBJECT()
        } else if is_rect_or_basic_text(&self.course_object_drag) {
            status_bar_text::SIZING_RECTANGLE()
        } else {
            status_bar_text::DRAGGING_CORNER()
        }
        .to_string()
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        DragAction::ImmediateDrag
    }

    fn left_button_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if !self.threshold.passed(self.start_drag, location, pixel_size) {
            return;
        }
        let mut location = location;
        let id = self.course_object_start.special_id;
        if id.is_not_none() && !self.is_rotating() && self.course_object_start.rotation == 0.0 {
            // The handle of an item that is not turned is drawn to the guides (not in the C#).
            let handle = PointF::new(
                self.handle_location.x + location.x - self.start_drag.x,
                self.handle_location.y + location.y - self.start_drag.y,
            );
            let snapped = self.snapper.snap_handle(controller, &[id], handle, pixel_size);
            location = PointF::new(location.x + snapped.x - handle.x, location.y + snapped.y - handle.y);
        }
        self.current_location = location;
        let keep = controller.keep_proportions();

        // Update the highlight.
        self.course_object_drag = self.course_object_start.clone();
        let new_handle_location = PointF::new(
            self.handle_location.x + location.x - self.start_drag.x,
            self.handle_location.y + location.y - self.start_drag.y,
        );
        self.course_object_drag.move_handle_keeping(self.handle_location, new_handle_location, keep);

        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        if self.threshold.passed(self.start_drag, location, pixel_size) {
            // The shift of the guides met by the last move.
            let location = self.snapper.shifted(location);
            let result = self.finish_drag(controller, location);
            report(controller, result);
        }
        controller.default_command_mode();
        false
    }

    fn left_button_cancel_drag(&mut self, controller: &mut Controller, _pane: Pane, _display_update_needed: &mut bool) {
        // Drag was cancelled. Go back to normal mode.
        controller.default_command_mode();
    }

    fn get_mouse_cursor(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
    ) -> MousePointerShape {
        if pane == Pane::Map { self.handle_cursor } else { MousePointerShape::ARROW }
    }
}
