//! A gap in a circle: start and stop angle in degrees (`CircleGap.cs`).
//!
//! Angles are counter-clockwise from the X-axis in a cartesian coordinate system (positive Y is up). Arrays that
//! may be `null` in C# are `Option<&[CircleGap]>` (parameters) and `Option<Vec<CircleGap>>` (results).

use crate::geometry::{self, PointF};
use crate::util;
use pp_dotnet::{round_trip, xml_convert};

/// A gap in a circle. Angle of start and stop, in degrees (`CircleGap`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CircleGap {
    /// Start angle of the gap, in degrees (`startAngle`).
    pub start_angle: f32,
    /// Stop angle of the gap, in degrees (`stopAngle`).
    pub stop_angle: f32,
}

/// Sorts the gaps by start angle with a stable insertion sort that uses the same three-way comparison as the C#
/// delegate (incomparable values count as equal, so the sort never panics).
fn sort_by_start(gaps: &mut [CircleGap]) {
    for i in 1..gaps.len() {
        let mut j = i;
        while j > 0 && gaps[j - 1].start_angle > gaps[j].start_angle {
            gaps.swap(j - 1, j);
            j -= 1;
        }
    }
}

impl CircleGap {
    /// Creates a gap (`new CircleGap(startAngle, stopAngle)`).
    pub fn new(start_angle: f32, stop_angle: f32) -> CircleGap {
        CircleGap { start_angle, stop_angle }
    }

    /// Orders two angles in start/finish, with finish in range 0..360 and start in the range -180-360 and before
    /// finish (`OrderGapAngles`). It is assumed that the gap is <= 180 degrees. Returns true if the two angles were
    /// swapped in order.
    pub fn order_gap_angles(angle1: &mut f32, angle2: &mut f32) -> bool {
        let mut swapped = false;

        // Put angles into range -180 to 180.
        *angle1 = geometry::ieee_remainder(f64::from(*angle1), 360.0) as f32;
        *angle2 = geometry::ieee_remainder(f64::from(*angle2), 360.0) as f32;
        if (*angle2 - *angle1).abs() > 180.0 {
            if *angle1 < *angle2 {
                *angle1 += 360.0;
            } else {
                *angle2 += 360.0;
            }
        }

        if *angle1 > *angle2 {
            swapped = true;
            std::mem::swap(angle1, angle2);
        }

        if *angle2 < 0.0 {
            *angle1 += 360.0;
            *angle2 += 360.0;
        }

        swapped
    }

    /// Encodes a gap array as text (`EncodeGaps`). The format is `start:stop,start:stop,...` with the invariant
    /// culture "R" format.
    pub fn encode_gaps(gaps: Option<&[CircleGap]>) -> String {
        let Some(gaps) = gaps else {
            return String::new();
        };
        let parts: Vec<String> = gaps
            .iter()
            .map(|gap| {
                format!("{}:{}", round_trip::format_f32(gap.start_angle), round_trip::format_f32(gap.stop_angle))
            })
            .collect();
        parts.join(",")
    }

    /// Decodes a gap array from text (`DecodeGaps`). Must be the exact kind produced by [`CircleGap::encode_gaps`];
    /// malformed items are skipped. Returns `None` for null or empty text.
    pub fn decode_gaps(text: Option<&str>) -> Option<Vec<CircleGap>> {
        let text = text?;
        if text.is_empty() {
            return None;
        }

        let mut gap_list = Vec::new();
        for gap_text in text.split(',') {
            let split_gap_text: Vec<&str> = gap_text.split(':').collect();
            if split_gap_text.len() == 2
                && let (Ok(start), Ok(stop)) = (
                    xml_convert::float_parse_invariant(split_gap_text[0]),
                    xml_convert::float_parse_invariant(split_gap_text[1]),
                )
            {
                gap_list.push(CircleGap::new(start, stop));
            }
        }

        Some(gap_list)
    }

    /// Gets the start/stop points of the gaps, `None` for no gaps (`GapStartStopPoints`). Primarily useful for
    /// finding where the handles should be.
    pub fn gap_start_stop_points(center: PointF, radius: f32, gaps: Option<&[CircleGap]>) -> Option<Vec<PointF>> {
        let gaps = gaps?;
        if gaps.is_empty() {
            return None;
        }
        let mut pts = Vec::with_capacity(gaps.len() * 2);
        for gap in gaps {
            pts.push(geometry::move_distance(center, radius, gap.start_angle));
            pts.push(geometry::move_distance(center, radius, gap.stop_angle));
        }
        Some(pts)
    }

