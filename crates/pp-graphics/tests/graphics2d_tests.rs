//! Port of `PurplePen-LEVE/src/MapModel/Graphics2D.Tests` (NUnit, 23 `[Test]` methods in four classes) against
//! `pp_graphics`. Each test keeps the name (in snake_case), the order and the assertions of its C# method, and
//! the deltas of the C# asserts. Each C# class is one module, so that the names of the tests match the C# names.
//!
//! Helpers: the C# `Assert.AreEqual(expected, actual, delta)` is `assert_near`, which compares in `f64` as NUnit
//! does. A `float.NaN` expected value of NUnit is matched by `assert_same_f32` (NaN equals NaN in NUnit).
//! Private C# helpers that no test calls (`MatrixTests.DumpElements`) are not ported.
//!
//! Naming: the C# private helper `CmykColorTests.RoundTripRgb(float, float, float)` is `check_round_trip_rgb`,
//! because the test `round_trip_rgb` has the same name in Rust.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

/// NUnit `Assert.AreEqual(expected, actual, delta)` for `float` values: `|expected - actual| <= delta`.
fn assert_near(expected: f32, actual: f32, delta: f32) {
    assert!(
        (f64::from(expected) - f64::from(actual)).abs() <= f64::from(delta),
        "expected {expected}, actual {actual}, delta {delta}"
    );
}

/// NUnit `Assert.AreEqual(expected, actual, delta)` where the expected value is a C# `double` literal.
fn assert_near_f64(expected: f64, actual: f32, delta: f32) {
    assert!(
        (expected - f64::from(actual)).abs() <= f64::from(delta),
        "expected {expected}, actual {actual}, delta {delta}"
    );
}

/// NUnit `Assert.AreEqual(expected, actual)` for `float` values: NaN is equal to NaN.
fn assert_same_f32(expected: f32, actual: f32) {
    if expected.is_nan() {
        assert!(actual.is_nan(), "expected NaN, actual {actual}");
    } else {
        assert_eq!(expected, actual);
    }
}

mod bezier_tests {
    use super::*;
    use pp_graphics::bezier::Bezier;
    use pp_graphics::geometry::PointF;

    /// `BezierTests.Initialize` (SetUp): the two curves of the fixture.
    fn initialize() -> (Bezier, Bezier) {
        let b1 =
            Bezier::new(PointF::new(0.0, 0.0), PointF::new(0.0, 1.0), PointF::new(1.0, 2.0), PointF::new(2.0, 2.0));
        let b2 =
            Bezier::new(PointF::new(0.0, 0.0), PointF::new(1.4, 0.5), PointF::new(1.0, 0.2), PointF::new(2.0, 0.0));
        (b1, b2)
    }

    // C#: BezierTests.InQuad
    #[test]
    fn in_quad() {
        let (b1, b2) = initialize();

        let b = b1.is_point_in_quad(PointF::new(0.9, 1.1), 0.0);
        assert!(b);

        let b = b1.is_point_in_quad(PointF::new(1.1, 0.9), 0.0);
        assert!(!b);

        let b = b1.is_point_in_quad(PointF::new(0.1, 1.2), 0.0);
        assert!(!b);

        let b = b1.is_point_in_quad(PointF::new(0.1, 1.05), 0.0);
        assert!(b);

        let b = b1.is_point_in_quad(PointF::new(2.1, 2.0), 0.0);
        assert!(!b);

        let b = b1.is_point_in_quad(PointF::new(2.1, 2.0), 0.11);
        assert!(b);

        let b = b2.is_point_in_quad(PointF::new(1.05, 0.25), 0.0);
        assert!(b);
    }

