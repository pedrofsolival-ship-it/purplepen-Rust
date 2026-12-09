//! Port of `PurplePen-LEVE/src/PurplePen_Tests/PurplePen/LegGapTests.cs` (MSTest). The file has 7 `[TestMethod]`s and
//! none of them is inside `#if false`, so all 7 are ported one to one.
//!
//! Ignored: none.
//!
//! The C# `Assert.AreEqual(expected, actual, delta)` for floats is `assert_near`, which keeps the C# delta and the
//! C# rule (a failure only when the difference is greater than the delta).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use common::assert_any_order;
use pp_core::geometry::PointF;
use pp_core::leg_gap::LegGap;
use pp_core::sym_path::{PointKind, SymPath};

/// `Assert.AreEqual(expected, actual, delta)` for `float`: fails when `|expected - actual| > delta`.
fn assert_near(expected: f32, actual: f32, delta: f32) {
    let difference = (f64::from(expected) - f64::from(actual)).abs();
    assert!(difference <= f64::from(delta), "expected {expected} but was {actual} (delta {delta})");
}

// C#: LegGapTests.SplitPathWithGaps
#[test]
fn split_path_with_gaps() {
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
    let kinds = [
        PointKind::Normal,
        PointKind::Normal,
        PointKind::BezierControl,
        PointKind::BezierControl,
        PointKind::Normal,
        PointKind::Normal,
        PointKind::Normal,
        PointKind::Normal,
    ];
    let p = SymPath::with_kinds(&points, &kinds).unwrap();

    let gap_start_stops =
        [LegGap::new(-2.0, 3.0), LegGap::new(15.0, 7.0), LegGap::new(25.0, 1.5), LegGap::new(300.0, 5.0)];

    let results = LegGap::split_path_with_gaps(&p, Some(&gap_start_stops));

    for path in &results {
        println!("{path}");
    }

    assert_eq!("N(0.71,0.71)--N(10,10)--B(10.09,10.28)--B(10.18,10.56)--N(10.27,10.83)", results[0].to_string());
    assert_eq!("N(11.95,17.61)--B(12.12,18.8)--B(12.17,19.79)--N(12.12,20.6)", results[1].to_string());
    assert_eq!(
        "N(11.88,22.07)--B(9.81,28.87)--B(-3.49,12.17)--N(20,20)--N(25,30)--N(25,30)--N(40,25)",
        results[2].to_string()
    );
}

// C#: LegGapTests.SimplifyGaps
#[test]
fn simplify_gaps() {
    let gaps = [
        LegGap::new(7.0, 8.0),
        LegGap::new(5.0, 0.0),
        LegGap::new(25.0, 5.0),
        LegGap::new(-7.0, 2.0),
        LegGap::new(-1.0, 3.0),
        LegGap::new(8.1, 2.2),
        LegGap::new(100.0, 100.0),
        LegGap::new(8.0, 1.4),
        LegGap::new(14.0, 8.5),
        LegGap::new(3.0, 0.5),
    ];
    let expected = [LegGap::new(0.0, 2.0), LegGap::new(3.0, 0.5), LegGap::new(7.0, 15.5), LegGap::new(25.0, 2.0)];

    let result = LegGap::simplify_gaps(Some(&gaps), 27.0).unwrap();
    assert_eq!(expected.len(), result.len());
    for (e, r) in expected.iter().zip(&result) {
        assert!(e == r);
    }
}

// C#: LegGapTests.MoveGapsToNewPath
#[test]
fn move_gaps_to_new_path() {
    let old_path = SymPath::new(&[PointF::new(0.0, 0.0), PointF::new(10.0, 10.0)]).unwrap();
    let old_gaps = [LegGap::new(1.0, 2.0), LegGap::new(7.0, 0.5), LegGap::new(12.0, 2.0)];
    let new_path = SymPath::new(&[PointF::new(10.0, 10.0), PointF::new(10.0, 0.0), PointF::new(0.0, 0.0)]).unwrap();
    let expected = [LegGap::new(0.1, 1.414), LegGap::new(17.88, 1.414)];

    let new_gaps = LegGap::move_gaps_to_new_path(Some(&old_gaps), &old_path, &new_path).unwrap();

    // Make sure result and expected match.
    assert_eq!(expected.len(), new_gaps.len());
    for (e, n) in expected.iter().zip(&new_gaps) {
        assert_near(e.distance_from_start, n.distance_from_start, 0.01);
        assert_near(e.length, n.length, 0.01);
    }
}

