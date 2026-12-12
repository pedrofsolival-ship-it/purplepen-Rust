//! Route choice lines (as in Condes): the alternative routes that the course setter draws on a leg, their lengths,
//! which one is the best route and the color each one is shown with.
//!
//! The best route of a leg is the route the course setter marked as the best one, or the shortest route when none
//! is marked. On the map the best route is green and the other routes blue; when the best route is not the shortest
//! one (another route was marked), the shortest route is red.
//!
//! The leg from the map issue point to the start has no route choices: it is measured along the purple line only.

use crate::course_view::{CourseView, CourseViewKind};
use crate::event_db::{ControlPoint, ControlPointKind, EventDB, LegRoute};
use crate::geometry::PointF;
use crate::object_store::Id;
use crate::query_event::{self, QueryResult};

/// How a route choice line is colored on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RouteColor {
    /// The best route of the leg: green.
    Best,
    /// The shortest route, when another route was marked as the best one: red.
    Shortest,
    /// Any other route: blue.
    Other,
}

/// One route choice line of a leg, measured.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteChoice {
    /// Index of the route in the leg's route list.
    pub route_index: usize,
    /// The full path: start control center, intermediate vertices, end control center, in map mm.
    pub path: Vec<PointF>,
    /// Length of the route, in meters.
    pub length: f32,
    /// The course setter marked this route as the best one.
    pub preferred: bool,
    /// The color of the route on the map.
    pub color: RouteColor,
}

/// The route choice lines of one leg, measured.
#[derive(Debug, Clone, PartialEq)]
pub struct LegRouteChoices {
    /// Start control of the leg.
    pub control_id1: Id<ControlPoint>,
    /// End control of the leg.
    pub control_id2: Id<ControlPoint>,
    /// The routes, in drawing order; never empty.
    pub routes: Vec<RouteChoice>,
    /// Index of the shortest route (the first one on a tie).
    pub shortest_index: usize,
    /// Index of the longest route (the first one on a tie).
    pub longest_index: usize,
    /// Index of the best route: the marked one, or else the shortest one.
    pub best_index: usize,
    /// Length of the leg as drawn without routes (straight line, or along its bends), in meters.
    pub leg_length: f32,
}

impl LegRouteChoices {
    /// The best route.
    pub fn best(&self) -> &RouteChoice {
        &self.routes[self.best_index]
    }

    /// The shortest route.
    pub fn shortest(&self) -> &RouteChoice {
        &self.routes[self.shortest_index]
    }

    /// The longest route.
    pub fn longest(&self) -> &RouteChoice {
        &self.routes[self.longest_index]
    }

    /// The best route is the one the course setter marked (not the shortest one chosen automatically).
    pub fn best_is_marked(&self) -> bool {
        self.routes.iter().any(|r| r.preferred)
    }
}

/// The route choices of a course (or of one part), with the course length measured four ways.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RouteSummary {
    /// The legs with route choice lines, in course order.
    pub legs: Vec<LegRouteChoices>,
    /// The name of each leg of `legs`, such as «12 (41) → 13 (54)».
    pub leg_names: Vec<String>,
    /// Length along the leg lines, in meters.
    pub straight: f32,
    /// Length along the shortest route of each leg with routes (the leg line elsewhere), in meters.
    pub shortest: f32,
    /// Length along the longest route of each leg with routes (the leg line elsewhere), in meters.
    pub longest: f32,
    /// Length along the best (chosen) route of each leg with routes (the leg line elsewhere), in meters.
    pub chosen: f32,
    /// The course length follows the chosen routes (option of the course).
    pub measured_along_routes: bool,
}

/// Finds the longest route among routes of the given lengths (the first one on a tie); `None` for no routes.
pub fn longest(lengths: &[f32]) -> Option<usize> {
    let mut longest: Option<usize> = None;
    for (i, &length) in lengths.iter().enumerate() {
        if longest.is_none_or(|l| length > lengths[l]) {
            longest = Some(i);
        }
    }
    longest
}

