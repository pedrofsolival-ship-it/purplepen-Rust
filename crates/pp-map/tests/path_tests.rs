//! Port of `PurplePen-LEVE/src/MapModel/Test_MapModel/PathTests.cs` (NUnit, 29 `[Test]` methods) against
//! `pp_map::sym_path` (`SymPath`, `SymPathWithHoles`). Every C# method is ported and none is ignored: no test
//! draws to a graphics target or needs a `Map`.
//!
//! Mapping notes:
//! - `[SetUp]` builds `p1`, `p2` and `p3` in [`fixture`]. The tests that read them call it; the others do not,
//!   since it has no side effects.
//! - `Assert.AreSame` (`GetSubpaths1`, `GetSubpaths2`) is `assert_eq!`. The Rust code returns an equal clone where
//!   the C# returns `this`, so these check equality of value, not identity.
//! - `Assert.AreEqual(expected, actual, delta)` is [`assert_near`]: it passes when `|expected - actual| <= delta`,
//!   computed in double as NUnit does. A C# `float` literal is written with an `_f32` suffix and a C# `double`
//!   literal with `_f64`, so the values promoted to double are the same as in C#.
//! - `Is.EquivalentTo` is [`assert_equivalent`]: the same elements with the same multiplicity, in any order, with
//!   exact equality.
//! - Intersects: a C# `null` intersection array that the test then reads is an empty slice here, so [`equal_points`]
//!   fails as the C# NullReferenceException does.
//! - `TestTangetAtPoint` keeps the spelling of the C# name.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use PointKind::{BezierControl, Corner, Dash, Normal};
use pp_graphics::geometry::{PointF, RectangleF};
use pp_map::sym_path::{PointKind, SymPath, SymPathWithHoles};
use std::fmt::Debug;

/// NUnit `Assert.AreEqual(expected, actual, delta)` for numbers: passes when `|expected - actual| <= delta`,
/// computed in double.
fn assert_near(expected: impl Into<f64>, actual: impl Into<f64>, delta: impl Into<f64>) {
    let (expected, actual, delta) = (expected.into(), actual.into(), delta.into());
    assert!((expected - actual).abs() <= delta, "expected {expected} within {delta} of {actual}");
}

/// NUnit `Is.EquivalentTo`: the same elements with the same multiplicity, in any order.
fn assert_equivalent<T: PartialEq + Debug>(actual: &[T], expected: &[T]) {
    let mut matched = actual.len() == expected.len();
    if matched {
        let mut remaining: Vec<&T> = expected.iter().collect();
        for item in actual {
            match remaining.iter().position(|candidate| *candidate == item) {
                Some(index) => {
                    remaining.swap_remove(index);
                }
                None => {
                    matched = false;
                    break;
                }
            }
        }
    }
    assert!(matched, "not equivalent: actual {actual:?}, expected {expected:?}");
}

/// The C# `EqualPoints` helper: same length and every coordinate within `delta` (a NaN difference passes, as
/// in C#, since `NaN > delta` is false).
fn equal_points(x: &[PointF], y: &[PointF], delta: f32) -> bool {
    if x.len() != y.len() {
        return false;
    }
    for (a, b) in x.iter().zip(y) {
        if (a.x - b.x).abs() > delta || (a.y - b.y).abs() > delta {
            return false;
        }
    }
    true
}

/// The three paths of `[SetUp]`.
struct Fixture {
    p1: SymPath,
    p2: SymPath,
    p3: SymPath,
}

/// `[SetUp] Initialize`.
fn fixture() -> Fixture {
    let p1 = SymPath::with_kinds(&[PointF::new(5.0, 5.0), PointF::new(5.0, 5.0)], &[Normal, Normal]).unwrap();
    let p2 = SymPath::create_ellipse_path(RectangleF::new(0.0, 0.0, 10.0, 10.0));
    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(20.0, 40.0),
        PointF::new(-10.0, 10.0),
        PointF::new(20.0, 20.0),
        PointF::new(25.0, 30.0),
        PointF::new(25.0, 30.0),
        PointF::new(40.0, 25.0),
    ];
    let kinds = [Normal, Normal, BezierControl, BezierControl, Normal, Normal, Normal, Normal];
    let p3 = SymPath::with_kinds(&points, &kinds).unwrap();
    Fixture { p1, p2, p3 }
}

