//! The terrain surface (`TerrainSurface.cs`): the triangulation (TIN) of the levelled contour points,
//! form line points and helper points that remove flat triangles. Batch B (Opus; `SurfacePoint` was
//! defined in batch A).
//!
//! The vertices of the TIN are the points of the contours (densified, so that triangle edges follow the
//! contours closely) and of the form lines, each at the level of its line. A Delaunay triangulation of
//! points that all lie on contours has flat triangles wherever three vertices of the same contour are
//! joined: on hilltops, in depressions, on saddles and inside sharp bends. Those are removed by adding a
//! helper point at the center of each flat triangle, with a height interpolated inside its face.
//!
//! The Delaunay triangulation is built with `spade` (instead of the NTS `DelaunayTriangulationBuilder`)
//! and the triangles are indexed with `rstar` (instead of the NTS `STRtree`). With cocircular points the
//! Delaunay triangulation is not unique, so the triangles can differ slightly from the C# ones.

use rstar::primitives::{GeomWithData, Rectangle};
use rstar::{AABB, RTree};
use spade::{DelaunayTriangulation, HasPosition, Point2, Triangulation};

use crate::levels::{LevelSolution, NO_LEVEL};

/// Longest distance between consecutive contour vertices in the TIN, in mm.
const DENSIFY_MM: f64 = 0.5;
/// Largest number of pieces one segment is split into; longer (or non-finite) segments get no extra points.
const MAX_DENSIFY_PIECES: f64 = 1_000_000.0;
/// Distance from the contour at which a hilltop has risen a quarter of an interval, in mm.
const SUMMIT_SCALE_MM: f64 = 1.0;
/// Number of rounds of helper points.
const FLAT_ROUNDS: usize = 3;
/// Smallest area of a flat triangle that matters, in square mm on paper.
const MIN_FLAT_AREA: f64 = 0.01;

/// A point of the terrain surface (`SurfacePoint`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfacePoint {
    /// X, in mm.
    pub x: f64,
    /// Y, in mm.
    pub y: f64,
    /// Height, in contour intervals (relative).
    pub z: f64,
    /// Index of the chain the point lies on; -1 for a form line point; -2 for a helper point.
    pub chain: i32,
    /// For a helper point, the face it was interpolated in; otherwise -1.
    pub face: i32,
}

impl SurfacePoint {
    /// Creates a surface point.
    pub fn new(x: f64, y: f64, z: f64, chain: i32, face: i32) -> SurfacePoint {
        SurfacePoint { x, y, z, chain, face }
    }
}

/// A vertex given to the Delaunay triangulation: a position and its height.
#[derive(Debug, Clone, Copy)]
struct TinVertex {
    /// X, in mm.
    x: f64,
    /// Y, in mm.
    y: f64,
    /// Height, in contour intervals.
    z: f64,
}

impl HasPosition for TinVertex {
    type Scalar = f64;

    /// The position of the vertex in the plane.
    fn position(&self) -> Point2<f64> {
        Point2::new(self.x, self.y)
    }
}

/// The bounding box of a triangle in the spatial index, with the index of the triangle.
type TriangleEntry = GeomWithData<Rectangle<[f64; 2]>, usize>;

/// A Delaunay triangulation of surface points with linear interpolation (`Tin`).
#[derive(Debug, Clone)]
pub struct Tin {
    /// The triangles: x0, y0, z0, x1, y1, z1, x2, y2, z2.
    triangles: Vec<[f64; 9]>,
    /// Spatial index of the bounding boxes of the triangles.
    index: RTree<TriangleEntry>,
}

