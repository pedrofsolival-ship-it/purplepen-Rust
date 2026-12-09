//! A single cubic Bezier curve and the calculations on it (`Graphics2D/Bezier.cs`): flattening into line
//! segments, finding the parameter of a point, and splitting. Needed by `SymPath` for paths
//! with Bezier segments.

use crate::geometry::{
    PointF, RectangleF, bounding_box_of_points, closest_point_on_line_segment, distance_f, distance_from_line_segment,
    inside_triangle, line_segment_intersects_rect,
};

/// A cubic Bezier curve: two end points and two control points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bezier {
    /// The first end point.
    pub end1: PointF,
    /// The second end point.
    pub end2: PointF,
    /// The control point next to the first end point.
    pub control1: PointF,
    /// The control point next to the second end point.
    pub control2: PointF,
}

impl Bezier {
    /// Creates a curve from end point 1, control points 1 and 2, and end point 2 (the order of the C# constructor).
    pub fn new(end1: PointF, control1: PointF, control2: PointF, end2: PointF) -> Bezier {
        Bezier { end1, end2, control1, control2 }
    }

    /// The bounding box of the four defining points (`BoundingBox`).
    pub fn bounding_box(&self) -> RectangleF {
        bounding_box_of_points(&[self.end1, self.control1, self.control2, self.end2])
    }

    /// True when the curve is within `error` of a straight line (`IsFlat`).
    pub fn is_flat(&self, error: f32) -> bool {
        distance_from_line_segment(self.end1, self.end2, self.control1) < error
            && distance_from_line_segment(self.end1, self.end2, self.control2) < error
    }

    /// True when the point is inside the quadrilateral of the four defining points, or within `error` of it
    /// (`IsPointInQuad`).
    pub fn is_point_in_quad(&self, point: PointF, error: f32) -> bool {
        let (e1, e2, c1, c2) = (self.end1, self.end2, self.control1, self.control2);
        if inside_triangle(e1, e2, c1, point)
            || inside_triangle(e1, e2, c2, point)
            || inside_triangle(e1, c1, c2, point)
            || inside_triangle(e2, c1, c2, point)
        {
            return true;
        }
        error > 0.0
            && (distance_from_line_segment(e1, e2, point) < error
                || distance_from_line_segment(e1, c1, point) < error
                || distance_from_line_segment(c1, c2, point) < error
                || distance_from_line_segment(c1, e2, point) < error
                || distance_from_line_segment(c2, e2, point) < error
                || distance_from_line_segment(c2, e1, point) < error)
    }

    /// True when the quadrilateral of the defining points touches the rectangle (`QuadIntersectsRectangle`).
    pub fn quad_intersects_rectangle(&self, rect: RectangleF) -> bool {
        if !self.bounding_box().intersects_with(rect) {
            return false;
        }
        if rect.contains_point(self.end1)
            || rect.contains_point(self.end2)
            || rect.contains_point(self.control1)
            || rect.contains_point(self.control2)
        {
            return true;
        }
        if line_segment_intersects_rect(self.end1, self.end2, rect)
            || line_segment_intersects_rect(self.end1, self.control1, rect)
            || line_segment_intersects_rect(self.control1, self.control2, rect)
            || line_segment_intersects_rect(self.control1, self.end2, rect)
            || line_segment_intersects_rect(self.control2, self.end2, rect)
            || line_segment_intersects_rect(self.control2, self.end1, rect)
        {
            return true;
        }
        self.is_point_in_quad(rect.location(), 0.0)
    }

    /// The curve parameter (0 to 1) of a point on the curve, or NaN when the point is not within `error` of
    /// the curve (`FindCoefficient(point, error)`).
    pub fn find_coefficient(&self, point: PointF, error: f32) -> f32 {
        if !self.is_point_in_quad(point, error) {
            return f32::NAN;
        }
        self.find_coefficient_range(point, 0.0, 1.0, error).0
    }

    /// Worker of [`Bezier::find_coefficient`] for the range `c1` to `c2` of the parameter; returns the
    /// parameter and the approximate distance of the point from the curve.
    fn find_coefficient_range(&self, point: PointF, c1: f32, c2: f32, error: f32) -> (f32, f32) {
        if self.is_flat(error) {
            let point_on_line = closest_point_on_line_segment(self.end1, self.end2, point);
            let distance = distance_f(point_on_line, point);
            let u = if self.end1 == self.end2 {
                0.0
            } else if (self.end2.x - self.end1.x).abs() > (self.end2.y - self.end1.y).abs() {
                (point_on_line.x - self.end1.x) / (self.end2.x - self.end1.x)
            } else {
                (point_on_line.y - self.end1.y) / (self.end2.y - self.end1.y)
            };
            return (c1 + u * (c2 - c1), distance);
        }

        let (bez1, bez2) = self.split_at_coefficient(0.5);
        let c3 = (c1 + c2) / 2.0;
        let mut res1 = f32::NAN;
        let mut res2 = f32::NAN;
        let mut dist1 = f32::INFINITY;
        let mut dist2 = f32::INFINITY;
        if bez1.is_point_in_quad(point, error) {
            (res1, dist1) = bez1.find_coefficient_range(point, c1, c3, error);
        }
        if bez2.is_point_in_quad(point, error) {
            (res2, dist2) = bez2.find_coefficient_range(point, c3, c2, error);
        }
        if !res1.is_nan() && (res2.is_nan() || dist1 < dist2) { (res1, dist1) } else { (res2, dist2) }
    }

