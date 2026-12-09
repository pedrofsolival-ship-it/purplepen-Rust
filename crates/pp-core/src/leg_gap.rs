//! A gap in a leg: location along the leg from its start and length of the gap (`LegGap.cs`).
//!
//! Arrays that may be `null` in C# are `Option<&[LegGap]>` (parameters) and `Option<Vec<LegGap>>` (results).

use crate::geometry::{self, PointF};
use crate::sym_path::SymPath;

/// A gap in a leg. Location along leg from start, and length of the gap (`LegGap`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LegGap {
    /// Distance along the leg to the start of the gap (`distanceFromStart`).
    pub distance_from_start: f32,
    /// Length of the gap (`length`).
    pub length: f32,
}

/// Sorts the gaps by start distance with a stable insertion sort that uses the same three-way comparison as the
/// C# delegate (incomparable values count as equal, so the sort never panics).
fn sort_by_start(gaps: &mut [LegGap]) {
    for i in 1..gaps.len() {
        let mut j = i;
        while j > 0 && gaps[j - 1].distance_from_start > gaps[j].distance_from_start {
            gaps.swap(j - 1, j);
            j -= 1;
        }
    }
}

impl LegGap {
    /// Creates a gap (`new LegGap(distanceFromStart, length)`).
    pub fn new(distance_from_start: f32, length: f32) -> LegGap {
        LegGap { distance_from_start, length }
    }

    /// Gets the start/stop points of the gaps, `None` for no gaps (`GapStartStopPoints`). Primarily useful for
    /// finding where the handles should be.
    pub fn gap_start_stop_points(path: &SymPath, gaps: Option<&[LegGap]>) -> Option<Vec<PointF>> {
        let gaps = gaps?;
        if gaps.is_empty() {
            return None;
        }
        let mut pts = Vec::with_capacity(gaps.len() * 2);
        for gap in gaps {
            pts.push(path.point_at_length(gap.distance_from_start));
            pts.push(path.point_at_length(gap.distance_from_start + gap.length));
        }
        Some(pts)
    }

    /// Moves a gap start/stop point to a new location and returns the new gap array (`MoveStartStopPoint`). The
    /// gap array is NOT simplified.
    pub fn move_start_stop_point(path: &SymPath, gaps: &[LegGap], old_pt: PointF, new_pt: PointF) -> Vec<LegGap> {
        let mut new_gaps = gaps.to_vec();
        let new_length_along_path = path.length_to_point(new_pt);

        for i in 0..new_gaps.len() {
            let start_pt = path.point_at_length(gaps[i].distance_from_start);
            let end_pt = path.point_at_length(gaps[i].distance_from_start + gaps[i].length);

            if geometry::distance(start_pt, old_pt) < 0.01 {
                // Moving start point of the gap.
                new_gaps[i].length -= new_length_along_path - new_gaps[i].distance_from_start;
                new_gaps[i].distance_from_start = new_length_along_path;
            } else if geometry::distance(end_pt, old_pt) < 0.01 {
                // Moving end point of the gap.
                new_gaps[i].length = new_length_along_path - gaps[i].distance_from_start;
            }
        }

        new_gaps
    }

    /// Adds a new gap to an array of gaps (`AddGap`). The resulting array is simplified. The original array may be
    /// `None`.
    pub fn add_gap(path: &SymPath, original: Option<&[LegGap]>, pt1: PointF, pt2: PointF) -> Option<Vec<LegGap>> {
        // Map points to the closest points on the line.
        let (_, pt1) = path.distance_from_point(pt1);
        let (_, pt2) = path.distance_from_point(pt2);

        // Map to distances along the line.
        let dist1 = path.length_to_point(pt1);
        let dist2 = path.length_to_point(pt2);

        // Create the new gap.
        let new_gap = if dist1 < dist2 { LegGap::new(dist1, dist2 - dist1) } else { LegGap::new(dist2, dist1 - dist2) };

        // Add to the old gaps.
        let mut new_gaps: Vec<LegGap> = original.map(<[LegGap]>::to_vec).unwrap_or_default();
        new_gaps.push(new_gap);

        // Simplify.
        LegGap::simplify_gaps(Some(&new_gaps), path.length())
    }

