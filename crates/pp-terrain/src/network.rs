//! The planar network of contour chains and faces (`ContourNetwork.cs`). Batch A (Fable).
//!
//! The noding and the polygonization, done by NetTopologySuite in the C# code, are written from scratch
//! in `noding.rs` and `polygonize.rs` (no approved crate provides them).

use geo::{LineString, Polygon};
use rstar::primitives::{GeomWithData, Rectangle};
use rstar::{AABB, RTree};

use crate::geom::{Coord, RectF, widen};
use crate::layers::TerrainLine;
use crate::noding::{node_lines, side};
use crate::polygonize::polygonize;
use crate::roles::SymbolRole;

/// Distance to each side of a chain where faces are sampled, in mm (`SideOffset`).
const SIDE_OFFSET: f64 = 0.03;
/// Length of chain used to find the direction of an end, in mm (`TangentLength`).
const TANGENT_LENGTH: f64 = 0.5;
/// Largest number of side samples per chain, approximately (`MaxSideSamples`).
const MAX_SIDE_SAMPLES: usize = 60;
/// Grid units per mm of the noding grid (`PrecisionModel(10000)`): a grid of 0.0001 mm.
const NODING_SCALE: f64 = 10000.0;
/// Largest gap, in mm, between two contour ends that are taken as one line drawn in two pieces: such ends are joined
/// even when their symbols differ (a contour drawn partly as an index contour) or when they close a loop shorter than
/// the stub length. Two different contours are never this close end to end. Not in the C# code.
const SAME_LINE_GAP: f64 = 0.25;
/// Gaps longer than the tolerance, up to this many times the tolerance, are bridged when the two ends point at each
/// other: the gaps left in a contour for its height label are often a little longer than the tolerance. Not in the C#
/// code.
const ALIGNED_GAP_FACTOR: f64 = 2.0;
/// Smallest cosine of the angle between the outward direction of an end and the bridge, for a long gap (45°).
const ALIGNED_GAP_COSINE: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Step, in degrees, between the directions tried for an end whose straight extension is blocked. Not in the C# code.
const TURN_STEP_DEGREES: f64 = 5.0;
/// Largest turn, in degrees, from the outward direction of an end, for its extension to the frame. Not in the C# code.
const MAX_TURN_DEGREES: f64 = 135.0;
/// Longest outer edge, in mm, of the triangles kept in the area covered by the contours (see
/// [`crate::outline::Region`]). Not in the C# code.
const REGION_MAX_EDGE: f64 = 10.0;
/// Longest part, in mm, of a turned extension inside the area covered by the contours: a turned extension leaves the
/// contours at the edge of the map, it never runs between them through the gaps of other contours. Not in the C# code.
const MAX_TURNED_INSIDE: f64 = 3.0;
/// Step, in mm, at which a turned extension is checked against the area covered by the contours.
const INSIDE_STEP: f64 = 0.25;
/// Longest wall, in mm, from an end that is still blocked to the nearest other contour: contours that stop against a
/// cliff run into their neighbours there. Not in the C# code.
const MERGE_MAX: f64 = 3.0;

/// An entry of the spatial index of the faces: the bounding box of a face and its index.
type FaceEntry = GeomWithData<Rectangle<[f64; 2]>, usize>;

/// A contour of the network: one contour object, or several joined across small gaps (`ContourChain`).
#[derive(Debug, Clone, PartialEq)]
pub struct ContourChain {
    /// Index of the chain in the network.
    pub index: usize,
    /// Ids of the contour objects (`TerrainLine::id`) that make up the chain.
    pub source_ids: Vec<i32>,
    /// Role of the chain: Contour or IndexContour.
    pub role: SymbolRole,
    /// True if the chain joins objects with different roles.
    pub mixed_roles: bool,
    /// The vertices. A closed chain repeats its first vertex at the end.
    pub points: Vec<Coord>,
    /// True if the chain is a closed curve.
    pub closed: bool,
    /// Number of gaps bridged to build the chain.
    pub joined_gaps: i32,
    /// Number of ends extended to the frame (0 to 2).
    pub extended_ends: i32,
    /// Number of ends inside the map that could neither be joined nor extended (0 to 2).
    pub blocked_ends: i32,
    /// Face on the left of the chain (in the direction of its vertices), or -1.
    pub face_left: i32,
    /// Face on the right of the chain, or -1.
    pub face_right: i32,
    /// Fraction of the side samples that agree with `face_left` and `face_right` (1 = all).
    pub side_purity: f64,
}

impl ContourChain {
    /// True if the chain separates two different faces.
    pub fn separates(&self) -> bool {
        self.face_left >= 0 && self.face_right >= 0 && self.face_left != self.face_right
    }

    /// Signed area enclosed by the chain (positive if counterclockwise); meaningful for closed chains.
    pub fn signed_area(&self) -> f64 {
        let sum: f64 = self.points.windows(2).map(|pair| pair[0].x * pair[1].y - pair[1].x * pair[0].y).sum();
        sum / 2.0
    }
}

/// A gap between two contour ends that was bridged (`JoinedGap`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JoinedGap {
    /// One side of the gap.
    pub from: Coord,
    /// The other side of the gap.
    pub to: Coord,
}