// C#: PathTests.DumpToString
#[test]
fn dump_to_string() {
    let fx = fixture();
    assert_eq!("N(0,0)--N(10,10)--B(20,40)--B(-10,10)--N(20,20)--N(25,30)--N(25,30)--N(40,25)", fx.p3.to_string());

    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(-10.5, 10.0),
        PointF::new(20.4562, -40.12345),
        PointF::new(-10.379, 10.0),
        PointF::new(20.0, 20.0),
        PointF::new(25.0, 30.0),
    ];
    let kinds = [Normal, Corner, BezierControl, BezierControl, Dash, Normal];
    let p = SymPath::with_kinds(&points, &kinds).unwrap();

    assert_eq!("N(0,0)--C(-10.5,10)--B(20.46,-40.12)--B(-10.38,10)--D(20,20)--N(25,30)", p.to_string());
}

// C#: PathTests.DumpToString2
#[test]
fn dump_to_string2() {
    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(20.0, 40.0),
        PointF::new(-10.0, 10.0),
        PointF::new(20.0, 20.0),
        PointF::new(25.0, 30.0),
        PointF::new(25.0, 30.0),
        PointF::new(40.0, 25.0),
    ];
    let kinds = [Normal, Normal, BezierControl, BezierControl, Normal, Normal, Normal, Normal];
    let start_stop_points: [u8; 7] = [0x1, 0x1, 0x0, 0x0, 0x3, 0x0, 0x3];
    let p = SymPath::with_flags(&points, &kinds, Some(&start_stop_points[..])).unwrap();

    assert_eq!("N(0,0)/1--N(10,10)/1--B(20,40)--B(-10,10)--N(20,20)/3--N(25,30)--N(25,30)/3--N(40,25)", p.to_string());
}