    /// Returns the start and stop angles of the gaps, as used by MapModel (`StartsAndStops`).
    pub fn starts_and_stops(gaps: Option<&[CircleGap]>) -> Option<Vec<f32>> {
        let gaps = gaps?;
        if gaps.is_empty() {
            return None;
        }
        let mut arcs = Vec::with_capacity(gaps.len() * 2);
        for gap in gaps {
            arcs.push(gap.start_angle);
            arcs.push(gap.stop_angle);
        }
        Some(arcs)
    }

    /// Gets a series of arc start angle/sweep angle pairs to draw a circle with the gaps (`ArcStartSweeps`). Gaps
    /// must be in simplified form.
    pub fn arc_start_sweeps(gaps: Option<&[CircleGap]>) -> Vec<f32> {
        let gaps = match gaps {
            Some(gaps) if !gaps.is_empty() => gaps,
            _ => return vec![0.0, 360.0],
        };

        let mut arcs = vec![0.0f32; gaps.len() * 2];
        for i in 0..gaps.len() {
            let start_arc = gaps[i].stop_angle;
            let end_arc = if i == gaps.len() - 1 { gaps[0].start_angle } else { gaps[i + 1].start_angle };
            arcs[i * 2] = -start_arc;
            arcs[i * 2 + 1] = -((end_arc - start_arc + 360.0) % 360.0);
        }
        arcs
    }

    /// Moves a gap start/stop point to a new location and returns the new gap array (`MoveStartStopPoint`). The
    /// gap array is NOT simplified.
    pub fn move_start_stop_point(
        center: PointF,
        radius: f32,
        gaps: &[CircleGap],
        old_pt: PointF,
        new_pt: PointF,
    ) -> Vec<CircleGap> {
        let mut new_gaps = gaps.to_vec();

        if new_pt != center {
            for i in 0..new_gaps.len() {
                let start_pt = geometry::move_distance(center, radius, gaps[i].start_angle);
                let stop_pt = geometry::move_distance(center, radius, gaps[i].stop_angle);
                let (mut new_start, mut new_stop);

                if geometry::distance(start_pt, old_pt) < 0.01 {
                    // Moving start point of the gap.
                    new_start = geometry::angle(center, new_pt);
                    new_stop = gaps[i].stop_angle;
                } else if geometry::distance(stop_pt, old_pt) < 0.01 {
                    // Moving end point of the gap.
                    new_start = gaps[i].start_angle;
                    new_stop = geometry::angle(center, new_pt);
                } else {
                    continue;
                }

                if CircleGap::order_gap_angles(&mut new_start, &mut new_stop) {
                    std::mem::swap(&mut new_start, &mut new_stop);
                }
                new_gaps[i] = CircleGap::new(new_start, new_stop);
                break;
            }
        }

        new_gaps
    }

    /// Adds a new gap defined by angles to an array of gaps (`AddGap(original, startAngle, stopAngle)`). The
    /// resulting array is simplified. The original array may be `None`.
    pub fn add_gap(original: Option<&[CircleGap]>, start_angle: f32, stop_angle: f32) -> Option<Vec<CircleGap>> {
        let mut new_gaps: Vec<CircleGap> = original.map(<[CircleGap]>::to_vec).unwrap_or_default();
        new_gaps.push(CircleGap::new(start_angle, stop_angle));
        CircleGap::simplify_gaps(Some(&new_gaps))
    }

    /// Adds a gap defined by two points (`AddGap(center, original, pt1, pt2)`). The gap is assumed to be
    /// <= 180 degrees. When a point equals the center the original array is returned unchanged.
    pub fn add_gap_points(
        center: PointF,
        original: Option<&[CircleGap]>,
        pt1: PointF,
        pt2: PointF,
    ) -> Option<Vec<CircleGap>> {
        if center == pt1 || center == pt2 {
            return original.map(<[CircleGap]>::to_vec);
        }

        let mut angle1 = geometry::angle(center, pt1);
        let mut angle2 = geometry::angle(center, pt2);
        CircleGap::order_gap_angles(&mut angle1, &mut angle2);
        CircleGap::add_gap(original, angle1, angle2)
    }

    /// Removes a gap (if any) from an array of gaps (`RemoveGap`). The C# `ArgumentNullException` raised when the
    /// original array is empty is reported here as `None`.
    pub fn remove_gap(original: Option<&[CircleGap]>, angle: f32) -> Option<Vec<CircleGap>> {
        let mut angle = angle % 360.0;
        if angle < 0.0 {
            angle += 360.0;
        }

        let original = original?;

        let mut newgaps = CircleGap::simplify_gaps(Some(original))?;
        // The index is advanced after a removal too, exactly as in the C# `for` loop.
        let mut i = 0;
        while i < newgaps.len() {
            if (newgaps[i].start_angle <= angle && newgaps[i].stop_angle >= angle)
                || (newgaps[i].start_angle <= angle - 360.0 && newgaps[i].stop_angle >= angle - 360.0)
            {
                newgaps.remove(i);
            }
            i += 1;
        }

        if newgaps.is_empty() { None } else { Some(newgaps) }
    }

