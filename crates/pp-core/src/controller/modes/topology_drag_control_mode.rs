// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `TopologyDragControlMode.cs`: the mode while a control is dragged in the topology view to another place of
//! the course.

use super::default_mode::is_drop_target;
use super::{highlights, report};
use crate::controller::{CommandMode, Controller, DragAction, Pane};
use crate::course_obj::{CourseObj, MousePointerShape, PointObjKind};
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::status_bar_text;
use std::sync::Arc;

/// The largest distance of a drop target from the pointer (`MAXDISTANCE`).
const MAX_DISTANCE: f32 = 9.0;
/// The smallest drag to a drop target next to the dragged control (`MINDRAGDIST`).
const MIN_DRAG_DIST: f64 = 5.0;

/// The mode while a control is dragged in the topology view (`TopologyDragControlMode`).
#[derive(Debug)]
pub struct TopologyDragControlMode {
    /// The object when the drag began (`courseObjectStart`).
    course_object_start: CourseObj,
    /// The object being dragged (`courseObjectDrag`).
    course_object_drag: CourseObj,
    /// Where the drag began (`startDrag`).
    start_drag: PointF,
    /// The current location (`currentLocation`).
    current_location: PointF,
    /// The drop target near the pointer (`dropTargetHighlight`).
    drop_target_highlight: Option<CourseObj>,
}

impl TopologyDragControlMode {
    /// Starts dragging an object of the topology (`new TopologyDragControlMode(...)`).
    pub fn new(course_object: CourseObj, start_drag: PointF, current_location: PointF) -> TopologyDragControlMode {
        TopologyDragControlMode {
            course_object_drag: course_object.clone(),
            course_object_start: course_object,
            start_drag,
            current_location,
            drop_target_highlight: None,
        }
    }

    /// The nearest drop target within the maximum distance of a location, not next to the dragged course control
    /// unless the drag is long enough (`FindNearbyDropTarget`).
    fn find_nearby_drop_target(&self, controller: &mut Controller, location: PointF) -> Option<CourseObj> {
        let layout = controller.selection_mgr().topology_layout();
        let layout = report(controller, layout).flatten()?;
        let course_control_drag = self.course_object_drag.course_control_id;
        let mut nearest = None;
        let mut nearest_distance = f32::MAX;
        for obj in layout.iter().filter(|o| is_drop_target(o)) {
            let (Some(point), Some(course_control_id2)) = (obj.as_point(), drop_target_second_control(obj)) else {
                continue;
            };
            if (obj.course_control_id != course_control_drag && course_control_id2 != course_control_drag)
                || self.course_object_start.distance_from_point(point.location) > MIN_DRAG_DIST
            {
                let distance = geometry::distance_f(location, point.location);
                if distance < nearest_distance && distance < MAX_DISTANCE {
                    nearest_distance = distance;
                    nearest = Some(obj.clone());
                }
            }
        }
        nearest
    }
}

/// The second course control of a drop target (`courseControlId2`).
fn drop_target_second_control(obj: &CourseObj) -> Option<crate::object_store::Id<crate::event_db::CourseControl>> {
    match obj.as_point()?.kind {
        PointObjKind::TopologyDropTarget { course_control_id2, .. } => Some(course_control_id2),
        _ => None,
    }
}

impl CommandMode for TopologyDragControlMode {
    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Topology {
            return None;
        }
        highlights(std::iter::once(self.course_object_drag.clone()).chain(self.drop_target_highlight.clone()))
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::DRAGGING_TOPOLOGY_OBJECT().to_string()
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        if pane == Pane::Topology { DragAction::ImmediateDrag } else { DragAction::None }
    }

    fn left_button_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        self.current_location = location;

        // Update the highlight.
        self.course_object_drag = self.course_object_start.clone();
        self.course_object_drag.offset(location.x - self.start_drag.x, location.y - self.start_drag.y);
        self.drop_target_highlight = self.find_nearby_drop_target(controller, location);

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
        let drop_at = self.find_nearby_drop_target(controller, location);
        if self.drop_target_highlight.is_some()
            && let Some(drop_at) = drop_at
            && let Some(PointObjKind::TopologyDropTarget { course_control_id2, leg_insertion_loc }) =
                drop_at.as_point().map(|p| p.kind.clone())
        {
            let result = controller.rearrange_control(
                self.course_object_start.course_control_id,
                drop_at.course_control_id,
                course_control_id2,
                leg_insertion_loc,
            );
            report(controller, result);
        }
        self.drop_target_highlight = None;
        controller.default_command_mode();
        true
    }

    fn left_button_cancel_drag(&mut self, controller: &mut Controller, _pane: Pane, display_update_needed: &mut bool) {
        // Drag was cancelled. Go back to normal mode.
        self.drop_target_highlight = None;
        *display_update_needed = true;
        controller.default_command_mode();
    }

    fn get_mouse_cursor(&mut self, _c: &mut Controller, pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        if pane == Pane::Topology { MousePointerShape::SIZE_ALL } else { MousePointerShape::ARROW }
    }
}