    // C#: BezierTests.Split
    #[test]
    fn split() {
        let (b1, _) = initialize();
        let (bez1, bez2) = b1.split_at_coefficient(0.5);
        assert_near(0.0, bez1.end1.x, 0.0001);
        assert_near(0.0, bez1.end1.y, 0.0001);
        assert_near(0.0, bez1.control1.x, 0.0001);
        assert_near(1.0, bez1.control2.y, 0.0001);
        assert_near(0.25, bez1.control2.x, 0.0001);
        assert_near(1.0, bez1.control2.y, 0.0001);
        assert_near(0.625, bez1.end2.x, 0.0001);
        assert_near(1.375, bez1.end2.y, 0.0001);

        assert_near(0.625, bez2.end1.x, 0.0001);
        assert_near(1.375, bez2.end1.y, 0.0001);
        assert_near(1.0, bez2.control1.x, 0.0001);
        assert_near(2.0, bez2.control2.y, 0.0001);
        assert_near(1.5, bez2.control2.x, 0.0001);
        assert_near(2.0, bez2.control2.y, 0.0001);
        assert_near(2.0, bez2.end2.x, 0.0001);
        assert_near(2.0, bez2.end2.y, 0.0001);
    }

    // C#: BezierTests.FindCoefficient
    #[test]
    fn find_coefficient() {
        let (b1, _) = initialize();
        let point = PointF::new(1.26, 1.83);
        let t = b1.find_coefficient(point, 0.01);
        assert_near(0.749, t, 0.005);
        let (bez2, bez3) = b1.split_at_coefficient(t);
        assert_near(bez2.end2.x, point.x, 0.01);
        assert_near(bez2.end2.y, point.y, 0.01);
        assert_near(bez3.end1.x, point.x, 0.01);
        assert_near(bez3.end1.y, point.y, 0.01);

        let point = PointF::new(0.05, 0.37);
        let t = b1.find_coefficient(point, 0.01);
        let (bez2, bez3) = b1.split_at_coefficient(t);
        assert_near(0.124, t, 0.005);
        assert_near(bez2.end2.x, point.x, 0.01);
        assert_near(bez2.end2.y, point.y, 0.01);
        assert_near(bez3.end1.x, point.x, 0.01);
        assert_near(bez3.end1.y, point.y, 0.01);
    }
}

mod cmyk_color_tests {
    use super::*;
    use pp_graphics::cmyk_color::CmykColor;

    /// `CmykColorTests.RoundTripRgb(float, float, float)`: RGB to CMYK and back, must agree within 0.001.
    fn check_round_trip_rgb(red: f32, green: f32, blue: f32) {
        let c = CmykColor::from_rgb(red, green, blue);
        let c2 = CmykColor::from_cmyk(c.cyan, c.magenta, c.yellow, c.black);
        assert_near(c2.red(), red, 0.001);
        assert_near(c2.green(), green, 0.001);
        assert_near(c2.blue(), blue, 0.001);
    }

    // C#: CmykColorTests.RoundTripRgb
    #[test]
    fn round_trip_rgb() {
        check_round_trip_rgb(1.0, 1.0, 1.0);
        check_round_trip_rgb(0.0, 0.0, 0.0);
        check_round_trip_rgb(1.0, 0.0, 0.0);
        check_round_trip_rgb(1.0, 1.0, 0.0);
        check_round_trip_rgb(0.0, 1.0, 1.0);
        check_round_trip_rgb(0.0, 1.0, 0.0);
        check_round_trip_rgb(0.5, 0.5, 0.3);
        check_round_trip_rgb(1.0, 0.5, 1.0);
        check_round_trip_rgb(0.0, 0.2, 0.0);
    }
}

mod geometry_tests {
    use super::*;
    use pp_graphics::geometry::{self, PointF, RectangleF, SizeF};
    use pp_graphics::matrix::Matrix;

