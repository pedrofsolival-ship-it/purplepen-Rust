//! `RouteOverlayLine.cs`: one alternative route drawn over the course in the distance and climb view.

use crate::distance_climb_report::DistanceClimbReport;
use crate::geometry::PointF;

/// A route option to draw over the course: its path, whether it is the best (shortest) route of its leg, and
/// which color it takes among the other routes of the leg (`RouteOverlayLine`).
#[derive(Debug, Clone, PartialEq)]
pub struct RouteOverlayLine {
    /// The path of the route, in map coordinates (mm) (`Path`).
    pub path: Vec<PointF>,
    /// True if this is the shortest route of its leg, drawn lime green (`IsBest`).
    pub is_best: bool,
    /// The index of the color among the other routes of the leg (`ColorIndex`).
    pub color_index: i32,
}

impl RouteOverlayLine {
    /// An overlay line (`new RouteOverlayLine(path, isBest, colorIndex)`).
    pub fn new(path: Vec<PointF>, is_best: bool, color_index: i32) -> RouteOverlayLine {
        RouteOverlayLine { path, is_best, color_index }
    }

    /// The overlay lines of every route of a distance and climb report, empty for none (`FromReport`).
    pub fn from_report(report: Option<&DistanceClimbReport>) -> Vec<RouteOverlayLine> {
        let mut lines = Vec::new();
        if let Some(report) = report {
            for leg in &report.legs {
                let mut color_index = 0;
                for route in &leg.routes {
                    let index = if route.is_best {
                        0
                    } else {
                        color_index += 1;
                        color_index - 1
                    };
                    lines.push(RouteOverlayLine::new(route.path.clone(), route.is_best, index));
                }
            }
        }
        lines
    }

    /// Whether two lists of overlay lines draw the same thing (`SameLines`); `None` is the C# null.
    pub fn same_lines(a: Option<&[RouteOverlayLine]>, b: Option<&[RouteOverlayLine]>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(x, y)| x.is_best == y.is_best && x.color_index == y.color_index && x.path == y.path)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal lines are the same; a difference in any field is not; null is only the same as null.
    #[test]
    fn same_lines() {
        let a = vec![RouteOverlayLine::new(vec![PointF::new(0.0, 0.0), PointF::new(1.0, 2.0)], true, 0)];
        let mut b = a.clone();
        assert!(RouteOverlayLine::same_lines(Some(&a), Some(&b)));
        assert!(RouteOverlayLine::same_lines(None, None));
        assert!(!RouteOverlayLine::same_lines(Some(&a), None));
        b[0].path[1] = PointF::new(1.0, 2.5);
        assert!(!RouteOverlayLine::same_lines(Some(&a), Some(&b)));
        assert!(!RouteOverlayLine::same_lines(Some(&a), Some(&[])));
    }
}