/// The planar network of contour chains and faces (`ContourNetwork`).
#[derive(Debug, Clone)]
pub struct ContourNetwork {
    /// The chains.
    pub chains: Vec<ContourChain>,
    /// The faces (polygons with holes), noded on a grid of 0.0001 mm.
    pub faces: Vec<Polygon<f64>>,
    /// The gaps that were bridged.
    pub gaps: Vec<JoinedGap>,
    /// The extensions of open ends to the frame (walls without height), as pairs of points.
    pub extensions: Vec<[Coord; 2]>,
    /// The ends inside the map that could neither be joined nor extended.
    pub blocked_ends: Vec<Coord>,
    /// True if the noding behind the faces settled, so that the faces are a valid planar arrangement.
    /// False if the noder stopped at its largest number of rounds: the faces, and everything derived
    /// from them, may then be wrong.
    pub noding_converged: bool,
    /// Number of segments left out of the noding because a coordinate is not finite (NaN or infinite).
    /// Not zero means that the faces do not represent all the lines.
    pub noding_skipped_segments: usize,
    /// Spatial index of the bounding boxes of the faces (`faceIndex`).
    face_index: RTree<FaceEntry>,
    /// Point locators of the rings of each face: the shell, then each hole (`IndexedPointInAreaLocator`).
    ring_locators: Vec<Vec<Option<RingLocator>>>,
}

/// The frame around the map (an NTS `Envelope`).
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// Smallest X.
    min_x: f64,
    /// Largest X.
    max_x: f64,
    /// Smallest Y.
    min_y: f64,
    /// Largest Y.
    max_y: f64,
}

/// Where a point is relative to a ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RingLocation {
    /// Strictly inside.
    Interior,
    /// On the ring.
    Boundary,
    /// Strictly outside.
    Exterior,
}

/// Distance between two coordinates, computed as NTS `Coordinate.Distance`.
fn distance(a: Coord, b: Coord) -> f64 {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    (dx * dx + dy * dy).sqrt()
}

/// True if the segments p1 p2 and q1 q2 have a point in common (the test behind NTS `Intersects` for
/// lines: bounding boxes, then robust orientations). Segments of zero length are handled.
fn segments_intersect(p1: Coord, p2: Coord, q1: Coord, q2: Coord) -> bool {
    if p1.x.max(p2.x) < q1.x.min(q2.x)
        || q1.x.max(q2.x) < p1.x.min(p2.x)
        || p1.y.max(p2.y) < q1.y.min(q2.y)
        || q1.y.max(q2.y) < p1.y.min(p2.y)
    {
        return false;
    }
    if side(p1, p2, q1) * side(p1, p2, q2) > 0 {
        return false;
    }
    side(q1, q2, p1) * side(q1, q2, p2) <= 0
}

/// True if the segment from `from` to `to` has a point in common with a line string.
fn segment_intersects_line(from: Coord, to: Coord, line: &[Coord]) -> bool {
    line.windows(2).any(|pair| segments_intersect(from, to, pair[0], pair[1]))
}

/// The first or the last point of a chain (`EndPoint`). Chains always have at least two points.
fn end_point(chain: &ContourChain, at_end: bool) -> Coord {
    let point = if at_end { chain.points.last() } else { chain.points.first() };
    point.copied().unwrap_or(Coord { x: f64::NAN, y: f64::NAN })
}

/// Length of a chain, in mm (`ChainLength`).
fn chain_length(chain: &ContourChain) -> f64 {
    chain.points.windows(2).map(|pair| distance(pair[1], pair[0])).sum()
}

/// The outward unit direction of an end of an open chain, from the last `TANGENT_LENGTH` mm of the chain,
/// or none if the chain is too short to have a direction (`EndDirection`).
fn end_direction(chain: &ContourChain, at_end: bool) -> Option<(f64, f64)> {
    let points = &chain.points;
    let count = points.len();
    let end = end_point(chain, at_end);
    let mut inner = end;
    let mut walked = 0.0;
    let mut k = 1;
    while k < count && walked < TANGENT_LENGTH {
        let next = if at_end { points[count - 1 - k] } else { points[k] };
        walked += distance(next, inner);
        inner = next;
        k += 1;
    }

    let (dx, dy) = (end.x - inner.x, end.y - inner.y);
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1e-6 {
        return None;
    }
    Some((dx / length, dy / length))
}

/// Distance from a point inside the frame to the frame, along a unit direction (`DistanceToFrame`).
fn distance_to_frame(from: Coord, dx: f64, dy: f64, frame: &Frame) -> f64 {
    let mut best = f64::MAX;
    if dx > 1e-12 {
        best = best.min((frame.max_x - from.x) / dx);
    }
    if dx < -1e-12 {
        best = best.min((frame.min_x - from.x) / dx);
    }
    if dy > 1e-12 {
        best = best.min((frame.max_y - from.y) / dy);
    }
    if dy < -1e-12 {
        best = best.min((frame.min_y - from.y) / dy);
    }
    best
}

/// What one segment of a ring contributes to the location of a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SegmentStep {
    /// The point is on the segment.
    Boundary,
    /// The ray from the point to the right crosses the segment.
    Crossing,
    /// The segment does not matter.
    Nothing,
}

/// The contribution of the segment p1 p2 of a ring to the location of a point (one step of the NTS
/// `RayCrossingCounter`).
fn segment_step(point: Coord, p1: Coord, p2: Coord) -> SegmentStep {
    if p1.x < point.x && p2.x < point.x {
        return SegmentStep::Nothing;
    }
    if point.x == p2.x && point.y == p2.y {
        return SegmentStep::Boundary;
    }
    if p1.y == point.y && p2.y == point.y {
        if point.x >= p1.x.min(p2.x) && point.x <= p1.x.max(p2.x) {
            return SegmentStep::Boundary;
        }
        return SegmentStep::Nothing;
    }
    if (p1.y > point.y && p2.y <= point.y) || (p2.y > point.y && p1.y <= point.y) {
        let mut orientation = side(p1, p2, point);
        if orientation == 0 {
            return SegmentStep::Boundary;
        }
        if p2.y < p1.y {
            orientation = -orientation;
        }
        if orientation > 0 {
            return SegmentStep::Crossing;
        }
    }
    SegmentStep::Nothing
}

