//! The route choice lines of the active course (as in Condes): showing them over the course, the selected route,
//! and the commands that change them (delete, mark as the best route, edit the vertices) and the option of a
//! course to measure its length along the best routes.

use super::{CommandStatus, Controller, ControllerResult};
use crate::change_event;
use crate::command_name_text;
use crate::course_view::CourseView;
use crate::event_db::ControlPoint;
use crate::geometry::PointF;
use crate::object_store::Id;
use crate::query_event;
use crate::route_choice::{self, LegRouteChoices, RouteSummary};
use crate::route_overlay_line::RouteOverlayLine;
use crate::selection_info::SelectionKind;

/// A route choice line: the start and end controls of its leg and its index among the routes of the leg.
pub type RouteRef = (Id<ControlPoint>, Id<ControlPoint>, usize);

/// The index of a route as the `i32` of the change functions. An index too large for `i32` saturates: it stays out
/// of range, so that removing it does nothing, as for any other index beyond the routes of the leg.
fn route_index_as_i32(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}

/// Which route choice lines are shown over the course.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RouteShowMode {
    /// The route choice lines of every leg.
    #[default]
    All,
    /// The lines of the leg of the selected route.
    Selected,
    /// The lines of the leg of the selected route and of the legs before and after it that have routes.
    SelectedAndNeighbors,
}

/// The legs shown in a mode, given the index in `legs` of the leg of the selected route (`None`: nothing is
/// selected, so every leg is shown).
pub fn legs_to_show(mode: RouteShowMode, count: usize, selected_leg: Option<usize>) -> std::ops::Range<usize> {
    match (mode, selected_leg) {
        (RouteShowMode::All, _) | (_, None) => 0..count,
        (RouteShowMode::Selected, Some(i)) => i..i + 1,
        (RouteShowMode::SelectedAndNeighbors, Some(i)) => i.saturating_sub(1)..(i + 2).min(count),
    }
}

impl Controller {
    /// What is shown of the route choice lines.
    pub fn route_show_mode(&self) -> RouteShowMode {
        self.route_show_mode
    }

    /// Chooses what is shown of the route choice lines, and shows them.
    pub fn set_route_show_mode(&mut self, mode: RouteShowMode) {
        self.route_show_mode = mode;
        self.show_route_choices = true;
        self.force_change_update(false);
    }

