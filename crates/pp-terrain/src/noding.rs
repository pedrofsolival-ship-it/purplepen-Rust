//! Noding of line strings with rounding to a fixed grid (the role of NTS `UnaryUnionNG` with
//! `PrecisionModel(10000)` in `ContourNetwork.Polygonize`). Batch A (Fable); written from scratch.
//!
//! The noding has two stages:
//!
//! 1. As the snap-rounding noder of NTS, the points where the lines meet are found on the coordinates as
//!    given, in full precision, and only then rounded to the grid; every segment gets a node at each of
//!    these points and its end points are rounded to the grid. (Finding the crossings after rounding the
//!    lines would move some nodes by one grid unit relative to NTS.)
//! 2. From there on all coordinates are integers (grid units), so that every predicate (orientation,
//!    point on segment, order along a segment) is exact. Rounding can make pieces of segments cross,
//!    touch or overlap again, so the segments are split again, with crossing points rounded to the grid,
//!    until no segment has to be split any more. Duplicate segments are dissolved.
//!
//! The result is a set of segments that meet only at their end points.
//!
//! Deviation from NTS: the snap-rounding noder of NTS also snaps a segment to a vertex that lies within
//! half a grid unit of it without touching it ("hot pixels"). This noder does not: such a segment and
//! vertex stay apart. The result is still a valid planar arrangement on the same grid.

use geo::algorithm::kernels::{Kernel, Orientation, RobustKernel};
use rstar::primitives::{GeomWithData, Rectangle};
use rstar::{AABB, RTree};

use crate::geom::Coord;

/// Sign of the side of the line from a to b where c lies (1 left, -1 right, 0 on the line), computed
/// robustly on full precision coordinates.
pub fn side(a: Coord, b: Coord, c: Coord) -> i32 {
    match RobustKernel::orient2d(a, b, c) {
        Orientation::CounterClockwise => 1,
        Orientation::Clockwise => -1,
        Orientation::Collinear => 0,
    }
}

/// True if a point is within the bounding box of a segment.
fn in_box(point: Coord, segment: &[Coord; 2]) -> bool {
    let [a, b] = *segment;
    point.x >= a.x.min(b.x) && point.x <= a.x.max(b.x) && point.y >= a.y.min(b.y) && point.y <= a.y.max(b.y)
}

/// Distance between two coordinates, computed as NTS `Coordinate.Distance`.
fn distance(a: Coord, b: Coord) -> f64 {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    (dx * dx + dy * dy).sqrt()
}

/// Distance from a point to a segment, computed as NTS `DistanceComputer.PointToSegment`.
fn point_to_segment(point: Coord, segment: &[Coord; 2]) -> f64 {
    let [a, b] = *segment;
    if a.x == b.x && a.y == b.y {
        return distance(point, a);
    }
    let len2 = (b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y);
    let r = ((point.x - a.x) * (b.x - a.x) + (point.y - a.y) * (b.y - a.y)) / len2;
    if r <= 0.0 {
        return distance(point, a);
    }
    if r >= 1.0 {
        return distance(point, b);
    }
    let s = ((a.y - point.y) * (b.x - a.x) - (a.x - point.x) * (b.y - a.y)) / len2;
    s.abs() * len2.sqrt()
}

/// The end point of either segment that is nearest to the other segment (NTS
/// `RobustLineIntersector.NearestEndpoint`). For two segments that cross at a very small angle this is
/// the best estimate of the crossing point when the computed one cannot be trusted. Ties, and distances
/// that cannot be compared, keep the earlier candidate (the order is p0, p1, q0, q1).
fn nearest_endpoint(p: &[Coord; 2], q: &[Coord; 2]) -> Coord {
    let mut nearest = p[0];
    let mut smallest = point_to_segment(p[0], q);
    for (candidate, other) in [(p[1], q), (q[0], p), (q[1], p)] {
        let dist = point_to_segment(candidate, other);
        if dist < smallest {
            smallest = dist;
            nearest = candidate;
        }
    }
    nearest
}