    // C#: GeometryTests.TransformRectangle
    #[test]
    fn transform_rectangle() {
        let from = RectangleF::new(7.8, 9.1, 11.1, 22.1);
        let to = RectangleF::new(72.8, 901.1, 234.1, 441.0);

        let result = geometry::create_rectangle_transform(from, to);

        let pt = geometry::transform_point(from.location(), &result);
        assert_near(to.left(), pt.x, 0.001);
        assert_near(to.top(), pt.y, 0.001);

        let pt = geometry::transform_point(PointF::new(from.left(), from.bottom()), &result);
        assert_near(to.left(), pt.x, 0.001);
        assert_near(to.bottom(), pt.y, 0.001);

        let pt = geometry::transform_point(PointF::new(from.right(), from.top()), &result);
        assert_near(to.right(), pt.x, 0.001);
        assert_near(to.top(), pt.y, 0.001);

        let pt = geometry::transform_point(PointF::new(from.right(), from.bottom()), &result);
        assert_near(to.right(), pt.x, 0.001);
        assert_near(to.bottom(), pt.y, 0.001);
    }

    // C#: GeometryTests.TransformInvertedRectangle
    #[test]
    fn transform_inverted_rectangle() {
        let source = RectangleF::new(3.0, 4.0, 7.0, 8.0);
        let dest = RectangleF::new(-1.0, 5.0, 19.0, 5.5);

        let m = geometry::create_inverted_rectangle_transform(source, dest);

        let mut pts =
            [source.location(), PointF::new(source.left(), source.bottom()), PointF::new(source.right(), source.top())];
        m.transform_points(&mut pts);

        assert_near(dest.left(), pts[0].x, 0.0001);
        assert_near(dest.bottom(), pts[0].y, 0.0001);
        assert_near(dest.left(), pts[1].x, 0.0001);
        assert_near(dest.top(), pts[1].y, 0.0001);
        assert_near(dest.right(), pts[2].x, 0.0001);
        assert_near(dest.bottom(), pts[2].y, 0.0001);
    }

    // C#: GeometryTests.TransformInvertedRectangle2
    #[test]
    fn transform_inverted_rectangle2() {
        let from = RectangleF::new(7.8, 9.1, 11.1, 22.1);
        let to = RectangleF::new(72.8, 901.1, 234.1, 441.0);

        let result = geometry::create_inverted_rectangle_transform(from, to);

        let pt = geometry::transform_point(from.location(), &result);
        assert_near(to.left(), pt.x, 0.001);
        assert_near(to.bottom(), pt.y, 0.001);

        let pt = geometry::transform_point(PointF::new(from.left(), from.bottom()), &result);
        assert_near(to.left(), pt.x, 0.001);
        assert_near(to.top(), pt.y, 0.001);

        let pt = geometry::transform_point(PointF::new(from.right(), from.top()), &result);
        assert_near(to.right(), pt.x, 0.001);
        assert_near(to.bottom(), pt.y, 0.001);

        let pt = geometry::transform_point(PointF::new(from.right(), from.bottom()), &result);
        assert_near(to.right(), pt.x, 0.001);
        assert_near(to.top(), pt.y, 0.001);
    }

    // C#: GeometryTests.TransformRect
    #[test]
    fn transform_rect() {
        let mut m = Matrix::new();
        m.translate(30.0, 50.0);
        let rect = geometry::transform_rectangle(&m, RectangleF::new(7.0, 9.0, 20.0, 30.0));
        assert_eq!(RectangleF::new(37.0, 59.0, 20.0, 30.0), rect);

        let mut m = Matrix::new();
        m.scale(1.0, -1.0);
        let rect = geometry::transform_rectangle(&m, RectangleF::new(7.0, 9.0, 20.0, 30.0));
        assert_eq!(RectangleF::new(7.0, -39.0, 20.0, 30.0), rect);
    }

    // C#: GeometryTests.RectFromPoints
    #[test]
    fn rect_from_points() {
        let rect = geometry::rect_from_points(5.0, 7.0, 12.0, 15.0);
        assert_eq!(5.0, rect.left());
        assert_eq!(7.0, rect.top());
        assert_eq!(12.0, rect.right());
        assert_eq!(15.0, rect.bottom());

        let rect = geometry::rect_from_points(12.0, 7.0, 5.0, 15.0);
        assert_eq!(5.0, rect.left());
        assert_eq!(7.0, rect.top());
        assert_eq!(12.0, rect.right());
        assert_eq!(15.0, rect.bottom());

        let rect = geometry::rect_from_points(12.0, 15.0, 5.0, 7.0);
        assert_eq!(5.0, rect.left());
        assert_eq!(7.0, rect.top());
        assert_eq!(12.0, rect.right());
        assert_eq!(15.0, rect.bottom());
    }