    /// Simplifies a gap array (`SimplifyGaps`). Sorts in order, combines overlapping gaps, and removes gaps
    /// before and beyond the end of the length. Returns `None` when no gap remains.
    pub fn simplify_gaps(gaps: Option<&[CircleGap]>) -> Option<Vec<CircleGap>> {
        let gaps = gaps?;
        if gaps.is_empty() {
            return None;
        }

        let mut new_gaps: Vec<CircleGap> = Vec::new();

        // Remove gaps that have start before end. Simplify to end angle between 0 and 360, start angle between
        // -360 and end angle.
        for gap in gaps {
            if gap.stop_angle <= gap.start_angle {
                continue;
            }

            let mut stop = gap.stop_angle % 360.0;
            if stop < 0.0 {
                stop += 360.0;
            }
            let mut start = gap.start_angle % 360.0;
            if start < 0.0 {
                start += 360.0;
            }
            if start > stop {
                start -= 360.0;
            }

            new_gaps.push(CircleGap::new(start, stop));
        }

        // Sort gaps by their start angle.
        sort_by_start(&mut new_gaps);

        // Combine gaps that overlap.
        let mut i = 0;
        while i + 1 < new_gaps.len() {
            if new_gaps[i].stop_angle >= new_gaps[i + 1].start_angle {
                if new_gaps[i].stop_angle < new_gaps[i + 1].stop_angle {
                    new_gaps[i] = CircleGap::new(new_gaps[i].start_angle, new_gaps[i + 1].stop_angle);
                }
                new_gaps.remove(i + 1);
            } else {
                i += 1;
            }
        }

        // Last and first can overlap.
        while new_gaps.len() >= 2 && new_gaps[0].start_angle < new_gaps[new_gaps.len() - 1].stop_angle - 360.0 {
            let last = new_gaps.len() - 1;
            new_gaps[0] = CircleGap::new(new_gaps[last].start_angle - 360.0, new_gaps[0].stop_angle);
            new_gaps.remove(last);
        }

        if new_gaps.is_empty() { None } else { Some(new_gaps) }
    }

    /// Computes the gaps from an old-style 32 bit field (`ComputeCircleGaps`). `0xFFFFFFFF` means no gaps and `0`
    /// means all gap.
    pub fn compute_circle_gaps(gaps: u32) -> Option<Vec<CircleGap>> {
        if gaps == 0xFFFF_FFFF {
            return None; // no gaps
        }
        if gaps == 0 {
            return Some(vec![CircleGap::new(-360.0, 0.0)]); // all gap
        }

        let mut first_gap: i32 = 0;

        // Find the first gap start (a 1 to 0 transition).
        for i in 0..32 {
            if !util::get_bit(gaps, i) && util::get_bit(gaps, i - 1) {
                first_gap = i;
                break;
            }
        }

        let mut gap_list = Vec::new();
        // Now create gaps.
        let mut last_gap_start = first_gap;
        for i in first_gap..first_gap + 32 {
            if util::get_bit(gaps, i) && !util::get_bit(gaps, i - 1) {
                // Found end of gap.
                let end_gap = i;
                gap_list.push(CircleGap::new(
                    (f64::from(last_gap_start) * 360.0 / 32.0) as f32,
                    (f64::from(end_gap) * 360.0 / 32.0) as f32,
                ));
            } else if !util::get_bit(gaps, i) && util::get_bit(gaps, i - 1) {
                last_gap_start = i;
            }
        }

        CircleGap::simplify_gaps(Some(&gap_list))
    }

    /// Puts the gaps into an old-style bit field approximating these gaps (`ComputeApproximateOldStyleGaps`).
    pub fn compute_approximate_old_style_gaps(gaps: Option<&[CircleGap]>) -> u32 {
        let gaps = match gaps {
            Some(gaps) if !gaps.is_empty() => gaps,
            _ => return 0xFFFF_FFFF, // no gaps
        };

        let mut bits: u32 = 0xFFFF_FFFF; // Start with all circle on.
        for gap in gaps {
            // Go through each bit and determine if on or off. A bit inefficient, but simple to get right.
            for bit_num in 0..32i32 {
                let angle = (bit_num as f32 + 0.5) * 360.0 / 32.0; // center point of gap represented by this bit
                if (angle >= gap.start_angle && angle <= gap.stop_angle)
                    || ((angle - 360.0) >= gap.start_angle && (angle - 360.0) <= gap.stop_angle)
                {
                    // Clear bit.
                    bits = util::set_bit(bits, bit_num, false);
                }
            }
        }

        bits
    }