/// The point where two segments that cross properly meet, in full precision, with the safeguard of NTS
/// `RobustLineIntersector`: if the computed point is not finite (the divisor vanished, which happens
/// for segments that are almost parallel) or is outside the bounding box of either segment, the nearest
/// end point is returned instead. The result is always one of the given coordinates or a finite point
/// within both bounding boxes.
fn crossing_point_full(p: &[Coord; 2], q: &[Coord; 2]) -> Coord {
    let point = crossing_point_raw(p, q);
    if point.x.is_finite() && point.y.is_finite() && in_box(point, p) && in_box(point, q) {
        point
    } else {
        nearest_endpoint(p, q)
    }
}

/// The point where the lines of two segments meet, in full precision and without any safeguard: the
/// result is not finite when the divisor vanishes. The coordinates are first moved to the middle of the
/// bounding box of the two segments to keep the precision of the products (NTS moves them to the middle
/// of the intersection of the two bounding boxes; the difference is far below the grid).
fn crossing_point_raw(p: &[Coord; 2], q: &[Coord; 2]) -> Coord {
    let min_x = p[0].x.min(p[1].x).min(q[0].x).min(q[1].x);
    let max_x = p[0].x.max(p[1].x).max(q[0].x).max(q[1].x);
    let min_y = p[0].y.min(p[1].y).min(q[0].y).min(q[1].y);
    let max_y = p[0].y.max(p[1].y).max(q[0].y).max(q[1].y);
    let (mid_x, mid_y) = ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0);
    let (p1x, p1y, p2x, p2y) = (p[0].x - mid_x, p[0].y - mid_y, p[1].x - mid_x, p[1].y - mid_y);
    let (q1x, q1y, q2x, q2y) = (q[0].x - mid_x, q[0].y - mid_y, q[1].x - mid_x, q[1].y - mid_y);

    let (px, py, pw) = (p1y - p2y, p2x - p1x, p1x * p2y - p2x * p1y);
    let (qx, qy, qw) = (q1y - q2y, q2x - q1x, q1x * q2y - q2x * q1y);
    let (x, y, w) = (py * qw - qy * pw, qx * pw - px * qw, px * qy - qx * py);
    Coord { x: x / w + mid_x, y: y / w + mid_y }
}

/// Finds the nodes that two segments in full precision give each other: the points where they cross,
/// touch or overlap, rounded to the grid. The nodes of the first are added to `split_p`, those of the
/// second to `split_q`.
fn intersect_full(
    p: &[Coord; 2],
    q: &[Coord; 2],
    scale: f64,
    split_p: &mut Vec<GridPoint>,
    split_q: &mut Vec<GridPoint>,
) {
    let o1 = side(p[0], p[1], q[0]);
    let o2 = side(p[0], p[1], q[1]);
    if o1 * o2 > 0 {
        return;
    }
    let o3 = side(q[0], q[1], p[0]);
    let o4 = side(q[0], q[1], p[1]);
    if o3 * o4 > 0 {
        return;
    }

    if o1 == 0 && o2 == 0 {
        // Collinear: each end point within the other segment is a node of it.
        split_p.extend(q.iter().filter(|end| in_box(**end, p)).map(|end| GridPoint::snap(*end, scale)));
        split_q.extend(p.iter().filter(|end| in_box(**end, q)).map(|end| GridPoint::snap(*end, scale)));
    } else if o1 == 0 || o2 == 0 || o3 == 0 || o4 == 0 {
        // An end point of one segment lies on the other.
        if o1 == 0 {
            split_p.push(GridPoint::snap(q[0], scale));
        }
        if o2 == 0 {
            split_p.push(GridPoint::snap(q[1], scale));
        }
        if o3 == 0 {
            split_q.push(GridPoint::snap(p[0], scale));
        }
        if o4 == 0 {
            split_q.push(GridPoint::snap(p[1], scale));
        }
    } else {
        let point = GridPoint::snap(crossing_point_full(p, q), scale);
        split_p.push(point);
        split_q.push(point);
    }
}