/// Locates a point relative to a closed ring by counting ray crossings with robust orientations (the
/// NTS `RayCrossingCounter`).
fn locate_in_ring(point: Coord, ring: &LineString<f64>) -> RingLocation {
    let mut crossings = 0_usize;
    for pair in ring.0.windows(2) {
        match segment_step(point, pair[0], pair[1]) {
            SegmentStep::Boundary => return RingLocation::Boundary,
            SegmentStep::Crossing => crossings += 1,
            SegmentStep::Nothing => {}
        }
    }
    if crossings % 2 == 1 { RingLocation::Interior } else { RingLocation::Exterior }
}

/// Rings with fewer segments than this are not split into bands.
const MIN_BANDED_SEGMENTS: usize = 32;
/// Largest number of bands of a ring.
const MAX_BANDS: usize = 4096;
/// Largest average number of bands a segment of a ring may be listed in.
const MAX_BANDS_PER_SEGMENT: usize = 8;

/// A locator of points in a ring that gives the same answer as `locate_in_ring` while looking at fewer
/// segments.
///
/// Only a segment whose Y range (bounds included) contains the Y of the point can be a boundary or a
/// crossing, and no segment can be if the point is right of the whole ring. The result of
/// `locate_in_ring` does not depend on the order of the segments (any boundary wins, otherwise the parity
/// of the crossings), so looking only at the segments of the horizontal band that holds the point gives
/// the same result. The band of a Y value is a monotone function of it, so a segment listed in the bands
/// of its lowest and highest Y, and all bands between, is found from any Y of its range.
#[derive(Debug, Clone)]
struct RingLocator {
    /// Number of segments of the ring the locator was built for.
    segments: usize,
    /// Smallest Y of the ring.
    min_y: f64,
    /// Largest Y of the ring.
    max_y: f64,
    /// Largest X of the ring.
    max_x: f64,
    /// Height of a band; unused when there are no bands.
    band_height: f64,
    /// Start of the segment list of each band in `items`, plus the end of the last one; empty when the
    /// ring is not split into bands.
    starts: Vec<usize>,
    /// Indices of the segments listed in each band, band after band.
    items: Vec<usize>,
}