impl Tin {
    /// Builds the Delaunay triangulation of some surface points; points at the same position as an earlier
    /// one are ignored (`Tin.Build`).
    pub fn build(points: &[SurfacePoint]) -> Tin {
        let empty = || Tin { triangles: Vec::new(), index: RTree::new() };
        let vertices: Vec<TinVertex> = points.iter().map(|p| TinVertex { x: p.x, y: p.y, z: p.z }).collect();
        // The stable bulk load keeps, of several vertices at the same position, the one with the lowest
        // index: the first one wins, as with the dictionary of the C# code.
        let Ok(triangulation) = DelaunayTriangulation::<TinVertex>::bulk_load_stable(vertices) else {
            return empty();
        };
        if triangulation.num_vertices() < 3 {
            return empty();
        }

        let mut triangles = Vec::with_capacity(triangulation.num_inner_faces());
        let mut entries = Vec::with_capacity(triangulation.num_inner_faces());
        for face in triangulation.inner_faces() {
            let [v0, v1, v2] = face.vertices().map(|v| *v.data());
            let triangle = [v0.x, v0.y, v0.z, v1.x, v1.y, v1.z, v2.x, v2.y, v2.z];
            let lower = [v0.x.min(v1.x).min(v2.x), v0.y.min(v1.y).min(v2.y)];
            let upper = [v0.x.max(v1.x).max(v2.x), v0.y.max(v1.y).max(v2.y)];
            entries.push(GeomWithData::new(Rectangle::from_corners(lower, upper), triangles.len()));
            triangles.push(triangle);
        }
        Tin { triangles, index: RTree::bulk_load(entries) }
    }

    /// The triangles, each as nine numbers: x, y and z of its three vertices (`Tin.Triangles`).
    pub fn triangles(&self) -> &[[f64; 9]] {
        &self.triangles
    }

    /// Height at a point by linear interpolation in the triangle that contains it, or NaN outside the
    /// triangulation (`Tin.HeightAt`).
    pub fn height_at(&self, x: f64, y: f64) -> f64 {
        self.height_and_slope_at(x, y).0
    }

    /// Height at a point and slope of the triangle that contains it, in contour intervals per mm on paper;
    /// NaN height (and slope 0) outside the triangulation (`Tin.HeightAt` with slope).
    pub fn height_and_slope_at(&self, x: f64, y: f64) -> (f64, f64) {
        self.locate(x, y).map_or((f64::NAN, 0.0), |(_, height, slope)| (height, slope))
    }

    /// The index (in [`Tin::triangles`]) of the triangle that contains a point, with the height at the point;
    /// `None` outside the triangulation. It is the triangle whose height `height_at` gives.
    pub fn triangle_and_height_at(&self, x: f64, y: f64) -> Option<(usize, f64)> {
        self.locate(x, y).map(|(triangle, height, _)| (triangle, height))
    }

    /// The first triangle that contains a point (its index), with the height at the point and the slope of the
    /// triangle.
    fn locate(&self, x: f64, y: f64) -> Option<(usize, f64, f64)> {
        for entry in self.index.locate_in_envelope_intersecting(AABB::from_point([x, y])) {
            let Some(t) = self.triangles.get(entry.data) else { continue };
            let denominator = (t[4] - t[7]) * (t[0] - t[6]) + (t[6] - t[3]) * (t[1] - t[7]);
            if denominator.abs() < 1e-12 {
                continue;
            }
            let a = ((t[4] - t[7]) * (x - t[6]) + (t[6] - t[3]) * (y - t[7])) / denominator;
            let b = ((t[7] - t[1]) * (x - t[6]) + (t[0] - t[6]) * (y - t[7])) / denominator;
            let c = 1.0 - a - b;
            if a < -1e-9 || b < -1e-9 || c < -1e-9 {
                continue;
            }

            // Gradient of the plane through the three vertices.
            let gx = ((t[2] - t[8]) * (t[4] - t[7]) + (t[5] - t[8]) * (t[7] - t[1])) / denominator;
            let gy = ((t[2] - t[8]) * (t[6] - t[3]) + (t[5] - t[8]) * (t[0] - t[6])) / denominator;
            let slope = (gx * gx + gy * gy).sqrt();
            return Some((entry.data, a * t[2] + b * t[5] + c * t[8], slope));
        }
        None
    }
}

/// The terrain surface built from a level solution (`TerrainSurface`).
#[derive(Debug, Clone)]
pub struct TerrainSurface {
    /// The points of the surface: contour points, form line points and helper points.
    pub points: Vec<SurfacePoint>,
    /// The triangulation.
    pub tin: Tin,
    /// Number of helper points added to remove flat triangles.
    pub helper_points: usize,
    /// Number of flat triangles left after the last round.
    pub flat_triangles_left: usize,
    /// The level solution the surface was built from.
    pub solution: LevelSolution,
}