    // C#: GeometryTests.InflateToPixelBoundaries
    #[test]
    fn inflate_to_pixel_boundaries() {
        let rect = RectangleF::from_ltrb(-3.3, 2.0, 5.2, 7.7);
        // C# passes the float 0.2F to a double parameter: widen it in the same way.
        let result = geometry::inflate_to_pixel_boundaries(rect, f64::from(0.2_f32), PointF::new(-0.1, 0.05));
        assert_eq!(RectangleF::from_ltrb(-3.3, 1.85, 5.3, 7.85), result);
    }

    // C#: GeometryTests.Angle
    #[test]
    fn angle() {
        let result = geometry::angle3(PointF::new(1.0, 2.0), PointF::new(4.0, 1.0), PointF::new(3.5, 7.0));
        assert_near(66.8, result, 0.01);

        let result = geometry::angle3(PointF::new(3.5, 7.0), PointF::new(4.0, 1.0), PointF::new(1.0, 2.0));
        assert_near(66.8, result, 0.01);

        let result = geometry::angle3(PointF::new(-1.0, 7.0), PointF::new(0.0, 0.0), PointF::new(1.0, 7.0));
        assert_near(16.26, result, 0.01);

        let result = geometry::angle3(PointF::new(1.0, 7.0), PointF::new(0.0, 0.0), PointF::new(-1.0, 7.0));
        assert_near(16.26, result, 0.01);

        let result = geometry::angle3(PointF::new(7.0, 1.0), PointF::new(0.0, 0.0), PointF::new(-7.0, 1.0));
        assert_near(163.74, result, 0.01);

        let result = geometry::angle3(PointF::new(-7.0, 1.0), PointF::new(0.0, 0.0), PointF::new(7.0, 1.0));
        assert_near(163.74, result, 0.01);

        let result = geometry::angle3(PointF::new(-7.0, 1.0), PointF::new(-7.0, 1.0), PointF::new(7.0, 1.0));
        assert_near(0.0, result, 0.01);

        let result = geometry::angle3(PointF::new(-7.0, 1.0), PointF::new(7.0, 1.0), PointF::new(7.0, 1.0));
        assert_near(0.0, result, 0.01);
    }

    // C#: GeometryTests.TransformPoint
    #[test]
    fn transform_point() {
        let mut m = Matrix::new();
        m.translate(30.0, 50.0);
        let pt = geometry::transform_point(PointF::new(7.0, 13.0), &m);
        assert_eq!(PointF::new(37.0, 63.0), pt);
    }

    // C#: GeometryTests.TransformDistance
    #[test]
    fn transform_distance() {
        let mut m = Matrix::new();
        m.translate(30.0, 50.0);
        m.scale(3.0, 3.0);
        m.rotate_at(67.0, PointF::new(12.0, -47.0));

        assert_near(30.0, geometry::transform_distance(10.0, &m), 0.0001);
    }

    // C#: GeometryTests.RadiansToDegrees
    #[test]
    fn radians_to_degrees() {
        // C# Math.Atan2(y, x) is Rust f64::atan2 on y.
        let radians = 5.0_f64.atan2(0.0);
        assert_eq!(0.0, geometry::radians_to_degrees(radians));

        let radians = 5.0_f64.atan2(-5.0);
        assert_eq!(45.0, geometry::radians_to_degrees(radians));

        let radians = 0.0_f64.atan2(-5.0);
        assert_eq!(90.0, geometry::radians_to_degrees(radians));

        let radians = (-5.0_f64).atan2(-5.0);
        assert_eq!(135.0, geometry::radians_to_degrees(radians));

        let radians = (-5.0_f64).atan2(0.0);
        assert_eq!(180.0, geometry::radians_to_degrees(radians));

        let radians = (-5.0_f64).atan2(5.0);
        assert_eq!(225.0, geometry::radians_to_degrees(radians));

        let radians = 0.0_f64.atan2(5.0);
        assert_eq!(270.0, geometry::radians_to_degrees(radians));

        let radians = 5.0_f64.atan2(5.0);
        assert_eq!(315.0, geometry::radians_to_degrees(radians));
    }