impl RingLocator {
    /// Builds the locator of a ring, or none if a coordinate of the ring is not finite.
    fn build(ring: &LineString<f64>) -> Option<RingLocator> {
        let coords = &ring.0;
        if coords.iter().any(|c| !c.x.is_finite() || !c.y.is_finite()) {
            return None;
        }
        let segments = coords.len().saturating_sub(1);
        let (mut min_y, mut max_y, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for c in coords {
            min_y = min_y.min(c.y);
            max_y = max_y.max(c.y);
            max_x = max_x.max(c.x);
        }
        let mut locator =
            RingLocator { segments, min_y, max_y, max_x, band_height: 0.0, starts: Vec::new(), items: Vec::new() };
        if segments < MIN_BANDED_SEGMENTS || max_y <= min_y {
            return Some(locator);
        }

        let mut bands = (segments / 4).min(MAX_BANDS);
        while bands > 1 {
            locator.band_height = (max_y - min_y) / bands as f64;
            if locator.band_height > 0.0 && locator.band_height.is_finite() {
                let spans: Vec<(usize, usize)> = coords
                    .windows(2)
                    .map(|pair| {
                        (locator.band(pair[0].y.min(pair[1].y), bands), locator.band(pair[0].y.max(pair[1].y), bands))
                    })
                    .collect();
                let total: usize = spans.iter().map(|(low, high)| high - low + 1).sum();
                if total <= segments * MAX_BANDS_PER_SEGMENT {
                    let mut counts = vec![0_usize; bands + 1];
                    for &(low, high) in &spans {
                        for count in &mut counts[low + 1..=high + 1] {
                            *count += 1;
                        }
                    }
                    for band in 0..bands {
                        counts[band + 1] += counts[band];
                    }
                    let mut next = counts.clone();
                    let mut items = vec![0_usize; total];
                    for (segment, &(low, high)) in spans.iter().enumerate() {
                        for slot in &mut next[low..=high] {
                            items[*slot] = segment;
                            *slot += 1;
                        }
                    }
                    locator.starts = counts;
                    locator.items = items;
                    return Some(locator);
                }
            }
            bands /= 2;
        }
        locator.band_height = 0.0;
        Some(locator)
    }

    /// The band of a Y value between `min_y` and `max_y`, among a number of bands.
    fn band(&self, y: f64, bands: usize) -> usize {
        let position = ((y - self.min_y) / self.band_height).floor();
        let last = bands.saturating_sub(1);
        if position >= last as f64 {
            last
        } else if position > 0.0 {
            position as usize
        } else {
            0
        }
    }

    /// Locates a point relative to the ring the locator was built for, with the same result as
    /// `locate_in_ring`.
    fn locate(&self, point: Coord, ring: &LineString<f64>) -> RingLocation {
        let coords = &ring.0;
        if coords.len().saturating_sub(1) != self.segments || !point.x.is_finite() || !point.y.is_finite() {
            return locate_in_ring(point, ring);
        }
        if point.y < self.min_y || point.y > self.max_y || point.x > self.max_x {
            return RingLocation::Exterior;
        }
        if self.starts.len() < 2 {
            return locate_in_ring(point, ring);
        }
        let band = self.band(point.y, self.starts.len() - 1);
        let (Some(&start), Some(&end)) = (self.starts.get(band), self.starts.get(band + 1)) else {
            return locate_in_ring(point, ring);
        };
        let mut crossings = 0_usize;
        for &segment in self.items.get(start..end).unwrap_or(&[]) {
            let (Some(&p1), Some(&p2)) = (coords.get(segment), coords.get(segment + 1)) else { continue };
            match segment_step(point, p1, p2) {
                SegmentStep::Boundary => return RingLocation::Boundary,
                SegmentStep::Crossing => crossings += 1,
                SegmentStep::Nothing => {}
            }
        }
        if crossings % 2 == 1 { RingLocation::Interior } else { RingLocation::Exterior }
    }
}

/// Locates a point relative to a ring, with its locator when there is one.
fn locate_with(point: Coord, ring: &LineString<f64>, locator: Option<&RingLocator>) -> RingLocation {
    match locator {
        Some(locator) => locator.locate(point, ring),
        None => locate_in_ring(point, ring),
    }
}

/// True if a point is strictly inside a polygon: inside its shell and outside all its holes. The
/// locators, when given, are those of the shell and then of each hole.
fn strictly_inside(point: Coord, polygon: &Polygon<f64>, locators: Option<&[Option<RingLocator>]>) -> bool {
    let locator = |ring: usize| locators.and_then(|list| list.get(ring)).and_then(Option::as_ref);
    locate_with(point, polygon.exterior(), locator(0)) == RingLocation::Interior
        && polygon
            .interiors()
            .iter()
            .enumerate()
            .all(|(hole, ring)| locate_with(point, ring, locator(hole + 1)) == RingLocation::Exterior)
}

/// Adds a vote for a face; votes for "no face" are not counted (`Vote`). The votes keep the order in
/// which the faces were first seen, as the C# `Dictionary` does.
fn vote(votes: &mut Vec<(i32, i32)>, face: i32) {
    if face < 0 {
        return;
    }
    match votes.iter_mut().find(|(candidate, _)| *candidate == face) {
        Some((_, count)) => *count += 1,
        None => votes.push((face, 1)),
    }
}

/// The face with most votes and its count, or -1 and 0 if there are none (`Winner`). Among faces with
/// the same count the first one seen wins.
fn winner(votes: &[(i32, i32)]) -> (i32, i32) {
    let mut best = (-1, 0);
    for &(face, count) in votes {
        if count > best.1 {
            best = (face, count);
        }
    }
    best
}

impl ContourNetwork {
    /// Builds the network from the contour layer (form lines are ignored), the map bounds and the largest
    /// gap between two contour ends that is bridged, in mm (`ContourNetwork.Build`).
    pub fn build(contours: &[TerrainLine], map_bounds: RectF, gap_tolerance_mm: f64) -> ContourNetwork {
        let mut network = ContourNetwork {
            chains: Vec::new(),
            faces: Vec::new(),
            gaps: Vec::new(),
            extensions: Vec::new(),
            blocked_ends: Vec::new(),
            noding_converged: true,
            noding_skipped_segments: 0,
            face_index: RTree::new(),
            ring_locators: Vec::new(),
        };

        for line in contours {
            if (line.role != SymbolRole::Contour && line.role != SymbolRole::IndexContour) || line.points.len() < 2 {
                continue;
            }
            let mut points: Vec<Coord> = Vec::with_capacity(line.points.len() + 1);
            for point in &line.points {
                let coordinate = widen(*point);
                if points.last() != Some(&coordinate) {
                    points.push(coordinate);
                }
            }
            if points.len() < 2 {
                continue;
            }
            if line.closed && points.first() != points.last() {
                points.push(points[0]);
            }
            network.chains.push(ContourChain {
                index: 0,
                source_ids: vec![line.id],
                role: line.role,
                mixed_roles: false,
                points,
                closed: line.closed,
                joined_gaps: 0,
                extended_ends: 0,
                blocked_ends: 0,
                face_left: -1,
                face_right: -1,
                side_purity: 0.0,
            });
        }

        network.join_gaps(gap_tolerance_mm);
        for (index, chain) in network.chains.iter_mut().enumerate() {
            chain.index = index;
        }

        // The frame is well outside the map, so that extensions of different ends have room to reach it.
        // Width, height, right and bottom are single precision values, as in .NET.
        let margin = f64::from(map_bounds.width.max(map_bounds.height)) * 0.05 + 5.0;
        let (x1, x2) = (f64::from(map_bounds.left()) - margin, f64::from(map_bounds.right()) + margin);
        let (y1, y2) = (f64::from(map_bounds.top()) - margin, f64::from(map_bounds.bottom()) + margin);
        let frame = Frame { min_x: x1.min(x2), max_x: x1.max(x2), min_y: y1.min(y2), max_y: y1.max(y2) };
        let mut walls = network.extend_open_ends(&frame);
        network.extend_blocked_ends(&frame, &mut walls);
        network.merge_into_neighbours(&mut walls);

        network.polygonize(&frame, &walls);
        network.find_sides();
        network
    }