/// The first stage of the noding: finds the nodes on the lines in full precision and returns the
/// segments, rounded to the grid and split at their nodes (sorted, without duplicates), and the number
/// of input segments that were left out because a coordinate is not finite.
fn node_full<L: AsRef<[Coord]>>(lines: &[L], scale: f64) -> (Vec<GridSegment>, usize) {
    let is_finite = |segment: &[Coord; 2]| segment.iter().all(|end| end.x.is_finite() && end.y.is_finite());
    let all = lines.iter().flat_map(|line| line.as_ref().windows(2).map(|pair| [pair[0], pair[1]]));
    let mut skipped = 0;
    let mut originals: Vec<[Coord; 2]> = Vec::new();
    for segment in all {
        if is_finite(&segment) {
            originals.push(segment);
        } else {
            skipped += 1;
        }
    }
    let corners = |segment: &[Coord; 2]| ([segment[0].x, segment[0].y], [segment[1].x, segment[1].y]);
    let entries: Vec<GeomWithData<Rectangle<[f64; 2]>, usize>> = originals
        .iter()
        .enumerate()
        .map(|(index, segment)| {
            let (from, to) = corners(segment);
            GeomWithData::new(Rectangle::from_corners(from, to), index)
        })
        .collect();
    let tree = RTree::bulk_load(entries);

    let mut splits: Vec<Vec<GridPoint>> = vec![Vec::new(); originals.len()];
    let mut mine = Vec::new();
    let mut theirs = Vec::new();
    for (i, segment) in originals.iter().enumerate() {
        let (from, to) = corners(segment);
        for candidate in tree.locate_in_envelope_intersecting(AABB::from_corners(from, to)) {
            let j = candidate.data;
            if j <= i {
                continue;
            }
            let Some(other) = originals.get(j) else { continue };
            intersect_full(segment, other, scale, &mut mine, &mut theirs);
            if let Some(list) = splits.get_mut(i) {
                list.append(&mut mine);
            }
            if let Some(list) = splits.get_mut(j) {
                list.append(&mut theirs);
            }
        }
    }

    let mut out = Vec::with_capacity(originals.len() + originals.len() / 8);
    for (segment, points) in originals.iter().zip(splits.iter_mut()) {
        let snapped = [GridPoint::snap(segment[0], scale), GridPoint::snap(segment[1], scale)];
        split_segment(&snapped, points, &mut out);
    }
    out.sort_unstable();
    out.dedup();
    (out, skipped)
}

/// Largest number of splitting rounds. The noding of real maps settles in two or three rounds.
const MAX_ROUNDS: usize = 64;

/// Largest absolute value of a grid coordinate (2^40 grid units; at 10000 grid units per mm this is
/// about 110 km on paper). `GridPoint::snap` clamps to this range, which keeps every product of the
/// integer predicates of the noder and of the polygonizer far inside the range of `i128`.
pub const GRID_LIMIT: i64 = 1 << 40;

/// The result of noding line strings (`node_lines`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noding {
    /// The noded segments, each stored once with its smaller end point first, sorted.
    pub segments: Vec<GridSegment>,
    /// True if a splitting round found nothing left to split, so that the segments are known to meet
    /// only at their end points. False if the noder stopped at its largest number of rounds: the
    /// segments may then still cross, touch or overlap, and faces built from them may be wrong.
    pub converged: bool,
    /// Number of input segments left out because one of their coordinates is not finite (NaN or
    /// infinite). Not zero means that the segments do not represent the whole input.
    pub skipped_non_finite: usize,
}

impl Noding {
    /// True if the noding is known to be complete: it converged and no input segment was left out.
    pub fn is_reliable(&self) -> bool {
        self.converged && self.skipped_non_finite == 0
    }
}

/// Rounds one value to the grid, clamped to `GRID_LIMIT` (a value that is not a number gives 0).
fn snap_value(value: f64, scale: f64) -> i64 {
    let limit = GRID_LIMIT as f64;
    (value * scale + 0.5).floor().clamp(-limit, limit) as i64
}

/// A point of the noding grid, in grid units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GridPoint {
    /// X in grid units.
    pub x: i64,
    /// Y in grid units.
    pub y: i64,
}