// C#: PathTests.DumpHolesToString
#[test]
fn dump_holes_to_string() {
    let path1 = SymPath::with_kinds(
        &[
            PointF::new(5.0, 5.0),
            PointF::new(10.0, 5.0),
            PointF::new(10.0, 10.0),
            PointF::new(5.0, 10.0),
            PointF::new(5.0, 5.0),
        ],
        &[Normal, Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let path2 = SymPath::with_kinds(
        &[PointF::new(6.0, 7.0), PointF::new(6.0, 8.0), PointF::new(8.0, 8.0), PointF::new(6.0, 7.0)],
        &[Corner, Corner, Corner, Corner],
    )
    .unwrap();
    let path3 = SymPath::with_kinds(
        &[
            PointF::new(8.567, 8.9),
            PointF::new(6.0, 8.0),
            PointF::new(8.123, 8.0),
            PointF::new(6.0, 7.0),
            PointF::new(8.567, 8.9),
        ],
        &[Corner, Corner, Dash, Normal, Normal],
    )
    .unwrap();

    let pholes = SymPathWithHoles::new(path1.clone(), Some(vec![path2, path3]));
    assert_eq!(
        "N(5,5)--N(10,5)--N(10,10)--N(5,10)--N(5,5)  HOLE 0: C(6,7)--C(6,8)--C(8,8)--C(6,7)  HOLE 1: C(8.57,8.9)--C(6,8)--D(8.12,8)--N(6,7)--N(8.57,8.9)",
        pholes.to_string()
    );

    let pholes2 = SymPathWithHoles::new(path1, None);
    assert_eq!("N(5,5)--N(10,5)--N(10,10)--N(5,10)--N(5,5)", pholes2.to_string());
}

// C#: PathTests.FirstLastPoint
#[test]
fn first_last_point() {
    let fx = fixture();
    assert_eq!(PointF::new(0.0, 0.0), fx.p3.first_point());
    assert_eq!(PointF::new(40.0, 25.0), fx.p3.last_point());
}

// C#: PathTests.SplitAtEnd
#[test]
fn split_at_end() {
    let path_initial = SymPath::new(&[PointF::new(2.0, 2.0), PointF::new(2.0, 10.0), PointF::new(5.0, 13.0)]).unwrap();

    let (res1, res2) = path_initial.split(PointF::new(2.0, 2.0)).unwrap();
    assert!(res1.is_none());
    assert_eq!("N(2,2)--N(2,10)--N(5,13)", res2.unwrap().to_string());

    let (res1, res2) = path_initial.split(PointF::new(5.0, 13.0)).unwrap();
    assert!(res2.is_none());
    assert_eq!("N(2,2)--N(2,10)--N(5,13)", res1.unwrap().to_string());
}

// C#: PathTests.SplitAtEnd2
#[test]
fn split_at_end2() {
    let flags: [u8; 2] = [0x1, 0x2];
    let path_initial = SymPath::with_flags(
        &[PointF::new(2.0, 2.0), PointF::new(2.0, 10.0), PointF::new(5.0, 13.0)],
        &[Normal, Corner, Normal],
        Some(&flags[..]),
    )
    .unwrap();

    let (res1, res2) = path_initial.split(PointF::new(2.0, 2.0)).unwrap();
    assert!(res1.is_none());
    assert_eq!("N(2,2)/1--C(2,10)/2--N(5,13)", res2.unwrap().to_string());

    let (res1, res2) = path_initial.split(PointF::new(5.0, 13.0)).unwrap();
    assert!(res2.is_none());
    assert_eq!("N(2,2)/1--C(2,10)/2--N(5,13)", res1.unwrap().to_string());
}

// C#: PathTests.SplitMiddle
#[test]
fn split_middle() {
    let path_initial = SymPath::new(&[PointF::new(2.0, 2.0), PointF::new(2.0, 10.0), PointF::new(5.0, 13.0)]).unwrap();

    let (res1, res2) = path_initial.split(PointF::new(3.0, 11.0)).unwrap();
    assert_eq!("N(2,2)--N(2,10)--N(3,11)", res1.unwrap().to_string());
    assert_eq!("N(3,11)--N(5,13)", res2.unwrap().to_string());
}

// C#: PathTests.SplitMiddle2
#[test]
fn split_middle2() {
    let flags: [u8; 2] = [0x1, 0x2];
    let path_initial = SymPath::with_flags(
        &[PointF::new(2.0, 2.0), PointF::new(2.0, 10.0), PointF::new(5.0, 13.0)],
        &[Normal, Corner, Normal],
        Some(&flags[..]),
    )
    .unwrap();

    let (res1, res2) = path_initial.split(PointF::new(3.0, 11.0)).unwrap();
    assert_eq!("N(2,2)/1--C(2,10)/2--N(3,11)", res1.unwrap().to_string());
    assert_eq!("N(3,11)/2--N(5,13)", res2.unwrap().to_string());
}

// C#: PathTests.SplitMiddle3
#[test]
fn split_middle3() {
    let flags: [u8; 2] = [0x1, 0x2];
    let path_initial = SymPath::with_flags(
        &[PointF::new(2.0, 2.0), PointF::new(2.0, 10.0), PointF::new(5.0, 13.0)],
        &[Normal, Corner, Normal],
        Some(&flags[..]),
    )
    .unwrap();

    let (res1, res2) = path_initial.split(PointF::new(2.0, 10.0)).unwrap();
    assert_eq!("N(2,2)/1--C(2,10)", res1.unwrap().to_string());
    assert_eq!("C(2,10)/2--N(5,13)", res2.unwrap().to_string());
}

// C#: PathTests.SplitMiddle4
#[test]
fn split_middle4() {
    let flags: [u8; 5] = [0x1, 0x2, 0, 0, 0x4];
    let path_initial = SymPath::with_flags(
        &[
            PointF::new(2.0, 2.0),
            PointF::new(2.0, 10.0),
            PointF::new(3.0, 11.0),
            PointF::new(3.0, 12.0),
            PointF::new(5.0, 13.0),
            PointF::new(7.0, 20.0),
        ],
        &[Normal, Corner, BezierControl, BezierControl, Normal, Normal],
        Some(&flags[..]),
    )
    .unwrap();
    let (_, split_point) = path_initial.distance_from_point(PointF::new(4.0, 11.5));

    let (res1, res2) = path_initial.split(split_point).unwrap();
    assert_eq!("N(2,2)/1--C(2,10)/2--B(2.66,10.66)--B(2.88,11.31)--N(3.52,11.97)", res1.unwrap().to_string());
    assert_eq!("N(3.52,11.97)/2--B(3.86,12.31)--B(4.31,12.66)--N(5,13)/4--N(7,20)", res2.unwrap().to_string());
}

// C#: PathTests.NearestPoint
#[test]
fn nearest_point() {
    let fx = fixture();

    let (distance, nearest) = fx.p1.distance_from_point(PointF::new(7.0, 6.0));
    assert_near(2.23608_f32, distance, 0.007_f32);
    assert_near(5, nearest.x, 0.007_f32);
    assert_near(5, nearest.y, 0.007_f32);

    let (distance, nearest) = fx.p2.distance_from_point(PointF::new(8.0, 4.0));
    assert_near(1.8344_f32, distance, 0.007_f32);
    assert_near(9.7226_f32, nearest.x, 0.007_f32);
    assert_near(3.3693_f32, nearest.y, 0.007_f32);

    let (distance, nearest) = fx.p3.distance_from_point(PointF::new(-4.0, -3.0));
    assert_near(5.0_f32, distance, 0.007_f32);
    assert_near(0, nearest.x, 0.007_f32);
    assert_near(0, nearest.y, 0.007_f32);

    let (distance, nearest) = fx.p3.distance_from_point(PointF::new(3.0, 25.0));
    assert_near(5.048_f32, distance, 0.007_f32);
    assert_near(7.063_f32, nearest.x, 0.007_f32);
    assert_near(22.005_f32, nearest.y, 0.007_f32);

    let (distance, nearest) = fx.p3.distance_from_point(PointF::new(22.0, 37.0));
    assert_near(7.615773_f32, distance, 0.007_f32);
    assert_near(25.0_f32, nearest.x, 0.007_f32);
    assert_near(30.0_f32, nearest.y, 0.007_f32);

    let (distance, nearest) = fx.p3.distance_from_point(PointF::new(30.0, 30.0));
    assert_near(1.58114_f32, distance, 0.007_f32);
    assert_near(29.5_f32, nearest.x, 0.007_f32);
    assert_near(28.5_f32, nearest.y, 0.007_f32);

    let (distance, nearest) = fx.p3.distance_from_point(PointF::new(50.0, 30.0));
    assert_near(11.18034_f32, distance, 0.007_f32);
    assert_near(40.0_f32, nearest.x, 0.007_f32);
    assert_near(25.0_f32, nearest.y, 0.007_f32);
}

// C#: PathTests.LengthToPoint
#[test]
fn length_to_point() {
    let fx = fixture();

    let distance = fx.p1.length_to_point(PointF::new(7.0, 6.0));
    assert_near(0, distance, 0.007_f32);

    let distance = fx.p2.length_to_point(PointF::new(8.0, 4.0));
    let point_at_length = fx.p2.point_at_length(distance);
    assert_near(9.7226_f32, point_at_length.x, 0.001_f32);
    assert_near(3.3693_f64, point_at_length.y, 0.001_f32);

    let distance = fx.p3.length_to_point(PointF::new(-4.0, -3.0));
    let point_at_length = fx.p3.point_at_length(distance);
    assert_near(0, point_at_length.x, 0.007_f32);
    assert_near(0, point_at_length.y, 0.007_f32);

    let distance = fx.p3.length_to_point(PointF::new(3.0, 25.0));
    let point_at_length = fx.p3.point_at_length(distance);
    assert_near(7.063_f32, point_at_length.x, 0.007_f32);
    assert_near(22.005_f32, point_at_length.y, 0.007_f32);

    let distance = fx.p3.length_to_point(PointF::new(22.0, 37.0));
    let point_at_length = fx.p3.point_at_length(distance);
    assert_near(25.0_f32, point_at_length.x, 0.007_f32);
    assert_near(30.0_f32, point_at_length.y, 0.007_f32);

    let distance = fx.p3.length_to_point(PointF::new(30.0, 30.0));
    let point_at_length = fx.p3.point_at_length(distance);
    assert_near(29.5_f32, point_at_length.x, 0.007_f32);
    assert_near(28.5_f32, point_at_length.y, 0.007_f32);

    let distance = fx.p3.length_to_point(PointF::new(50.0, 30.0));
    let point_at_length = fx.p3.point_at_length(distance);
    assert_near(40.0_f32, point_at_length.x, 0.007_f32);
    assert_near(25.0_f32, point_at_length.y, 0.007_f32);
}

// C#: PathTests.PathSegment
#[test]
fn path_segment() {
    let fx = fixture();
    let (_, pt1) = fx.p3.distance_from_point(PointF::new(12.0, 15.0));
    let (_, pt2) = fx.p3.distance_from_point(PointF::new(30.0, 28.0));

    let result = fx.p3.segment(pt1, pt2).unwrap();
    assert_eq!(
        "N(11.47,15.13)--B(16.35,36.26)--B(-8.05,10.65)--N(20,20)--N(25,30)--N(25,30)--N(30.1,28.3)",
        result.to_string()
    );

    // Do in reverse order, should get null.
    let result = fx.p3.segment(pt2, pt1);
    assert!(result.is_none());
}

// C#: PathTests.PathSegment2
#[test]
fn path_segment2() {
    let fx = fixture();
    let result = fx.p3.segment(PointF::new(20.0, 20.0), PointF::new(0.0, 0.0));
    assert!(result.is_none());
}

// C#: PathTests.Area
#[test]
fn area() {
    let fx = fixture();
    assert!(fx.p2.is_closed_curve());

    let area = fx.p2.area();
    assert_near(78.5_f32, area, 0.1_f32);

    let rect = SymPath::create_rectangle_path(RectangleF::new(30000.0, -10000.0, 13.0, 37.0));
    let area = rect.area();
    assert_near(area, 13.0_f32 * 37.0_f32, 0.01_f32);

    let ph = SymPathWithHoles::new(fx.p2.clone(), None);
    let area = ph.area();
    assert_near(78.5_f32, area, 0.1_f32);

    let ph = SymPathWithHoles::new(
        fx.p2.clone(),
        Some(vec![SymPath::create_rectangle_path(RectangleF::new(3.0, 3.0, 2.0, 2.0))]),
    );
    let area = ph.area();
    assert_near(74.5_f32, area, 0.1_f32);
}

// C#: PathTests.EqualPaths
#[test]
fn equal_paths() {
    let path1 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let path2 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let path3 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Normal, BezierControl, BezierControl, Normal],
    )
    .unwrap();
    let path4 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Corner, Normal, Normal, Normal],
    )
    .unwrap();
    let path5 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.1), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let path6 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, -8.0), PointF::new(10.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let path7 = SymPath::with_flags_synthesized(
        &[PointF::new(10.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
        None,
        true,
    )
    .unwrap();
    let path8 = SymPath::with_flags_synthesized(
        &[PointF::new(10.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
        None,
        true,
    )
    .unwrap();
    let path9 = SymPath::with_flags_synthesized(
        &[PointF::new(10.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(10.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
        None,
        false,
    )
    .unwrap();

    assert_eq!(path1, path1);
    assert_eq!(path1, path2);
    assert_ne!(path1, path3);
    assert_ne!(path1, path4);
    assert_ne!(path1, path5);
    assert_ne!(path1, path6);
    assert_eq!(path7, path8);
    assert_ne!(path7, path9);
}

// C#: PathTests.EqualPathsWithHoles
#[test]
fn equal_paths_with_holes() {
    let path1 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let path2 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let path3 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, BezierControl, BezierControl, Normal],
    )
    .unwrap();

    let ph1 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Normal, Normal],
        )
        .unwrap(),
        None,
    );
    let ph2 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Normal, Normal],
        )
        .unwrap(),
        None,
    );
    let ph3 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 4.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Normal, Normal],
        )
        .unwrap(),
        None,
    );
    let ph4 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Dash, Normal],
        )
        .unwrap(),
        None,
    );
    let ph5 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Normal, Normal],
        )
        .unwrap(),
        Some(vec![path1.clone()]),
    );
    let ph6 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Normal, Normal],
        )
        .unwrap(),
        Some(vec![path1.clone(), path2.clone()]),
    );
    let ph7 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Normal, Normal],
        )
        .unwrap(),
        Some(vec![path1.clone(), path2.clone()]),
    );
    let ph8 = SymPathWithHoles::new(
        SymPath::with_kinds(
            &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
            &[Normal, Normal, Normal, Normal],
        )
        .unwrap(),
        Some(vec![path3.clone(), path2.clone()]),
    );

    assert_eq!(ph1, ph1);
    assert_eq!(ph1, ph2);
    assert_ne!(ph1, ph3);
    assert_ne!(ph1, ph4);
    assert_ne!(ph1, ph5);
    assert_ne!(ph5, ph1);
    assert_eq!(ph6, ph7);
    assert_ne!(ph5, ph7);
    assert_ne!(ph7, ph5);
    assert_ne!(ph8, ph7);
}