    /// Joins pairs of open ends that are each the nearest open end of the other, closer than the
    /// tolerance, when the bridge between them crosses no contour. Repeats until nothing more can be
    /// joined (`JoinGaps`).
    fn join_gaps(&mut self, tolerance: f64) {
        let mut joined = true;
        while joined {
            joined = false;

            // Open ends: (chain, is end).
            let mut ends: Vec<(usize, bool)> = Vec::new();
            for (index, chain) in self.chains.iter().enumerate() {
                if !chain.closed {
                    ends.push((index, false));
                    ends.push((index, true));
                }
            }
            let points: Vec<Coord> =
                ends.iter().map(|&(chain, at_end)| end_point(&self.chains[chain], at_end)).collect();

            let mut nearest: Vec<Option<usize>> = vec![None; ends.len()];
            for i in 0..ends.len() {
                let mut best = tolerance * ALIGNED_GAP_FACTOR;
                for j in 0..ends.len() {
                    if i == j {
                        continue;
                    }
                    let gap = distance(points[i], points[j]);
                    if gap <= best {
                        best = gap;
                        nearest[i] = Some(j);
                    }
                }
            }

            for i in 0..ends.len() {
                let Some(j) = nearest[i] else { continue };
                if nearest[j] != Some(i) {
                    continue;
                }
                let (a, a_at_end) = ends[i];
                let (b, b_at_end) = ends[j];
                let (from, to) = (points[i], points[j]);
                let gap = distance(from, to);
                if gap > tolerance && !self.ends_point_at_each_other(a, a_at_end, b, b_at_end) {
                    continue; // a long gap is bridged only along the line
                }
                // Ends this close are one line drawn in two pieces, whatever their symbols and length.
                let same_line = gap <= SAME_LINE_GAP;
                if a == b && !same_line && chain_length(&self.chains[a]) < 3.0 * tolerance {
                    continue; // a short stub: closing it on itself would invent a tiny loop
                }
                if self.chains[a].role != self.chains[b].role && !same_line {
                    continue; // a contour does not change from normal to index: these are two different contours
                }
                if self.bridge_is_blocked(from, to, a, b) {
                    continue;
                }

                self.gaps.push(JoinedGap { from, to });
                if a == b {
                    let chain = &mut self.chains[a];
                    chain.points.push(chain.points[0]);
                    chain.closed = true;
                    chain.joined_gaps += 1;
                } else {
                    // Orient a so that it ends at the gap, and b so that it starts at the gap; then append b to a.
                    let mut tail = self.chains.remove(b);
                    let a = if b < a { a - 1 } else { a };
                    let chain = &mut self.chains[a];
                    if !a_at_end {
                        chain.points.reverse();
                    }
                    if b_at_end {
                        tail.points.reverse();
                    }
                    chain.points.append(&mut tail.points);
                    chain.source_ids.append(&mut tail.source_ids);
                    chain.joined_gaps += tail.joined_gaps + 1;
                    if chain.role != tail.role {
                        chain.mixed_roles = true;
                    }
                    if tail.role == SymbolRole::IndexContour {
                        chain.role = SymbolRole::IndexContour;
                    }
                }
                joined = true;
                break;
            }
        }
    }

    /// True if two ends point at each other: the bridge between them leaves each end within 45° of its outward
    /// direction.
    fn ends_point_at_each_other(&self, a: usize, a_at_end: bool, b: usize, b_at_end: bool) -> bool {
        let (from, to) = (end_point(&self.chains[a], a_at_end), end_point(&self.chains[b], b_at_end));
        let gap = distance(from, to);
        let (Some(da), Some(db)) = (end_direction(&self.chains[a], a_at_end), end_direction(&self.chains[b], b_at_end))
        else {
            return false;
        };
        if gap.is_nan() || gap <= 0.0 {
            return false;
        }
        let (ux, uy) = ((to.x - from.x) / gap, (to.y - from.y) / gap);
        da.0 * ux + da.1 * uy >= ALIGNED_GAP_COSINE && -(db.0 * ux + db.1 * uy) >= ALIGNED_GAP_COSINE
    }

    /// True if the straight bridge between two ends meets a chain other than the two it joins
    /// (`BridgeIsBlocked`).
    fn bridge_is_blocked(&self, from: Coord, to: Coord, a: usize, b: usize) -> bool {
        self.chains
            .iter()
            .enumerate()
            .any(|(index, chain)| index != a && index != b && segment_intersects_line(from, to, &chain.points))
    }

    /// Extends each open end straight to the frame, if the way is free of contours. Returns the walls: the
    /// extensions, each reaching a little beyond the frame so that noding ties them to it (`ExtendOpenEnds`).
    fn extend_open_ends(&mut self, frame: &Frame) -> Vec<[Coord; 2]> {
        let mut walls = Vec::new();
        for index in 0..self.chains.len() {
            if self.chains[index].closed {
                continue;
            }
            for at_end in [false, true] {
                let chain = &self.chains[index];
                let end = end_point(chain, at_end);
                let wall = end_direction(chain, at_end).and_then(|(dx, dy)| {
                    let reach = distance_to_frame(end, dx, dy, frame) + 1.0;
                    // Just off the end, so the chain itself is not hit at its end.
                    let start = Coord { x: end.x + dx * 0.01, y: end.y + dy * 0.01 };
                    let far = Coord { x: end.x + dx * reach, y: end.y + dy * reach };
                    let blocked = self.chains.iter().any(|other| segment_intersects_line(start, far, &other.points));
                    if blocked { None } else { Some([end, far]) }
                });
                match wall {
                    Some(wall) => {
                        self.chains[index].extended_ends += 1;
                        self.extensions.push(wall);
                        walls.push(wall);
                    }
                    None => {
                        self.chains[index].blocked_ends += 1;
                        self.blocked_ends.push(end);
                    }
                }
            }
        }
        walls
    }