impl TerrainSurface {
    /// Builds the surface from a level solution (`TerrainSurface.Build`).
    pub fn build(solution: LevelSolution) -> TerrainSurface {
        let mut points = Vec::new();

        for level in solution.chains.iter().filter(|level| level.has_level) {
            let Some(chain) = solution.network.chains.get(level.chain) else { continue };
            let z = f64::from(level.level);
            let index = i32::try_from(chain.index).unwrap_or(-1);
            for (i, p) in chain.points.iter().enumerate() {
                if i > 0 {
                    let q = chain.points[i - 1];
                    add_between(&mut points, q.x, q.y, p.x, p.y, z, index);
                }
                points.push(SurfacePoint::new(p.x, p.y, z, index, -1));
            }
        }

        for form_line in solution.form_lines.iter().filter(|form_line| form_line.has_level) {
            let line = &form_line.line.points;
            for (i, p) in line.iter().enumerate() {
                let (x, y) = (f64::from(p[0]), f64::from(p[1]));
                if i > 0 {
                    let q = line[i - 1];
                    add_between(&mut points, f64::from(q[0]), f64::from(q[1]), x, y, form_line.level, -1);
                }
                points.push(SurfacePoint::new(x, y, form_line.level, -1, -1));
            }
        }

        let tin = Tin::build(&points);
        let lines = FaceLineIndex::build(&solution);
        let mut surface = TerrainSurface { points, tin, helper_points: 0, flat_triangles_left: 0, solution };
        for _ in 0..FLAT_ROUNDS {
            let added = surface.add_helper_points(&lines);
            if added == 0 {
                break;
            }
            surface.helper_points += added;
            surface.tin = Tin::build(&surface.points);
        }
        surface.flat_triangles_left = surface.count_flat_triangles();
        surface
    }

    /// Adds a helper point at the center of each flat triangle, where the face interpolation gives a
    /// different height; returns the number of points added (`AddHelperPoints`). The heights come from
    /// the index of the levelled lines of the faces, built from the same solution.
    fn add_helper_points(&mut self, lines: &FaceLineIndex) -> usize {
        let mut added = Vec::new();
        for t in self.tin.triangles() {
            if !is_flat(t) || area(t) < MIN_FLAT_AREA {
                continue;
            }
            let x = (t[0] + t[3] + t[6]) / 3.0;
            let y = (t[1] + t[4] + t[7]) / 3.0;
            let face = self.solution.network.face_at(x, y);
            if face < 0 {
                continue;
            }
            let height = self.interpolate_in_face_indexed(lines, face, x, y, -1);
            if height.is_nan() || (height - t[2]).abs() < 0.02 {
                continue;
            }
            added.push(SurfacePoint::new(x, y, height, -2, face));
        }
        let count = added.len();
        self.points.extend(added);
        count
    }

    /// Counts the flat triangles that are not negligibly small (`CountFlatTriangles`).
    fn count_flat_triangles(&self) -> usize {
        self.tin.triangles().iter().filter(|t| is_flat(t) && area(t) >= MIN_FLAT_AREA).count()
    }

    /// Interpolates the height at a point inside a face from the levelled lines of the face, leaving out one
    /// chain (or none with -1); NaN if the face has no level (`TerrainSurface.InterpolateInFace`).
    pub fn interpolate_in_face(&self, face: i32, x: f64, y: f64, ignore_chain: i32) -> f64 {
        let solution = &self.solution;
        let face_id = face;
        let Ok(face) = usize::try_from(face) else { return f64::NAN };
        let Some(&base_level) = solution.face_level.get(face) else { return f64::NAN };
        let chains_of_face = solution.chains_of_face.get(face).map_or(&[][..], Vec::as_slice);
        // An empty list stands for the null list of the C# code.
        if base_level == NO_LEVEL || chains_of_face.is_empty() {
            return f64::NAN;
        }

        // Shortest distance to the lines of each level present in the face: base, base + 1/2 and base + 1.
        let mut distance = [f64::MAX; 3];
        for &chain_index in chains_of_face {
            let Some(level) = solution.chains.get(chain_index) else { continue };
            if !level.has_level || i32::try_from(chain_index).is_ok_and(|i| i == ignore_chain) {
                continue;
            }
            let slot = if level.level == base_level { 0 } else { 2 };
            let Some(chain) = solution.network.chains.get(level.chain) else { continue };
            for pair in chain.points.windows(2) {
                let d = distance_to_segment(x, y, pair[0].x, pair[0].y, pair[1].x, pair[1].y);
                distance[slot] = distance[slot].min(d);
            }
        }
        // The levelled form lines of the face, in their order (the `formLinesOfFace` list of the C# code).
        for form_line in solution.form_lines.iter().filter(|f| f.has_level && f.face == face_id) {
            for pair in form_line.line.points.windows(2) {
                let (ax, ay) = (f64::from(pair[0][0]), f64::from(pair[0][1]));
                let (bx, by) = (f64::from(pair[1][0]), f64::from(pair[1][1]));
                distance[1] = distance[1].min(distance_to_segment(x, y, ax, ay, bx, by));
            }
        }
        height_from_distances(base_level, distance)
    }