// C#: LegGapTests.GapStartStopPoints
#[test]
fn gap_start_stop_points() {
    let path = SymPath::new(&[PointF::new(10.0, 10.0), PointF::new(10.0, 0.0), PointF::new(0.0, 0.0)]).unwrap();
    let gaps = [LegGap::new(1.0, 2.0), LegGap::new(7.0, 0.5), LegGap::new(12.0, 2.0)];
    let expected = [
        PointF::new(10.0, 9.0),
        PointF::new(10.0, 7.0),
        PointF::new(10.0, 3.0),
        PointF::new(10.0, 2.5),
        PointF::new(8.0, 0.0),
        PointF::new(6.0, 0.0),
    ];

    let result = LegGap::gap_start_stop_points(&path, Some(&gaps)).unwrap();
    assert_any_order(result, expected.to_vec());
}

// C#: LegGapTests.MoveStartStopPoint
#[test]
fn move_start_stop_point() {
    let path = SymPath::new(&[PointF::new(10.0, 10.0), PointF::new(10.0, 0.0), PointF::new(0.0, 0.0)]).unwrap();
    let gaps = [LegGap::new(1.0, 2.0), LegGap::new(7.0, 0.5), LegGap::new(12.0, 2.0)];

    let result = LegGap::move_start_stop_point(&path, &gaps, PointF::new(8.0, 0.0), PointF::new(8.5, 0.0));
    let expected = [LegGap::new(1.0, 2.0), LegGap::new(7.0, 0.5), LegGap::new(11.5, 2.5)];
    assert_any_order(result, expected.to_vec());

    let result = LegGap::move_start_stop_point(&path, &gaps, PointF::new(10.0, 2.5), PointF::new(8.0, 2.0));
    let expected = [LegGap::new(1.0, 2.0), LegGap::new(7.0, 1.0), LegGap::new(12.0, 2.0)];
    assert_any_order(result, expected.to_vec());
}

// C#: LegGapTests.AddGap1
#[test]
fn add_gap1() {
    // Add a gap to a null gap array.
    let path = SymPath::new(&[PointF::new(10.0, 10.0), PointF::new(10.0, 0.0), PointF::new(0.0, 0.0)]).unwrap();
    let pt1 = PointF::new(7.0, -2.0);
    let pt2 = PointF::new(11.0, 4.0);

    let gaps = LegGap::add_gap(&path, None, pt1, pt2).unwrap();
    assert_eq!(1, gaps.len());
    assert_eq!(6.0, gaps[0].distance_from_start);
    assert_eq!(7.0, gaps[0].length);
}

// C#: LegGapTests.AddGap2
#[test]
fn add_gap2() {
    // Add a gap to an existing array.
    let path = SymPath::new(&[PointF::new(10.0, 10.0), PointF::new(10.0, 0.0), PointF::new(0.0, 0.0)]).unwrap();
    let old_gaps = [LegGap::new(6.0, 7.0)];
    let pt1 = PointF::new(8.0, -2.0);
    let pt2 = PointF::new(11.0, 8.5);

    let gaps = LegGap::add_gap(&path, Some(&old_gaps), pt1, pt2).unwrap();
    assert_eq!(1, gaps.len());
    assert_eq!(1.5, gaps[0].distance_from_start);
    assert_eq!(11.5, gaps[0].length);

    let pt1 = PointF::new(3.0, -2.0);
    let pt2 = PointF::new(1.5, 1.0);
    let gaps = LegGap::add_gap(&path, Some(&old_gaps), pt1, pt2).unwrap();
    assert_eq!(2, gaps.len());
    assert_eq!(6.0, gaps[0].distance_from_start);
    assert_eq!(7.0, gaps[0].length);
    assert_eq!(17.0, gaps[1].distance_from_start);
    assert_eq!(1.5, gaps[1].length);
}