    /// Extends each end whose straight extension is blocked in another direction, if one is free (not in the C#
    /// code).
    ///
    /// On a map whose contours stop along an edge that is not square to them, the straight extension of an end meets
    /// the neighbouring contours, and the contour, open at that end, separates nothing: it has no level and is left
    /// out of the surface. The directions turned from the outward direction of the end by `TURN_STEP_DEGREES`, then
    /// twice as much, and so on up to `MAX_TURN_DEGREES`, to the left and to the right, are tried in turn; the first
    /// that reaches the frame without meeting a contour, and leaves the area covered by the contours within
    /// `MAX_TURNED_INSIDE`, is taken. An end inside a closed contour, or in the middle of the map, finds none.
    fn extend_blocked_ends(&mut self, frame: &Frame, walls: &mut Vec<[Coord; 2]>) {
        if self.blocked_ends.is_empty() {
            return;
        }
        let vertices: Vec<Coord> = self.chains.iter().flat_map(|chain| chain.points.iter().copied()).collect();
        let region = crate::outline::Region::new(&vertices, REGION_MAX_EDGE);
        // True if the ray from `end` along (ux, uy) is inside the region for more than `MAX_TURNED_INSIDE` mm in all.
        let runs_inside = |end: Coord, ux: f64, uy: f64, reach: f64| -> bool {
            let mut inside = 0.0;
            let mut t = INSIDE_STEP / 2.0;
            while t < reach {
                if region.contains(Coord { x: end.x + ux * t, y: end.y + uy * t }) {
                    inside += INSIDE_STEP;
                    if inside > MAX_TURNED_INSIDE {
                        return true;
                    }
                }
                t += INSIDE_STEP;
            }
            false
        };
        let mut extended = Vec::new();
        for index in 0..self.chains.len() {
            if self.chains[index].closed || self.chains[index].blocked_ends == 0 {
                continue;
            }
            for at_end in [false, true] {
                let chain = &self.chains[index];
                let end = end_point(chain, at_end);
                if !self.blocked_ends.contains(&end) {
                    continue;
                }
                let Some((dx, dy)) = end_direction(chain, at_end) else { continue };
                let steps = (MAX_TURN_DEGREES / TURN_STEP_DEGREES).floor() as i32;
                let wall = (1..=steps).flat_map(|k| [k, -k]).find_map(|k| {
                    let (sin, cos) = (f64::from(k) * TURN_STEP_DEGREES).to_radians().sin_cos();
                    let (ux, uy) = (dx * cos - dy * sin, dx * sin + dy * cos);
                    let reach = distance_to_frame(end, ux, uy, frame) + 1.0;
                    let start = Coord { x: end.x + ux * 0.01, y: end.y + uy * 0.01 };
                    let far = Coord { x: end.x + ux * reach, y: end.y + uy * reach };
                    let blocked = self.chains.iter().any(|other| segment_intersects_line(start, far, &other.points));
                    if blocked || runs_inside(end, ux, uy, reach) { None } else { Some([end, far]) }
                });
                if let Some(wall) = wall {
                    walls.push(wall);
                    self.extensions.push(wall);
                    let chain = &mut self.chains[index];
                    chain.blocked_ends -= 1;
                    chain.extended_ends += 1;
                    extended.push(end);
                }
            }
        }
        self.blocked_ends.retain(|end| !extended.contains(end));
    }

    /// Joins each end that is still blocked to the nearest point of another contour, closer than `MERGE_MAX`, if the
    /// way there crosses no contour: contours that stop against a cliff run into their neighbours there (not in the C#
    /// code).
    fn merge_into_neighbours(&mut self, walls: &mut Vec<[Coord; 2]>) {
        let mut merged = Vec::new();
        for index in 0..self.chains.len() {
            if self.chains[index].closed || self.chains[index].blocked_ends == 0 {
                continue;
            }
            for at_end in [false, true] {
                let end = end_point(&self.chains[index], at_end);
                if !self.blocked_ends.contains(&end) {
                    continue;
                }
                let mut best: Option<(f64, Coord)> = None;
                for (other_index, other) in self.chains.iter().enumerate() {
                    if other_index == index {
                        continue;
                    }
                    for pair in other.points.windows(2) {
                        let target = crate::outline::nearest_on_segment(end, pair[0], pair[1]);
                        let reach = distance(target, end);
                        if reach <= MERGE_MAX && best.is_none_or(|(d, _)| reach < d) {
                            best = Some((reach, target));
                        }
                    }
                }
                let Some((reach, target)) = best else { continue };
                if reach < 1e-9 {
                    continue; // already touching: the noding ties it
                }
                let (dx, dy) = ((target.x - end.x) / reach, (target.y - end.y) / reach);
                let start = Coord { x: end.x + dx * 0.01, y: end.y + dy * 0.01 };
                let stop = Coord { x: target.x - dx * 0.01, y: target.y - dy * 0.01 };
                if reach > 0.02 && self.chains.iter().any(|other| segment_intersects_line(start, stop, &other.points)) {
                    continue;
                }
                walls.push([end, target]);
                self.extensions.push([end, target]);
                let chain = &mut self.chains[index];
                chain.blocked_ends -= 1;
                chain.extended_ends += 1;
                merged.push(end);
            }
        }
        self.blocked_ends.retain(|end| !merged.contains(end));
    }