    /// The same as `interpolate_in_face`, with the shortest distances found through the index of the
    /// levelled lines of the faces; the index must have been built from `self.solution`.
    fn interpolate_in_face_indexed(&self, lines: &FaceLineIndex, face: i32, x: f64, y: f64, ignore_chain: i32) -> f64 {
        let solution = &self.solution;
        let Ok(face_index) = usize::try_from(face) else { return f64::NAN };
        let Some(&base_level) = solution.face_level.get(face_index) else { return f64::NAN };
        let chains_of_face = solution.chains_of_face.get(face_index).map_or(&[][..], Vec::as_slice);
        if base_level == NO_LEVEL || chains_of_face.is_empty() {
            return f64::NAN;
        }
        let indexed = lines.faces.get(face_index).and_then(Option::as_ref);
        let Some(face_lines) = indexed.filter(|_| x.is_finite() && y.is_finite()) else {
            return self.interpolate_in_face(face, x, y, ignore_chain);
        };
        let distance = face_lines.slots.each_ref().map(|slot| slot.shortest_distance(x, y, ignore_chain));
        height_from_distances(base_level, distance)
    }
}

/// The height at a point of a face from its shortest distances to the lines of the levels base,
/// base + 1/2 and base + 1 (`f64::MAX` where a level has no line): the end of `InterpolateInFace`.
fn height_from_distances(base_level: i32, distance: [f64; 3]) -> f64 {
    // The two nearest levels.
    let mut first: Option<usize> = None;
    let mut second: Option<usize> = None;
    for slot in 0..3 {
        if distance[slot] == f64::MAX {
            continue;
        }
        match first {
            Some(f) if distance[slot] >= distance[f] => {
                if second.is_none_or(|s| distance[slot] < distance[s]) {
                    second = Some(slot);
                }
            }
            _ => {
                second = first;
                first = Some(slot);
            }
        }
    }
    let Some(first) = first else { return f64::NAN };

    let first_level = f64::from(base_level) + first as f64 * 0.5;
    if let Some(second) = second {
        let second_level = f64::from(base_level) + second as f64 * 0.5;
        let total = distance[first] + distance[second];
        return if total <= 0.0 {
            first_level
        } else {
            (first_level * distance[second] + second_level * distance[first]) / total
        };
    }

    // Lines of a single level: a hilltop (the face is above its lines) or a bottom (below them). The
    // height leaves that level and approaches, without reaching, half an interval away. Away from a form
    // line alone, the direction is unknown and the height stays at the level of the form line.
    let away = 0.5 * distance[first] / (distance[first] + SUMMIT_SCALE_MM);
    match first {
        0 => first_level + away,
        2 => first_level - away,
        _ => first_level,
    }
}

/// A segment of a levelled line of a face.
#[derive(Debug, Clone, Copy)]
struct FaceSegment {
    /// X of the first end, in mm.
    ax: f64,
    /// Y of the first end, in mm.
    ay: f64,
    /// X of the second end, in mm.
    bx: f64,
    /// Y of the second end, in mm.
    by: f64,
    /// Index of the chain (in `LevelSolution::chains`) the segment belongs to, or none for a form line.
    chain: Option<i32>,
}

impl FaceSegment {
    /// Distance from a point to the segment, computed exactly as in `interpolate_in_face`.
    fn distance(&self, x: f64, y: f64) -> f64 {
        distance_to_segment(x, y, self.ax, self.ay, self.bx, self.by)
    }

    /// True if the segment belongs to the chain left out of an interpolation.
    fn is_ignored(&self, ignore_chain: i32) -> bool {
        self.chain.is_some_and(|chain| chain == ignore_chain)
    }
}

