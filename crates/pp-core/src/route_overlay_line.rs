//! One route choice line drawn over the course on the screen (never printed).

use crate::event_db::ControlPoint;
use crate::geometry::PointF;
use crate::object_store::Id;
use crate::route_choice::{LegRouteChoices, RouteColor};

/// A route choice line to draw over the course: its path, its color, and whether it is the selected route.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteOverlayLine {
    /// The path of the route, in map coordinates (mm).
    pub path: Vec<PointF>,
    /// The color of the route: green for the best route, red for the shortest one when it is not the best, blue
    /// for the others.
    pub color: RouteColor,
    /// The route is the selected one: drawn wider.
    pub selected: bool,
    /// The number of the route in its leg (1, 2, ...) as the route choice panel shows it, drawn next to the line;
    /// `None` when the leg has a single route, which needs no number.
    pub number: Option<usize>,
}

impl RouteOverlayLine {
    /// An overlay line.
    pub fn new(path: Vec<PointF>, color: RouteColor, selected: bool) -> RouteOverlayLine {
        RouteOverlayLine { path, color, selected, number: None }
    }

    /// The same line with the number of its route.
    pub fn with_number(mut self, number: usize) -> RouteOverlayLine {
        self.number = Some(number);
        self
    }

    /// Where the number of the route is drawn: the point halfway along the line; `None` for a line without two
    /// points.
    pub fn label_point(&self) -> Option<PointF> {
        point_at_half_length(&self.path)
    }

    /// The overlay lines of the route choices of some legs. `selected` names the selected route as (start control,
    /// end control, route index).
    pub fn from_legs(
        legs: &[LegRouteChoices],
        selected: Option<(Id<ControlPoint>, Id<ControlPoint>, usize)>,
    ) -> Vec<RouteOverlayLine> {
        let mut lines = Vec::new();
        for leg in legs {
            for route in &leg.routes {
                let is_selected = selected == Some((leg.control_id1, leg.control_id2, route.route_index));
                let mut line = RouteOverlayLine::new(route.path.clone(), route.color, is_selected);
                if leg.routes.len() > 1 {
                    line = line.with_number(route.route_index + 1);
                }
                lines.push(line);
            }
        }
        lines
    }

    /// Whether two lists of overlay lines draw the same thing; `None` is no overlay.
    pub fn same_lines(a: Option<&[RouteOverlayLine]>, b: Option<&[RouteOverlayLine]>) -> bool {
        a == b
    }
}

/// The point halfway along a path, measured along its segments; `None` for fewer than two points.
fn point_at_half_length(path: &[PointF]) -> Option<PointF> {
    if path.len() < 2 {
        return None;
    }
    let lengths: Vec<f64> = path.windows(2).map(|w| crate::geometry::distance(w[0], w[1])).collect();
    let total: f64 = lengths.iter().sum();
    if total <= 0.0 {
        return Some(path[0]);
    }
    let mut remaining = total / 2.0;
    for (w, length) in path.windows(2).zip(&lengths) {
        if remaining <= *length {
            let t = if *length > 0.0 { (remaining / length) as f32 } else { 0.0 };
            return Some(PointF::new(w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t));
        }
        remaining -= length;
    }
    path.last().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal lines are the same; a difference in any field is not; none is only the same as none.
    #[test]
    fn same_lines() {
        let a =
            vec![RouteOverlayLine::new(vec![PointF::new(0.0, 0.0), PointF::new(1.0, 2.0)], RouteColor::Best, false)];
        let mut b = a.clone();
        assert!(RouteOverlayLine::same_lines(Some(&a), Some(&b)));
        assert!(RouteOverlayLine::same_lines(None, None));
        assert!(!RouteOverlayLine::same_lines(Some(&a), None));
        b[0].selected = true;
        assert!(!RouteOverlayLine::same_lines(Some(&a), Some(&b)));
        b[0].selected = false;
        b[0].path[1] = PointF::new(1.0, 2.5);
        assert!(!RouteOverlayLine::same_lines(Some(&a), Some(&b)));
        assert!(!RouteOverlayLine::same_lines(Some(&a), Some(&[])));
    }

    /// The label is halfway along the line, measured along its segments, not between the end points.
    #[test]
    fn label_point_is_halfway_along_the_line() {
        let straight =
            RouteOverlayLine::new(vec![PointF::new(0.0, 0.0), PointF::new(10.0, 0.0)], RouteColor::Best, false);
        assert_eq!(straight.label_point(), Some(PointF::new(5.0, 0.0)));
        // An L: 10 along x, then 10 along y; halfway (10 of 20) is the corner.
        let corner = RouteOverlayLine::new(
            vec![PointF::new(0.0, 0.0), PointF::new(10.0, 0.0), PointF::new(10.0, 10.0)],
            RouteColor::Other,
            false,
        );
        assert_eq!(corner.label_point(), Some(PointF::new(10.0, 0.0)));
        // An L with a long second segment: halfway (15 of 30) is on the second segment.
        let long = RouteOverlayLine::new(
            vec![PointF::new(0.0, 0.0), PointF::new(10.0, 0.0), PointF::new(10.0, 20.0)],
            RouteColor::Other,
            false,
        );
        assert_eq!(long.label_point(), Some(PointF::new(10.0, 5.0)));
        let single = RouteOverlayLine::new(vec![PointF::new(1.0, 1.0)], RouteColor::Other, false);
        assert_eq!(single.label_point(), None);
    }

    /// Only the routes of a leg with several routes are numbered, by their position in the leg.
    #[test]
    fn only_legs_with_several_routes_are_numbered() {
        use crate::route_choice::{LegRouteChoices, RouteChoice};
        let route = |i: usize| RouteChoice {
            route_index: i,
            path: vec![PointF::new(0.0, 0.0), PointF::new(1.0, 1.0)],
            length: 100.0 + i as f32,
            preferred: false,
            color: RouteColor::Other,
        };
        let leg = |routes: Vec<RouteChoice>| LegRouteChoices {
            control_id1: Id::new(1),
            control_id2: Id::new(2),
            routes,
            shortest_index: 0,
            longest_index: 0,
            best_index: 0,
            leg_length: 100.0,
        };
        let one = RouteOverlayLine::from_legs(&[leg(vec![route(0)])], None);
        assert_eq!(one.iter().map(|l| l.number).collect::<Vec<_>>(), vec![None]);
        let three = RouteOverlayLine::from_legs(&[leg(vec![route(0), route(1), route(2)])], None);
        assert_eq!(three.iter().map(|l| l.number).collect::<Vec<_>>(), vec![Some(1), Some(2), Some(3)]);
    }
}