    /// Nodes the chains, the walls and the frame, polygonizes them into faces and indexes the faces
    /// (`Polygonize`).
    fn polygonize(&mut self, frame: &Frame, walls: &[[Coord; 2]]) {
        let frame_ring = [
            Coord { x: frame.min_x, y: frame.min_y },
            Coord { x: frame.max_x, y: frame.min_y },
            Coord { x: frame.max_x, y: frame.max_y },
            Coord { x: frame.min_x, y: frame.max_y },
            Coord { x: frame.min_x, y: frame.min_y },
        ];
        let mut lines: Vec<&[Coord]> = self.chains.iter().map(|chain| chain.points.as_slice()).collect();
        lines.extend(walls.iter().map(|wall| wall.as_slice()));
        lines.push(&frame_ring);

        // Noding on a grid of 0.0001 mm is robust and far finer than anything drawn on the map.
        let noded = node_lines(&lines, NODING_SCALE);
        self.noding_converged = noded.converged;
        self.noding_skipped_segments = noded.skipped_non_finite;
        self.faces = polygonize(&noded.segments, NODING_SCALE);

        let entries: Vec<FaceEntry> = self
            .faces
            .iter()
            .enumerate()
            .filter_map(|(index, face)| {
                let mut coords = face.exterior().0.iter();
                let first = coords.next()?;
                let (mut min, mut max) = ([first.x, first.y], [first.x, first.y]);
                for coord in coords {
                    min = [min[0].min(coord.x), min[1].min(coord.y)];
                    max = [max[0].max(coord.x), max[1].max(coord.y)];
                }
                Some(FaceEntry::new(Rectangle::from_corners(min, max), index))
            })
            .collect();
        self.face_index = RTree::bulk_load(entries);
        self.ring_locators = self
            .faces
            .iter()
            .map(|face| std::iter::once(face.exterior()).chain(face.interiors()).map(RingLocator::build).collect())
            .collect();
    }

    /// Index of the face that contains a point, or -1 if the point is in no face or on a boundary
    /// (`ContourNetwork.FaceAt`).
    pub fn face_at(&self, x: f64, y: f64) -> i32 {
        let point = Coord { x, y };
        self.face_index
            .locate_in_envelope_intersecting(AABB::from_point([x, y]))
            .find(|entry| {
                self.faces.get(entry.data).is_some_and(|face| {
                    // Locators that do not match the rings of the face are not used.
                    let locators = self
                        .ring_locators
                        .get(entry.data)
                        .map(Vec::as_slice)
                        .filter(|list| list.len() == face.interiors().len() + 1);
                    strictly_inside(point, face, locators)
                })
            })
            .and_then(|entry| i32::try_from(entry.data).ok())
            .unwrap_or(-1)
    }

    /// Finds the faces on the left and on the right of each chain, by majority among samples along the
    /// chain (`FindSides`).
    fn find_sides(&mut self) {
        let mut results = Vec::with_capacity(self.chains.len());
        for chain in &self.chains {
            let mut left_votes: Vec<(i32, i32)> = Vec::new();
            let mut right_votes: Vec<(i32, i32)> = Vec::new();
            let segments = chain.points.len().saturating_sub(1);
            let step = (segments / MAX_SIDE_SAMPLES).max(1);
            let mut samples = 0_i32;

            for segment in (0..segments).step_by(step) {
                let Some((left, right)) = self.sides_of_segment(chain, segment) else { continue };
                samples += 1;
                vote(&mut left_votes, left);
                vote(&mut right_votes, right);
            }

            let (face_left, left_count) = winner(&left_votes);
            let (face_right, right_count) = winner(&right_votes);
            let purity = if samples == 0 { 0.0 } else { f64::from(left_count.min(right_count)) / f64::from(samples) };
            results.push((face_left, face_right, purity));
        }
        for (chain, (face_left, face_right, purity)) in self.chains.iter_mut().zip(results) {
            chain.face_left = face_left;
            chain.face_right = face_right;
            chain.side_purity = purity;
        }
    }

