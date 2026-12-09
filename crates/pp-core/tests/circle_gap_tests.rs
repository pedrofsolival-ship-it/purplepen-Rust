//! Port of `PurplePen-LEVE/src/PurplePen_Tests/PurplePen/CircleGapTests.cs` (MSTest). The file has 14 `[TestMethod]`s;
//! 3 of them (`MoveGapsToNewPath`, and the second `GapStartStopPoints` and `MoveStartStopPoint` of the same class)
//! are inside `#if false` and are not ported. The other 11 are ported one to one.
//!
//! Ignored: none.
//!
//! `DecodeCircleGaps` sets the C# culture to `fr` around its parsing. The Rust parser is always invariant and has
//! no culture state, so the same assertions run without any culture change: the test checks the same values.
//!
//! The C# `Assert.AreEqual(expected, actual, delta)` for floats is `assert_near`, which keeps the C# delta.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use common::assert_any_order;
use pp_core::circle_gap::CircleGap;
use pp_core::geometry::PointF;

// C#: CircleGapTests.SimplifyGaps
#[test]
fn simplify_gaps() {
    let gaps = [
        CircleGap::new(125.0, 134.0),
        CircleGap::new(290.0, 270.0),
        CircleGap::new(125.0, 140.0),
        CircleGap::new(-40.0, -20.0),
        CircleGap::new(180.0, 180.0),
        CircleGap::new(-30.0, 45.0),
        CircleGap::new(50.0, 100.0),
        CircleGap::new(-140.0, -120.0),
        CircleGap::new(55.0, 65.0),
        CircleGap::new(75.0, 102.0),
        CircleGap::new(129.0, 130.0),
    ];
    let expected = [
        CircleGap::new(-40.0, 45.0),
        CircleGap::new(50.0, 102.0),
        CircleGap::new(125.0, 140.0),
        CircleGap::new(220.0, 240.0),
    ];

    let result = CircleGap::simplify_gaps(Some(&gaps)).unwrap();
    assert_eq!(expected.len(), result.len());
    for (e, r) in expected.iter().zip(&result) {
        assert!(e == r);
    }
}

// C#: CircleGapTests.GapStartStopPoints
#[test]
fn gap_start_stop_points() {
    let gaps = [CircleGap::new(-45.0, 30.0), CircleGap::new(60.0, 270.0), CircleGap::new(290.0, 300.0)];

    let sqrt2 = 2f64.sqrt();
    let sqrt3 = 3f64.sqrt();
    let two_pi = 2.0 * std::f64::consts::PI;
    // 2 * Math.PI * degrees / 360, evaluated in the same order as the C# expressions.
    let radians = |degrees: f64| two_pi * degrees / 360.0;

    let result = CircleGap::gap_start_stop_points(PointF::new(7.0, 13.0), 10.0, Some(&gaps)).unwrap();
    let expected = [
        PointF::new((10.0 * sqrt2 / 2.0 + 7.0) as f32, (10.0 * -sqrt2 / 2.0 + 13.0) as f32),
        PointF::new((10.0 * sqrt3 / 2.0 + 7.0) as f32, 18.0),
        PointF::new(12.0, (10.0 * sqrt3 / 2.0 + 13.0) as f32),
        PointF::new(7.0, 3.0),
        PointF::new((10.0 * radians(290.0).cos() + 7.0) as f32, (10.0 * radians(290.0).sin() + 13.0) as f32),
        PointF::new((10.0 * radians(300.0).cos() + 7.0) as f32, (10.0 * radians(300.0).sin() + 13.0) as f32),
    ];
    assert_any_order(result, expected.to_vec());

    let result = CircleGap::gap_start_stop_points(PointF::new(7.0, 13.0), 10.0, None);
    assert!(result.is_none());

    let result = CircleGap::gap_start_stop_points(PointF::new(7.0, 13.0), 10.0, Some(&[]));
    assert!(result.is_none());
}