/// Finds the shortest route and the best route among routes of the given lengths: the best route is the first
/// marked one, or else the shortest. Returns `(shortest, best)`; `None` for no routes.
pub fn shortest_and_best(lengths: &[f32], preferred: &[bool]) -> Option<(usize, usize)> {
    let mut shortest: Option<usize> = None;
    for (i, &length) in lengths.iter().enumerate() {
        if shortest.is_none_or(|s| length < lengths[s]) {
            shortest = Some(i);
        }
    }
    let shortest = shortest?;
    let best = preferred.iter().position(|&p| p).filter(|&p| p < lengths.len()).unwrap_or(shortest);
    Some((shortest, best))
}

/// The color of a route, given the shortest and best route indices.
pub fn route_color(index: usize, shortest: usize, best: usize) -> RouteColor {
    if index == best {
        RouteColor::Best
    } else if index == shortest {
        RouteColor::Shortest
    } else {
        RouteColor::Other
    }
}

/// True if the leg can have route choice lines: every leg except the one from the map issue point.
pub fn leg_can_have_routes(event_db: &EventDB, control_id1: Id<ControlPoint>) -> QueryResult<bool> {
    Ok(event_db.get_control(control_id1)?.kind != ControlPointKind::MapIssue)
}

/// Measures the route choice lines of the leg between two controls; `None` if the leg has none (or is the leg from
/// the map issue point).
pub fn leg_route_choices(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<Option<LegRouteChoices>> {
    if !leg_can_have_routes(event_db, control_id1)? {
        return Ok(None);
    }
    let routes: Vec<LegRoute> = query_event::get_leg_routes(event_db, control_id1, control_id2)?;
    if routes.is_empty() {
        return Ok(None);
    }

    let mut paths = Vec::with_capacity(routes.len());
    let mut lengths = Vec::with_capacity(routes.len());
    for route in &routes {
        let path = query_event::get_leg_route_path(event_db, control_id1, control_id2, route)?;
        lengths.push(query_event::compute_path_length_in_meters(event_db, &path));
        paths.push(path);
    }
    let preferred: Vec<bool> = routes.iter().map(|r| r.preferred).collect();
    let Some((shortest_index, best_index)) = shortest_and_best(&lengths, &preferred) else {
        return Ok(None);
    };
    let longest_index = longest(&lengths).unwrap_or(shortest_index);

    let leg_id = query_event::find_leg(event_db, control_id1, control_id2)?;
    let leg_length = query_event::compute_leg_length(event_db, control_id1, control_id2, leg_id)?;

    let routes = paths
        .into_iter()
        .enumerate()
        .map(|(i, path)| RouteChoice {
            route_index: i,
            path,
            length: lengths[i],
            preferred: preferred[i],
            color: route_color(i, shortest_index, best_index),
        })
        .collect();
    Ok(Some(LegRouteChoices {
        control_id1,
        control_id2,
        routes,
        shortest_index,
        longest_index,
        best_index,
        leg_length,
    }))
}

/// The length of the best route of a leg, in meters; `None` if the leg has no route choice lines.
pub fn best_route_length(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<Option<f32>> {
    Ok(leg_route_choices(event_db, control_id1, control_id2)?.map(|leg| leg.best().length))
}

/// The route choice lines of every leg of a course view, in course order, each leg once. Empty for the all
/// controls view and for score courses.
pub fn course_route_choices(event_db: &EventDB, course_view: &CourseView<'_>) -> QueryResult<Vec<LegRouteChoices>> {
    let mut result: Vec<LegRouteChoices> = Vec::new();
    let kind = course_view.kind()?;
    if kind == CourseViewKind::AllControls || kind == CourseViewKind::Score {
        return Ok(result);
    }

    let control_views = course_view.control_views();
    for from in control_views {
        let Some(leg_to) = &from.leg_to else {
            continue;
        };
        if from.control_id.is_none() {
            continue;
        }
        for &to_index in leg_to {
            let Some(to) = usize::try_from(to_index).ok().and_then(|t| control_views.get(t)) else {
                continue;
            };
            if to.control_id.is_none() {
                continue;
            }
            if result.iter().any(|l| l.control_id1 == from.control_id && l.control_id2 == to.control_id) {
                continue;
            }
            if let Some(leg) = leg_route_choices(event_db, from.control_id, to.control_id)? {
                result.push(leg);
            }
        }
    }
    Ok(result)
}

/// The name of a control of a course view as the course setter sees it: the number and the code of a control
/// («12 (41)»), «Start», «Finish», or the code of any other kind.
fn control_name(event_db: &EventDB, view: &crate::course_view::ControlView) -> QueryResult<String> {
    let control = event_db.get_control(view.control_id)?;
    let code = control.code.clone().unwrap_or_default();
    let capitalized = |text: &str| {
        let mut chars = text.chars();
        chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
    };
    Ok(match control.kind {
        ControlPointKind::Start => capitalized(crate::selection_description_text::START_SINGULAR()),
        ControlPointKind::Finish => capitalized(crate::selection_description_text::FINISH_SINGULAR()),
        ControlPointKind::Normal if view.ordinal > 0 && !code.is_empty() => format!("{} ({code})", view.ordinal),
        ControlPointKind::Normal if view.ordinal > 0 => view.ordinal.to_string(),
        _ => code,
    })
}

/// The route choices of a course view and its length measured along the leg lines, the shortest, the longest and
/// the chosen routes. The legs are counted as in the course view: the first leg of each split control.
pub fn course_route_summary(event_db: &EventDB, course_view: &CourseView<'_>) -> QueryResult<RouteSummary> {
    let mut summary = RouteSummary { legs: course_route_choices(event_db, course_view)?, ..RouteSummary::default() };
    summary.measured_along_routes = course_view.measured_along_route_choices();
    let control_views = course_view.control_views();
    summary.leg_names = vec![String::new(); summary.legs.len()];
    for from in control_views {
        for &to_index in from.leg_to.iter().flatten() {
            let Some(to) = usize::try_from(to_index).ok().and_then(|t| control_views.get(t)) else {
                continue;
            };
            let found =
                summary.legs.iter().position(|l| l.control_id1 == from.control_id && l.control_id2 == to.control_id);
            if let Some(k) = found
                && summary.leg_names[k].is_empty()
            {
                summary.leg_names[k] =
                    format!("{} \u{2192} {}", control_name(event_db, from)?, control_name(event_db, to)?);
            }
        }
    }
    for from in control_views {
        let (Some(leg_to), Some(leg_length)) = (&from.leg_to, &from.leg_length) else {
            continue;
        };
        let (Some(&to_index), Some(&straight)) = (leg_to.first(), leg_length.first()) else {
            continue;
        };
        summary.straight += straight;
        let to = usize::try_from(to_index).ok().and_then(|t| control_views.get(t));
        let leg = to.and_then(|to| {
            summary.legs.iter().find(|l| l.control_id1 == from.control_id && l.control_id2 == to.control_id)
        });
        match leg {
            Some(leg) => {
                summary.shortest += leg.shortest().length;
                summary.longest += leg.longest().length;
                summary.chosen += leg.best().length;
            }
            None => {
                summary.shortest += straight;
                summary.longest += straight;
                summary.chosen += straight;
            }
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortest_is_best_without_a_mark() {
        assert_eq!(shortest_and_best(&[], &[]), None);
        assert_eq!(shortest_and_best(&[300.0, 250.0, 400.0], &[false, false, false]), Some((1, 1)));
        // A tie keeps the first one.
        assert_eq!(shortest_and_best(&[250.0, 250.0], &[false, false]), Some((0, 0)));
    }

    #[test]
    fn marked_route_is_best() {
        assert_eq!(shortest_and_best(&[300.0, 250.0, 400.0], &[false, false, true]), Some((1, 2)));
        assert_eq!(shortest_and_best(&[300.0, 250.0], &[false, true]), Some((1, 1)));
    }

    #[test]
    fn longest_route() {
        assert_eq!(longest(&[]), None);
        assert_eq!(longest(&[300.0, 250.0, 400.0]), Some(2));
        // A tie keeps the first one.
        assert_eq!(longest(&[400.0, 250.0, 400.0]), Some(0));
    }

    #[test]
    fn colors() {
        // No mark: the shortest is green, the others blue.
        assert_eq!(route_color(1, 1, 1), RouteColor::Best);
        assert_eq!(route_color(0, 1, 1), RouteColor::Other);
        // Another route marked as best: it is green, the shortest red, the others blue.
        assert_eq!(route_color(2, 1, 2), RouteColor::Best);
        assert_eq!(route_color(1, 1, 2), RouteColor::Shortest);
        assert_eq!(route_color(0, 1, 2), RouteColor::Other);
    }
}