    // C#: GeometryTests.CenteredRectangle
    #[test]
    fn centered_rectangle() {
        let center_on = RectangleF::new(1.0, 3.0, 4.0, 7.0); // center point: 3, 6.5
        let size = SizeF::new(3.0, 2.5);

        let rect = geometry::centered_rectangle(size, center_on);

        assert_near(1.5, rect.left(), 0.0001);
        assert_near(6.5 - 1.25, rect.top(), 0.0001);
        assert_near(4.5, rect.right(), 0.0001);
        assert_near(6.5 + 1.25, rect.bottom(), 0.0001);
    }

    // C#: GeometryTests.LineSegmentsIntersect
    #[test]
    fn line_segments_intersect() {
        // no intersect
        let (result, intsect) = geometry::line_segments_intersect_point(
            PointF::new(0.0, 0.0),
            PointF::new(2.0, 8.0),
            PointF::new(8.0, 0.0),
            PointF::new(0.0, 20.0),
        );
        assert!(!result);
        assert_same_f32(f32::NAN, intsect.x);
        assert_same_f32(f32::NAN, intsect.y);

        // intersect
        let (result, intsect) = geometry::line_segments_intersect_point(
            PointF::new(0.0, 10.0),
            PointF::new(2.0, 0.0),
            PointF::new(10.0, 0.0),
            PointF::new(0.0, 5.0),
        );
        assert!(result);
        assert_near(1.111111, intsect.x, 0.00001);
        assert_near(4.444444, intsect.y, 0.00001);

        // parallel, vertical
        let (result, intsect) = geometry::line_segments_intersect_point(
            PointF::new(0.0, 0.0),
            PointF::new(0.0, 10.0),
            PointF::new(2.0, 0.0),
            PointF::new(2.0, 10.0),
        );
        assert!(!result);
        assert_same_f32(f32::NAN, intsect.x);
        assert_same_f32(f32::NAN, intsect.y);

        // parallel, diagonal
        let (result, intsect) = geometry::line_segments_intersect_point(
            PointF::new(0.0, 0.0),
            PointF::new(5.0, 5.0),
            PointF::new(2.0, 0.0),
            PointF::new(7.0, 5.0),
        );
        assert!(!result);
        assert_same_f32(f32::NAN, intsect.x);
        assert_same_f32(f32::NAN, intsect.y);

        // collinear, overlap
        let (result, intsect) = geometry::line_segments_intersect_point(
            PointF::new(0.0, 0.0),
            PointF::new(5.0, 5.0),
            PointF::new(2.0, 2.0),
            PointF::new(7.0, 7.0),
        );
        assert!(result);
        assert_same_f32(f32::NAN, intsect.x);
        assert_same_f32(f32::NAN, intsect.y);

        // collinear, no overlap
        let (result, intsect) = geometry::line_segments_intersect_point(
            PointF::new(0.0, 0.0),
            PointF::new(5.0, 5.0),
            PointF::new(7.0, 7.0),
            PointF::new(10.0, 10.0),
        );
        assert!(!result);
        assert_same_f32(f32::NAN, intsect.x);
        assert_same_f32(f32::NAN, intsect.y);
    }