// C#: CircleGapTests.ArcStartSweeps
#[test]
fn arc_start_sweeps() {
    let gaps = [CircleGap::new(-45.0, 30.0), CircleGap::new(55.0, 270.0), CircleGap::new(290.0, 300.0)];
    let result = CircleGap::arc_start_sweeps(Some(&gaps));
    let expected = [-30.0_f32, -25.0, -270.0, -20.0, -300.0, -15.0];

    assert_eq!(expected.len(), result.len());

    for (e, r) in expected.iter().zip(&result) {
        assert_eq!(*e, *r);
    }

    let result = CircleGap::arc_start_sweeps(None);
    assert_eq!(0.0, result[0]);
    assert_eq!(360.0, result[1]);
}

// C#: CircleGapTests.ComputeCircleGaps
#[test]
fn compute_circle_gaps() {
    let result = CircleGap::compute_circle_gaps(0xFFFF_FFFF);
    assert!(result.is_none());

    let result = CircleGap::compute_circle_gaps(0).unwrap();
    assert_eq!(1, result.len());
    assert_eq!(CircleGap::new(-360.0, 0.0), result[0]);

    let result = CircleGap::compute_circle_gaps(0x03FF_0060).unwrap();
    assert_eq!(2, result.len());
    assert_eq!(CircleGap::new(-67.5, 56.25), result[0]);
    assert_eq!(CircleGap::new(78.75, 180.0), result[1]);

    let result = CircleGap::compute_circle_gaps(0xF3F1_006F).unwrap();
    assert_eq!(4, result.len());
    assert_eq!(CircleGap::new(45.0, 56.25), result[0]);
    assert_eq!(CircleGap::new(78.75, 180.0), result[1]);
    assert_eq!(CircleGap::new(191.25, 225.0), result[2]);
    assert_eq!(CircleGap::new(292.5, 315.0), result[3]);
}

// C#: CircleGapTests.DecodeCircleGaps
#[test]
fn decode_circle_gaps() {
    let result = CircleGap::decode_gaps(None);
    assert!(result.is_none());
    let result = CircleGap::decode_gaps(Some(""));
    assert!(result.is_none());

    // The C# test switches the culture to "fr" here (decimal comma). The Rust decoding is always invariant.
    let result = CircleGap::decode_gaps(Some("45.4:90")).unwrap();
    assert_eq!(1, result.len());
    assert_eq!(45.4, result[0].start_angle);
    assert_eq!(90.0, result[0].stop_angle);

    let result = CircleGap::decode_gaps(Some("-4.3:7.1,98:123.412,180:270")).unwrap();
    assert_eq!(3, result.len());
    assert_eq!(-4.3, result[0].start_angle);
    assert_eq!(7.1, result[0].stop_angle);
    assert_eq!(98.0, result[1].start_angle);
    assert_eq!(123.412, result[1].stop_angle);
    assert_eq!(180.0, result[2].start_angle);
    assert_eq!(270.0, result[2].stop_angle);
}

// C#: CircleGapTests.EncodeCircleGaps
#[test]
fn encode_circle_gaps() {
    assert_eq!("", CircleGap::encode_gaps(None));
    assert_eq!("", CircleGap::encode_gaps(Some(&[])));

    assert_eq!("-4.5:8.7", CircleGap::encode_gaps(Some(&[CircleGap::new(-4.5, 8.7)])));
    assert_eq!(
        "-4.5:8.7,34.1:220",
        CircleGap::encode_gaps(Some(&[CircleGap::new(-4.5, 8.7), CircleGap::new(34.1, 220.0)]))
    );
    assert_eq!(
        "-4.5:8.7,34.1:220,270:271.0001",
        CircleGap::encode_gaps(Some(&[
            CircleGap::new(-4.5, 8.7),
            CircleGap::new(34.1, 220.0),
            CircleGap::new(270.0, 271.0001),
        ]))
    );
}