// C#: PathTests.InitStartStopPoints
#[test]
fn init_start_stop_points() {
    let path1 = SymPath::with_flags(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, BezierControl, BezierControl, Normal],
        Some(&[0, 0, 0][..]),
    )
    .unwrap();
    // all zero start/stop flags should become null.
    assert!(path1.start_stop_flags().is_none());

    let path2 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    // start/stop flags should become null.
    assert!(path2.start_stop_flags().is_none());

    let path3 = SymPath::with_flags(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
        Some(&[0, 2, 3][..]),
    )
    .unwrap();
    let flags = path3.start_stop_flags().unwrap();
    assert_eq!(0, flags[0]);
    assert_eq!(2, flags[1]);
    assert_eq!(3, flags[2]);
}

// C#: PathTests.GetSubpaths1
#[test]
fn get_subpaths1() {
    let path1 = SymPath::with_kinds(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
    )
    .unwrap();
    let result = path1.get_subpaths(1);
    assert_eq!(1, result.len());
    // C# Assert.AreSame: the Rust code returns an equal clone, not the same object, so equality is checked.
    assert_eq!(result[0], path1);
}

// C#: PathTests.GetSubpaths2
#[test]
fn get_subpaths2() {
    let path1 = SymPath::with_flags(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(5.0, 5.0)],
        &[Normal, Normal, Normal, Normal],
        Some(&[1, 3, 1][..]),
    )
    .unwrap();
    let result = path1.get_subpaths(4);
    assert_eq!(1, result.len());
    // entire path. Same as Assert.AreSame: an equal clone here.
    assert_eq!(result[0], path1);

    let result = path1.get_subpaths(1);
    assert_eq!(0, result.len()); // no paths.
}