    /// Simplifies a gap array (`SimplifyGaps`). Sorts in order, combines overlapping gaps, and removes gaps before
    /// and beyond the end of the length. Returns `None` when no gap remains.
    pub fn simplify_gaps(gaps: Option<&[LegGap]>, path_length: f32) -> Option<Vec<LegGap>> {
        let gaps = gaps?;
        if gaps.is_empty() {
            return None;
        }

        let mut new_gaps: Vec<LegGap> = gaps.to_vec();

        // Truncate to the length of the path. Doesn't remove gaps, but may set their length to negative, which
        // will cause them to be removed later.
        for gap in new_gaps.iter_mut() {
            if gap.distance_from_start + gap.length > path_length {
                *gap = LegGap::new(gap.distance_from_start, path_length - gap.distance_from_start);
            }

            if gap.distance_from_start < 0.0 {
                *gap = LegGap::new(0.0, gap.length + gap.distance_from_start);
            }
        }

        // Remove any gaps with 0 or negative length.
        let mut i = 0;
        while i < new_gaps.len() {
            if new_gaps[i].length <= 0.0 {
                new_gaps.remove(i);
            } else {
                i += 1;
            }
        }

        // Sort gaps by their start point.
        sort_by_start(&mut new_gaps);

        // Combine gaps that overlap.
        let mut i = 0;
        while i + 1 < new_gaps.len() {
            if new_gaps[i].distance_from_start + new_gaps[i].length >= new_gaps[i + 1].distance_from_start {
                if new_gaps[i].distance_from_start + new_gaps[i].length
                    < new_gaps[i + 1].distance_from_start + new_gaps[i + 1].length
                {
                    new_gaps[i] = LegGap::new(
                        new_gaps[i].distance_from_start,
                        new_gaps[i + 1].length
                            + (new_gaps[i + 1].distance_from_start - new_gaps[i].distance_from_start),
                    );
                }
                new_gaps.remove(i + 1);
            } else {
                i += 1;
            }
        }

        if new_gaps.is_empty() { None } else { Some(new_gaps) }
    }

    /// Splits a path into multiple paths based on an array of gaps (`SplitPathWithGaps`). The gaps might extend
    /// beyond the end or the beginning of the path. The gaps array need not be in simplified form.
    pub fn split_path_with_gaps(path_initial: &SymPath, gaps: Option<&[LegGap]>) -> Vec<SymPath> {
        // Get the length of the path.
        let path_length = path_initial.length();

        // Simplify and sort the gaps.
        let Some(gaps) = LegGap::simplify_gaps(gaps, path_length) else {
            // No gaps: the entire path is correct.
            return vec![path_initial.clone()];
        };

        // Transform into start/stop distances from the beginning of the path.
        let mut starts = vec![0.0f32; gaps.len() + 1];
        let mut ends = vec![0.0f32; gaps.len() + 1];
        starts[0] = 0.0;
        ends[gaps.len()] = path_length;
        for (i, gap) in gaps.iter().enumerate() {
            ends[i] = gap.distance_from_start;
            starts[i + 1] = gap.distance_from_start + gap.length;
        }

        // Each 2 points is a new path.
        let mut list = Vec::with_capacity(starts.len());
        for i in 0..starts.len() {
            let p =
                path_initial.segment(path_initial.point_at_length(starts[i]), path_initial.point_at_length(ends[i]));
            if let Some(p) = p {
                list.push(p);
            }
        }

        list
    }