// C#: CircleGapTests.AddGap1
#[test]
fn add_gap1() {
    let gaps = CircleGap::add_gap(None, 20.0, 50.0).unwrap();
    assert_eq!(1, gaps.len());
    assert_eq!(20.0, gaps[0].start_angle);
    assert_eq!(50.0, gaps[0].stop_angle);
}

// C#: CircleGapTests.AddGap2
#[test]
fn add_gap2() {
    // Add a gap to an existing array.
    let old_gaps = [CircleGap::new(6.0, 8.0), CircleGap::new(45.0, 90.0)];

    let gaps = CircleGap::add_gap(Some(&old_gaps), -30.0, 7.0).unwrap();
    assert_eq!(2, gaps.len());
    assert_eq!(-30.0, gaps[0].start_angle);
    assert_eq!(8.0, gaps[0].stop_angle);
    assert_eq!(45.0, gaps[1].start_angle);
    assert_eq!(90.0, gaps[1].stop_angle);
}

// C#: CircleGapTests.RemoveGap
#[test]
fn remove_gap() {
    let gaps = CircleGap::remove_gap(None, 40.0);
    assert!(gaps.is_none());

    let old_gaps = [CircleGap::new(6.0, 8.0), CircleGap::new(45.0, 90.0)];
    let gaps = CircleGap::remove_gap(Some(&old_gaps), 7.0).unwrap();
    assert_eq!(1, gaps.len());
    assert_eq!(45.0, gaps[0].start_angle);
    assert_eq!(90.0, gaps[0].stop_angle);

    let old_gaps = [CircleGap::new(-10.0, 10.0)];
    let gaps = CircleGap::remove_gap(Some(&old_gaps), 355.0);
    assert!(gaps.is_none());
}

// C#: CircleGapTests.MoveStartStopPoint
#[test]
fn move_start_stop_point() {
    let old_gaps = [CircleGap::new(-45.0, 90.0)];
    let old_pts = CircleGap::gap_start_stop_points(PointF::new(5.0, 7.0), 10.0, Some(&old_gaps)).unwrap();

    let new_gaps =
        CircleGap::move_start_stop_point(PointF::new(5.0, 7.0), 10.0, &old_gaps, old_pts[0], PointF::new(35.0, 37.0));
    assert_eq!(1, new_gaps.len());
    assert_eq!(45.0, new_gaps[0].start_angle);
    assert_eq!(90.0, new_gaps[0].stop_angle);
}

// C#: CircleGapTests.OrderGapAngles
#[test]
fn order_gap_angles() {
    let mut a1 = -15.0_f32;
    let mut a2 = -30.0_f32;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(330.0, a1);
    assert_eq!(345.0, a2);
    assert!(result);

    a1 = -30.0;
    a2 = -15.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(330.0, a1);
    assert_eq!(345.0, a2);
    assert!(!result);

    a1 = 270.0;
    a2 = 95.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(95.0, a1);
    assert_eq!(270.0, a2);
    assert!(result);

    a1 = 275.0;
    a2 = -90.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(270.0, a1);
    assert_eq!(275.0, a2);
    assert!(result);

    a1 = 265.0;
    a2 = -90.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(265.0, a1);
    assert_eq!(270.0, a2);
    assert!(!result);

    a1 = -300.0;
    a2 = 300.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(-60.0, a1);
    assert_eq!(60.0, a2);
    assert!(result);

    a1 = 95.0;
    a2 = 270.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(95.0, a1);
    assert_eq!(270.0, a2);
    assert!(!result);

    a1 = -90.0;
    a2 = 275.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(270.0, a1);
    assert_eq!(275.0, a2);
    assert!(!result);

    a1 = 300.0;
    a2 = -300.0;
    let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
    assert_eq!(-60.0, a1);
    assert_eq!(60.0, a2);
    assert!(!result);
}