    // C#: GeometryTests.LineSegmentRectIntersection
    #[test]
    fn line_segment_rect_intersection() {
        let rect = RectangleF::new(1.0, 1.0, 4.0, 9.0);

        let result = geometry::line_segment_intersects_rect(PointF::new(2.0, 2.0), PointF::new(3.0, 3.0), rect);
        assert!(result);

        let result = geometry::line_segment_intersects_rect(PointF::new(2.0, 2.0), PointF::new(23.0, 3.0), rect);
        assert!(result);

        let result = geometry::line_segment_intersects_rect(PointF::new(22.0, 2.0), PointF::new(3.0, 3.0), rect);
        assert!(result);

        let result = geometry::line_segment_intersects_rect(PointF::new(-1.0, 5.0), PointF::new(3.0, 11.0), rect);
        assert!(result);

        let result = geometry::line_segment_intersects_rect(PointF::new(3.0, -1.0), PointF::new(6.0, 5.0), rect);
        assert!(result);

        let result = geometry::line_segment_intersects_rect(PointF::new(3.0, -1.0), PointF::new(7.0, -2.0), rect);
        assert!(!result);

        let result = geometry::line_segment_intersects_rect(PointF::new(-1.0, 11.0), PointF::new(10.0, 11.0), rect);
        assert!(!result);
    }
}

mod matrix_tests {
    use super::*;
    use pp_graphics::geometry::PointF;
    use pp_graphics::matrix::{Matrix, MatrixOrder};

    /// `MatrixTests.TransformPoint(Matrix, PointF)`: transforms one point with `TransformPoints`.
    fn transform_point(matrix: &Matrix, pt: PointF) -> PointF {
        let mut a = [pt];
        matrix.transform_points(&mut a);
        a[0]
    }

    /// `MatrixTests.CheckPoint`: the transformed point must match within 0.00001.
    fn check_point(expected: PointF, matrix: &Matrix, pt: PointF) {
        let actual = transform_point(matrix, pt);
        assert_near(expected.x, actual.x, 0.00001);
        assert_near(expected.y, actual.y, 0.00001);
    }

    // C#: MatrixTests.Translate
    #[test]
    fn translate() {
        let mut matrix = Matrix::new();
        matrix.translate(7.0, -12.0);
        let e = matrix.elements();
        assert_eq!(1.0, e[0]);
        assert_eq!(0.0, e[1]);
        assert_eq!(0.0, e[2]);
        assert_eq!(1.0, e[3]);
        assert_eq!(7.0, e[4]);
        assert_eq!(-12.0, e[5]);

        assert_eq!(PointF::new(11.0, -2.0), transform_point(&matrix, PointF::new(4.0, 10.0)));
    }

    // C#: MatrixTests.Scale
    #[test]
    fn scale() {
        let mut matrix = Matrix::new();
        matrix.scale(2.0, -3.0);
        let e = matrix.elements();
        assert_eq!(2.0, e[0]);
        assert_eq!(0.0, e[1]);
        assert_eq!(0.0, e[2]);
        assert_eq!(-3.0, e[3]);
        assert_eq!(0.0, e[4]);
        assert_eq!(0.0, e[5]);

        assert_eq!(PointF::new(8.0, -30.0), transform_point(&matrix, PointF::new(4.0, 10.0)));
    }

    // C#: MatrixTests.Rotate
    #[test]
    fn rotate() {
        let mut matrix = Matrix::new();
        matrix.rotate(30.0);
        let e = matrix.elements();
        assert_near(0.8660254, e[0], 0.0001);
        assert_near(0.5, e[1], 0.0001);
        assert_near(-0.5, e[2], 0.0001);
        assert_near(0.8660254, e[3], 0.0001);
        assert_eq!(0.0, e[4]);
        assert_eq!(0.0, e[5]);

        check_point(PointF::new(-1.535898, 10.66025), &matrix, PointF::new(4.0, 10.0));
    }