    /// The start and end controls of the leg selected on the map (the purple line between two controls), if any.
    fn selected_leg_controls(&mut self) -> ControllerResult<Option<(Id<ControlPoint>, Id<ControlPoint>)>> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Leg {
            return Ok(None);
        }
        let c1 = self.event_db().get_course_control(selection.selected_course_control)?.control;
        let c2 = self.event_db().get_course_control(selection.selected_course_control2)?.control;
        Ok(Some((c1, c2)))
    }

    /// The route choice lines of the legs that are shown (see [`RouteShowMode`]).
    pub fn visible_route_choices(&mut self) -> ControllerResult<Vec<LegRouteChoices>> {
        let mut legs = self.active_route_choices()?;
        let reference = match self.selected_route() {
            Some((c1, c2, _)) => Some((c1, c2)),
            None => self.selected_leg_controls()?,
        };
        let at = reference.and_then(|(c1, c2)| legs.iter().position(|l| l.control_id1 == c1 && l.control_id2 == c2));
        let range = legs_to_show(self.route_show_mode, legs.len(), at);
        legs.truncate(range.end);
        Ok(legs.split_off(range.start))
    }

    /// The route choice lines are shown over the course.
    pub fn show_route_choices(&self) -> bool {
        self.show_route_choices
    }

    /// Shows or hides the route choice lines over the course.
    pub fn set_show_route_choices(&mut self, value: bool) {
        if self.show_route_choices != value {
            self.show_route_choices = value;
            if !value {
                self.selected_route = None;
            }
            self.force_change_update(false);
        }
    }

    /// The selected route choice line, if it still exists.
    pub fn selected_route(&self) -> Option<RouteRef> {
        let (c1, c2, index) = self.selected_route?;
        let routes = query_event::get_leg_routes(self.event_db(), c1, c2).ok()?;
        (index < routes.len()).then_some((c1, c2, index))
    }

    /// Selects a route choice line, or none.
    pub fn set_selected_route(&mut self, value: Option<RouteRef>) {
        if self.selected_route != value {
            self.selected_route = value;
            self.force_change_update(false);
        }
    }

    /// The route choice lines of every leg of the active course, measured.
    pub fn active_route_choices(&mut self) -> ControllerResult<Vec<LegRouteChoices>> {
        let designator = self.active_designator()?;
        let view = CourseView::create_viewing_course_view(self.doc.event_db(), &designator)?;
        Ok(route_choice::course_route_choices(self.doc.event_db(), &view)?)
    }

    /// The route choices of the active course (or part) and its length measured along the leg lines, the shortest,
    /// the longest and the chosen routes. `None` for the all controls view and for score courses.
    pub fn active_route_summary(&mut self) -> ControllerResult<Option<RouteSummary>> {
        let designator = self.active_designator()?;
        if designator.course_id().is_none() {
            return Ok(None);
        }
        let view = CourseView::create_viewing_course_view(self.doc.event_db(), &designator)?;
        if view.kind()? == crate::course_view::CourseViewKind::Score {
            return Ok(None);
        }
        Ok(Some(route_choice::course_route_summary(self.doc.event_db(), &view)?))
    }

    /// Marks a route as the best route of its leg (`Some(index)`), or removes the mark so that the shortest route
    /// is the best one (`None`), as one undo command.
    pub fn set_best_route(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        index: Option<usize>,
    ) -> ControllerResult<()> {
        let routes = query_event::get_leg_routes(self.event_db(), control_id1, control_id2)?;
        if index.is_some_and(|i| i >= routes.len()) {
            return Ok(());
        }
        let current = routes.iter().position(|r| r.preferred);
        if current == index {
            return Ok(());
        }
        self.command(9105, command_name_text::SET_BEST_LEG_ROUTE(), |db| {
            change_event::set_preferred_leg_route(db, control_id1, control_id2, index)
        })
    }

    /// The route choice lines to draw over the course: `None` when they are hidden.
    pub fn route_overlay_lines(&mut self) -> ControllerResult<Option<Vec<RouteOverlayLine>>> {
        if !self.show_route_choices {
            return Ok(None);
        }
        let legs = self.visible_route_choices()?;
        Ok(Some(RouteOverlayLine::from_legs(&legs, self.selected_route())))
    }

    /// The measured route choices of the leg of the selected route.
    pub fn selected_route_leg(&mut self) -> ControllerResult<Option<(LegRouteChoices, usize)>> {
        let Some((c1, c2, index)) = self.selected_route() else {
            return Ok(None);
        };
        Ok(route_choice::leg_route_choices(self.event_db(), c1, c2)?.map(|leg| (leg, index)))
    }

    /// The selected route can be deleted or marked.
    pub fn can_change_selected_route(&self) -> CommandStatus {
        if self.selected_route().is_some() { CommandStatus::Enabled } else { CommandStatus::Disabled }
    }

    /// Deletes the selected route choice line; false if there is none.
    pub fn delete_selected_route(&mut self) -> ControllerResult<bool> {
        let Some((c1, c2, index)) = self.selected_route() else {
            return Ok(false);
        };
        self.selected_route = None;
        self.remove_leg_route(c1, c2, route_index_as_i32(index))?;
        Ok(true)
    }

    /// The selected route is the one marked as the best route of its leg.
    pub fn selected_route_is_marked_best(&self) -> bool {
        self.selected_route()
            .and_then(|(c1, c2, index)| {
                let routes = query_event::get_leg_routes(self.event_db(), c1, c2).ok()?;
                routes.get(index).map(|r| r.preferred)
            })
            .unwrap_or(false)
    }

    /// Marks the selected route as the best route of its leg, or, if it is already marked, removes the mark so that
    /// the shortest route is the best one again.
    pub fn toggle_selected_route_best(&mut self) -> ControllerResult<()> {
        let Some((c1, c2, index)) = self.selected_route() else {
            return Ok(());
        };
        let new_value = if self.selected_route_is_marked_best() { None } else { Some(index) };
        self.command(9105, command_name_text::SET_BEST_LEG_ROUTE(), |db| {
            change_event::set_preferred_leg_route(db, c1, c2, new_value)
        })
    }

    /// Replaces the intermediate vertices of a route choice line, as one undo command.
    pub fn change_leg_route_points(&mut self, route: RouteRef, new_points: &[PointF]) -> ControllerResult<()> {
        let (c1, c2, index) = route;
        let routes = query_event::get_leg_routes(self.event_db(), c1, c2)?;
        if routes.get(index).is_none_or(|r| r.points == new_points) {
            return Ok(());
        }
        self.command(9103, command_name_text::CHANGE_LEG_ROUTE(), |db| {
            change_event::change_leg_route_points(db, c1, c2, index, new_points)
        })
    }

    /// Removes one intermediate vertex of a route choice line.
    pub fn remove_leg_route_vertex(&mut self, route: RouteRef, vertex_index: usize) -> ControllerResult<()> {
        let (c1, c2, index) = route;
        let routes = query_event::get_leg_routes(self.event_db(), c1, c2)?;
        let Some(r) = routes.get(index) else {
            return Ok(());
        };
        if vertex_index >= r.points.len() {
            return Ok(());
        }
        let mut points = r.points.clone();
        points.remove(vertex_index);
        self.change_leg_route_points(route, &points)
    }

    /// The active course is a course (not all controls) whose length can follow the route choices.
    pub fn can_change_route_choice_length(&mut self) -> ControllerResult<CommandStatus> {
        let course_id = self.active_designator()?.course_id();
        Ok(if course_id.is_none() { CommandStatus::Disabled } else { CommandStatus::Enabled })
    }

    /// The length of the active course follows the best route choices.
    pub fn route_choice_length(&mut self) -> ControllerResult<bool> {
        let course_id = self.active_designator()?.course_id();
        if course_id.is_none() {
            return Ok(false);
        }
        Ok(self.event_db().get_course(course_id)?.route_choice_length)
    }

    /// Sets whether the length of the active course follows the best route choices.
    pub fn set_route_choice_length(&mut self, value: bool) -> ControllerResult<()> {
        let course_id = self.active_designator()?.course_id();
        if course_id.is_none() || self.event_db().get_course(course_id)?.route_choice_length == value {
            return Ok(());
        }
        self.command(9107, command_name_text::CHANGE_ROUTE_CHOICE_LENGTH(), |db| {
            change_event::change_course_route_choice_length(db, course_id, value)
        })
    }
}