// C#: PathTests.GetSubpaths3
#[test]
fn get_subpaths3() {
    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(20.0, 40.0),
        PointF::new(-10.0, 10.0),
        PointF::new(20.0, 20.0),
        PointF::new(25.0, 30.0),
        PointF::new(25.0, 30.0),
        PointF::new(40.0, 25.0),
    ];
    let kinds = [Normal, Normal, BezierControl, BezierControl, Normal, Normal, Normal, Normal];
    let start_stop_points: [u8; 7] = [0x11, 0x11, 0x2, 0x4, 0x13, 0x14, 0x13];
    let p = SymPath::with_flags(&points, &kinds, Some(&start_stop_points[..])).unwrap();

    let result = p.get_subpaths(0x10);
    assert_eq!(0, result.len()); // no paths.

    let result = p.get_subpaths(0x1);
    assert_eq!(1, result.len());
    assert_eq!("N(25,30)--N(25,30)", result[0].to_string());

    let result = p.get_subpaths(0x2);
    assert_eq!(2, result.len());
    assert_eq!("N(0,0)--N(10,10)--B(20,40)--B(-10,10)--N(20,20)", result[0].to_string());
    assert_eq!("N(25,30)--N(25,30)", result[1].to_string());

    let result = p.get_subpaths(0x4);
    assert_eq!(2, result.len());
    assert_eq!("N(0,0)--N(10,10)--B(20,40)--B(-10,10)--N(20,20)--N(25,30)", result[0].to_string());
    assert_eq!("N(25,30)--N(40,25)", result[1].to_string());
}

