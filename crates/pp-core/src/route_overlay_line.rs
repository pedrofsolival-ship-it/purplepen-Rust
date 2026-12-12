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
    /// The number of the route in its leg, from 1, shown next to the line; 0 shows none.
    pub number: usize,
}

impl RouteOverlayLine {
    /// An overlay line.
    pub fn new(path: Vec<PointF>, color: RouteColor, selected: bool) -> RouteOverlayLine {
        RouteOverlayLine { path, color, selected, number: 0 }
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
                line.number = route.route_index + 1;
                lines.push(line);
            }
        }
        lines
    }

    /// The point halfway along the path, where the number of the route is shown; `None` for an empty path.
    pub fn label_point(&self) -> Option<PointF> {
        let first = *self.path.first()?;
        let segment = |a: PointF, b: PointF| ((b.x - a.x).hypot(b.y - a.y), a, b);
        let total: f32 = self.path.windows(2).map(|w| segment(w[0], w[1]).0).sum();
        let mut left = total / 2.0;
        for w in self.path.windows(2) {
            let (length, a, b) = segment(w[0], w[1]);
            if length > 0.0 && left <= length {
                let t = left / length;
                return Some(PointF::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
            }
            left -= length;
        }
        Some(first)
    }

    /// Whether two lists of overlay lines draw the same thing; `None` is no overlay.
    pub fn same_lines(a: Option<&[RouteOverlayLine]>, b: Option<&[RouteOverlayLine]>) -> bool {
        a == b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The label is halfway along the path, not at the middle vertex.
    #[test]
    fn label_point() {
        let line = RouteOverlayLine::new(
            vec![PointF::new(0.0, 0.0), PointF::new(1.0, 0.0), PointF::new(1.0, 3.0)],
            RouteColor::Other,
            false,
        );
        assert_eq!(line.label_point(), Some(PointF::new(1.0, 1.0)));
        assert_eq!(RouteOverlayLine::new(vec![], RouteColor::Other, false).label_point(), None);
    }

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
}