    // C#: MatrixTests.RotateAt
    #[test]
    fn rotate_at() {
        let mut matrix = Matrix::new();
        matrix.rotate_at(-30.0, PointF::new(7.0, -3.0));
        let e = matrix.elements();
        assert_near(0.8660254, e[0], 0.0001);
        assert_near(-0.5, e[1], 0.0001);
        assert_near(0.5, e[2], 0.0001);
        assert_near(0.8660254, e[3], 0.0001);
        assert_near_f64(2.43782234, e[4], 0.0001);
        // The f32 literals below are truncated to the digits clippy suggests (same f32 value as the C# literal).
        assert_near(3.098_076_6, e[5], 0.0001);

        check_point(PointF::new(10.901_924, 9.758_329), &matrix, PointF::new(4.0, 10.0));
    }

    // C#: MatrixTests.Multiply
    #[test]
    fn multiply() {
        let mut m1 = Matrix::new();
        m1.translate(4.0, -8.0);
        let mut m2 = Matrix::new();
        m2.rotate_at(55.0, PointF::new(4.0, 1.0));

        // C# m1.Clone(): Matrix is Copy, so the copy is plain assignment.
        let mut m3 = m1;
        m3.multiply_order(&m2, MatrixOrder::Append);
        let e = m3.elements();
        assert_near(0.5735764, e[0], 0.0001);
        assert_near(0.819152, e[1], 0.0001);
        assert_near(-0.819152, e[2], 0.0001);
        assert_near(0.5735764, e[3], 0.0001);
        assert_near(11.37237, e[4], 0.0001);
        assert_near(-4.162188, e[5], 0.0001);

        m3 = m1;
        m3.multiply_order(&m2, MatrixOrder::Prepend);
        let e = m3.elements();
        assert_near(0.5735764, e[0], 0.0001);
        assert_near(0.819152, e[1], 0.0001);
        assert_near(-0.819152, e[2], 0.0001);
        assert_near(0.5735764, e[3], 0.0001);
        assert_near(6.524846, e[4], 0.0001);
        assert_near(-10.85018, e[5], 0.0001);

        m3 = m1;
        m3.multiply(&m2);
        let e = m3.elements();
        assert_near(0.5735764, e[0], 0.0001);
        assert_near(0.819152, e[1], 0.0001);
        assert_near(-0.819152, e[2], 0.0001);
        assert_near(0.5735764, e[3], 0.0001);
        assert_near(6.524846, e[4], 0.0001);
        assert_near(-10.85018, e[5], 0.0001);
    }

    // C#: MatrixTests.Compose
    #[test]
    fn compose() {
        let mut m3 = Matrix::new();
        m3.translate(4.0, -8.0);
        m3.rotate_at_order(55.0, PointF::new(4.0, 1.0), MatrixOrder::Append);
        let e = m3.elements();
        assert_near(0.5735764, e[0], 0.0001);
        assert_near(0.819152, e[1], 0.0001);
        assert_near(-0.819152, e[2], 0.0001);
        assert_near(0.5735764, e[3], 0.0001);
        assert_near(11.37237, e[4], 0.0001);
        assert_near(-4.162188, e[5], 0.0001);

        m3 = Matrix::new();
        m3.translate(4.0, -8.0);
        m3.rotate_at_order(55.0, PointF::new(4.0, 1.0), MatrixOrder::Prepend);
        let e = m3.elements();
        assert_near(0.5735764, e[0], 0.0001);
        assert_near(0.819152, e[1], 0.0001);
        assert_near(-0.819152, e[2], 0.0001);
        assert_near(0.5735764, e[3], 0.0001);
        assert_near(6.524846, e[4], 0.0001);
        assert_near(-10.85018, e[5], 0.0001);

        m3 = Matrix::new();
        m3.translate(4.0, -8.0);
        m3.rotate_at_order(55.0, PointF::new(4.0, 1.0), MatrixOrder::Prepend);
        let e = m3.elements();
        assert_near(0.5735764, e[0], 0.0001);
        assert_near(0.819152, e[1], 0.0001);
        assert_near(-0.819152, e[2], 0.0001);
        assert_near(0.5735764, e[3], 0.0001);
        assert_near(6.524846, e[4], 0.0001);
        assert_near(-10.85018, e[5], 0.0001);
    }
}