// C#: PathTests.Shorten
#[test]
fn shorten() {
    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(20.0, 40.0),
        PointF::new(-10.0, 10.0),
        PointF::new(20.0, 20.0),
        PointF::new(25.0, 30.0),
        PointF::new(25.0, 30.0),
        PointF::new(40.0, 25.0),
    ];
    let kinds = [Normal, Normal, BezierControl, BezierControl, Normal, Normal, Normal, Normal];
    let start_stop_points: [u8; 7] = [0x01, 0x11, 0x2, 0x4, 0x13, 0x14, 0x13];
    let p = SymPath::with_flags(&points, &kinds, Some(&start_stop_points[..])).unwrap();

    let result = p.shorten(20.0, 12.0).unwrap();
    assert_eq!(
        "N(11.59,15.65)/11--B(15.94,35.84)--B(-7.81,10.73)--N(20,20)/13--N(25,30)/14--N(25,30)/13--N(28.62,28.79)",
        result.to_string()
    );
}

// C#: PathTests.Join
#[test]
fn join() {
    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(20.0, 40.0),
        PointF::new(-10.0, 10.0),
        PointF::new(20.0, 20.0),
        PointF::new(25.0, 30.0),
        PointF::new(25.0, 30.0),
        PointF::new(5.0, 5.0),
    ];
    let kinds = [Normal, Normal, BezierControl, BezierControl, Normal, Normal, Normal, Normal];
    let start_stop_points: [u8; 7] = [0x01, 0x11, 0x0, 0x0, 0x13, 0x14, 0x13];
    let path1 = SymPath::with_flags(&points, &kinds, Some(&start_stop_points[..])).unwrap();
    let path2 = SymPath::with_flags(
        &[PointF::new(5.0, 5.0), PointF::new(6.0, 3.0), PointF::new(7.0, 8.0), PointF::new(12.0, 9.0)],
        &[Normal, Normal, Normal, Normal],
        Some(&[1, 3, 1][..]),
    )
    .unwrap();

    let result = SymPath::join(&path1, &path2, Corner).unwrap();
    assert_eq!(
        "N(0,0)/1--N(10,10)/11--B(20,40)--B(-10,10)--N(20,20)/13--N(25,30)/14--N(25,30)/13--C(5,5)/1--N(6,3)/3--N(7,8)/1--N(12,9)",
        result.to_string()
    );
}