#[cfg(test)]
mod tests_modo {
    use super::*;

    /// An index that fits is kept; one beyond `i32::MAX` saturates, so that it stays out of range (and the
    /// removal does nothing) instead of wrapping to a negative or to a valid index.
    #[test]
    fn route_index_converts_without_wrapping() {
        assert_eq!(route_index_as_i32(0), 0);
        assert_eq!(route_index_as_i32(7), 7);
        assert_eq!(route_index_as_i32(i32::MAX as usize), i32::MAX);
        assert_eq!(route_index_as_i32(i32::MAX as usize + 1), i32::MAX);
        assert_eq!(route_index_as_i32(usize::MAX), i32::MAX);
    }

    /// The legs shown in each mode; with no selected route every leg is shown.
    #[test]
    fn legs_shown_in_each_mode() {
        assert_eq!(legs_to_show(RouteShowMode::All, 5, Some(2)), 0..5);
        assert_eq!(legs_to_show(RouteShowMode::Selected, 5, Some(2)), 2..3);
        assert_eq!(legs_to_show(RouteShowMode::SelectedAndNeighbors, 5, Some(2)), 1..4);
        assert_eq!(legs_to_show(RouteShowMode::SelectedAndNeighbors, 5, Some(0)), 0..2);
        assert_eq!(legs_to_show(RouteShowMode::SelectedAndNeighbors, 5, Some(4)), 3..5);
        assert_eq!(legs_to_show(RouteShowMode::Selected, 5, None), 0..5);
    }
}