/// The bounding box of a segment in the spatial index, with the segment.
type SegmentEntry = GeomWithData<Rectangle<[f64; 2]>, FaceSegment>;

/// The segments of the lines of one level of one face, indexed for the shortest distance search.
#[derive(Debug, Clone)]
struct LevelSegments {
    /// Spatial index of the segments whose coordinates are all finite.
    index: RTree<SegmentEntry>,
    /// The segments with a coordinate that is not finite, searched one by one.
    loose: Vec<FaceSegment>,
    /// Largest absolute value of a coordinate of an indexed segment, to bound the rounding errors.
    magnitude: f64,
}

impl LevelSegments {
    /// Indexes some segments.
    fn build(segments: Vec<FaceSegment>) -> LevelSegments {
        let mut entries = Vec::with_capacity(segments.len());
        let mut loose = Vec::new();
        let mut magnitude = 0.0_f64;
        for segment in segments {
            let coordinates = [segment.ax, segment.ay, segment.bx, segment.by];
            if coordinates.iter().all(|c| c.is_finite()) {
                magnitude = coordinates.iter().fold(magnitude, |m, c| m.max(c.abs()));
                let lower = [segment.ax.min(segment.bx), segment.ay.min(segment.by)];
                let upper = [segment.ax.max(segment.bx), segment.ay.max(segment.by)];
                entries.push(GeomWithData::new(Rectangle::from_corners(lower, upper), segment));
            } else {
                loose.push(segment);
            }
        }
        LevelSegments { index: RTree::bulk_load(entries), loose, magnitude }
    }

    /// The shortest distance from a point with finite coordinates to the segments, leaving out those of
    /// one chain; `f64::MAX` if there is none. This is the minimum that `interpolate_in_face` finds by
    /// looking at every segment: `f64::min` ignores NaN distances and the minimum of a set of values does
    /// not depend on the order in which they are looked at.
    ///
    /// The segments are visited by increasing distance to their bounding boxes. The distance to a
    /// segment is never less than the distance to its bounding box, so the search stops when a bounding
    /// box is further away than the best distance found plus a margin far larger than the rounding
    /// errors of both distances: no segment left can then give a smaller distance.
    fn shortest_distance(&self, x: f64, y: f64, ignore_chain: i32) -> f64 {
        let mut best = f64::MAX;
        for segment in &self.loose {
            if !segment.is_ignored(ignore_chain) {
                best = best.min(segment.distance(x, y));
            }
        }
        let margin = 1e-9 * (1.0 + self.magnitude + x.abs() + y.abs());
        for (entry, box_distance_2) in self.index.nearest_neighbor_iter_with_distance_2([x, y]) {
            if best < f64::MAX && box_distance_2.is_finite() && box_distance_2.sqrt() > best + margin {
                break;
            }
            let segment = &entry.data;
            if !segment.is_ignored(ignore_chain) {
                best = best.min(segment.distance(x, y));
            }
        }
        best
    }
}

/// The levelled lines of one face, by level: base, base + 1/2 (form lines) and base + 1 (other chains).
#[derive(Debug, Clone)]
struct FaceLines {
    /// The segments of each level.
    slots: [LevelSegments; 3],
}

/// The levelled lines of every face of a level solution, indexed once for the helper points (the
/// `formLinesOfFace` list of the C# code, with the chains of each face).
#[derive(Debug, Clone)]
struct FaceLineIndex {
    /// The lines of each face; none for a face without level or without chains, where the
    /// interpolation gives NaN without measuring distances.
    faces: Vec<Option<FaceLines>>,
}