    /// Rotates circle gaps by adding the rotation amount to all gaps (`RotateGaps`).
    pub fn rotate_gaps(original: Option<&[CircleGap]>, rotation: f32) -> Option<Vec<CircleGap>> {
        let original = original?;
        let new_gaps: Vec<CircleGap> =
            original.iter().map(|gap| CircleGap::new(gap.start_angle + rotation, gap.stop_angle + rotation)).collect();
        CircleGap::simplify_gaps(Some(&new_gaps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(a: f32, b: f32) -> CircleGap {
        CircleGap::new(a, b)
    }

    #[test]
    fn simplify_gaps() {
        let gaps = [
            g(125.0, 134.0),
            g(290.0, 270.0),
            g(125.0, 140.0),
            g(-40.0, -20.0),
            g(180.0, 180.0),
            g(-30.0, 45.0),
            g(50.0, 100.0),
            g(-140.0, -120.0),
            g(55.0, 65.0),
            g(75.0, 102.0),
            g(129.0, 130.0),
        ];
        let expected = vec![g(-40.0, 45.0), g(50.0, 102.0), g(125.0, 140.0), g(220.0, 240.0)];
        assert_eq!(CircleGap::simplify_gaps(Some(&gaps)).unwrap(), expected);
    }

    #[test]
    fn gap_start_stop_points() {
        let gaps = [g(-45.0, 30.0), g(60.0, 270.0), g(290.0, 300.0)];
        let result = CircleGap::gap_start_stop_points(PointF::new(7.0, 13.0), 10.0, Some(&gaps)).unwrap();
        let s2 = 2.0f64.sqrt();
        let s3 = 3.0f64.sqrt();
        let c = |a: f64| (10.0 * (2.0 * std::f64::consts::PI * a / 360.0).cos() + 7.0) as f32;
        let s = |a: f64| (10.0 * (2.0 * std::f64::consts::PI * a / 360.0).sin() + 13.0) as f32;
        let expected = [
            PointF::new((10.0 * s2 / 2.0 + 7.0) as f32, (10.0 * -s2 / 2.0 + 13.0) as f32),
            PointF::new((10.0 * s3 / 2.0 + 7.0) as f32, 18.0),
            PointF::new(12.0, (10.0 * s3 / 2.0 + 13.0) as f32),
            PointF::new(7.0, 3.0),
            PointF::new(c(290.0), s(290.0)),
            PointF::new(c(300.0), s(300.0)),
        ];
        assert_eq!(result.len(), expected.len());
        for e in &expected {
            assert!(result.contains(e), "missing {e:?}");
        }
        assert!(CircleGap::gap_start_stop_points(PointF::new(7.0, 13.0), 10.0, None).is_none());
        assert!(CircleGap::gap_start_stop_points(PointF::new(7.0, 13.0), 10.0, Some(&[])).is_none());
    }

    #[test]
    fn arc_start_sweeps() {
        let gaps = [g(-45.0, 30.0), g(55.0, 270.0), g(290.0, 300.0)];
        assert_eq!(CircleGap::arc_start_sweeps(Some(&gaps)), vec![-30.0, -25.0, -270.0, -20.0, -300.0, -15.0]);
        assert_eq!(CircleGap::arc_start_sweeps(None), vec![0.0, 360.0]);
    }

    #[test]
    fn compute_circle_gaps() {
        assert!(CircleGap::compute_circle_gaps(0xFFFF_FFFF).is_none());
        assert_eq!(CircleGap::compute_circle_gaps(0).unwrap(), vec![g(-360.0, 0.0)]);
        assert_eq!(CircleGap::compute_circle_gaps(0x03FF_0060).unwrap(), vec![g(-67.5, 56.25), g(78.75, 180.0)]);
        assert_eq!(
            CircleGap::compute_circle_gaps(0xF3F1_006F).unwrap(),
            vec![g(45.0, 56.25), g(78.75, 180.0), g(191.25, 225.0), g(292.5, 315.0)]
        );
    }

    #[test]
    fn decode_circle_gaps() {
        assert!(CircleGap::decode_gaps(None).is_none());
        assert!(CircleGap::decode_gaps(Some("")).is_none());
        assert_eq!(CircleGap::decode_gaps(Some("45.4:90")).unwrap(), vec![g(45.4, 90.0)]);
        assert_eq!(
            CircleGap::decode_gaps(Some("-4.3:7.1,98:123.412,180:270")).unwrap(),
            vec![g(-4.3, 7.1), g(98.0, 123.412), g(180.0, 270.0)]
        );
        // Malformed items are skipped.
        assert_eq!(CircleGap::decode_gaps(Some("1:2,x:3,4")).unwrap(), vec![g(1.0, 2.0)]);
    }

    #[test]
    fn encode_circle_gaps() {
        assert_eq!(CircleGap::encode_gaps(None), "");
        assert_eq!(CircleGap::encode_gaps(Some(&[])), "");
        assert_eq!(CircleGap::encode_gaps(Some(&[g(-4.5, 8.7)])), "-4.5:8.7");
        assert_eq!(CircleGap::encode_gaps(Some(&[g(-4.5, 8.7), g(34.1, 220.0)])), "-4.5:8.7,34.1:220");
        assert_eq!(
            CircleGap::encode_gaps(Some(&[g(-4.5, 8.7), g(34.1, 220.0), g(270.0, 271.0001)])),
            "-4.5:8.7,34.1:220,270:271.0001"
        );
    }

    #[test]
    fn add_gap1() {
        assert_eq!(CircleGap::add_gap(None, 20.0, 50.0).unwrap(), vec![g(20.0, 50.0)]);
    }

    #[test]
    fn add_gap2() {
        let old_gaps = [g(6.0, 8.0), g(45.0, 90.0)];
        assert_eq!(CircleGap::add_gap(Some(&old_gaps), -30.0, 7.0).unwrap(), vec![g(-30.0, 8.0), g(45.0, 90.0)]);
    }

    #[test]
    fn remove_gap() {
        assert!(CircleGap::remove_gap(None, 40.0).is_none());
        let old_gaps = [g(6.0, 8.0), g(45.0, 90.0)];
        assert_eq!(CircleGap::remove_gap(Some(&old_gaps), 7.0).unwrap(), vec![g(45.0, 90.0)]);
        assert!(CircleGap::remove_gap(Some(&[g(-10.0, 10.0)]), 355.0).is_none());
    }

    #[test]
    fn move_start_stop_point() {
        let old_gaps = [g(-45.0, 90.0)];
        let center = PointF::new(5.0, 7.0);
        let old_pts = CircleGap::gap_start_stop_points(center, 10.0, Some(&old_gaps)).unwrap();
        let new_gaps = CircleGap::move_start_stop_point(center, 10.0, &old_gaps, old_pts[0], PointF::new(35.0, 37.0));
        assert_eq!(new_gaps, vec![g(45.0, 90.0)]);
    }

    #[test]
    fn order_gap_angles() {
        let cases: [(f32, f32, f32, f32, bool); 9] = [
            (-15.0, -30.0, 330.0, 345.0, true),
            (-30.0, -15.0, 330.0, 345.0, false),
            (270.0, 95.0, 95.0, 270.0, true),
            (275.0, -90.0, 270.0, 275.0, true),
            (265.0, -90.0, 265.0, 270.0, false),
            (-300.0, 300.0, -60.0, 60.0, true),
            (95.0, 270.0, 95.0, 270.0, false),
            (-90.0, 275.0, 270.0, 275.0, false),
            (300.0, -300.0, -60.0, 60.0, false),
        ];
        for (in1, in2, out1, out2, swapped) in cases {
            let (mut a1, mut a2) = (in1, in2);
            let result = CircleGap::order_gap_angles(&mut a1, &mut a2);
            assert_eq!((a1, a2, result), (out1, out2, swapped), "inputs {in1} {in2}");
        }
    }

    #[test]
    fn add_gap_points_and_rotate() {
        let center = PointF::new(0.0, 0.0);
        let gaps = CircleGap::add_gap_points(center, None, PointF::new(1.0, 0.0), PointF::new(0.0, 1.0)).unwrap();
        assert_eq!(gaps, vec![g(0.0, 90.0)]);
        assert!(CircleGap::add_gap_points(center, None, center, PointF::new(0.0, 1.0)).is_none());
        assert_eq!(CircleGap::rotate_gaps(Some(&gaps), 10.0).unwrap(), vec![g(10.0, 100.0)]);
        assert_eq!(CircleGap::starts_and_stops(Some(&gaps)).unwrap(), vec![0.0, 90.0]);
        assert_eq!(CircleGap::compute_approximate_old_style_gaps(None), 0xFFFF_FFFF);
    }
}