    /// Transforms a gap array to a new path, keeping close gaps in the closest position on the new path and
    /// removing far away gaps (`MoveGapsToNewPath`).
    pub fn move_gaps_to_new_path(
        old_gaps: Option<&[LegGap]>,
        old_path: &SymPath,
        new_path: &SymPath,
    ) -> Option<Vec<LegGap>> {
        let old_gaps = LegGap::simplify_gaps(old_gaps, old_path.length())?;

        let mut new_gaps: Vec<LegGap> = Vec::new();

        // Move gap to a new gap by converting start and end to point, finding closest points on the new path.
        // If the gap has moved too far, just remove it, else transform it.
        for gap in &old_gaps {
            let old_start = old_path.point_at_length(gap.distance_from_start);
            let old_end = old_path.point_at_length(gap.distance_from_start + gap.length);
            let (distance_start, new_start) = new_path.distance_from_point(old_start);
            let (distance_end, new_end) = new_path.distance_from_point(old_end);

            // If the new gap is close enough to the old gap, then add the new gap.
            if distance_start + distance_end <= 2.0 * gap.length {
                let new_distance_to_start = new_path.length_to_point(new_start);
                let new_distance_to_end = new_path.length_to_point(new_end);
                if new_distance_to_start < new_distance_to_end {
                    new_gaps.push(LegGap::new(new_distance_to_start, new_distance_to_end - new_distance_to_start));
                } else {
                    new_gaps.push(LegGap::new(new_distance_to_end, new_distance_to_start - new_distance_to_end));
                }
            }
        }

        // Simplify the new gap array.
        LegGap::simplify_gaps(Some(&new_gaps), new_path.length())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sym_path::PointKind;

    fn p(x: f32, y: f32) -> PointF {
        PointF::new(x, y)
    }

    fn path3() -> SymPath {
        SymPath::new(&[p(10.0, 10.0), p(10.0, 0.0), p(0.0, 0.0)]).unwrap()
    }

    fn g(a: f32, b: f32) -> LegGap {
        LegGap::new(a, b)
    }

    fn any_order(result: &[PointF], expected: &[PointF]) {
        assert_eq!(result.len(), expected.len());
        for e in expected {
            assert!(result.iter().any(|r| r == e), "missing {e:?}");
        }
    }

    #[test]
    fn split_path_with_gaps() {
        use PointKind::{BezierControl as B, Normal as N};
        let points = [
            p(0.0, 0.0),
            p(10.0, 10.0),
            p(20.0, 40.0),
            p(-10.0, 10.0),
            p(20.0, 20.0),
            p(25.0, 30.0),
            p(25.0, 30.0),
            p(40.0, 25.0),
        ];
        let kinds = [N, N, B, B, N, N, N, N];
        let path = SymPath::with_kinds(&points, &kinds).unwrap();
        let gaps = [g(-2.0, 3.0), g(15.0, 7.0), g(25.0, 1.5), g(300.0, 5.0)];
        let results = LegGap::split_path_with_gaps(&path, Some(&gaps));
        assert_eq!(results[0].to_string(), "N(0.71,0.71)--N(10,10)--B(10.09,10.28)--B(10.18,10.56)--N(10.27,10.83)");
        assert_eq!(results[1].to_string(), "N(11.95,17.61)--B(12.12,18.8)--B(12.17,19.79)--N(12.12,20.6)");
        assert_eq!(
            results[2].to_string(),
            "N(11.88,22.07)--B(9.81,28.87)--B(-3.49,12.17)--N(20,20)--N(25,30)--N(25,30)--N(40,25)"
        );
    }

    #[test]
    fn simplify_gaps() {
        let gaps = [
            g(7.0, 8.0),
            g(5.0, 0.0),
            g(25.0, 5.0),
            g(-7.0, 2.0),
            g(-1.0, 3.0),
            g(8.1, 2.2),
            g(100.0, 100.0),
            g(8.0, 1.4),
            g(14.0, 8.5),
            g(3.0, 0.5),
        ];
        let expected = [g(0.0, 2.0), g(3.0, 0.5), g(7.0, 15.5), g(25.0, 2.0)];
        let result = LegGap::simplify_gaps(Some(&gaps), 27.0).unwrap();
        assert_eq!(result, expected);
        assert!(LegGap::simplify_gaps(None, 27.0).is_none());
    }

    #[test]
    fn move_gaps_to_new_path() {
        let old_path = SymPath::new(&[p(0.0, 0.0), p(10.0, 10.0)]).unwrap();
        let old_gaps = [g(1.0, 2.0), g(7.0, 0.5), g(12.0, 2.0)];
        let new_path = path3();
        let expected = [g(0.1, 1.414), g(17.88, 1.414)];
        let new_gaps = LegGap::move_gaps_to_new_path(Some(&old_gaps), &old_path, &new_path).unwrap();
        assert_eq!(new_gaps.len(), expected.len());
        for (n, e) in new_gaps.iter().zip(expected.iter()) {
            assert!((n.distance_from_start - e.distance_from_start).abs() <= 0.01);
            assert!((n.length - e.length).abs() <= 0.01);
        }
    }

    #[test]
    fn gap_start_stop_points() {
        let gaps = [g(1.0, 2.0), g(7.0, 0.5), g(12.0, 2.0)];
        let expected = [p(10.0, 9.0), p(10.0, 7.0), p(10.0, 3.0), p(10.0, 2.5), p(8.0, 0.0), p(6.0, 0.0)];
        let result = LegGap::gap_start_stop_points(&path3(), Some(&gaps)).unwrap();
        any_order(&result, &expected);
        assert!(LegGap::gap_start_stop_points(&path3(), None).is_none());
        assert!(LegGap::gap_start_stop_points(&path3(), Some(&[])).is_none());
    }

    #[test]
    fn move_start_stop_point() {
        let path = path3();
        let gaps = [g(1.0, 2.0), g(7.0, 0.5), g(12.0, 2.0)];
        let result = LegGap::move_start_stop_point(&path, &gaps, p(8.0, 0.0), p(8.5, 0.0));
        assert_eq!(result, vec![g(1.0, 2.0), g(7.0, 0.5), g(11.5, 2.5)]);
        let result = LegGap::move_start_stop_point(&path, &gaps, p(10.0, 2.5), p(8.0, 2.0));
        assert_eq!(result, vec![g(1.0, 2.0), g(7.0, 1.0), g(12.0, 2.0)]);
    }

    #[test]
    fn add_gap1() {
        let gaps = LegGap::add_gap(&path3(), None, p(7.0, -2.0), p(11.0, 4.0)).unwrap();
        assert_eq!(gaps, vec![g(6.0, 7.0)]);
    }

    #[test]
    fn add_gap2() {
        let path = path3();
        let old_gaps = [g(6.0, 7.0)];
        let gaps = LegGap::add_gap(&path, Some(&old_gaps), p(8.0, -2.0), p(11.0, 8.5)).unwrap();
        assert_eq!(gaps, vec![g(1.5, 11.5)]);

        let gaps = LegGap::add_gap(&path, Some(&old_gaps), p(3.0, -2.0), p(1.5, 1.0)).unwrap();
        assert_eq!(gaps, vec![g(6.0, 7.0), g(17.0, 1.5)]);
    }
}