impl GridPoint {
    /// Rounds a coordinate to the grid with `scale` grid units per unit of length.
    ///
    /// The rounding is `floor(value * scale + 0.5)`: ties go up, also for negative values. This is the
    /// rounding that reproduces the faces of NTS `PrecisionModel.MakePrecise` on the sample map, where
    /// ties do occur (products that are exactly half a grid unit); ties to even and ties away from zero
    /// both give faces that differ from the reference by one grid unit at some vertices.
    ///
    /// The result is clamped to `GRID_LIMIT` in each direction, so that an infinite or huge coordinate
    /// cannot make the integer predicates overflow; a coordinate that is not a number gives 0. Values
    /// within the limit (all real maps) are not affected.
    pub fn snap(coord: Coord, scale: f64) -> GridPoint {
        GridPoint { x: snap_value(coord.x, scale), y: snap_value(coord.y, scale) }
    }

    /// The coordinate of the grid point, `value / scale` as NTS computes it.
    pub fn to_coord(self, scale: f64) -> Coord {
        Coord { x: self.x as f64 / scale, y: self.y as f64 / scale }
    }
}

/// A noded segment between two grid points, stored with the smaller point first.
pub type GridSegment = [GridPoint; 2];

/// The difference `a - b` of two grid values, widened first so that it cannot overflow.
fn diff(a: i64, b: i64) -> i128 {
    i128::from(a) - i128::from(b)
}

/// Twice the signed area of the triangle a, b, c: positive if c is on the left of the line from a to b.
///
/// Computed in `i128`: exact for all points with coordinates below 2^61 in absolute value (the points
/// made by `GridPoint::snap` are within `GRID_LIMIT`, far below). Beyond that the arithmetic saturates
/// instead of overflowing, so the function never panics.
pub fn cross(a: GridPoint, b: GridPoint, c: GridPoint) -> i128 {
    let (abx, aby) = (diff(b.x, a.x), diff(b.y, a.y));
    let (acx, acy) = (diff(c.x, a.x), diff(c.y, a.y));
    abx.saturating_mul(acy).saturating_sub(aby.saturating_mul(acx))
}

/// Returns a segment with its smaller end point first, or none if the two points are equal.
fn normalized(a: GridPoint, b: GridPoint) -> Option<GridSegment> {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => Some([a, b]),
        std::cmp::Ordering::Greater => Some([b, a]),
        std::cmp::Ordering::Equal => None,
    }
}

/// True if a point known to be on the line of a segment is within the segment, end points excluded.
fn strictly_within(point: GridPoint, segment: &GridSegment) -> bool {
    let [a, b] = *segment;
    if point == a || point == b {
        return false;
    }
    point.x >= a.x.min(b.x) && point.x <= a.x.max(b.x) && point.y >= a.y.min(b.y) && point.y <= a.y.max(b.y)
}

/// Rounds the quotient of two integers to the nearest integer (ties away from zero); `den` is not zero.
fn rounded_quotient(num: i128, den: i128) -> i64 {
    let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
    let quotient = if num >= 0 { (2 * num + den) / (2 * den) } else { -((-2 * num + den) / (2 * den)) };
    quotient as i64
}

/// The point where two segments that cross properly meet, rounded to the grid.
fn crossing_point(p: &GridSegment, q: &GridSegment) -> GridPoint {
    let (rx, ry) = (diff(p[1].x, p[0].x), diff(p[1].y, p[0].y));
    let (sx, sy) = (diff(q[1].x, q[0].x), diff(q[1].y, q[0].y));
    let (wx, wy) = (diff(q[0].x, p[0].x), diff(q[0].y, p[0].y));
    let den = rx * sy - ry * sx;
    let num = wx * sy - wy * sx;
    GridPoint {
        x: rounded_quotient(i128::from(p[0].x) * den + rx * num, den),
        y: rounded_quotient(i128::from(p[0].y) * den + ry * num, den),
    }
}