impl FaceLineIndex {
    /// Indexes the levelled lines of every face, as `interpolate_in_face` selects them.
    fn build(solution: &LevelSolution) -> FaceLineIndex {
        let mut form_lines_of_face: Vec<Vec<FaceSegment>> = vec![Vec::new(); solution.face_level.len()];
        for form_line in solution.form_lines.iter().filter(|f| f.has_level) {
            let Some(list) = usize::try_from(form_line.face).ok().and_then(|face| form_lines_of_face.get_mut(face))
            else {
                continue;
            };
            for pair in form_line.line.points.windows(2) {
                list.push(FaceSegment {
                    ax: f64::from(pair[0][0]),
                    ay: f64::from(pair[0][1]),
                    bx: f64::from(pair[1][0]),
                    by: f64::from(pair[1][1]),
                    chain: None,
                });
            }
        }

        let mut faces = Vec::with_capacity(solution.face_level.len());
        for (face, (form_segments, &base_level)) in form_lines_of_face.into_iter().zip(&solution.face_level).enumerate()
        {
            let chains_of_face = solution.chains_of_face.get(face).map_or(&[][..], Vec::as_slice);
            if base_level == NO_LEVEL || chains_of_face.is_empty() {
                faces.push(None);
                continue;
            }
            let (mut base, mut other) = (Vec::new(), Vec::new());
            for &chain_index in chains_of_face {
                let Some(level) = solution.chains.get(chain_index) else { continue };
                if !level.has_level {
                    continue;
                }
                let Some(chain) = solution.network.chains.get(level.chain) else { continue };
                let list = if level.level == base_level { &mut base } else { &mut other };
                let id = i32::try_from(chain_index).ok();
                for pair in chain.points.windows(2) {
                    list.push(FaceSegment { ax: pair[0].x, ay: pair[0].y, bx: pair[1].x, by: pair[1].y, chain: id });
                }
            }
            faces.push(Some(FaceLines {
                slots: [LevelSegments::build(base), LevelSegments::build(form_segments), LevelSegments::build(other)],
            }));
        }
        FaceLineIndex { faces }
    }
}

/// Adds intermediate points on a segment so that consecutive points are no further apart than
/// `DENSIFY_MM` (`TerrainSurface.AddBetween`).
fn add_between(points: &mut Vec<SurfacePoint>, ax: f64, ay: f64, bx: f64, by: f64, z: f64, chain: i32) {
    let length = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
    // The float to int cast saturates in Rust, whereas C# gives a negative count that skips the loop. A
    // non-finite length, or one needing more than `MAX_DENSIFY_PIECES` pieces, adds no points.
    let raw = (length / DENSIFY_MM).ceil();
    if !raw.is_finite() || raw > MAX_DENSIFY_PIECES {
        return;
    }
    let pieces = raw as i32;
    for k in 1..pieces {
        let t = f64::from(k) / f64::from(pieces);
        points.push(SurfacePoint::new(ax + (bx - ax) * t, ay + (by - ay) * t, z, chain, -1));
    }
}

/// True if the three vertices of a triangle are at the same height (`IsFlat`).
#[allow(clippy::float_cmp)]
fn is_flat(t: &[f64; 9]) -> bool {
    t[2] == t[5] && t[5] == t[8]
}

/// Area of a triangle, in square mm.
fn area(t: &[f64; 9]) -> f64 {
    ((t[3] - t[0]) * (t[7] - t[1]) - (t[6] - t[0]) * (t[4] - t[1])).abs() / 2.0
}