    /// Splits the curve at the parameter `t` into two curves (`SplitAtCoefficient`).
    pub fn split_at_coefficient(&self, t: f32) -> (Bezier, Bezier) {
        let s = 1.0 - t;
        let mix = |a: PointF, b: PointF| PointF::new(s * a.x + t * b.x, s * a.y + t * b.y);
        let f00t = mix(self.end1, self.control1);
        let f01t = mix(self.control1, self.control2);
        let f11t = mix(self.control2, self.end2);
        let f0tt = mix(f00t, f01t);
        let f1tt = mix(f01t, f11t);
        let fttt = mix(f0tt, f1tt);
        (Bezier::new(self.end1, f00t, f0tt, fttt), Bezier::new(fttt, f1tt, f11t, self.end2))
    }

    /// Splits the curve at a point on it; `None` when the point is not within `error` of the curve
    /// (`SplitAtPoint`).
    pub fn split_at_point(&self, point: PointF, error: f32) -> Option<(Bezier, Bezier)> {
        let t = self.find_coefficient(point, error);
        if t.is_nan() { None } else { Some(self.split_at_coefficient(t)) }
    }

    /// The recursive subdivision of the flattening (adaptive Bezier of Anti-Grain Geometry), in `double`.
    #[allow(clippy::too_many_arguments)]
    fn recursively_flatten(
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x3: f64,
        y3: f64,
        x4: f64,
        y4: f64,
        tolerance: f64,
        list: &mut Vec<PointF>,
        level: i32,
    ) {
        // Combined taxicab measure of how far the control points are from the chord.
        let mut distance = 0.0f64;
        distance += (x1 + x3 - x2 - x2).abs();
        distance += (y1 + y3 - y2 - y2).abs();
        distance += (x2 + x4 - x3 - x3).abs();
        distance += (y2 + y4 - y3 - y3).abs();
        if distance <= tolerance || level > 20 {
            return;
        }

        let x12 = (x1 + x2) / 2.0;
        let y12 = (y1 + y2) / 2.0;
        let x23 = (x2 + x3) / 2.0;
        let y23 = (y2 + y3) / 2.0;
        let x34 = (x3 + x4) / 2.0;
        let y34 = (y3 + y4) / 2.0;
        let x123 = (x12 + x23) / 2.0;
        let y123 = (y12 + y23) / 2.0;
        let x234 = (x23 + x34) / 2.0;
        let y234 = (y23 + y34) / 2.0;
        let x1234 = (x123 + x234) / 2.0;
        let y1234 = (y123 + y234) / 2.0;

        Bezier::recursively_flatten(x1, y1, x12, y12, x123, y123, x1234, y1234, tolerance, list, level + 1);
        list.push(PointF::new(x1234 as f32, y1234 as f32));
        Bezier::recursively_flatten(x1234, y1234, x234, y234, x34, y34, x4, y4, tolerance, list, level + 1);
    }

    /// Flattens the curve into line segments within `error`, appending end point 1, the interior points and
    /// end point 2 to `list` (`Flatten`).
    pub fn flatten(&self, error: f32, list: &mut Vec<PointF>) {
        list.push(self.end1);
        Bezier::recursively_flatten(
            f64::from(self.end1.x),
            f64::from(self.end1.y),
            f64::from(self.control1.x),
            f64::from(self.control1.y),
            f64::from(self.control2.x),
            f64::from(self.control2.y),
            f64::from(self.end2.x),
            f64::from(self.end2.y),
            f64::from(error * 2.5),
            list,
            1,
        );
        list.push(self.end2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A curve with collinear control points flattens to its end points and is found at the right parameter.
    #[test]
    fn straight_curve() {
        let b = Bezier::new(PointF::new(0.0, 0.0), PointF::new(1.0, 0.0), PointF::new(2.0, 0.0), PointF::new(3.0, 0.0));
        assert!(b.is_flat(0.01));
        let mut list = Vec::new();
        b.flatten(0.01, &mut list);
        assert_eq!(list, vec![PointF::new(0.0, 0.0), PointF::new(3.0, 0.0)]);
        let t = b.find_coefficient(PointF::new(1.5, 0.0), 0.01);
        assert!((t - 0.5).abs() < 1e-5);
        // A degenerate (collinear) quad contains every point, so the C# code finds a parameter even for a far point.
        assert!((b.find_coefficient(PointF::new(1.5, 5.0), 0.01) - 0.5).abs() < 1e-5);
    }

    /// A curved Bezier is split at a point on it, and the halves join up.
    #[test]
    fn curved_split_and_flatten() {
        let b = Bezier::new(
            PointF::new(10.0, 10.0),
            PointF::new(20.0, 40.0),
            PointF::new(-10.0, 10.0),
            PointF::new(20.0, 20.0),
        );
        assert!(!b.is_flat(0.01));
        let mut list = Vec::new();
        b.flatten(0.01, &mut list);
        assert!(list.len() > 10);
        assert_eq!(list[0], b.end1);
        assert_eq!(list[list.len() - 1], b.end2);
        let (h1, h2) = b.split_at_coefficient(0.5);
        assert_eq!(h1.end2, h2.end1);
        assert_eq!(h1.end1, b.end1);
        assert_eq!(h2.end2, b.end2);
        let (s1, s2) = b.split_at_point(h1.end2, 0.01).unwrap();
        assert!(distance_f(s1.end2, h1.end2) < 0.05 && distance_f(s2.end1, h1.end2) < 0.05);
        assert!(b.bounding_box().width > 0.0);
        assert!(b.quad_intersects_rectangle(RectangleF::new(0.0, 0.0, 30.0, 50.0)));
        assert!(!b.quad_intersects_rectangle(RectangleF::new(100.0, 100.0, 1.0, 1.0)));
    }
}