/// Finds where two segments must be split because of each other. The points where the first must be split
/// are added to `split_p`, those of the second to `split_q`. End points of a segment never split it.
fn intersect(p: &GridSegment, q: &GridSegment, split_p: &mut Vec<GridPoint>, split_q: &mut Vec<GridPoint>) {
    let o1 = cross(p[0], p[1], q[0]).signum();
    let o2 = cross(p[0], p[1], q[1]).signum();
    if o1 * o2 > 0 {
        return;
    }
    let o3 = cross(q[0], q[1], p[0]).signum();
    let o4 = cross(q[0], q[1], p[1]).signum();
    if o3 * o4 > 0 {
        return;
    }

    if o1 == 0 && o2 == 0 {
        // Collinear: each end point inside the other segment splits it.
        for end in q {
            if strictly_within(*end, p) {
                split_p.push(*end);
            }
        }
        for end in p {
            if strictly_within(*end, q) {
                split_q.push(*end);
            }
        }
        return;
    }

    if o1 == 0 || o2 == 0 || o3 == 0 || o4 == 0 {
        // An end point of one segment lies on the other.
        if o1 == 0 && strictly_within(q[0], p) {
            split_p.push(q[0]);
        }
        if o2 == 0 && strictly_within(q[1], p) {
            split_p.push(q[1]);
        }
        if o3 == 0 && strictly_within(p[0], q) {
            split_q.push(p[0]);
        }
        if o4 == 0 && strictly_within(p[1], q) {
            split_q.push(p[1]);
        }
        return;
    }

    let point = crossing_point(p, q);
    if point != p[0] && point != p[1] {
        split_p.push(point);
    }
    if point != q[0] && point != q[1] {
        split_q.push(point);
    }
}

/// The bounding box of a segment for the spatial index. Grid units are far below 2^53, so the
/// conversion to floating point is exact.
fn envelope(segment: &GridSegment) -> AABB<[f64; 2]> {
    AABB::from_corners([segment[0].x as f64, segment[0].y as f64], [segment[1].x as f64, segment[1].y as f64])
}

/// Splits a segment at the given points, in their order along the segment, and adds the pieces to `out`.
fn split_segment(segment: &GridSegment, points: &mut Vec<GridPoint>, out: &mut Vec<GridSegment>) {
    let [a, b] = *segment;
    let along = |point: &GridPoint| diff(point.x, a.x) * diff(b.x, a.x) + diff(point.y, a.y) * diff(b.y, a.y);
    points.sort_by_key(|point| (along(point), *point));
    points.dedup();
    let mut previous = a;
    for point in points.iter().copied().chain(std::iter::once(b)) {
        if let Some(piece) = normalized(previous, point) {
            out.push(piece);
        }
        previous = point;
    }
}

/// One round of noding: splits every segment where another crosses, touches or overlaps it. Returns the
/// new segments (sorted, without duplicates) and whether any segment was split.
fn split_round(segments: &[GridSegment]) -> (Vec<GridSegment>, bool) {
    let entries: Vec<GeomWithData<Rectangle<[f64; 2]>, usize>> = segments
        .iter()
        .enumerate()
        .map(|(index, segment)| {
            let aabb = envelope(segment);
            GeomWithData::new(Rectangle::from_corners(aabb.lower(), aabb.upper()), index)
        })
        .collect();
    let tree = RTree::bulk_load(entries);

    let mut splits: Vec<Vec<GridPoint>> = vec![Vec::new(); segments.len()];
    let mut mine = Vec::new();
    let mut theirs = Vec::new();
    for (i, segment) in segments.iter().enumerate() {
        for candidate in tree.locate_in_envelope_intersecting(envelope(segment)) {
            let j = candidate.data;
            if j <= i {
                continue;
            }
            let Some(other) = segments.get(j) else { continue };
            mine.clear();
            theirs.clear();
            intersect(segment, other, &mut mine, &mut theirs);
            if let Some(list) = splits.get_mut(i) {
                list.append(&mut mine);
            }
            if let Some(list) = splits.get_mut(j) {
                list.append(&mut theirs);
            }
        }
    }

    let mut changed = false;
    let mut out = Vec::with_capacity(segments.len() + segments.len() / 8);
    for (segment, points) in segments.iter().zip(splits.iter_mut()) {
        if points.is_empty() {
            out.push(*segment);
        } else {
            changed = true;
            split_segment(segment, points, &mut out);
        }
    }
    out.sort_unstable();
    out.dedup();
    (out, changed)
}

/// Nodes line strings on a grid with `scale` grid units per unit of length.
///
/// Returns segments between grid points that meet only at their end points, each stored once with its
/// smaller end point first, sorted. Segments that collapse to a point are dropped and segments covered
/// more than once are dissolved into one.
///
/// The noder never panics and never fails silently: if the splitting does not settle within the largest
/// number of rounds, `Noding::converged` is false and the segments may still cross; segments with a
/// coordinate that is not finite are left out and counted in `Noding::skipped_non_finite`. The caller
/// must check both (or `Noding::is_reliable`) before trusting faces built from the segments.
pub fn node_lines<L: AsRef<[Coord]>>(lines: &[L], scale: f64) -> Noding {
    node_lines_with_limit(lines, scale, MAX_ROUNDS)
}