// C#: PathTests.FindCornerPoints
// The float literals keep the C# digits, so each f32 value is the C# one (clippy would truncate them).
#[allow(clippy::excessive_precision)]
#[test]
fn find_corner_points() {
    let points = [
        PointF::new(20.0, 0.0),
        PointF::new(15.0, 0.0),
        PointF::new(10.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(10.0, 20.0),
    ];
    let kinds = [Corner, Corner, Corner, Corner, Corner];
    let path1 = SymPath::with_kinds(&points, &kinds).unwrap();

    let (result, perp_angles, subtended_angles) = path1.find_corner_or_dash_points(Corner, false).unwrap();

    assert_equivalent(&result, &points);
    assert_equivalent(&perp_angles, &[90.0_f32, 90.0, 45.0, 0.0, 0.0]);
    assert_equivalent(&subtended_angles, &[180.0_f32, 180.0, 90.0, 180.0, 180.0]);

    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 0.0),
        PointF::new(20.0, 1.76),
        PointF::new(30.0, 0.0),
        PointF::new(40.0, 0.0),
    ];
    let kinds = [Corner, Corner, Corner, Corner, Corner];
    let path1 = SymPath::with_kinds(&points, &kinds).unwrap();

    let (result, perp_angles, subtended_angles) = path1.find_corner_or_dash_points(Corner, false).unwrap();

    assert_equivalent(&result, &points);
    assert_equivalent(&perp_angles, &[-90.0_f32, -85.00909, -90.0, -94.99091, -90.0]);
    assert_equivalent(&subtended_angles, &[180.0_f32, 170.018173, 160.036346, 170.018173, 180.0]);
}

// C#: PathTests.PointsAlongLine
#[test]
fn points_along_line() {
    let points = [PointF::new(0.0, 0.0), PointF::new(10.0, 0.0)];
    let kinds = [Normal, Normal];
    let path1 = SymPath::with_kinds(&points, &kinds).unwrap();

    let (result, _perp_angles) = path1.find_points_along_line(&[-1.0_f32, 3.0, 3.0, 3.0, 3.0, 3.0]).unwrap();

    assert_equivalent(
        &result,
        &[
            PointF::new(0.0, 0.0),
            PointF::new(2.0, 0.0),
            PointF::new(5.0, 0.0),
            PointF::new(8.0, 0.0),
            PointF::new(10.0, 0.0),
            PointF::new(10.0, 0.0),
        ],
    );
}

// C#: PathTests.OffsetRight
#[test]
fn offset_right() {
    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(0.0, 10.0),
        PointF::new(0.0, 1.0),
    ];
    let kinds = [Normal, Corner, Corner, Corner, Normal];
    let path1 = SymPath::with_kinds(&points, &kinds).unwrap();

    let result1 = path1.offset_right(-3.0, 5.0);
    assert_eq!("N(0,3)--C(7,3)--C(7,7)--C(3,7)--N(3,1)", result1.to_string());

    let result2 = path1.offset_right(4.0, 5.0);
    assert_eq!("N(0,-4)--C(14,-4)--C(14,14)--C(-4,14)--N(-4,1)", result2.to_string());
}