/// Distance from a point to a segment (`DistanceToSegment`).
fn distance_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let (dx, dy) = (bx - ax, by - ay);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= 0.0 { 0.0 } else { ((px - ax) * dx + (py - ay) * dy) / length_squared };
    let t = t.clamp(0.0, 1.0);
    let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
    (qx * qx + qy * qy).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane z = x + 2y is reproduced exactly inside the triangulation, NaN outside.
    #[test]
    fn tin_reproduces_a_plane() {
        let mut points = Vec::new();
        for i in 0..5 {
            for j in 0..5 {
                let (x, y) = (f64::from(i), f64::from(j) * 1.3);
                points.push(SurfacePoint::new(x, y, x + 2.0 * y, 0, -1));
            }
        }
        let tin = Tin::build(&points);
        assert_eq!(tin.triangles().len(), 32);
        let (height, slope) = tin.height_and_slope_at(1.7, 2.1);
        assert!((height - (1.7 + 4.2)).abs() < 1e-12);
        assert!((slope - 5.0_f64.sqrt()).abs() < 1e-12);
        assert!(tin.height_at(-1.0, 0.0).is_nan());
        assert!(tin.height_and_slope_at(10.0, 10.0).1.abs() < f64::EPSILON);
    }

    /// The first of several points at the same position keeps its height.
    #[test]
    fn tin_keeps_the_first_duplicate() {
        let points = [
            SurfacePoint::new(0.0, 0.0, 1.0, 0, -1),
            SurfacePoint::new(1.0, 0.0, 1.0, 0, -1),
            SurfacePoint::new(0.0, 1.0, 1.0, 0, -1),
            SurfacePoint::new(0.0, 0.0, 5.0, 0, -1),
        ];
        let tin = Tin::build(&points);
        assert_eq!(tin.triangles().len(), 1);
        assert!((tin.height_at(0.0, 0.0) - 1.0).abs() < 1e-12);
    }

    /// Fewer than three distinct points give an empty triangulation.
    #[test]
    fn tin_of_too_few_points_is_empty() {
        let points = [SurfacePoint::new(0.0, 0.0, 1.0, 0, -1), SurfacePoint::new(0.0, 0.0, 2.0, 0, -1)];
        let tin = Tin::build(&points);
        assert!(tin.triangles().is_empty());
        assert!(tin.height_at(0.0, 0.0).is_nan());
    }

    /// Segments are split into pieces of at most half a millimetre.
    #[test]
    fn add_between_densifies() {
        let mut points = Vec::new();
        add_between(&mut points, 0.0, 0.0, 1.2, 0.0, 3.0, 7);
        assert_eq!(points.len(), 2);
        assert!((points[0].x - 0.4).abs() < 1e-12);
        assert_eq!(points[1].chain, 7);
    }

    /// Non-finite or absurdly long segments add no points instead of billions of them.
    #[test]
    fn add_between_ignores_invalid_segments() {
        let mut points = Vec::new();
        add_between(&mut points, 0.0, 0.0, f64::INFINITY, 0.0, 1.0, 0);
        add_between(&mut points, f64::NAN, 0.0, 1.0, 0.0, 1.0, 0);
        add_between(&mut points, 0.0, f64::NEG_INFINITY, 1.0, 0.0, 1.0, 0);
        add_between(&mut points, 0.0, 0.0, 1e300, 0.0, 1.0, 0);
        add_between(&mut points, 0.0, 0.0, 1e12, 0.0, 1.0, 0);
        assert!(points.is_empty());
        add_between(&mut points, 0.0, 0.0, 0.0, 0.0, 1.0, 0);
        assert!(points.is_empty());
    }

    /// Distance to a segment, inside and beyond its ends.
    #[test]
    fn distance_to_segment_clamps() {
        assert!((distance_to_segment(0.5, 1.0, 0.0, 0.0, 1.0, 0.0) - 1.0).abs() < 1e-12);
        assert!((distance_to_segment(2.0, 0.0, 0.0, 0.0, 1.0, 0.0) - 1.0).abs() < 1e-12);
        assert!((distance_to_segment(3.0, 4.0, 0.0, 0.0, 0.0, 0.0) - 5.0).abs() < 1e-12);
    }

    /// The indexed shortest distance is the same number as the minimum over all segments, also when a
    /// chain is left out and when some segments are not finite.
    #[test]
    fn indexed_shortest_distance_matches_the_scan() {
        let mut segments = Vec::new();
        for k in 0..300 {
            let angle = f64::from(k) * 0.37;
            let (ax, ay) = (f64::from(k % 17) * 3.1, f64::from(k % 23) * 2.3);
            let (bx, by) = (ax + angle.cos() * 2.5, ay + angle.sin() * 2.5);
            segments.push(FaceSegment { ax, ay, bx, by, chain: Some(k % 5) });
        }
        segments.push(FaceSegment { ax: f64::NAN, ay: 0.0, bx: 1.0, by: 1.0, chain: None });
        segments.push(FaceSegment { ax: 0.0, ay: 0.0, bx: f64::INFINITY, by: 1.0, chain: None });
        let indexed = LevelSegments::build(segments.clone());
        for i in -10..60 {
            for j in -10..60 {
                let (x, y) = (f64::from(i) * 0.9, f64::from(j) * 0.8);
                for ignore in [-1, 0, 3] {
                    let scanned = segments
                        .iter()
                        .filter(|s| !s.is_ignored(ignore))
                        .fold(f64::MAX, |best, s| best.min(s.distance(x, y)));
                    assert_eq!(indexed.shortest_distance(x, y, ignore).to_bits(), scanned.to_bits());
                }
            }
        }
        assert_eq!(LevelSegments::build(Vec::new()).shortest_distance(1.0, 2.0, -1).to_bits(), f64::MAX.to_bits());
    }
}