/// As `node_lines`, with the largest number of splitting rounds given. The noding has converged only
/// when a round finds nothing to split, so the limit must be at least 1 for a converged result.
fn node_lines_with_limit<L: AsRef<[Coord]>>(lines: &[L], scale: f64, max_rounds: usize) -> Noding {
    let (mut segments, skipped_non_finite) = node_full(lines, scale);
    let mut converged = false;
    for _ in 0..max_rounds {
        let (next, changed) = split_round(&segments);
        segments = next;
        if !changed {
            converged = true;
            break;
        }
    }
    Noding { segments, converged, skipped_non_finite }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a coordinate.
    fn c(x: f64, y: f64) -> Coord {
        Coord { x, y }
    }

    /// Builds a grid point.
    fn g(x: i64, y: i64) -> GridPoint {
        GridPoint { x, y }
    }

    /// Two crossing lines are split at the crossing point.
    #[test]
    fn crossing_is_noded() {
        let noded = node_lines(&[vec![c(0.0, 0.0), c(2.0, 2.0)], vec![c(0.0, 2.0), c(2.0, 0.0)]], 1.0).segments;
        assert_eq!(noded.len(), 4);
        assert!(noded.iter().all(|s| s[0] == g(1, 1) || s[1] == g(1, 1)));
    }

    /// An end that touches the inside of a segment splits it; overlapping segments are dissolved.
    #[test]
    fn touching_and_overlapping_are_noded() {
        let noded = node_lines(&[vec![c(0.0, 0.0), c(4.0, 0.0)], vec![c(2.0, 0.0), c(2.0, 3.0)]], 1.0).segments;
        assert_eq!(noded, vec![[g(0, 0), g(2, 0)], [g(2, 0), g(2, 3)], [g(2, 0), g(4, 0)]]);
        let noded = node_lines(&[vec![c(0.0, 0.0), c(3.0, 0.0)], vec![c(1.0, 0.0), c(5.0, 0.0)]], 1.0).segments;
        assert_eq!(noded, vec![[g(0, 0), g(1, 0)], [g(1, 0), g(3, 0)], [g(3, 0), g(5, 0)]]);
    }

    /// Coordinates are rounded to the grid and a crossing point off the grid is rounded too.
    #[test]
    fn rounding_to_grid() {
        assert_eq!(GridPoint::snap(c(1.23456, -1.23456), 10000.0), g(12346, -12346));
        assert_eq!(GridPoint::snap(c(0.5, 1.5), 1.0), g(1, 2));
        assert_eq!(GridPoint::snap(c(-0.5, -1.5), 1.0), g(0, -1));
        assert_eq!(g(12346, -5).to_coord(10000.0), c(1.2346, -0.0005));
        let noded = node_lines(&[vec![c(0.0, 0.0), c(3.0, 1.0)], vec![c(1.0, 3.0), c(1.0, -3.0)]], 1.0).segments;
        assert!(noded.contains(&[g(0, 0), g(1, 0)]));
        assert!(noded.contains(&[g(1, 0), g(3, 1)]));
        assert_eq!(rounded_quotient(-3, 2), -2);
        assert_eq!(rounded_quotient(3, -2), -2);
        assert_eq!(rounded_quotient(5, 3), 2);
    }

    /// Two segments that cross at a very small angle, for which the divisor of the crossing point
    /// vanishes in floating point (found by a search over ordinary coordinates).
    fn near_parallel_pair() -> ([Coord; 2], [Coord; 2]) {
        let p = [c(19.8524443517319, 2.9748388443270217), c(47.87955414430351, 91.31478724709142)];
        let q = [c(19.8524443517319, 2.974838844327033), c(47.87955414430351, 91.3147872470914)];
        (p, q)
    }

    /// For a near-parallel crossing pair the raw crossing point is not finite; the safeguard returns
    /// the nearest end point, and the noder gives finite segments that converge.
    #[test]
    fn near_parallel_crossing_falls_back_to_nearest_endpoint() {
        let (p, q) = near_parallel_pair();
        assert!(side(p[0], p[1], q[0]) * side(p[0], p[1], q[1]) < 0);
        assert!(side(q[0], q[1], p[0]) * side(q[0], q[1], p[1]) < 0);
        let raw = crossing_point_raw(&p, &q);
        assert!(!raw.x.is_finite() || !raw.y.is_finite());

        let point = crossing_point_full(&p, &q);
        assert!(point.x.is_finite() && point.y.is_finite());
        assert!(in_box(point, &p) && in_box(point, &q));
        assert_eq!(point, nearest_endpoint(&p, &q));
        assert!(p.contains(&point) || q.contains(&point));

        let noding = node_lines(&[p.to_vec(), q.to_vec()], 10000.0);
        assert!(noding.is_reliable());
        assert!(!noding.segments.is_empty());
        let limit = 1_000_000;
        assert!(noding.segments.iter().flatten().all(|point| point.x.abs() < limit && point.y.abs() < limit));

        // A point outside the bounding boxes is replaced too: lines that only meet beyond the segments.
        let (far_p, far_q) = ([c(0.0, 0.0), c(1.0, 0.0)], [c(5.0, 1.0), c(5.0, 2.0)]);
        assert_eq!(crossing_point_raw(&far_p, &far_q), c(5.0, 0.0));
        assert_eq!(crossing_point_full(&far_p, &far_q), c(1.0, 0.0));
        // On an ordinary crossing the safeguard changes nothing.
        let (plain_p, plain_q) = ([c(0.0, 0.0), c(3.0, 1.0)], [c(1.0, 3.0), c(1.0, -3.0)]);
        assert_eq!(crossing_point_full(&plain_p, &plain_q), crossing_point_raw(&plain_p, &plain_q));
    }

    /// The nearest end point is chosen by the distance to the other segment, as NTS does.
    #[test]
    fn nearest_endpoint_and_distance() {
        let segment = [c(0.0, 0.0), c(10.0, 0.0)];
        assert_eq!(point_to_segment(c(5.0, 2.0), &segment), 2.0);
        assert_eq!(point_to_segment(c(-3.0, 4.0), &segment), 5.0);
        assert_eq!(point_to_segment(c(13.0, -4.0), &segment), 5.0);
        assert_eq!(point_to_segment(c(3.0, 4.0), &[c(0.0, 0.0), c(0.0, 0.0)]), 5.0);
        let other = [c(4.0, 0.5), c(4.0, 9.0)];
        assert_eq!(nearest_endpoint(&segment, &other), c(4.0, 0.5));
        assert_eq!(nearest_endpoint(&other, &segment), c(4.0, 0.5));
    }

    /// Coordinates that are not finite never reach the integer predicates: rounding clamps them, the
    /// noder leaves their segments out and counts them, and `cross` cannot overflow.
    #[test]
    fn non_finite_coordinates_are_refused() {
        assert_eq!(GridPoint::snap(c(f64::INFINITY, f64::NEG_INFINITY), 10000.0), g(GRID_LIMIT, -GRID_LIMIT));
        assert_eq!(GridPoint::snap(c(f64::NAN, 1e300), 10000.0), g(0, GRID_LIMIT));
        assert_eq!(GridPoint::snap(c(-1e300, 2.0), 10000.0), g(-GRID_LIMIT, 20000));

        let lines = [
            vec![c(0.0, 0.0), c(2.0, 2.0)],
            vec![c(0.0, 2.0), c(f64::NAN, 1.0), c(2.0, 0.0)],
            vec![c(0.0, 1.0), c(f64::INFINITY, 1.0)],
        ];
        let noding = node_lines(&lines, 1.0);
        assert_eq!(noding.segments, vec![[g(0, 0), g(2, 2)]]);
        assert_eq!(noding.skipped_non_finite, 3);
        assert!(noding.converged && !noding.is_reliable());

        // Huge finite coordinates are clamped and noded without overflow.
        let diagonals = [vec![c(-1e300, -1e300), c(1e300, 1e300)], vec![c(-1e300, 1e300), c(1e300, -1e300)]];
        let huge = node_lines(&diagonals, 1.0);
        assert_eq!(huge.skipped_non_finite, 0);
        assert!(huge.segments.iter().flatten().all(|point| point.x.abs() <= GRID_LIMIT && point.y.abs() <= GRID_LIMIT));

        // The extreme points that a saturated rounding used to give no longer overflow.
        let (low, high) = (g(i64::MIN, i64::MIN), g(i64::MAX, i64::MAX));
        assert_eq!(cross(low, high, g(0, 0)), 0);
        assert!(cross(low, g(i64::MAX, i64::MIN), high) > 0);
        assert!(cross(low, g(i64::MIN, i64::MAX), high) < 0);
        assert_eq!(cross(g(0, 0), g(4, 0), g(1, 3)), 12);
        assert_eq!(cross(g(-7, 2), g(5, -3), g(1, 1)), 28);
    }

    /// An input that needs a second round (a vertex that only touches a segment after rounding) is
    /// reported as not converged when the limit of rounds is too small, and never silently.
    #[test]
    fn non_convergence_is_reported() {
        let lines = [vec![c(0.0, 0.0), c(10.0, 0.4)], vec![c(5.0, 0.3), c(5.0, 5.0)]];
        let expected = vec![[g(0, 0), g(5, 0)], [g(5, 0), g(5, 5)], [g(5, 0), g(10, 0)]];

        let none = node_lines_with_limit(&lines, 1.0, 0);
        assert!(!none.converged && !none.is_reliable());
        assert_eq!(none.segments, vec![[g(0, 0), g(10, 0)], [g(5, 0), g(5, 5)]]);

        let one = node_lines_with_limit(&lines, 1.0, 1);
        assert!(!one.converged && !one.is_reliable());
        assert_eq!(one.segments, expected);

        let two = node_lines_with_limit(&lines, 1.0, 2);
        assert!(two.converged && two.is_reliable());
        assert_eq!(two.segments, expected);
        assert_eq!(node_lines(&lines, 1.0), two);
    }

    /// Collinear segments with coordinates off the grid that overlap in part are noded at the rounded
    /// end points and the overlap is dissolved.
    #[test]
    fn off_grid_collinear_overlap() {
        let lines = [vec![c(0.2, 0.2), c(3.3, 3.3)], vec![c(1.4, 1.4), c(5.1, 5.1)]];
        let noding = node_lines(&lines, 1.0);
        assert!(noding.is_reliable());
        assert_eq!(noding.segments, vec![[g(0, 0), g(1, 1)], [g(1, 1), g(3, 3)], [g(3, 3), g(5, 5)]]);

        let lines = [vec![c(0.00003, 0.0), c(3.00004, 0.0)], vec![c(5.00001, 0.0), c(1.00002, 0.0)]];
        let noding = node_lines(&lines, 10000.0);
        assert!(noding.is_reliable());
        assert_eq!(
            noding.segments,
            vec![[g(0, 0), g(10000, 0)], [g(10000, 0), g(30000, 0)], [g(30000, 0), g(50000, 0)]]
        );
    }

    /// Vertices within half a grid unit of each other become one node, and a segment shorter than
    /// half a grid unit collapses and is dropped.
    #[test]
    fn near_coincident_vertices_become_one_node() {
        let lines = [
            vec![c(0.0, 0.0), c(1.00002, 1.00001)],
            vec![c(0.99998, 1.00004), c(2.0, 0.0)],
            vec![c(1.50001, 1.50002), c(1.50004, 1.49998)],
        ];
        let noding = node_lines(&lines, 10000.0);
        assert!(noding.is_reliable());
        assert_eq!(noding.segments, vec![[g(0, 0), g(10000, 10000)], [g(10000, 10000), g(20000, 0)]]);

        let lines = [vec![c(0.0, 0.0), c(1.2, 1.1)], vec![c(0.9, 0.8), c(3.0, 0.0)], vec![c(2.1, 2.2), c(2.4, 1.9)]];
        let noding = node_lines(&lines, 1.0);
        assert!(noding.is_reliable());
        assert_eq!(noding.segments, vec![[g(0, 0), g(1, 1)], [g(1, 1), g(3, 0)]]);
    }
}