    /// The faces just to the left and to the right of the middle of a segment of a chain, or none if the
    /// segment is too short to have sides (`ContourNetwork.SidesOfSegment`).
    pub fn sides_of_segment(&self, chain: &ContourChain, segment: usize) -> Option<(i32, i32)> {
        let a = *chain.points.get(segment)?;
        let b = *chain.points.get(segment + 1)?;
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = (dx * dx + dy * dy).sqrt();
        if length < 1e-4 {
            return None;
        }
        let (nx, ny) = (-dy / length * SIDE_OFFSET, dx / length * SIDE_OFFSET);
        let (mx, my) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        Some((self.face_at(mx + nx, my + ny), self.face_at(mx - nx, my - ny)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a contour line.
    fn contour(id: i32, role: SymbolRole, closed: bool, points: &[[f32; 2]]) -> TerrainLine {
        TerrainLine {
            id,
            symbol_id: "101.0".to_string(),
            role,
            closed,
            points: points.to_vec(),
            vertex_count: points.len(),
            length_mm: 0.0,
        }
    }

    /// A contour whose straight extension runs into another contour is extended in a turned direction that is
    /// free, and both contours separate faces.
    #[test]
    #[allow(clippy::unwrap_used)]
    fn blocked_end_turns_to_a_free_direction() {
        let lines = [
            contour(1, SymbolRole::Contour, false, &[[10.0, 50.0], [50.0, 50.0]]),
            contour(2, SymbolRole::Contour, false, &[[60.0, 40.0], [60.0, 95.0]]),
        ];
        let bounds = RectF { x: 0.0, y: 0.0, width: 100.0, height: 100.0 };
        let network = ContourNetwork::build(&lines, bounds, 2.0);
        let horizontal = &network.chains[0];
        assert_eq!((horizontal.extended_ends, horizontal.blocked_ends), (2, 0));
        assert!(network.blocked_ends.is_empty());
        // The turned extension passes below the end of the other contour.
        let turned = network.extensions.iter().find(|wall| wall[0] == Coord { x: 50.0, y: 50.0 }).unwrap();
        assert!(turned[1].y < 50.0 && turned[1].x > 50.0, "{turned:?}");
        assert!(network.chains.iter().all(ContourChain::separates));
    }

    /// Ends this close are one line, even across symbols, and a short loop with such a gap is closed.
    #[test]
    #[allow(clippy::unwrap_used)]
    fn same_line_ends_are_joined_across_symbols() {
        let lines = [
            contour(1, SymbolRole::Contour, false, &[[0.0, 50.0], [50.0, 50.0]]),
            contour(2, SymbolRole::IndexContour, false, &[[50.1, 50.0], [100.0, 50.0]]),
            contour(
                3,
                SymbolRole::Contour,
                false,
                &[[20.0, 70.0], [21.0, 70.0], [21.0, 71.0], [20.0, 71.0], [20.0, 70.1]],
            ),
        ];
        let bounds = RectF { x: 0.0, y: 0.0, width: 100.0, height: 100.0 };
        let network = ContourNetwork::build(&lines, bounds, 2.0);
        assert_eq!(network.chains.len(), 2);
        let line = network.chains.iter().find(|chain| chain.source_ids.len() == 2).unwrap();
        assert!(line.mixed_roles);
        assert_eq!(line.role, SymbolRole::IndexContour);
        let loop_ = network.chains.iter().find(|chain| chain.source_ids == vec![3]).unwrap();
        assert!(loop_.closed);
    }

    /// Two halves of a contour across a small gap are joined, extended to the frame and separate two
    /// faces; a closed contour inside one of them is a third face and a hole; a form line is ignored.
    #[test]
    fn small_network() {
        let lines = [
            contour(1, SymbolRole::Contour, false, &[[0.0, 50.0], [20.0, 50.0], [20.0, 50.0], [45.0, 50.0]]),
            contour(2, SymbolRole::Contour, false, &[[100.0, 50.0], [46.0, 50.0]]),
            contour(3, SymbolRole::IndexContour, true, &[[40.0, 70.0], [60.0, 70.0], [50.0, 85.0]]),
            contour(4, SymbolRole::FormLine, false, &[[0.0, 20.0], [100.0, 20.0]]),
        ];
        let bounds = RectF { x: 0.0, y: 0.0, width: 100.0, height: 100.0 };
        let network = ContourNetwork::build(&lines, bounds, 2.0);

        assert_eq!(network.chains.len(), 2);
        assert_eq!(network.gaps, vec![JoinedGap { from: Coord { x: 45.0, y: 50.0 }, to: Coord { x: 46.0, y: 50.0 } }]);
        let joined = &network.chains[0];
        assert_eq!(joined.source_ids, vec![1, 2]);
        assert_eq!((joined.points.len(), joined.joined_gaps, joined.extended_ends), (5, 1, 2));
        assert_eq!(network.extensions.len(), 2);
        assert_eq!(network.extensions[0][1], Coord { x: -11.0, y: 50.0 });
        assert!(network.blocked_ends.is_empty());
        assert!(network.noding_converged);
        assert_eq!(network.noding_skipped_segments, 0);

        assert_eq!(network.faces.len(), 3);
        let below = network.face_at(50.0, 10.0);
        let above = network.face_at(50.0, 60.0);
        let island = network.face_at(50.0, 75.0);
        assert!(below >= 0 && above >= 0 && island >= 0 && below != above && above != island);
        assert_eq!(network.face_at(50.0, 50.0), -1);
        assert_eq!(network.face_at(500.0, 50.0), -1);
        assert_eq!(network.faces[above as usize].interiors().len(), 1);
        assert_eq!((joined.face_left, joined.face_right), (above, below));
        assert!(joined.separates());
        let ring = &network.chains[1];
        assert!(ring.closed && ring.points.len() == 4);
        assert_eq!((ring.face_left, ring.face_right, ring.side_purity), (island, above, 1.0));
        assert_eq!(network.sides_of_segment(ring, 3), None);
    }

    /// The band locator of a long ring gives the same location as the plain ray crossing count, at
    /// vertices, on edges, on horizontal edges, inside, outside and beyond the ring.
    #[test]
    fn ring_locator_matches_the_plain_count() {
        // A star with 200 tips and a horizontal step at y = 0.
        let mut coords = Vec::new();
        for k in 0..400 {
            let angle = f64::from(k) * std::f64::consts::PI / 200.0;
            let radius = if k % 2 == 0 { 10.0 } else { 6.0 };
            let y = (radius * angle.sin() * 4.0).round() / 4.0;
            coords.push(geo::Coord { x: (radius * angle.cos() * 4.0).round() / 4.0, y });
        }
        coords.push(geo::Coord { x: 12.0, y: 0.0 });
        coords.push(geo::Coord { x: 12.0, y: 0.0 });
        coords.push(coords[0]);
        let ring = LineString::new(coords.clone());
        let locator = RingLocator::build(&ring);
        assert!(locator.as_ref().is_some_and(|l| l.starts.len() > 2));

        let mut points: Vec<Coord> = coords.clone();
        points.extend(
            coords.windows(2).map(|pair| Coord { x: (pair[0].x + pair[1].x) / 2.0, y: (pair[0].y + pair[1].y) / 2.0 }),
        );
        for i in -50..=50 {
            for j in -50..=50 {
                points.push(Coord { x: f64::from(i) * 0.25, y: f64::from(j) * 0.25 });
            }
        }
        points.push(Coord { x: f64::NAN, y: 0.0 });
        points.push(Coord { x: 0.0, y: f64::INFINITY });
        let mut seen = [0_usize; 3];
        for point in points {
            let expected = locate_in_ring(point, &ring);
            assert_eq!(locate_with(point, &ring, locator.as_ref()), expected, "{point:?}");
            seen[expected as usize] += 1;
        }
        assert!(seen.iter().all(|&count| count > 0));
    }
}