// C#: PathTests.OffsetRightClosed
#[test]
fn offset_right_closed() {
    let points = [
        PointF::new(0.0, 0.0),
        PointF::new(10.0, 0.0),
        PointF::new(10.0, 10.0),
        PointF::new(0.0, 10.0),
        PointF::new(0.0, 0.0),
    ];
    let kinds = [Normal, Corner, Corner, Corner, Normal];
    let start_stop_flags: [u8; 4] = [1, 0, 1, 0];
    let path1 = SymPath::with_flags(&points, &kinds, Some(&start_stop_flags[..])).unwrap();

    let result1 = path1.offset_right(-3.0, 5.0);
    assert_eq!("N(3,3)/1--C(7,3)--C(7,7)/1--C(3,7)--N(3,3)", result1.to_string());

    let result2 = path1.offset_right(4.0, 5.0);
    assert_eq!("N(-4,-4)/1--C(14,-4)--C(14,14)/1--C(-4,14)--N(-4,-4)", result2.to_string());
}

// C#: PathTests.Intersects
// The float literals keep the C# digits, so each f32 value is the C# one (clippy would truncate them).
#[allow(clippy::excessive_precision)]
#[test]
fn intersects() {
    let path1 = SymPath::with_kinds(
        &[PointF::new(17.0, 17.0), PointF::new(35.0, 25.0), PointF::new(25.0, 50.0)],
        &[Normal, Corner, Normal],
    )
    .unwrap();
    let path2 = SymPath::with_kinds(
        &[PointF::new(25.0, 10.0), PointF::new(26.0, 32.0), PointF::new(50.0, 50.0)],
        &[Normal, Corner, Normal],
    )
    .unwrap();
    let path3 = SymPath::with_kinds(
        &[PointF::new(10.0, 10.0), PointF::new(24.0, 2.0), PointF::new(55.0, 25.0), PointF::new(36.0, 51.0)],
        &[Normal, Corner, Corner, Normal],
    )
    .unwrap();

    let expected_intersections: &[PointF] = &[PointF::new(25.48969, 20.7731953), PointF::new(30.76923, 35.5769234)];

    let (result, intersections) = path1.intersects(&path2);
    assert!(result);
    assert!(equal_points(intersections.as_deref().unwrap_or_default(), expected_intersections, 0.001));

    let (result, intersections) = path2.intersects(&path1);
    assert!(result);
    assert!(equal_points(intersections.as_deref().unwrap_or_default(), expected_intersections, 0.001));

    let (result, _) = path1.intersects(&path3);
    assert!(!result);

    let (result, _) = path3.intersects(&path1);
    assert!(!result);

    let expected_intersections: &[PointF] = &[PointF::new(41.42857, 43.57143)];

    let (result, intersections) = path2.intersects(&path3);
    assert!(result);
    assert!(equal_points(intersections.as_deref().unwrap_or_default(), expected_intersections, 0.001));

    let (result, intersections) = path3.intersects(&path2);
    assert!(result);
    assert!(equal_points(intersections.as_deref().unwrap_or_default(), expected_intersections, 0.001));
}

// C#: PathTests.TestTangetAtPoint
#[test]
fn test_tanget_at_point() {
    let fx = fixture();

    let result = fx.p1.tangent_angle_at_point(PointF::new(5.0, 5.0));
    assert_eq!(0.0_f32, result);

    let result = fx.p3.tangent_angle_at_point(PointF::new(0.0, 0.0));
    assert_eq!(45.0_f32, result);

    let result = fx.p3.tangent_angle_at_point(PointF::new(3.0, 3.0));
    assert_eq!(45.0_f32, result);

    let result = fx.p3.tangent_angle_at_point(PointF::new(10.0, 10.0));
    assert_near(58.41796_f64, result, 0.0001_f32);

    let result = fx.p3.tangent_angle_at_point(PointF::new(10.0, 10.0));
    assert_near(58.41796_f64, result, 0.0001_f32);

    let result = fx.p2.tangent_angle_at_point(PointF::new(0.0753633, 4.16412));
    assert_near(98.6774139_f64, result, 0.0001_f32);
}
