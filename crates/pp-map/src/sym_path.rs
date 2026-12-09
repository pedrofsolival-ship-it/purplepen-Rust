//! The path of the map model (`MapModel/SymPath.cs`): `PointKind`, `SymPath` and `SymPathWithHoles`, with
//! `Util.BezierFromPoints` of `MapModel/Util.cs`.
//!
//! A path is a sequence of points with their kinds (normal points, corners, dash points and pairs of Bezier
//! control points) and optional start/stop flags. Lengths, points at a length, distances, splitting, segments,
//! joins, offsets, corners, intersections, areas and the shape constructors are ported with the same
//! arithmetic as the C# code (`float` where the C# uses `float`, `double` where it uses `double`).
//!
//! Batch 3 added the drawing entry points: `Draw`, `DrawTransformed`, `Fill*`, `GetPathKey*`, the six
//! `DrawDashed*` methods and the same for `SymPathWithHoles`; they call the graphics target.
//!
//! Differences from the C# class:
//!
//! - an exception becomes an error value or `None` (documented on each function);
//! - `GetHashCode` throws `NotSupportedException` in C#, so neither type implements `Hash`;
//! - where the C# returns `this` (identity transform, no shortening, no offset, a single subpath) the Rust
//!   returns a clone, which is equal (`==`) but not the same object;
//! - the drawing entry points (batch 3) take `&mut dyn GraphicsTarget` and return a `GraphicsResult`; a path is its
//!   own key on a target (`this` in `GetPathKey`), through a [`KeyCell`] that a clone does not copy;
//! - the lazily computed values (flattened points, lengths, maximum miter) are cached in `OnceLock`s, the
//!   equivalent of the `volatile` fields of the C# class.

use pp_dotnet::custom_format;
use pp_dotnet::error::DotNetError;
use pp_graphics::bezier::Bezier;
use pp_graphics::errors::MapUsageException;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::{
    Matrix, PointF, RectangleF, closest_point_on_line_segment, distance, distance_squared, find_control_points,
    find_end_control_point, is_point_on_line_segment, line_segment_intersects_rect, line_segments_intersect_point,
    miter_factor, transform_points,
};
use pp_graphics::graphics_target::{
    GraphicsError, GraphicsKey, GraphicsPathPart, GraphicsPathPartKind, GraphicsResult, GraphicsTarget, KeyCell,
};
use pp_graphics::util::KAPPA;
use std::fmt;
use std::sync::OnceLock;

/// The kind of a point of a path (`PointKind`). `Interpolated` is only used in the flattened points, for a
/// point of a Bezier curve that was interpolated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum PointKind {
    /// An ordinary point of the path.
    #[default]
    Normal = 0,
    /// A control point of a Bezier segment (always two in a row).
    BezierControl = 1,
    /// A corner.
    Corner = 2,
    /// A dash point.
    Dash = 3,
    /// A point created by flattening a Bezier segment.
    Interpolated = 4,
}

/// The error tolerance used to flatten Bezier segments and to find points on the path (`FLATTENAMOUNT`).
pub const FLATTEN_AMOUNT: f32 = 0.01;

/// A distance metric between two points (`SymPath.DistanceMetric`): [`euclid_distance`] or
/// [`bizzarro_distance`].
pub type DistanceMetric = fn(PointF, PointF) -> f64;

/// The flattened form of a path with Bezier segments: no Bezier control points.
#[derive(Debug, Clone)]
struct Flattened {
    /// The points of the flattened path.
    points: Vec<PointF>,
    /// The kinds of the flattened points (`Interpolated` for points created from a Bezier curve).
    kinds: Vec<PointKind>,
    /// The start/stop flags of the flattened segments, `None` when the path has none.
    start_stop: Option<Vec<u8>>,
}

/// A path of straight and Bezier segments (`SymPath`).
#[derive(Debug, Clone)]
pub struct SymPath {
    /// The bounding box of the points (control points included).
    bounding_box: RectangleF,
    /// The points of the path.
    points: Vec<PointF>,
    /// The kind of each point; same length as `points`.
    kinds: Vec<PointKind>,
    /// The start/stop flags (one per segment); `None` when all are zero. A set bit `b` in `flags[k]` means
    /// the segment from `points[k]` to `points[k + 1]` is not present in the set `b`.
    start_stop_flags: Option<Vec<u8>>,
    /// The flattened path, computed on first use (only for paths with Bezier segments).
    flat: OnceLock<Flattened>,
    /// True when the last point was added to close the curve on import (for a round trip on export).
    last_point_synthesized: bool,
    /// True when the path has Bezier segments.
    any_beziers: bool,
    /// True when the last point equals the first.
    is_closed_curve: bool,
    /// True when all points are the same.
    is_zero_length: bool,
    /// The length with the Euclidean metric, computed on first use.
    path_length: OnceLock<f32>,
    /// The length with the "Bizzarro" metric, computed on first use.
    bizzarro_length: OnceLock<f32>,
    /// The maximum miter factor at the corners, computed on first use.
    max_miter: OnceLock<f32>,
    /// The identity of the path as a key of a graphics target (`this` in `GetPathKey`).
    key: KeyCell,
}

/// `Math.Min(float, float)` of .NET: NaN when either is NaN, and -0 below +0.
pub(crate) fn dotnet_min_f32(val1: f32, val2: f32) -> f32 {
    if val1 != val2 {
        if val1.is_nan() || val1 < val2 { val1 } else { val2 }
    } else if val1.is_sign_negative() {
        val1
    } else {
        val2
    }
}

/// `Math.Max(float, float)` of .NET: NaN when either is NaN, and +0 above -0.
pub(crate) fn dotnet_max_f32(val1: f32, val2: f32) -> f32 {
    if val1 != val2 {
        if val1.is_nan() || val2 < val1 { val1 } else { val2 }
    } else if val2.is_sign_negative() {
        val1
    } else {
        val2
    }
}

/// `Math.Min(double, double)` of .NET: NaN when either is NaN, and -0 below +0.
pub(crate) fn dotnet_min_f64(val1: f64, val2: f64) -> f64 {
    if val1 != val2 {
        if val1.is_nan() || val1 < val2 { val1 } else { val2 }
    } else if val1.is_sign_negative() {
        val1
    } else {
        val2
    }
}

/// `Math.Max(double, double)` of .NET: NaN when either is NaN, and +0 above -0.
pub(crate) fn dotnet_max_f64(val1: f64, val2: f64) -> f64 {
    if val1 != val2 {
        if val1.is_nan() || val2 < val1 { val1 } else { val2 }
    } else if val2.is_sign_negative() {
        val1
    } else {
        val2
    }
}

/// The normal Euclidean distance between two points, in `double` (`SymPath.EuclidDistance`).
pub fn euclid_distance(pt1: PointF, pt2: PointF) -> f64 {
    let delta1 = f64::from(pt2.x) - f64::from(pt1.x);
    let delta2 = f64::from(pt2.y) - f64::from(pt1.y);
    (delta1 * delta1 + delta2 * delta2).sqrt()
}

/// The "Bizzarro" distance that OCAD uses for text and dashes along a path: the larger coordinate difference
/// plus half the smaller (`SymPath.BizzarroDistance`).
pub fn bizzarro_distance(point1: PointF, point2: PointF) -> f64 {
    let delta_x = f64::from((point2.x - point1.x).abs());
    let delta_y = f64::from((point2.y - point1.y).abs());
    let big_delta = dotnet_max_f64(delta_x, delta_y);
    let little_delta = dotnet_min_f64(delta_x, delta_y);
    big_delta + little_delta / 2.0
}

/// The angle in degrees, as a `float`, of the vector (`dx`, `dy`) given as `float` differences.
fn angle_degrees(dy: f32, dx: f32) -> f32 {
    (f64::from(dy).atan2(f64::from(dx)) * 360.0 / (std::f64::consts::PI * 2.0)) as f32
}

/// The angle the line makes as it enters point `i`, or NaN if that point is at the beginning. With `is_closed`
/// the points wrap around, and NaN is returned only if all points are the same (`AngleIntoPoint`).
fn angle_into_point(points: &[PointF], i: usize, is_closed: bool) -> f32 {
    let len = points.len() as isize;
    let i = i as isize;
    let mut j = i - 1;
    while j != i {
        if j < 0 {
            if is_closed && i != len - 1 {
                j = len - 1;
            } else {
                break;
            }
        }
        let (pj, pi) = (points[j as usize], points[i as usize]);
        if pj.x != pi.x || pj.y != pi.y {
            return angle_degrees(pi.y - pj.y, pi.x - pj.x);
        }
        j -= 1;
    }
    f32::NAN
}

/// The angle the line makes as it exits point `i`, or NaN if that point is at the end. With `is_closed` the
/// points wrap around, and NaN is returned only if all points are the same (`AngleOutOfPoint`).
fn angle_out_of_point(points: &[PointF], i: usize, is_closed: bool) -> f32 {
    let len = points.len();
    let mut j = i + 1;
    while j != i {
        if j == len {
            if is_closed && i != 0 {
                j = 0;
            } else {
                break;
            }
        }
        let (pj, pi) = (points[j], points[i]);
        if pj.x != pi.x || pj.y != pi.y {
            return angle_degrees(pj.y - pi.y, pj.x - pi.x);
        }
        j += 1;
    }
    f32::NAN
}

/// The tangent angle at point `i` of a point array: the mean of the angles into and out of the point
/// (static `TangentAngleAtPoint`).
fn tangent_angle_at_index(flattened: &[PointF], is_closed: bool, i: usize) -> f32 {
    let mut angle_prev = angle_into_point(flattened, i, is_closed);
    let mut angle_next = angle_out_of_point(flattened, i, is_closed);
    if angle_prev.is_nan() {
        if angle_next.is_nan() { 0.0 } else { angle_next }
    } else if angle_next.is_nan() {
        angle_prev
    } else {
        // Make sure the two angles are within 180 degrees of each other.
        if angle_prev - 180.0 > angle_next {
            angle_prev -= 360.0;
        } else if angle_next - 180.0 > angle_prev {
            angle_next -= 360.0;
        }
        (angle_prev + angle_next) / 2.0
    }
}

/// The perpendicular angle (on the right side) and the subtended angle at point `i` (`GetAnglesAtPoint`).
fn get_angles_at_point(points: &[PointF], i: usize, is_closed: bool) -> (f32, f32) {
    let mut angle_prev = angle_into_point(points, i, is_closed);
    let mut angle_next = angle_out_of_point(points, i, is_closed);
    if angle_prev.is_nan() {
        let perp_angle = if angle_next.is_nan() { 0.0 } else { angle_next - 90.0 };
        (perp_angle, 180.0)
    } else if angle_next.is_nan() {
        (angle_prev - 90.0, 180.0)
    } else {
        // Make sure the two angles are within 180 degrees of each other.
        if angle_prev - 180.0 > angle_next {
            angle_prev -= 360.0;
        } else if angle_next - 180.0 > angle_prev {
            angle_next -= 360.0;
        }
        (((angle_prev + angle_next) / 2.0) - 90.0, 180.0 - (angle_prev - angle_next).abs())
    }
}

/// Offsets points to the right by `offset_amount` (to the left when negative), stretching acute angles at
/// most by `miter_limit` (`OffsetPointsRight`, private in C#; also used by the dashed drawing of batch 3).
pub fn offset_points_right(pts: &[PointF], offset_amount: f32, miter_limit: f32) -> Vec<PointF> {
    let Some((first, last)) = pts.first().zip(pts.last()) else {
        return Vec::new();
    };
    let is_closed = first == last;
    let mut offset_points = Vec::with_capacity(pts.len());
    for (i, pt) in pts.iter().enumerate() {
        let (perp_angle, subtended_angle) = get_angles_at_point(pts, i, is_closed);
        let multiplier = dotnet_min_f32(miter_limit, miter_factor(subtended_angle));
        let distance = multiplier * offset_amount;
        let radians = f64::from(perp_angle) * std::f64::consts::PI / 180.0;
        let dx = (radians.cos() * f64::from(distance)) as f32;
        let dy = (radians.sin() * f64::from(distance)) as f32;
        offset_points.push(PointF::new(pt.x + dx, pt.y + dy));
    }
    offset_points
}

/// Sets a negative zero or tiny negative number to positive zero for the text form (`SanitizeZero`).
fn sanitize_zero(f: f32) -> f32 {
    if f64::from(f) >= -1e-5 && f <= 0.0 { 0.0 } else { f }
}

impl SymPath {
    /// Start/stop flag of the left line of a double line (`DOUBLE_LEFT_STARTSTOPFLAG`).
    pub const DOUBLE_LEFT_STARTSTOPFLAG: u8 = 0x1;
    /// Start/stop flag of the right line of a double line (`DOUBLE_RIGHT_STARTSTOPFLAG`).
    pub const DOUBLE_RIGHT_STARTSTOPFLAG: u8 = 0x2;
    /// Start/stop flag of the main line (`MAIN_STARTSTOPFLAG`).
    pub const MAIN_STARTSTOPFLAG: u8 = 0x4;

    /// Creates a path from normal points, without Beziers (`new SymPath(points)`). At least two points are
    /// required.
    pub fn new(points: &[PointF]) -> Result<SymPath, MapUsageException> {
        SymPath::with_kinds(points, &vec![PointKind::Normal; points.len()])
    }

    /// Creates a path from points and their kinds (`new SymPath(points, kinds)`).
    pub fn with_kinds(points: &[PointF], kinds: &[PointKind]) -> Result<SymPath, MapUsageException> {
        SymPath::with_flags_synthesized(points, kinds, None, false)
    }

    /// Creates a path from points, kinds and start/stop flags (`new SymPath(points, kinds, startStopFlags)`).
    /// The flags are `None` or one per segment (one less than the points); all-zero flags are dropped.
    pub fn with_flags(
        points: &[PointF],
        kinds: &[PointKind],
        start_stop_flags: Option<&[u8]>,
    ) -> Result<SymPath, MapUsageException> {
        SymPath::with_flags_synthesized(points, kinds, start_stop_flags, false)
    }

    /// Creates a path and records whether its last point was added to close it
    /// (`new SymPath(points, kinds, startStopFlags, lastPointSynthesized)`).
    ///
    /// Errors (`MapUsageException`): fewer than two points, kinds or flags of the wrong length, Bezier
    /// control points not in pairs. A control point at either end is an `IndexOutOfRangeException` in C#
    /// and the same `MapUsageException` here.
    pub fn with_flags_synthesized(
        points: &[PointF],
        kinds: &[PointKind],
        start_stop_flags: Option<&[u8]>,
        last_point_synthesized: bool,
    ) -> Result<SymPath, MapUsageException> {
        if points.len() < 2 {
            return Err(MapUsageException::new("Points array must have at least two elements"));
        }
        if points.len() != kinds.len() {
            return Err(MapUsageException::new("points and kinds must have same length"));
        }
        if let Some(flags) = start_stop_flags
            && flags.len() != points.len() - 1
        {
            return Err(MapUsageException::new("start/stop flags must be null or one less in length than points"));
        }
        for i in 0..kinds.len() {
            if kinds[i] == PointKind::BezierControl {
                let previous_bezier = i > 0 && kinds[i - 1] == PointKind::BezierControl;
                let next_bezier = i + 1 < kinds.len() && kinds[i + 1] == PointKind::BezierControl;
                if i == 0 || i + 1 >= kinds.len() || previous_bezier == next_bezier {
                    return Err(MapUsageException::new("exactly two bezier control points must be in sequence"));
                }
            }
        }
        let path = SymPath::build(points.to_vec(), kinds.to_vec(), start_stop_flags.map(<[u8]>::to_vec), false);
        if last_point_synthesized {
            debug_assert!(path.is_closed_curve);
            return Ok(SymPath { last_point_synthesized: true, ..path });
        }
        Ok(path)
    }

    /// Builds a path from arrays already known to be valid (`InitFromPoints` without the checks).
    fn build(
        points: Vec<PointF>,
        kinds: Vec<PointKind>,
        start_stop_flags: Option<Vec<u8>>,
        last_point_synthesized: bool,
    ) -> SymPath {
        // Only keep the start/stop flags if at least one is non-zero.
        let start_stop_flags = start_stop_flags.filter(|flags| flags.iter().any(|&f| f != 0));

        let mut bounding_left = f32::MAX;
        let mut bounding_right = f32::MIN;
        let mut bounding_top = f32::MAX;
        let mut bounding_bottom = f32::MIN;
        let mut is_zero_length = true;
        let first = points.first().copied().unwrap_or_default();
        for pt in &points {
            if pt.x < bounding_left {
                bounding_left = pt.x;
            }
            if pt.x > bounding_right {
                bounding_right = pt.x;
            }
            if pt.y < bounding_top {
                bounding_top = pt.y;
            }
            if pt.y > bounding_bottom {
                bounding_bottom = pt.y;
            }
            if is_zero_length && *pt != first {
                is_zero_length = false;
            }
        }
        let any_beziers = kinds.contains(&PointKind::BezierControl);
        let is_closed_curve = points.last().copied().unwrap_or_default() == first;

        SymPath {
            bounding_box: RectangleF::new(
                bounding_left,
                bounding_top,
                bounding_right - bounding_left,
                bounding_bottom - bounding_top,
            ),
            points,
            kinds,
            start_stop_flags,
            flat: OnceLock::new(),
            last_point_synthesized,
            any_beziers,
            is_closed_curve,
            is_zero_length,
            path_length: OnceLock::new(),
            bizzarro_length: OnceLock::new(),
            max_miter: OnceLock::new(),
            key: KeyCell::default(),
        }
    }

    /// True when the last point equals the first (`IsClosedCurve`).
    pub fn is_closed_curve(&self) -> bool {
        self.is_closed_curve
    }

    /// True when the last point was added to close the curve on import (`LastPointSynthesized`).
    pub fn last_point_synthesized(&self) -> bool {
        self.last_point_synthesized
    }

    /// The points of the path, Bezier control points included (`Points`).
    pub fn points(&self) -> &[PointF] {
        &self.points
    }

    /// The points of the flattened path, without Bezier control points (`FlattenedPoints`).
    pub fn flattened_points(&self) -> &[PointF] {
        self.flat().0
    }

    /// The kind of each point (`PointKinds`).
    pub fn point_kinds(&self) -> &[PointKind] {
        &self.kinds
    }

    /// The start/stop flags, `None` when there are none or all are zero (`StartStopFlags`).
    pub fn start_stop_flags(&self) -> Option<&[u8]> {
        self.start_stop_flags.as_deref()
    }

    /// The bounding box of the points, control points included (`BoundingBox`).
    pub fn bounding_box(&self) -> RectangleF {
        self.bounding_box
    }

    /// The first point (`FirstPoint`).
    pub fn first_point(&self) -> PointF {
        self.points[0]
    }

    /// The last point (`LastPoint`).
    pub fn last_point(&self) -> PointF {
        self.points[self.points.len() - 1]
    }

    /// True when all points are the same (`IsZeroLength`).
    pub fn is_zero_length(&self) -> bool {
        self.is_zero_length
    }

    /// Does nothing (`CheckConstructed`, `internal` in C#).
    pub fn check_constructed(&self) {}

    /// The flattened points, kinds and start/stop flags (`GetFlattenedPoints`): the path itself when it has
    /// no Bezier segments.
    fn flat(&self) -> (&[PointF], &[PointKind], Option<&[u8]>) {
        if !self.any_beziers {
            return (&self.points, &self.kinds, self.start_stop_flags.as_deref());
        }
        let flat = self.flat.get_or_init(|| self.compute_flattened());
        (&flat.points, &flat.kinds, flat.start_stop.as_deref())
    }

    /// Converts the Bezier segments into line segments (the flattening part of `GetFlattenedPoints`).
    fn compute_flattened(&self) -> Flattened {
        let points = &self.points;
        let kinds = &self.kinds;
        let mut new_points: Vec<PointF> = Vec::new();
        let mut new_kinds: Vec<PointKind> = Vec::new();
        let mut new_start_stop: Option<Vec<u8>> = self.start_stop_flags.as_ref().map(|_| Vec::new());

        let mut i_start = 0;
        let mut start_stop = 0u8;
        while i_start < points.len() {
            new_points.push(points[i_start]);
            new_kinds.push(kinds[i_start]);
            if i_start != points.len() - 1
                && let (Some(list), Some(flags)) = (new_start_stop.as_mut(), self.start_stop_flags.as_ref())
            {
                start_stop = flags[i_start];
                list.push(start_stop);
            }

            if i_start + 1 < points.len() && kinds[i_start + 1] == PointKind::BezierControl {
                // Get a Bezier and convert it to lines.
                new_points.pop();
                let bez = Bezier::new(points[i_start], points[i_start + 1], points[i_start + 2], points[i_start + 3]);
                bez.flatten(FLATTEN_AMOUNT, &mut new_points);
                new_points.pop();
                while new_kinds.len() < new_points.len() {
                    new_kinds.push(PointKind::Interpolated);
                    if let Some(list) = new_start_stop.as_mut() {
                        list.push(start_stop);
                    }
                }
                i_start += 3;
            } else {
                i_start += 1;
            }
        }
        Flattened { points: new_points, kinds: new_kinds, start_stop: new_start_stop }
    }

    /// A copy of the path transformed by a matrix; the same path for the identity (`Transform`).
    pub fn transform(&self, mat: &Matrix) -> SymPath {
        if mat.is_identity() {
            return self.clone();
        }
        SymPath::build(
            transform_points(&self.points, mat),
            self.kinds.clone(),
            self.start_stop_flags.clone(),
            self.last_point_synthesized,
        )
    }

    /// True if the path might intersect the rectangle; exact for paths of line segments only, possibly true
    /// without an intersection with Bezier segments (`MayIntersectRect`).
    pub fn may_intersect_rect(&self, rect: RectangleF) -> bool {
        if !self.bounding_box.intersects_with(rect) {
            return false;
        }
        let points = &self.points;
        let mut i = 0;
        while i + 1 < points.len() {
            debug_assert!(self.kinds[i] != PointKind::BezierControl);
            if self.kinds[i + 1] != PointKind::BezierControl {
                // The segment from i to i + 1 is a line.
                if line_segment_intersects_rect(points[i], points[i + 1], rect) {
                    return true;
                }
                i += 1;
            } else {
                // The segment from i to i + 3 is a Bezier.
                let bez = Bezier::new(points[i], points[i + 1], points[i + 2], points[i + 3]);
                if bez.quad_intersects_rectangle(rect) {
                    return true;
                }
                i += 3;
            }
        }
        false
    }

    /// The length of the flattened path with a metric, accumulated in `double` (`ComputeLength`).
    fn compute_length(&self, metric: DistanceMetric) -> f32 {
        let flat = self.flat().0;
        if flat.len() <= 1 {
            return 0.0;
        }
        let mut accumulate = 0.0f64;
        let mut last_point = flat[0];
        for &pt in &flat[1..] {
            accumulate += metric(last_point, pt);
            last_point = pt;
        }
        accumulate as f32
    }

    /// The length of the path, cached (`Length`).
    pub fn length(&self) -> f32 {
        *self.path_length.get_or_init(|| self.compute_length(euclid_distance))
    }

    /// The length of the path with the "Bizzarro" metric, cached (`BizzarroLength`).
    pub fn bizzarro_length(&self) -> f32 {
        *self.bizzarro_length.get_or_init(|| self.compute_length(bizzarro_distance))
    }

    /// The largest distance of a point of the path (control points included) from `point` (`FindMaxDistance`).
    pub fn find_max_distance(&self, point: PointF) -> f32 {
        let mut max_dist = 0.0f64;
        for &pt in &self.points {
            let dist = distance(pt, point);
            if dist > max_dist {
                max_dist = dist;
            }
        }
        max_dist as f32
    }

    /// True when the point is inside the (flattened) path, by the even-odd rule (`IsInside`).
    pub fn is_inside(&self, point: PointF) -> bool {
        if !self.bounding_box.contains_point(point) {
            return false;
        }
        let flat = self.flat().0;
        let mut inside = false;
        let mut j = flat.len() - 1;
        for i in 0..flat.len() {
            let (fi, fj) = (flat[i], flat[j]);
            if ((fi.y > point.y) != (fj.y > point.y))
                && (point.x < (fj.x - fi.x) * (point.y - fi.y) / (fj.y - fi.y) + fi.x)
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    /// The point a given length along the path; the first point for zero or negative lengths, the last point
    /// beyond the end (`PointAtLength`).
    pub fn point_at_length(&self, length: f32) -> PointF {
        self.point_at_length_metric(length, euclid_distance)
    }

    /// [`SymPath::point_at_length`] with the "Bizzarro" metric (`PointAtLengthBizzarro`).
    pub fn point_at_length_bizzarro(&self, length: f32) -> PointF {
        self.point_at_length_metric(length, bizzarro_distance)
    }

    /// [`SymPath::point_at_length`] with a given metric (`PointAtLength(length, metric)`, `internal` in C#).
    pub fn point_at_length_metric(&self, length: f32, metric: DistanceMetric) -> PointF {
        if length <= 0.0 {
            return self.points[0];
        }
        let flat = self.flat().0;
        let mut prev_point = flat[0];
        let mut accumulate = 0.0f64;
        let length64 = f64::from(length);
        for &next_point in &flat[1..] {
            let dist_x = f64::from(next_point.x - prev_point.x);
            let dist_y = f64::from(next_point.y - prev_point.y);
            let dist = metric(next_point, prev_point);
            if accumulate < length64 && accumulate + dist >= length64 {
                let fraction = (length64 - accumulate) / dist;
                return PointF::new(
                    (f64::from(prev_point.x) + dist_x * fraction) as f32,
                    (f64::from(prev_point.y) + dist_y * fraction) as f32,
                );
            }
            prev_point = next_point;
            accumulate += dist;
        }
        // Went beyond the end.
        flat[flat.len() - 1]
    }

    /// A path shorter at the beginning and the end by the given amounts; `None` when nothing is left
    /// (`Shorten`). The C# code returns `this` when nothing is to be shortened (a clone here).
    pub fn shorten(&self, start_distance: f32, end_distance: f32) -> Option<SymPath> {
        self.shorten_metric(start_distance, end_distance, euclid_distance)
    }

    /// [`SymPath::shorten`] with the "Bizzarro" metric (`ShortenBizzarro`).
    pub fn shorten_bizzarro(&self, start_distance: f32, end_distance: f32) -> Option<SymPath> {
        self.shorten_metric(start_distance, end_distance, bizzarro_distance)
    }

    /// [`SymPath::shorten`] with a given metric (`Shorten(start, end, metric)`, `internal` in C#). Also `None`
    /// where the C# code would throw (a split point not found on the path).
    pub fn shorten_metric(&self, start_distance: f32, end_distance: f32, metric: DistanceMetric) -> Option<SymPath> {
        if start_distance <= 0.0 && end_distance <= 0.0 {
            return Some(self.clone()); // No shortening.
        }

        // The end distance becomes the distance from the beginning.
        let mut end_distance = self.compute_length(metric) - end_distance;
        if end_distance <= start_distance {
            return None; // No line left.
        }

        // Split off the first part.
        let new_path = if start_distance > 0.0 {
            let split_point = self.point_at_length_metric(start_distance, metric);
            let (_, after) = self.split(split_point)?;
            end_distance -= start_distance;
            after?
        } else {
            self.clone()
        };

        // Split off the last part.
        if end_distance > 0.0 {
            let split_point = new_path.point_at_length_metric(end_distance, metric);
            new_path.split(split_point)?.0
        } else {
            Some(new_path)
        }
    }

    /// The points at the given successive distances along the path and the angles of the path there; points
    /// before the beginning or beyond the end are placed at the beginning or the end (`FindPointsAlongLine`).
    /// `None` for an empty array of lengths (an exception in C#).
    pub fn find_points_along_line(&self, dash_lengths: &[f32]) -> Option<(Vec<PointF>, Vec<f32>)> {
        self.find_points_along_line_metric(dash_lengths, euclid_distance)
    }

    /// [`SymPath::find_points_along_line`] with the "Bizzarro" metric (`FindPointsAlongLineBizzarro`).
    pub fn find_points_along_line_bizzarro(&self, dash_lengths: &[f32]) -> Option<(Vec<PointF>, Vec<f32>)> {
        self.find_points_along_line_metric(dash_lengths, bizzarro_distance)
    }

    /// [`SymPath::find_points_along_line`] with a given metric (`internal` in C#).
    pub fn find_points_along_line_metric(
        &self,
        dash_lengths: &[f32],
        metric: DistanceMetric,
    ) -> Option<(Vec<PointF>, Vec<f32>)> {
        let mut next_length = f64::from(*dash_lengths.first()?);
        let mut cur_dash = 0usize;
        let mut output_points: Vec<PointF> = Vec::with_capacity(dash_lengths.len());
        let mut output_angles: Vec<f32> = Vec::with_capacity(dash_lengths.len());

        let flat = self.flat().0;
        let mut prev_point = flat[0];
        let mut i = 1;
        while i < flat.len() {
            let next_point = flat[i];
            let dist_x = f64::from(next_point.x - prev_point.x);
            let dist_y = f64::from(next_point.y - prev_point.y);
            let dist = metric(prev_point, next_point);

            if next_length < dist {
                // The desired point is at or beyond prev_point and before next_point.
                let fraction = (next_length / dist).clamp(0.0, 1.0);
                output_points.push(PointF::new(
                    (f64::from(prev_point.x) + dist_x * fraction) as f32,
                    (f64::from(prev_point.y) + dist_y * fraction) as f32,
                ));
                output_angles.push((dist_y.atan2(dist_x) * 360.0 / (std::f64::consts::PI * 2.0)) as f32);

                cur_dash += 1;
                if cur_dash >= dash_lengths.len() {
                    break;
                }
                next_length += f64::from(dash_lengths[cur_dash]);
            } else {
                // The desired point is at or beyond next_point.
                prev_point = next_point;
                next_length -= dist;
                i += 1;
            }
        }

        // Missed the last points: put them at the end.
        let last = flat.len() - 1;
        while output_points.len() < dash_lengths.len() {
            output_points.push(flat[last]);
            output_angles.push(angle_degrees(flat[last].y - flat[last - 1].y, flat[last].x - flat[last - 1].x));
        }
        Some((output_points, output_angles))
    }

    /// The tangent angle in degrees of the path at the point of the path nearest to `pt`
    /// (`TangentAngleAtPoint`).
    pub fn tangent_angle_at_point(&self, pt: PointF) -> f32 {
        let (_, closest_point) = self.distance_from_point(pt);
        let flat = self.flat().0;
        if let Some(index) = flat.iter().position(|&p| p == closest_point) {
            return tangent_angle_at_index(flat, self.is_closed_curve, index);
        }
        for pair in flat.windows(2) {
            if closest_point_on_line_segment(pair[0], pair[1], closest_point) == closest_point {
                return tangent_angle_at_index(&[pair[0], closest_point, pair[1]], false, 1);
            }
        }
        0.0 // Should not get here.
    }

    /// The corner or dash points (`point_kind`) of the path, with the perpendicular angle (on the right side)
    /// and the subtended angle at each; 0 degrees is positive x, 90 degrees positive y. With `ignore_ends` the
    /// end points are never returned. `None` when there is no such point (`FindCornerOrDashPoints`).
    #[allow(clippy::type_complexity)]
    pub fn find_corner_or_dash_points(
        &self,
        point_kind: PointKind,
        ignore_ends: bool,
    ) -> Option<(Vec<PointF>, Vec<f32>, Vec<f32>)> {
        let (first, end) = if ignore_ends { (1, self.points.len() - 1) } else { (0, self.points.len()) };
        let mut pts = Vec::new();
        let mut perp_angles = Vec::new();
        let mut subtended_angles = Vec::new();
        for i in first..end {
            if self.kinds[i] == point_kind {
                let (perp, subtended) = get_angles_at_point(&self.points, i, self.is_closed_curve);
                perp_angles.push(perp);
                subtended_angles.push(subtended);
                pts.push(self.points[i]);
            }
        }
        if pts.is_empty() { None } else { Some((pts, perp_angles, subtended_angles)) }
    }

    /// The maximum miter factor at the corners of the path, at least 1 (`FindMaxMiter`).
    fn find_max_miter(&self) -> f32 {
        match self.find_corner_or_dash_points(PointKind::Corner, true) {
            Some((_, _, subtended_angles)) if !subtended_angles.is_empty() => {
                let mut current_max_miter = 1.0f32;
                for &angle in &subtended_angles {
                    let m = miter_factor(angle);
                    if m > current_max_miter {
                        current_max_miter = m;
                    }
                }
                current_max_miter
            }
            _ => 1.0,
        }
    }

    /// The maximum miter factor at the corners of the path, cached (`MaxMiter`).
    pub fn max_miter(&self) -> f32 {
        *self.max_miter.get_or_init(|| self.find_max_miter())
    }

    /// The distance (always Euclidean) of a point from the path, the closest point on it, and the length along
    /// the path to that point with the metric (private `DistanceFromPoint`).
    fn distance_from_point_metric(&self, test_point: PointF, metric: DistanceMetric) -> (f32, PointF, f32) {
        let mut current_distance = 0.0f32;
        let mut min_dist_sq = f64::INFINITY;
        let mut closest_point = PointF::default();
        let mut distance_along_path = 0.0f32;
        for pair in self.flat().0.windows(2) {
            let closest = closest_point_on_line_segment(pair[0], pair[1], test_point);
            let dist_sq = distance_squared(test_point, closest);
            if dist_sq < min_dist_sq {
                min_dist_sq = dist_sq;
                closest_point = closest;
                distance_along_path = current_distance + metric(pair[0], closest) as f32;
            }
            current_distance += metric(pair[0], pair[1]) as f32;
        }
        (min_dist_sq.sqrt() as f32, closest_point, distance_along_path)
    }

    /// The distance of a point from the path and the closest point on it (`DistanceFromPoint(point, out
    /// closest)`).
    pub fn distance_from_point(&self, test_point: PointF) -> (f32, PointF) {
        let (dist, closest, _) = self.distance_from_point_metric(test_point, euclid_distance);
        (dist, closest)
    }

    /// The distance of a point from the path (`DistanceFromPoint(point)`).
    pub fn distance_from_point_only(&self, test_point: PointF) -> f32 {
        self.distance_from_point(test_point).0
    }

    /// The length along the path to the point of the path nearest to `point` (`LengthToPoint`).
    pub fn length_to_point(&self, point: PointF) -> f32 {
        self.length_to_point_metric(point, euclid_distance)
    }

    /// [`SymPath::length_to_point`] with the "Bizzarro" metric (`LengthToPointBizzarro`).
    pub fn length_to_point_bizzarro(&self, point: PointF) -> f32 {
        self.length_to_point_metric(point, bizzarro_distance)
    }

    /// [`SymPath::length_to_point`] with a given metric (`internal` in C#).
    pub fn length_to_point_metric(&self, point: PointF, metric: DistanceMetric) -> f32 {
        self.distance_from_point_metric(point, metric).2
    }

    /// Finds the straight or Bezier segment that contains a point, as the indexes of its first and last points
    /// in [`SymPath::points`] (`FindSegmentWithPoint`). Both are -1 when the point is not on the path (the C#
    /// code throws an `IndexOutOfRangeException` in that case).
    pub fn find_segment_with_point(&self, point: PointF, error: f32) -> (i32, i32) {
        let (flat_points, flat_kinds, _) = self.flat();
        let mut i_flat = 0usize;
        let mut i_reg = 0usize;
        let mut index_second: Option<usize> = None;
        loop {
            if flat_kinds[i_flat] != PointKind::Interpolated {
                loop {
                    i_reg += 1;
                    match self.kinds.get(i_reg) {
                        Some(PointKind::BezierControl) => continue,
                        Some(_) => break,
                        None => return (-1, -1),
                    }
                }
            }
            if i_flat + 1 < flat_points.len()
                && is_point_on_line_segment(flat_points[i_flat], flat_points[i_flat + 1], point, error)
            {
                index_second = Some(i_reg);
                break;
            }
            i_flat += 1;
            if i_flat >= flat_points.len() {
                break;
            }
        }
        let Some(second) = index_second else {
            return (-1, -1);
        };
        let first = if self.kinds[second - 1] == PointKind::BezierControl { second - 3 } else { second - 1 };
        (i32::try_from(first).unwrap_or(-1), i32::try_from(second).unwrap_or(-1))
    }

    /// Whether this path intersects another, and the intersection points (`Intersects`). The points are
    /// `None` when there is none with a defined location (the C# `null`).
    pub fn intersects(&self, other: &SymPath) -> (bool, Option<Vec<PointF>>) {
        let other_bounding_box = other.bounding_box;
        if !self.bounding_box.intersects_with(other_bounding_box) {
            return (false, None);
        }
        let mut intersects = false;
        let mut intersection_points: Option<Vec<PointF>> = None;
        let other_flattened = other.flattened_points();

        // Compare each line segment to each other line segment.
        for pair in self.flat().0.windows(2) {
            let (pt1, pt2) = (pair[0], pair[1]);
            if !line_segment_intersects_rect(pt1, pt2, other_bounding_box) {
                continue;
            }
            for other_pair in other_flattened.windows(2) {
                let (hit, point) = line_segments_intersect_point(pt1, pt2, other_pair[0], other_pair[1]);
                if hit {
                    intersects = true;
                    if !point.x.is_nan() && !point.y.is_nan() {
                        intersection_points.get_or_insert_with(Vec::new).push(point);
                    }
                }
            }
        }
        (intersects, intersection_points)
    }

    /// Splits the path at a point on it into the part before and the part after (`Split`). A part with fewer
    /// than two points is `None` (the C# `null`). Returns `None` altogether where the C# code throws: the
    /// point is not on the path, or a split Bezier curve does not contain it.
    #[allow(clippy::type_complexity)]
    pub fn split(&self, point: PointF) -> Option<(Option<SymPath>, Option<SymPath>)> {
        let (index_first, index_second) = self.find_segment_with_point(point, FLATTEN_AMOUNT);
        let first = usize::try_from(index_first).ok()?;
        let second = usize::try_from(index_second).ok()?;
        if second <= first {
            return None;
        }
        let length = self.points.len();
        let flags = self.start_stop_flags.as_deref();

        let (pts1, kinds1, flags1, pts2, kinds2, flags2);
        if self.points[first] == point {
            // Splitting at the point `first`.
            pts1 = self.points[..=first].to_vec();
            kinds1 = self.kinds[..=first].to_vec();
            flags1 = flags.map(|f| f[..first].to_vec());
            pts2 = self.points[first..].to_vec();
            kinds2 = self.kinds[first..].to_vec();
            flags2 = flags.map(|f| f[first..length - 1].to_vec());
        } else if self.points[second] == point {
            // Splitting at the point `second`.
            pts1 = self.points[..=second].to_vec();
            kinds1 = self.kinds[..=second].to_vec();
            flags1 = flags.map(|f| f[..second].to_vec());
            pts2 = self.points[second..].to_vec();
            kinds2 = self.kinds[second..].to_vec();
            flags2 = flags.map(|f| f[second..length - 1].to_vec());
        } else if first + 1 == second {
            // Splitting inside a line segment.
            let mut p1 = self.points[..=first].to_vec();
            let mut k1 = self.kinds[..=first].to_vec();
            p1.push(point);
            k1.push(PointKind::Normal);
            let mut p2 = vec![point];
            let mut k2 = vec![PointKind::Normal];
            p2.extend_from_slice(&self.points[second..]);
            k2.extend_from_slice(&self.kinds[second..]);
            (pts1, kinds1, pts2, kinds2) = (p1, k1, p2, k2);
            flags1 = flags.map(|f| f[..=first].to_vec());
            // The last flag of the first part is the first flag of the second part, which is right.
            flags2 = flags.map(|f| f[second - 1..length - 1].to_vec());
        } else {
            // Splitting inside a Bezier segment.
            debug_assert!(first + 3 == second);
            let bez =
                Bezier::new(self.points[first], self.points[first + 1], self.points[first + 2], self.points[first + 3]);
            let (bez1, bez2) = bez.split_at_point(point, FLATTEN_AMOUNT)?;
            let mut p1 = self.points[..=first].to_vec();
            let mut k1 = self.kinds[..=first].to_vec();
            p1.extend_from_slice(&[bez1.control1, bez1.control2, bez1.end2]);
            k1.extend_from_slice(&[PointKind::BezierControl, PointKind::BezierControl, PointKind::Normal]);
            let mut p2 = vec![bez2.end1, bez2.control1, bez2.control2];
            let mut k2 = vec![PointKind::Normal, PointKind::BezierControl, PointKind::BezierControl];
            p2.extend_from_slice(&self.points[second..]);
            k2.extend_from_slice(&self.kinds[second..]);
            (pts1, kinds1, pts2, kinds2) = (p1, k1, p2, k2);
            // Bezier control points always have zero start/stop flags.
            flags1 = flags.map(|f| {
                let mut v = vec![0u8; first + 3];
                v[..=first].copy_from_slice(&f[..=first]);
                v
            });
            flags2 = flags.map(|f| {
                let mut v = vec![0u8; length - second + 2];
                v[3..].copy_from_slice(&f[second..length - 1]);
                v[0] = f[first];
                v
            });
        }

        let path1 = if pts1.len() >= 2 {
            Some(SymPath::with_flags_synthesized(&pts1, &kinds1, flags1.as_deref(), false).ok()?)
        } else {
            None
        };
        let path2 = if pts2.len() >= 2 {
            Some(SymPath::with_flags_synthesized(&pts2, &kinds2, flags2.as_deref(), false).ok()?)
        } else {
            None
        };
        Some((path1, path2))
    }

    /// The part of the path between two points that lie on it, the first before the second; `None` when the
    /// points are in the wrong order or not on the path (`Segment`).
    pub fn segment(&self, pt1: PointF, pt2: PointF) -> Option<SymPath> {
        let (beginning, _end) = self.split(pt2)?;
        let beginning = beginning?;
        // If pt1 is not on the beginning, the points must be in the opposite order.
        if beginning.distance_from_point_only(pt1) >= FLATTEN_AMOUNT {
            return None;
        }
        let (_start, end) = beginning.split(pt1)?;
        end
    }

    /// Joins two paths; the last point of the first must be the first point of the second, and that join
    /// point gets the given kind (`Join`). An error when the resulting kinds are invalid (an exception in C#).
    pub fn join(path1: &SymPath, path2: &SymPath, kind: PointKind) -> Result<SymPath, MapUsageException> {
        debug_assert!(path1.last_point() == path2.first_point());
        let length = path1.points.len();
        let mut points = path1.points.clone();
        points.extend_from_slice(&path2.points[1..]);
        let mut kinds = path1.kinds.clone();
        kinds.extend_from_slice(&path2.kinds[1..]);
        kinds[length - 1] = kind;

        let mut start_stop_flags = None;
        if path1.start_stop_flags.is_some() || path2.start_stop_flags.is_some() {
            let mut flags = vec![0u8; points.len() - 1];
            if let Some(f1) = &path1.start_stop_flags {
                flags[..f1.len()].copy_from_slice(f1);
            }
            if let Some(f2) = &path2.start_stop_flags {
                flags[length - 1..length - 1 + f2.len()].copy_from_slice(f2);
            }
            start_stop_flags = Some(flags);
        }
        SymPath::with_flags_synthesized(&points, &kinds, start_stop_flags.as_deref(), false)
    }

    /// The path offset to the right by `offset_amount` (to the left when negative), made of straight segments
    /// only; `miter_limit` limits how far an acute angle stretches (`OffsetRight`).
    pub fn offset_right(&self, offset_amount: f32, miter_limit: f32) -> SymPath {
        if offset_amount == 0.0 {
            return self.clone();
        }
        let (flat_points, flat_kinds, flat_start_stop) = self.flat();
        let offset_pts = offset_points_right(flat_points, offset_amount, miter_limit);
        SymPath::build(offset_pts, flat_kinds.to_vec(), flat_start_stop.map(<[u8]>::to_vec), false)
    }

    /// The lengths of the pieces of the path between corner and dash points, and the kinds of the points that
    /// delimit them (one more than the lengths; the ends count as corners) (`GetCornerAndDashPointDistances`).
    pub fn get_corner_and_dash_point_distances(&self) -> (Vec<f32>, Vec<PointKind>) {
        self.get_corner_and_dash_point_distances_metric(euclid_distance)
    }

    /// [`SymPath::get_corner_and_dash_point_distances`] with the "Bizzarro" metric
    /// (`GetCornerAndDashPointDistancesBizzarro`).
    pub fn get_corner_and_dash_point_distances_bizzarro(&self) -> (Vec<f32>, Vec<PointKind>) {
        self.get_corner_and_dash_point_distances_metric(bizzarro_distance)
    }

    /// [`SymPath::get_corner_and_dash_point_distances`] with a given metric (`internal` in C#).
    pub fn get_corner_and_dash_point_distances_metric(&self, metric: DistanceMetric) -> (Vec<f32>, Vec<PointKind>) {
        let mut distances: Vec<f32> = Vec::new();
        let mut point_kinds: Vec<PointKind> = vec![PointKind::Corner];
        let (flat_points, flat_kinds, _) = self.flat();
        let mut accumulate = 0.0f64;
        let mut last_point = flat_points[0];
        for (i, &pt) in flat_points.iter().enumerate() {
            if i > 0 {
                accumulate += metric(last_point, pt);
            }
            if (i != 0 && flat_kinds[i] == PointKind::Corner) || i == flat_points.len() - 1 {
                distances.push(accumulate as f32);
                accumulate = 0.0;
                point_kinds.push(PointKind::Corner);
            } else if i != 0 && flat_kinds[i] == PointKind::Dash {
                distances.push(accumulate as f32);
                accumulate = 0.0;
                point_kinds.push(PointKind::Dash);
            }
            last_point = pt;
        }
        (distances, point_kinds)
    }

    /// The subpaths for one start/stop flag bit (`flag_position` must be a single bit); the whole path when it
    /// has no start/stop flags or none with that bit (a clone where the C# returns `this`). The subpaths have
    /// no start/stop flags (`GetSubpaths`).
    pub fn get_subpaths(&self, flag_position: u8) -> Vec<SymPath> {
        debug_assert!(flag_position != 0 && (flag_position & (flag_position.wrapping_sub(1))) == 0);
        let Some(flags) = self.start_stop_flags.as_deref() else {
            return vec![self.clone()];
        };

        // Count the subpaths, and check if the only subpath is the whole path.
        let mut sub_path_count = 0;
        let mut any_set_bits = false;
        let mut previous_bit = true;
        for (i, &flag) in flags.iter().enumerate() {
            if self.kinds[i] == PointKind::BezierControl {
                continue; // Skip Bezier points.
            }
            let current_bit = (flag & flag_position) != 0;
            if current_bit {
                any_set_bits = true;
            } else if previous_bit {
                sub_path_count += 1; // The beginning of a subpath.
            }
            previous_bit = current_bit;
        }

        if !any_set_bits {
            // The only subpath is the whole path.
            debug_assert!(sub_path_count == 1);
            return vec![self.clone()];
        }
        if sub_path_count == 0 {
            return Vec::new(); // No subpath (all bits were set).
        }

        let mut result = Vec::with_capacity(sub_path_count);
        let mut start_location = 0;
        previous_bit = true;
        for i in 0..self.points.len() {
            if self.kinds[i] == PointKind::BezierControl {
                continue; // Skip Bezier points.
            }
            let current_bit = i == flags.len() || (flags[i] & flag_position) != 0;
            if previous_bit && !current_bit {
                // The beginning of a subpath.
                start_location = i;
            } else if current_bit && !previous_bit {
                // The end of a subpath.
                if let Ok(path) = SymPath::with_kinds(&self.points[start_location..=i], &self.kinds[start_location..=i])
                {
                    result.push(path);
                }
            }
            previous_bit = current_bit;
        }
        result
    }

    /// The area of a closed path (`Area`).
    pub fn area(&self) -> f32 {
        debug_assert!(self.is_closed_curve);
        let mut sum = 0.0f64;
        for pair in self.flat().0.windows(2) {
            sum += (f64::from(pair[0].x) * f64::from(pair[1].y)) - (f64::from(pair[0].y) * f64::from(pair[1].x));
        }
        (sum.abs() / 2.0) as f32
    }

    /// The centroid of the area bounded by the path (`AreaCentroid`).
    pub fn area_centroid(&self) -> PointF {
        let flat = self.flat().0;
        let mut sum = 0.0f64;
        let mut centroid_x = 0.0f64;
        let mut centroid_y = 0.0f64;
        let limit = if self.is_closed_curve { flat.len() - 1 } else { flat.len() };
        for i in 0..limit {
            let next = flat[(i + 1) % flat.len()];
            let (x0, x1) = (f64::from(flat[i].x), f64::from(next.x));
            let (y0, y1) = (f64::from(flat[i].y), f64::from(next.y));
            let a = (x0 * y1) - (y0 * x1);
            sum += a;
            centroid_x += (x0 + x1) * a;
            centroid_y += (y0 + y1) * a;
        }
        sum /= 2.0;
        centroid_x /= sum * 6.0;
        centroid_y /= sum * 6.0;
        PointF::new(centroid_x as f32, centroid_y as f32)
    }

    /// A closed Bezier path that is the ellipse inside the rectangle (`CreateEllipsePath`).
    pub fn create_ellipse_path(bounding_rect: RectangleF) -> SymPath {
        let r = bounding_rect;
        let mid_x = (r.left() + r.right()) / 2.0;
        let mid_y = (r.top() + r.bottom()) / 2.0;
        let alpha_x = KAPPA / 2.0 * r.width;
        let alpha_y = KAPPA / 2.0 * r.height;
        let pts = vec![
            PointF::new(mid_x, r.top()),
            PointF::new(mid_x - alpha_x, r.top()),
            PointF::new(r.left(), mid_y - alpha_y),
            PointF::new(r.left(), mid_y),
            PointF::new(r.left(), mid_y + alpha_y),
            PointF::new(mid_x - alpha_x, r.bottom()),
            PointF::new(mid_x, r.bottom()),
            PointF::new(mid_x + alpha_x, r.bottom()),
            PointF::new(r.right(), mid_y + alpha_y),
            PointF::new(r.right(), mid_y),
            PointF::new(r.right(), mid_y - alpha_y),
            PointF::new(mid_x + alpha_x, r.top()),
            PointF::new(mid_x, r.top()),
        ];
        SymPath::build(pts, bezier_kinds(4), None, false)
    }

    /// A part of a circular arc; the angles are in degrees (`CreateArcPath`). An `ArgumentException` for a
    /// start angle outside [0, 360) or a sweep angle outside [0, 360]. `Ok(None)` is the C# `null` (for
    /// example a zero sweep); it also stands for the `NullReferenceException` the C# would raise if the start
    /// point could not be split off (not reachable with valid angles).
    #[allow(clippy::manual_range_contains)]
    pub fn create_arc_path(
        center: PointF,
        radius: f32,
        start_angle: f64,
        sweep_angle: f64,
    ) -> Result<Option<SymPath>, DotNetError> {
        // Written as in C#: a NaN angle passes both checks.
        if start_angle < 0.0 || start_angle >= 360.0 {
            return Err(DotNetError::Argument("startAngle must be >=0 and <360".to_string()));
        }
        if sweep_angle < 0.0 || sweep_angle > 360.0 {
            return Err(DotNetError::Argument("sweepAngle must be >=0 and <=360".to_string()));
        }
        let (cx, cy) = (center.x, center.y);
        let alpha = KAPPA * radius;

        // A Bezier path that starts at angle 0 and wraps the circle twice.
        let quarter = [
            PointF::new(cx + radius, cy),
            PointF::new(cx + radius, cy + alpha),
            PointF::new(cx + alpha, cy + radius),
            PointF::new(cx, cy + radius),
            PointF::new(cx - alpha, cy + radius),
            PointF::new(cx - radius, cy + alpha),
            PointF::new(cx - radius, cy),
            PointF::new(cx - radius, cy - alpha),
            PointF::new(cx - alpha, cy - radius),
            PointF::new(cx, cy - radius),
            PointF::new(cx + alpha, cy - radius),
            PointF::new(cx + radius, cy - alpha),
        ];
        let mut pts: Vec<PointF> = Vec::with_capacity(25);
        pts.extend_from_slice(&quarter);
        pts.extend_from_slice(&quarter);
        pts.push(PointF::new(cx + radius, cy));
        let double_circle = SymPath::build(pts, bezier_kinds(8), None, false);

        // Split the double circle at the start and sweep values.
        let length = f64::from(double_circle.length());
        let length_to_first = (start_angle / 720.0) * length;
        let length_to_second = ((start_angle + sweep_angle) / 720.0) * length;
        let first_point = double_circle.point_at_length(length_to_first as f32);
        let second_point = double_circle.point_at_length(length_to_second as f32);
        let Some((_, Some(split_after_first))) = double_circle.split(first_point) else {
            return Ok(None);
        };
        Ok(split_after_first.split(second_point).and_then(|(result, _)| result))
    }

    /// A closed rectangle path of corner points (`CreateRectanglePath`).
    pub fn create_rectangle_path(rect: RectangleF) -> SymPath {
        SymPath::build(rectangle_points(rect), vec![PointKind::Corner; 5], None, false)
    }

    /// A rectangle path rotated by `angle` degrees around the point (left, bottom) of the rectangle
    /// (`CreateRotatedRectanglePath`).
    pub fn create_rotated_rectangle_path(rect: RectangleF, angle: f32) -> SymPath {
        let mut transform = Matrix::new();
        transform.rotate_at(angle, PointF::new(rect.left(), rect.bottom()));
        let pts = transform_points(&rectangle_points(rect), &transform);
        SymPath::build(pts, vec![PointKind::Corner; 5], None, false)
    }

    /// A rectangle or a rounded rectangle path; the corner radius is limited to half the width and height
    /// (`CreateRoundedRectangle`).
    pub fn create_rounded_rectangle(rect: RectangleF, corner_radius: f32) -> SymPath {
        let (width, height) = (rect.width, rect.height);
        let mut corner_radius = corner_radius;
        if width < corner_radius * 2.0 {
            corner_radius = width / 2.0;
        }
        if height < corner_radius * 2.0 {
            corner_radius = height / 2.0;
        }

        use PointKind::{BezierControl as B, Corner as C, Normal as N};
        let (kinds, mut pathpts): (Vec<PointKind>, Vec<PointF>);
        if width == 0.0 {
            kinds = vec![C, C];
            pathpts = vec![PointF::new(0.0, 0.0), PointF::new(0.0, height)];
        } else if height == 0.0 {
            kinds = vec![C, C];
            pathpts = vec![PointF::new(0.0, 0.0), PointF::new(width, 0.0)];
        } else if corner_radius == 0.0 {
            kinds = vec![C; 5];
            pathpts = vec![
                PointF::new(0.0, 0.0),
                PointF::new(0.0, height),
                PointF::new(width, height),
                PointF::new(width, 0.0),
                PointF::new(0.0, 0.0),
            ];
        } else {
            kinds = vec![N, N, B, B, N, N, B, B, N, N, B, B, N, N, B, B, N];
            let k = (1.0 - KAPPA) * corner_radius;
            pathpts = vec![
                PointF::new(corner_radius, 0.0),
                PointF::new(width - corner_radius, 0.0),
                PointF::new(width - k, 0.0),
                PointF::new(width, k),
                PointF::new(width, corner_radius),
                PointF::new(width, height - corner_radius),
                PointF::new(width, height - k),
                PointF::new(width - k, height),
                PointF::new(width - corner_radius, height),
                PointF::new(corner_radius, height),
                PointF::new(k, height),
                PointF::new(0.0, height - k),
                PointF::new(0.0, height - corner_radius),
                PointF::new(0.0, corner_radius),
                PointF::new(0.0, k),
                PointF::new(k, 0.0),
                PointF::new(corner_radius, 0.0),
            ];
        }

        // Offset the points.
        for pt in &mut pathpts {
            pt.x += rect.x;
            pt.y += rect.y;
        }
        SymPath::build(pathpts, kinds, None, false)
    }
}

/// The kinds of a closed path of `segments` Bezier segments: N B B N B B ... N.
fn bezier_kinds(segments: usize) -> Vec<PointKind> {
    let mut kinds = Vec::with_capacity(segments * 3 + 1);
    for _ in 0..segments {
        kinds.extend_from_slice(&[PointKind::Normal, PointKind::BezierControl, PointKind::BezierControl]);
    }
    kinds.push(PointKind::Normal);
    kinds
}

/// The five points of a closed rectangle: top left, top right, bottom right, bottom left, top left.
fn rectangle_points(rect: RectangleF) -> Vec<PointF> {
    vec![
        PointF::new(rect.left(), rect.top()),
        PointF::new(rect.right(), rect.top()),
        PointF::new(rect.right(), rect.bottom()),
        PointF::new(rect.left(), rect.bottom()),
        PointF::new(rect.left(), rect.top()),
    ]
}

/// A smooth Bezier path through the points (`Util.BezierFromPoints` of `MapModel/Util.cs`); a path of normal
/// points for two points or fewer. An error for fewer than two points (an exception in C#).
pub fn bezier_from_points(points: &[PointF]) -> Result<SymPath, MapUsageException> {
    let length = points.len();
    if length <= 2 {
        return SymPath::new(points);
    }
    let size = length + (length - 1) * 2;
    let mut newpts = vec![PointF::default(); size];
    let mut kinds = vec![PointKind::Normal; size];

    // Find the control points for all but the ends.
    for i in 1..length - 1 {
        newpts[i * 3] = points[i];
        kinds[i * 3] = PointKind::Normal;
        let (c1, c2) = find_control_points(points[i - 1], points[i], points[i + 1]);
        newpts[i * 3 - 1] = c1;
        newpts[i * 3 + 1] = c2;
        kinds[i * 3 - 1] = PointKind::BezierControl;
        kinds[i * 3 + 1] = PointKind::BezierControl;
    }

    let last = (length - 1) * 3;
    newpts[0] = points[0];
    newpts[last] = points[length - 1];
    kinds[0] = PointKind::Normal;
    kinds[last] = PointKind::Normal;

    if points[0] == points[length - 1] {
        // Closed curve.
        let (c1, c2) = find_control_points(points[length - 2], points[0], points[1]);
        newpts[last - 1] = c1;
        newpts[1] = c2;
    } else {
        // Open curve.
        newpts[1] = find_end_control_point(points[0], points[1], newpts[2]);
        newpts[last - 1] = find_end_control_point(points[length - 1], points[length - 2], newpts[last - 2]);
    }
    kinds[last - 1] = PointKind::BezierControl;
    kinds[1] = PointKind::BezierControl;
    kinds[size - 1] = PointKind::Normal;

    SymPath::with_kinds(&newpts, &kinds)
}

/// The drawing entry points of `SymPath` (batch 3): they call the graphics target.
impl SymPath {
    /// Draws the path with a pen (`Draw`).
    pub fn draw(&self, g: &mut dyn GraphicsTarget, pen_key: GraphicsKey) -> GraphicsResult<()> {
        self.draw_core(g, pen_key, &self.points)
    }

    /// Draws the path transformed by a matrix, with the pen width untransformed (`DrawTransformed`).
    pub fn draw_transformed(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        transform: &Matrix,
    ) -> GraphicsResult<()> {
        let points_xform = transform_points(&self.points, transform);
        self.draw_core(g, pen_key, &points_xform)
    }

    /// Draws the given points (the path points, possibly transformed) as a polygon, a polyline or a path.
    fn draw_core(&self, g: &mut dyn GraphicsTarget, pen_key: GraphicsKey, points: &[PointF]) -> GraphicsResult<()> {
        if !self.any_beziers {
            if self.is_closed_curve { g.draw_polygon(pen_key, points) } else { g.draw_polyline(pen_key, points) }
        } else {
            let part_list = self.get_path_part_list_core(points, None, None);
            g.draw_path_parts(pen_key, &part_list)
        }
    }

    /// Fills the path with a brush (`Fill`).
    pub fn fill(&self, g: &mut dyn GraphicsTarget, brush_key: GraphicsKey) -> GraphicsResult<()> {
        self.fill_core(g, brush_key, &self.points, None, None)
    }

    /// Fills the path transformed by a matrix (`FillTransformed`).
    pub fn fill_transformed(
        &self,
        g: &mut dyn GraphicsTarget,
        brush_key: GraphicsKey,
        transform: &Matrix,
    ) -> GraphicsResult<()> {
        self.fill_transformed_with_holes(g, brush_key, transform, None)
    }

    /// Fills the path with holes (`FillWithHoles`).
    pub fn fill_with_holes(
        &self,
        g: &mut dyn GraphicsTarget,
        brush_key: GraphicsKey,
        holes: Option<&[SymPath]>,
    ) -> GraphicsResult<()> {
        let hole_points: Option<Vec<Vec<PointF>>> = holes.map(|h| h.iter().map(|p| p.points.clone()).collect());
        self.fill_core(g, brush_key, &self.points, holes, hole_points.as_deref())
    }

    /// Fills the path with holes, all transformed by a matrix (`FillTransformedWithHoles`).
    pub fn fill_transformed_with_holes(
        &self,
        g: &mut dyn GraphicsTarget,
        brush_key: GraphicsKey,
        transform: &Matrix,
        holes: Option<&[SymPath]>,
    ) -> GraphicsResult<()> {
        let points_xform = transform_points(&self.points, transform);
        let hole_points: Option<Vec<Vec<PointF>>> =
            holes.map(|h| h.iter().map(|p| transform_points(&p.points, transform)).collect());
        self.fill_core(g, brush_key, &points_xform, holes, hole_points.as_deref())
    }

    /// Fills the given points, with the holes given as paths (for their kinds) and as points (`FillCore`).
    fn fill_core(
        &self,
        g: &mut dyn GraphicsTarget,
        brush_key: GraphicsKey,
        points: &[PointF],
        holes: Option<&[SymPath]>,
        hole_points: Option<&[Vec<PointF>]>,
    ) -> GraphicsResult<()> {
        if self.any_beziers || holes.is_some() {
            let part_list = self.get_path_part_list_core(points, holes, hole_points);
            g.fill_path_parts(brush_key, &part_list, AreaFillMode::Alternate)
        } else {
            // One simple line. Fill it in directly.
            g.fill_polygon(brush_key, points, AreaFillMode::Alternate)
        }
    }

    /// The key of the path on a target, creating the path there when needed (`GetPathKey`); the path itself is
    /// the key.
    pub fn get_path_key(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        self.get_path_key_core(g, self.key.key(), &self.points, None, None)
    }

    /// The key of the path with holes under a given key, creating the path on the target when needed
    /// (`GetPathKeyWithHoles`).
    pub fn get_path_key_with_holes(
        &self,
        g: &mut dyn GraphicsTarget,
        path_key: GraphicsKey,
        holes: Option<&[SymPath]>,
    ) -> GraphicsResult<GraphicsKey> {
        match holes {
            None => self.get_path_key_core(g, path_key, &self.points, None, None),
            Some(h) => {
                let hole_points: Vec<Vec<PointF>> = h.iter().map(|p| p.points.clone()).collect();
                self.get_path_key_core(g, path_key, &self.points, Some(h), Some(&hole_points))
            }
        }
    }

    /// Adds the parts of a path to a part list (`AddToPathPartList`): a start, then runs of lines or Bezier
    /// segments, then a close when asked or when the path is a closed curve.
    fn add_to_path_part_list(
        part_list: &mut Vec<GraphicsPathPart>,
        path: &SymPath,
        points: &[PointF],
        always_close: bool,
    ) {
        part_list.push(GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![points[0]]));

        if !path.any_beziers {
            part_list.push(GraphicsPathPart::new(GraphicsPathPartKind::Lines, points[1..].to_vec()));
        } else {
            let mut i_start = 1;
            while i_start < points.len() {
                // First, scan ahead to find the number of points we can draw in a single call.
                let scanning_bezier = path.kinds[i_start] == PointKind::BezierControl;
                let mut i_end = i_start;
                while i_end < points.len() {
                    let kind = path.kinds[i_end];

                    // Check for switch between bezier/non-bezier.
                    if !scanning_bezier && kind == PointKind::BezierControl {
                        break;
                    }
                    if scanning_bezier && (i_end - i_start + 1) % 3 != 0 && kind != PointKind::BezierControl {
                        break;
                    }
                    i_end += 1;
                }

                // Now we can add a component from i_start to i_end, where i_end is just beyond the last point.
                if i_end > i_start {
                    let kind =
                        if scanning_bezier { GraphicsPathPartKind::Beziers } else { GraphicsPathPartKind::Lines };
                    part_list.push(GraphicsPathPart::new(kind, points[i_start..i_end].to_vec()));
                }

                // Advance i_start for the next component.
                i_start = i_end;
            }
        }

        if always_close || path.is_closed_curve {
            part_list.push(GraphicsPathPart::new(GraphicsPathPartKind::Close, Vec::new()));
        }
    }

    /// Creates the path on the target under the key when it is not there, and returns the key
    /// (`GetPathKeyCore`).
    fn get_path_key_core(
        &self,
        g: &mut dyn GraphicsTarget,
        path_key: GraphicsKey,
        points: &[PointF],
        holes: Option<&[SymPath]>,
        hole_points: Option<&[Vec<PointF>]>,
    ) -> GraphicsResult<GraphicsKey> {
        if g.has_path(path_key)? {
            return Ok(path_key);
        }
        let part_list = self.get_path_part_list_core(points, holes, hole_points);
        g.create_path(path_key, &part_list, AreaFillMode::Alternate)?;
        Ok(path_key)
    }

    /// The parts of the path and its holes (`GetPathPartListCore`).
    fn get_path_part_list_core(
        &self,
        points: &[PointF],
        holes: Option<&[SymPath]>,
        hole_points: Option<&[Vec<PointF>]>,
    ) -> Vec<GraphicsPathPart> {
        let mut part_list = Vec::new();
        SymPath::add_to_path_part_list(&mut part_list, self, points, holes.is_some());
        if let (Some(holes), Some(hole_points)) = (holes, hole_points) {
            for (hole, pts) in holes.iter().zip(hole_points) {
                SymPath::add_to_path_part_list(&mut part_list, hole, pts, true);
            }
        }
        part_list
    }

    /// Draws a dashed line with a distance metric (`DrawDashed`, `internal` in C#). `dash_lengths` holds the
    /// dash and gap lengths of the whole line, wrapping around at the end; `offset_to_start` is how far into
    /// them to start.
    pub fn draw_dashed_metric(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        dash_lengths: &[f32],
        offset_to_start: f32,
        metric: DistanceMetric,
    ) -> GraphicsResult<()> {
        self.draw_dashed_core(g, pen_key, dash_lengths, offset_to_start, metric, 0.0, 1.0)
    }

    /// Draws a dashed line with the Euclidean metric (`DrawDashed`).
    pub fn draw_dashed(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        dash_lengths: &[f32],
        offset_to_start: f32,
    ) -> GraphicsResult<()> {
        self.draw_dashed_core(g, pen_key, dash_lengths, offset_to_start, euclid_distance, 0.0, 1.0)
    }

    /// Draws a dashed line with the Bizzarro metric (`DrawDashedBizzarro`).
    pub fn draw_dashed_bizzarro(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        dash_lengths: &[f32],
        offset_to_start: f32,
    ) -> GraphicsResult<()> {
        self.draw_dashed_core(g, pen_key, dash_lengths, offset_to_start, bizzarro_distance, 0.0, 1.0)
    }

    /// Draws a dashed line offset to the right, with a distance metric (`DrawDashedOffset`, `internal` in C#).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_dashed_offset_metric(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        dash_lengths: &[f32],
        offset_to_start: f32,
        offset_right: f32,
        miter_limit: f32,
        metric: DistanceMetric,
    ) -> GraphicsResult<()> {
        self.draw_dashed_core(g, pen_key, dash_lengths, offset_to_start, metric, offset_right, miter_limit)
    }

    /// Draws a dashed line offset to the right, with the Euclidean metric (`DrawDashedOffset`).
    pub fn draw_dashed_offset(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        dash_lengths: &[f32],
        offset_to_start: f32,
        offset_right: f32,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        self.draw_dashed_core(g, pen_key, dash_lengths, offset_to_start, euclid_distance, offset_right, miter_limit)
    }

    /// Draws a dashed line offset to the right, with the Bizzarro metric (`DrawDashedOffsetBizzarro`).
    pub fn draw_dashed_offset_bizzarro(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        dash_lengths: &[f32],
        offset_to_start: f32,
        offset_right: f32,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        self.draw_dashed_core(g, pen_key, dash_lengths, offset_to_start, bizzarro_distance, offset_right, miter_limit)
    }

    /// Walks the flattened path and draws a polyline for each dash (`DrawDashedCore`). An empty dash list is an
    /// error (the C# code throws `IndexOutOfRangeException`).
    #[allow(clippy::too_many_arguments)]
    fn draw_dashed_core(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        dash_lengths: &[f32],
        mut offset_to_start: f32,
        metric: DistanceMetric,
        offset_right: f32,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let Some(first_length) = dash_lengths.first() else {
            return Err(GraphicsError::InvalidOperation("The dash lengths are empty".to_string()));
        };
        let mut next_length = f64::from(*first_length); // distance to next dash beginning/end
        let mut cur_dash = 0usize; // current index into the dash lengths
        let mut in_drawn_part = true; // true=in a drawn part, false=in a gap part

        // Consume offset_to_start.
        while f64::from(offset_to_start) >= next_length && offset_to_start > 0.0 {
            offset_to_start -= next_length as f32;
            cur_dash += 1;
            if cur_dash >= dash_lengths.len() {
                cur_dash = 0;
            }
            next_length = f64::from(dash_lengths[cur_dash]);
            in_drawn_part = !in_drawn_part;
        }
        next_length -= f64::from(offset_to_start);

        // Set up the loop.
        let (flat_points, _, _) = self.flat();
        if flat_points.is_empty() {
            return Ok(());
        }
        let mut prev_point = flat_points[0]; // previous point being processed
        let mut last_dash_end = prev_point; // point that was the last beginning/end of a dash
        let mut last_dash_end_index = 1usize; // index into the flat points just beyond that
        let mut i = 1usize; // index of the current point being processed

        while i < flat_points.len() {
            // compute distance from prev_point to next_point
            let next_point = flat_points[i];
            let dist_x = f64::from(next_point.x - prev_point.x);
            let dist_y = f64::from(next_point.y - prev_point.y);
            let dist = metric(next_point, prev_point);

            if next_length < dist {
                // desired point is at or beyond prev_point and before next_point.
                let fraction = next_length / dist; // percent between prev_point and desired point.
                let pt = PointF::new(
                    (f64::from(prev_point.x) + dist_x * fraction) as f32,
                    (f64::from(prev_point.y) + dist_y * fraction) as f32,
                );

                // pt is the beginning or end of a dash.
                if in_drawn_part {
                    // Draw the dash. The start point is last_dash_end, the end point is pt and the
                    // intermediate points are indexed last_dash_end_index ... i - 1.
                    let mut pts = Vec::with_capacity(2 + i.saturating_sub(last_dash_end_index));
                    pts.push(last_dash_end);
                    if i > last_dash_end_index {
                        pts.extend_from_slice(&flat_points[last_dash_end_index..i]);
                    }
                    pts.push(pt);
                    if offset_right != 0.0 {
                        pts = offset_points_right(&pts, offset_right, miter_limit);
                    }
                    g.draw_polyline(pen_key, &pts)?;
                }

                // update last_dash_end with the current point
                last_dash_end = pt;
                last_dash_end_index = i;
                in_drawn_part = !in_drawn_part;

                // find distance to next dash beginning/end
                cur_dash += 1;
                if cur_dash >= dash_lengths.len() {
                    cur_dash = 0;
                }
                next_length += f64::from(dash_lengths[cur_dash]);
            } else {
                // desired point is at or beyond next_point
                prev_point = next_point;
                next_length -= dist;
                i += 1;
            }
        }

        if in_drawn_part {
            // Draw the last dash.
            let mut pts = vec![last_dash_end];
            if flat_points.len() > last_dash_end_index {
                pts.extend_from_slice(&flat_points[last_dash_end_index..]);
            }
            if offset_right != 0.0 {
                pts = offset_points_right(&pts, offset_right, miter_limit);
            }
            g.draw_polyline(pen_key, &pts)?;
        }
        Ok(())
    }
}

impl PartialEq for SymPath {
    /// `SymPath.Equals`: the same points, kinds, start/stop flags and `LastPointSynthesized`.
    fn eq(&self, other: &SymPath) -> bool {
        if other.points.len() != self.points.len() || other.last_point_synthesized != self.last_point_synthesized {
            return false;
        }
        if other.start_stop_flags.is_none() != self.start_stop_flags.is_none() {
            return false;
        }
        for i in 0..self.points.len() {
            if other.points[i] != self.points[i] || other.kinds[i] != self.kinds[i] {
                return false;
            }
            if let (Some(mine), Some(theirs)) = (&self.start_stop_flags, &other.start_stop_flags)
                && i < mine.len()
                && theirs.get(i) != mine.get(i)
            {
                return false;
            }
        }
        true
    }
}

impl fmt::Display for SymPath {
    /// `SymPath.ToString`: the kind letter and the point of each point, separated by `--`, with `/flags` in
    /// hexadecimal after a point whose following segment has non-zero start/stop flags, for example
    /// `N(0,0)/1--B(1.5,2)--B(3,2)--N(4,0)`. Coordinates have at most two decimals, with the invariant culture.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (kind, pt)) in self.kinds.iter().zip(&self.points).enumerate() {
            if i != 0 {
                write!(f, "--")?;
            }
            let letter = match kind {
                PointKind::Normal => 'N',
                PointKind::BezierControl => 'B',
                PointKind::Corner => 'C',
                PointKind::Dash => 'D',
                PointKind::Interpolated => 'I',
            };
            write!(
                f,
                "{letter}({},{})",
                custom_format::format_f32(sanitize_zero(pt.x), 0, 2),
                custom_format::format_f32(sanitize_zero(pt.y), 0, 2)
            )?;
            if let Some(flag) = self.start_stop_flags.as_ref().and_then(|flags| flags.get(i))
                && *flag != 0
            {
                write!(f, "/{flag:X}")?;
            }
        }
        Ok(())
    }
}

/// A path with holes (`SymPathWithHoles`). With holes, the main path and all holes must be closed.
#[derive(Debug, Clone)]
pub struct SymPathWithHoles {
    /// The outer path (`MainPath`).
    main_path: SymPath,
    /// The holes, `None` when there are none (an empty array becomes `None`).
    holes: Option<Vec<SymPath>>,
    /// The bounding box of the main path and the holes.
    bounding_box: RectangleF,
    /// The identity of the area as a key of a graphics target (`this` in `GetPathKey`).
    key: KeyCell,
}

impl SymPathWithHoles {
    /// Creates a path with holes (`new SymPathWithHoles(path, holes)`); an empty list of holes is `None`.
    pub fn new(path: SymPath, holes: Option<Vec<SymPath>>) -> SymPathWithHoles {
        path.check_constructed();
        let holes = holes.filter(|h| !h.is_empty());
        if let Some(h) = &holes {
            debug_assert!(path.is_closed_curve());
            debug_assert!(h.iter().all(SymPath::is_closed_curve));
        }
        let mut bounding_box = path.bounding_box();
        if let Some(h) = &holes {
            for hole in h {
                bounding_box = RectangleF::union(bounding_box, hole.bounding_box());
            }
        }
        SymPathWithHoles { main_path: path, holes, bounding_box, key: KeyCell::default() }
    }

    /// The outer path (`MainPath`).
    pub fn main_path(&self) -> &SymPath {
        &self.main_path
    }

    /// The holes, `None` when there are none (`Holes`).
    pub fn holes(&self) -> Option<&[SymPath]> {
        self.holes.as_deref()
    }

    /// The bounding box of the main path and the holes (`BoundingBox`).
    pub fn bounding_box(&self) -> RectangleF {
        self.bounding_box
    }

    /// True when the point is inside the main path and not in a hole, by the even-odd rule (`IsInside`).
    pub fn is_inside(&self, point: PointF) -> bool {
        let mut inside = self.main_path.is_inside(point);
        for hole in self.holes.iter().flatten() {
            if hole.is_inside(point) {
                inside = !inside;
            }
        }
        inside
    }

    /// A copy transformed by a matrix; the same path for the identity (`Transform`).
    pub fn transform(&self, mat: &Matrix) -> SymPathWithHoles {
        if mat.is_identity() {
            return self.clone();
        }
        let new_holes = self.holes.as_ref().map(|h| h.iter().map(|hole| hole.transform(mat)).collect());
        SymPathWithHoles::new(self.main_path.transform(mat), new_holes)
    }

    /// The points of the main path followed by those of the holes, as a new array (`GetPoints`).
    pub fn get_points(&self) -> Vec<PointF> {
        let mut points = self.main_path.points().to_vec();
        for hole in self.holes.iter().flatten() {
            points.extend_from_slice(hole.points());
        }
        points
    }

    /// The point kinds of the main path followed by those of the holes, as a new array (`GetPointKinds`).
    pub fn get_point_kinds(&self) -> Vec<PointKind> {
        let mut kinds = self.main_path.point_kinds().to_vec();
        for hole in self.holes.iter().flatten() {
            kinds.extend_from_slice(hole.point_kinds());
        }
        kinds
    }

    /// The area of the main path minus the holes, at least zero; wrong if the holes are not inside the main
    /// path (`Area`).
    pub fn area(&self) -> f32 {
        let mut area = self.main_path.area();
        for hole in self.holes.iter().flatten() {
            area -= hole.area();
        }
        if area < 0.0 {
            area = 0.0;
        }
        area
    }

    /// The largest distance of a point of the main path or the holes from `point` (`FindMaxDistance`).
    pub fn find_max_distance(&self, point: PointF) -> f32 {
        let mut max_dist = f64::from(self.main_path.find_max_distance(point));
        for hole in self.holes.iter().flatten() {
            let dist = f64::from(hole.find_max_distance(point));
            if dist > max_dist {
                max_dist = dist;
            }
        }
        max_dist as f32
    }
}

/// The drawing entry points of `SymPathWithHoles` (batch 3).
impl SymPathWithHoles {
    /// Draws the main path and the holes with a pen (`Draw`).
    pub fn draw(&self, g: &mut dyn GraphicsTarget, pen_key: GraphicsKey) -> GraphicsResult<()> {
        self.main_path.draw(g, pen_key)?;
        for hole in self.holes.iter().flatten() {
            hole.draw(g, pen_key)?;
        }
        Ok(())
    }

    /// Draws the main path and the holes transformed by a matrix (`DrawTransformed`).
    pub fn draw_transformed(
        &self,
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        matrix: &Matrix,
    ) -> GraphicsResult<()> {
        self.main_path.draw_transformed(g, pen_key, matrix)?;
        for hole in self.holes.iter().flatten() {
            hole.draw_transformed(g, pen_key, matrix)?;
        }
        Ok(())
    }

    /// Fills the area with a brush (`Fill`).
    pub fn fill(&self, g: &mut dyn GraphicsTarget, brush_key: GraphicsKey) -> GraphicsResult<()> {
        self.main_path.fill_with_holes(g, brush_key, self.holes.as_deref())
    }

    /// Fills the area transformed by a matrix (`FillTransformed`).
    pub fn fill_transformed(
        &self,
        g: &mut dyn GraphicsTarget,
        brush_key: GraphicsKey,
        matrix: &Matrix,
    ) -> GraphicsResult<()> {
        self.main_path.fill_transformed_with_holes(g, brush_key, matrix, self.holes.as_deref())
    }

    /// The key of the area as a path on a target, created there when needed (`GetPathKey`); the area itself is
    /// the key.
    pub fn get_path_key(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        self.main_path.get_path_key_with_holes(g, self.key.key(), self.holes.as_deref())
    }
}

impl PartialEq for SymPathWithHoles {
    /// `SymPathWithHoles.Equals`: equal main paths and equal holes in the same order.
    fn eq(&self, other: &SymPathWithHoles) -> bool {
        self.main_path == other.main_path && self.holes == other.holes
    }
}

impl fmt::Display for SymPathWithHoles {
    /// `SymPathWithHoles.ToString`: the main path, then `  HOLE i: path` for each hole.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.main_path)?;
        for (i, hole) in self.holes.iter().flatten().enumerate() {
            write!(f, "  HOLE {i}: {hole}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The L-shaped path used by the leg gap tests.
    fn l_path() -> SymPath {
        SymPath::new(&[PointF::new(10.0, 10.0), PointF::new(10.0, 0.0), PointF::new(0.0, 0.0)]).unwrap()
    }

    /// Length, point at length, distance from a point, length to a point.
    #[test]
    fn polyline_measures() {
        let p = l_path();
        assert_eq!(p.length(), 20.0);
        assert_eq!(p.first_point(), PointF::new(10.0, 10.0));
        assert_eq!(p.last_point(), PointF::new(0.0, 0.0));
        assert_eq!(p.point_at_length(5.0), PointF::new(10.0, 5.0));
        assert_eq!(p.point_at_length(15.0), PointF::new(5.0, 0.0));
        assert_eq!(p.point_at_length(-1.0), p.first_point());
        assert_eq!(p.point_at_length(100.0), p.last_point());
        let (d, closest) = p.distance_from_point(PointF::new(12.0, 5.0));
        assert_eq!(d, 2.0);
        assert_eq!(closest, PointF::new(10.0, 5.0));
        assert_eq!(p.length_to_point(PointF::new(12.0, 5.0)), 5.0);
        assert_eq!(p.length_to_point(PointF::new(4.0, -3.0)), 16.0);
        assert!(!p.is_closed_curve());
        assert!(!p.is_zero_length());
        assert_eq!(p.to_string(), "N(10,10)--N(10,0)--N(0,0)");
    }

    /// Construction errors.
    #[test]
    fn construction_rules() {
        assert!(SymPath::new(&[PointF::new(0.0, 0.0)]).is_err());
        let pts = [PointF::new(0.0, 0.0), PointF::new(1.0, 1.0)];
        assert!(SymPath::with_kinds(&pts, &[PointKind::Normal]).is_err());
        let three = [PointF::new(0.0, 0.0), PointF::new(1.0, 1.0), PointF::new(2.0, 0.0)];
        assert!(
            SymPath::with_kinds(&three, &[PointKind::Normal, PointKind::BezierControl, PointKind::Normal]).is_err()
        );
        assert!(SymPath::new(&[PointF::new(1.0, 1.0), PointF::new(1.0, 1.0)]).unwrap().is_zero_length());
    }

    /// Splitting and extracting segments of a polyline.
    #[test]
    fn split_and_segment() {
        let p = l_path();
        let (a, b) = p.split(PointF::new(10.0, 4.0)).unwrap();
        assert_eq!(a.unwrap().to_string(), "N(10,10)--N(10,4)");
        assert_eq!(b.unwrap().to_string(), "N(10,4)--N(10,0)--N(0,0)");
        // Split at an existing point.
        let (a, b) = p.split(PointF::new(10.0, 0.0)).unwrap();
        assert_eq!(a.unwrap().to_string(), "N(10,10)--N(10,0)");
        assert_eq!(b.unwrap().to_string(), "N(10,0)--N(0,0)");
        // At the first point the first part has a single point.
        let (a, _) = p.split(PointF::new(10.0, 10.0)).unwrap();
        assert!(a.is_none());
        let s = p.segment(PointF::new(10.0, 6.0), PointF::new(5.0, 0.0)).unwrap();
        assert_eq!(s.to_string(), "N(10,6)--N(10,0)--N(5,0)");
        assert!(p.segment(PointF::new(5.0, 0.0), PointF::new(10.0, 6.0)).is_none());
        assert!(p.split(PointF::new(50.0, 50.0)).is_none());
    }

    /// A path with Bezier segments: flattened length, text form, and the split of the first test of `LegGapTests`.
    #[test]
    fn bezier_path_as_in_leg_gap_tests() {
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
        assert!(p.flattened_points().len() > points.len());
        assert!(p.length() > 60.0);
        // The three pieces that `LegGap.SplitPathWithGaps` keeps for the gaps (-2, 3), (15, 7), (25, 1.5) and
        // (300, 5) in `LegGapTests.SplitPathWithGaps`, with the text that test expects.
        let piece = |from: f32, to: f32| p.segment(p.point_at_length(from), p.point_at_length(to)).unwrap().to_string();
        assert_eq!(piece(1.0, 15.0), "N(0.71,0.71)--N(10,10)--B(10.09,10.28)--B(10.18,10.56)--N(10.27,10.83)");
        assert_eq!(piece(22.0, 25.0), "N(11.95,17.61)--B(12.12,18.8)--B(12.17,19.79)--N(12.12,20.6)");
        assert_eq!(
            piece(26.5, 1000.0),
            "N(11.88,22.07)--B(9.81,28.87)--B(-3.49,12.17)--N(20,20)--N(25,30)--N(25,30)--N(40,25)"
        );
        let (before, after) = p.split(p.point_at_length(25.0)).unwrap();
        assert!((before.unwrap().length() + after.unwrap().length() - p.length()).abs() < 0.1);
    }

    /// Shorthand for a point.
    fn p(x: f32, y: f32) -> PointF {
        PointF::new(x, y)
    }

    /// The Bezier path `p3` of the C# `PathTests`.
    fn p3() -> SymPath {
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
        SymPath::with_kinds(&points, &[N, N, B, B, N, N, N, N]).unwrap()
    }

    /// `p3` with start/stop flags.
    fn p3_with_flags(flags: &[u8]) -> SymPath {
        let base = p3();
        SymPath::with_flags(base.points(), base.point_kinds(), Some(flags)).unwrap()
    }

    /// Text form with start/stop flags (`PathTests.DumpToString`, `DumpToString2`).
    #[test]
    fn to_string_with_kinds_and_flags() {
        use PointKind::{BezierControl as B, Corner as C, Dash as D, Normal as N};
        let points =
            [p(0.0, 0.0), p(-10.5, 10.0), p(20.4562, -40.12345), p(-10.379, 10.0), p(20.0, 20.0), p(25.0, 30.0)];
        let path = SymPath::with_kinds(&points, &[N, C, B, B, D, N]).unwrap();
        assert_eq!(path.to_string(), "N(0,0)--C(-10.5,10)--B(20.46,-40.12)--B(-10.38,10)--D(20,20)--N(25,30)");
        let path = p3_with_flags(&[0x1, 0x1, 0x0, 0x0, 0x3, 0x0, 0x3]);
        assert_eq!(
            path.to_string(),
            "N(0,0)/1--N(10,10)/1--B(20,40)--B(-10,10)--N(20,20)/3--N(25,30)--N(25,30)/3--N(40,25)"
        );
    }

    /// All-zero flags are dropped; flags of the wrong length are an error (`PathTests.InitStartStopPoints`).
    #[test]
    fn start_stop_flags() {
        let pts = [p(5.0, 5.0), p(6.0, 3.0), p(7.0, 8.0), p(5.0, 5.0)];
        let kinds = [PointKind::Normal; 4];
        assert!(SymPath::with_flags(&pts, &kinds, Some(&[0, 0, 0])).unwrap().start_stop_flags().is_none());
        let flagged = SymPath::with_flags(&pts, &kinds, Some(&[0, 2, 3])).unwrap();
        assert_eq!(flagged.start_stop_flags(), Some(&[0u8, 2, 3][..]));
        assert!(SymPath::with_flags(&pts, &kinds, Some(&[0, 2])).is_err());
    }

    /// Equality compares points, kinds, flags and `LastPointSynthesized` (`PathTests.EqualPaths`).
    #[test]
    fn equal_paths() {
        use PointKind::{BezierControl as B, Corner as C, Normal as N};
        let pts = [p(5.0, 5.0), p(6.0, 3.0), p(7.0, 8.0), p(10.0, 5.0)];
        let path1 = SymPath::with_kinds(&pts, &[N, N, N, N]).unwrap();
        let path2 = SymPath::with_kinds(&pts, &[N, N, N, N]).unwrap();
        let path3 = SymPath::with_kinds(&pts, &[N, B, B, N]).unwrap();
        let path4 = SymPath::with_kinds(&pts, &[C, N, N, N]).unwrap();
        let path5 = SymPath::new(&[p(5.0, 5.1), p(6.0, 3.0), p(7.0, 8.0), p(10.0, 5.0)]).unwrap();
        let closed = [p(10.0, 5.0), p(6.0, 3.0), p(7.0, 8.0), p(10.0, 5.0)];
        let path7 = SymPath::with_flags_synthesized(&closed, &[N; 4], None, true).unwrap();
        let path8 = SymPath::with_flags_synthesized(&closed, &[N; 4], None, true).unwrap();
        let path9 = SymPath::with_flags_synthesized(&closed, &[N; 4], None, false).unwrap();
        assert_eq!(path1, path2);
        assert_ne!(path1, path3);
        assert_ne!(path1, path4);
        assert_ne!(path1, path5);
        assert_eq!(path7, path8);
        assert_ne!(path7, path9);
        let flagged = SymPath::with_flags(&pts, &[N; 4], Some(&[0, 1, 0])).unwrap();
        assert_ne!(path1, flagged);
        assert_ne!(flagged, SymPath::with_flags(&pts, &[N; 4], Some(&[0, 2, 0])).unwrap());
    }

    /// Subpaths by start/stop flag bit (`PathTests.GetSubpaths1` to `3`).
    #[test]
    fn subpaths() {
        let pts = [p(5.0, 5.0), p(6.0, 3.0), p(7.0, 8.0), p(5.0, 5.0)];
        let plain = SymPath::new(&pts).unwrap();
        assert_eq!(plain.get_subpaths(1), vec![plain.clone()]);
        let flagged = SymPath::with_flags(&pts, &[PointKind::Normal; 4], Some(&[1, 3, 1])).unwrap();
        assert_eq!(flagged.get_subpaths(4), vec![flagged.clone()]);
        assert!(flagged.get_subpaths(1).is_empty());

        let path = p3_with_flags(&[0x11, 0x11, 0x2, 0x4, 0x13, 0x14, 0x13]);
        assert!(path.get_subpaths(0x10).is_empty());
        let texts = |bit: u8| path.get_subpaths(bit).iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(texts(0x1), ["N(25,30)--N(25,30)"]);
        assert_eq!(texts(0x2), ["N(0,0)--N(10,10)--B(20,40)--B(-10,10)--N(20,20)", "N(25,30)--N(25,30)"]);
        assert_eq!(texts(0x4), ["N(0,0)--N(10,10)--B(20,40)--B(-10,10)--N(20,20)--N(25,30)", "N(25,30)--N(40,25)"]);
    }

    /// Shortening through a Bezier keeps the flags (`PathTests.Shorten`).
    #[test]
    fn shorten() {
        let path = p3_with_flags(&[0x01, 0x11, 0x2, 0x4, 0x13, 0x14, 0x13]);
        let result = path.shorten(20.0, 12.0).unwrap();
        assert_eq!(
            result.to_string(),
            "N(11.59,15.65)/11--B(15.94,35.84)--B(-7.81,10.73)--N(20,20)/13--N(25,30)/14--N(25,30)/13--N(28.62,28.79)"
        );
        assert_eq!(path.shorten(0.0, 0.0).unwrap(), path);
        assert!(path.shorten(50.0, 50.0).is_none());
    }

    /// Joining paths with flags (`PathTests.Join`).
    #[test]
    fn join() {
        use PointKind::{BezierControl as B, Normal as N};
        let points = [
            p(0.0, 0.0),
            p(10.0, 10.0),
            p(20.0, 40.0),
            p(-10.0, 10.0),
            p(20.0, 20.0),
            p(25.0, 30.0),
            p(25.0, 30.0),
            p(5.0, 5.0),
        ];
        let flags1 = [0x01, 0x11, 0x0, 0x0, 0x13, 0x14, 0x13];
        let path1 = SymPath::with_flags(&points, &[N, N, B, B, N, N, N, N], Some(&flags1)).unwrap();
        let points2 = [p(5.0, 5.0), p(6.0, 3.0), p(7.0, 8.0), p(12.0, 9.0)];
        let path2 = SymPath::with_flags(&points2, &[N; 4], Some(&[1, 3, 1])).unwrap();
        let result = SymPath::join(&path1, &path2, PointKind::Corner).unwrap();
        assert_eq!(
            result.to_string(),
            "N(0,0)/1--N(10,10)/11--B(20,40)--B(-10,10)--N(20,20)/13--N(25,30)/14--N(25,30)/13--C(5,5)/1--N(6,3)/3--N(7,8)/1--N(12,9)"
        );
    }

    /// Corner points with perpendicular and subtended angles (`PathTests.FindCornerPoints`), and the miter.
    #[test]
    fn corner_points() {
        let points = [p(20.0, 0.0), p(15.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(10.0, 20.0)];
        let path = SymPath::with_kinds(&points, &[PointKind::Corner; 5]).unwrap();
        let (pts, perp, subtended) = path.find_corner_or_dash_points(PointKind::Corner, false).unwrap();
        assert_eq!(pts, points);
        assert_eq!(perp, [90.0, 90.0, 45.0, 0.0, 0.0]);
        assert_eq!(subtended, [180.0, 180.0, 90.0, 180.0, 180.0]);
        assert!((path.max_miter() - std::f32::consts::SQRT_2).abs() < 1e-5);

        let points = [p(0.0, 0.0), p(10.0, 0.0), p(20.0, 1.76), p(30.0, 0.0), p(40.0, 0.0)];
        let path = SymPath::with_kinds(&points, &[PointKind::Corner; 5]).unwrap();
        let (pts, perp, subtended) = path.find_corner_or_dash_points(PointKind::Corner, false).unwrap();
        assert_eq!(pts, points);
        assert_eq!(perp, [-90.0, -85.00909, -90.0, -94.99091, -90.0]);
        assert_eq!(subtended, [180.0, 170.018_17, 160.036_35, 170.018_17, 180.0]);
        assert!(path.find_corner_or_dash_points(PointKind::Dash, false).is_none());
        let (pts, _, _) = path.find_corner_or_dash_points(PointKind::Corner, true).unwrap();
        assert_eq!(pts.len(), 3);
    }

    /// Lengths between corner and dash points, and the Bizzarro metric.
    #[test]
    fn corner_and_dash_distances() {
        use PointKind::{Corner as C, Dash as D, Normal as N};
        let points = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 5.0), p(20.0, 5.0)];
        let path = SymPath::with_kinds(&points, &[N, C, D, N]).unwrap();
        let (distances, kinds) = path.get_corner_and_dash_point_distances();
        assert_eq!(distances, [10.0, 5.0, 10.0]);
        assert_eq!(kinds, [C, C, D, C]);
        assert_eq!(bizzarro_distance(p(0.0, 0.0), p(3.0, -4.0)), 5.5);
        let diagonal = SymPath::new(&[p(0.0, 0.0), p(3.0, 4.0)]).unwrap();
        assert_eq!(diagonal.bizzarro_length(), 5.5);
        assert_eq!(diagonal.length(), 5.0);
        assert_eq!(diagonal.point_at_length_bizzarro(2.75), p(1.5, 2.0));
    }

    /// Points along a line (`PathTests.PointsAlongLine`).
    #[test]
    fn points_along_line() {
        let path = SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0)]).unwrap();
        let (pts, angles) = path.find_points_along_line(&[-1.0, 3.0, 3.0, 3.0, 3.0, 3.0]).unwrap();
        assert_eq!(pts, [p(0.0, 0.0), p(2.0, 0.0), p(5.0, 0.0), p(8.0, 0.0), p(10.0, 0.0), p(10.0, 0.0)]);
        assert_eq!(angles, [0.0; 6]);
        assert!(path.find_points_along_line(&[]).is_none());
    }

    /// Offsets to both sides, open and closed with flags (`PathTests.OffsetRight`, `OffsetRightClosed`).
    #[test]
    fn offset_right() {
        use PointKind::{Corner as C, Normal as N};
        let open = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, 1.0)];
        let path = SymPath::with_kinds(&open, &[N, C, C, C, N]).unwrap();
        assert_eq!(path.offset_right(-3.0, 5.0).to_string(), "N(0,3)--C(7,3)--C(7,7)--C(3,7)--N(3,1)");
        assert_eq!(path.offset_right(4.0, 5.0).to_string(), "N(0,-4)--C(14,-4)--C(14,14)--C(-4,14)--N(-4,1)");
        let closed = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, 0.0)];
        let path = SymPath::with_flags(&closed, &[N, C, C, C, N], Some(&[1, 0, 1, 0])).unwrap();
        assert_eq!(path.offset_right(-3.0, 5.0).to_string(), "N(3,3)/1--C(7,3)--C(7,7)/1--C(3,7)--N(3,3)");
        assert_eq!(path.offset_right(4.0, 5.0).to_string(), "N(-4,-4)/1--C(14,-4)--C(14,14)/1--C(-4,14)--N(-4,-4)");
        assert_eq!(path.offset_right(0.0, 5.0), path);
    }

    /// True when the found intersection points match the expected ones within 0.001.
    fn same_points(found: Option<Vec<PointF>>, expected: &[PointF]) -> bool {
        let found = found.unwrap_or_default();
        found.len() == expected.len()
            && found.iter().zip(expected).all(|(a, b)| (a.x - b.x).abs() <= 0.001 && (a.y - b.y).abs() <= 0.001)
    }

    /// Intersections of polylines (`PathTests.Intersects`).
    #[test]
    fn intersections() {
        use PointKind::{Corner as C, Normal as N};
        let path1 = SymPath::with_kinds(&[p(17.0, 17.0), p(35.0, 25.0), p(25.0, 50.0)], &[N, C, N]).unwrap();
        let path2 = SymPath::with_kinds(&[p(25.0, 10.0), p(26.0, 32.0), p(50.0, 50.0)], &[N, C, N]).unwrap();
        let points3 = [p(10.0, 10.0), p(24.0, 2.0), p(55.0, 25.0), p(36.0, 51.0)];
        let path3 = SymPath::with_kinds(&points3, &[N, C, C, N]).unwrap();
        let expected = [p(25.48969, 20.773_195), p(30.76923, 35.576_923)];
        let (hit, pts) = path1.intersects(&path2);
        assert!(hit && same_points(pts, &expected));
        let (hit, pts) = path2.intersects(&path1);
        assert!(hit && same_points(pts, &expected));
        assert!(!path1.intersects(&path3).0);
        assert!(!path3.intersects(&path1).0);
        let expected = [p(41.42857, 43.57143)];
        let (hit, pts) = path2.intersects(&path3);
        assert!(hit && same_points(pts, &expected));
        let (hit, pts) = path3.intersects(&path2);
        assert!(hit && same_points(pts, &expected));
    }

    /// Tangent angles (`PathTests.TestTangetAtPoint`).
    #[test]
    fn tangent_angles() {
        let p1 = SymPath::new(&[p(5.0, 5.0), p(5.0, 5.0)]).unwrap();
        let p2 = SymPath::create_ellipse_path(RectangleF::new(0.0, 0.0, 10.0, 10.0));
        let p3 = p3();
        assert_eq!(p1.tangent_angle_at_point(p(5.0, 5.0)), 0.0);
        assert_eq!(p3.tangent_angle_at_point(p(0.0, 0.0)), 45.0);
        assert_eq!(p3.tangent_angle_at_point(p(3.0, 3.0)), 45.0);
        assert!((f64::from(p3.tangent_angle_at_point(p(10.0, 10.0))) - 58.41796).abs() <= 0.0001);
        assert!((f64::from(p2.tangent_angle_at_point(p(0.0753633, 4.16412))) - 98.6774139).abs() <= 0.0001);
    }

    /// Areas, centroid and inside test of closed paths (`PathTests.Area`).
    #[test]
    fn areas_and_inside() {
        let ellipse = SymPath::create_ellipse_path(RectangleF::new(0.0, 0.0, 10.0, 10.0));
        assert!(ellipse.is_closed_curve());
        assert!((ellipse.area() - 78.5).abs() <= 0.1);
        let centroid = ellipse.area_centroid();
        assert!((centroid.x - 5.0).abs() < 1e-3 && (centroid.y - 5.0).abs() < 1e-3);
        let rect = SymPath::create_rectangle_path(RectangleF::new(30000.0, -10000.0, 13.0, 37.0));
        assert!((rect.area() - 13.0 * 37.0).abs() <= 0.01);
        assert!(ellipse.is_inside(p(5.0, 5.0)));
        assert!(!ellipse.is_inside(p(0.5, 0.5)));
        let holed = SymPathWithHoles::new(ellipse.clone(), None);
        assert!((holed.area() - 78.5).abs() <= 0.1);
        let hole = SymPath::create_rectangle_path(RectangleF::new(3.0, 3.0, 2.0, 2.0));
        let holed = SymPathWithHoles::new(ellipse, Some(vec![hole]));
        assert!((holed.area() - 74.5).abs() <= 0.1);
        assert!(!holed.is_inside(p(4.0, 4.0)));
        assert!(holed.is_inside(p(6.0, 6.0)));
        assert_eq!(holed.get_points().len(), 13 + 5);
        assert_eq!(holed.get_point_kinds()[13], PointKind::Corner);
        assert_eq!(holed.find_max_distance(p(0.0, 0.0)), holed.main_path().find_max_distance(p(0.0, 0.0)));
    }

    /// Text form, equality and transform of paths with holes (`PathTests.DumpHolesToString`,
    /// `EqualPathsWithHoles`).
    #[test]
    fn paths_with_holes() {
        use PointKind::{BezierControl as B, Corner as C, Dash as D, Normal as N};
        let path1 = SymPath::new(&[p(5.0, 5.0), p(10.0, 5.0), p(10.0, 10.0), p(5.0, 10.0), p(5.0, 5.0)]).unwrap();
        let path2 = SymPath::with_kinds(&[p(6.0, 7.0), p(6.0, 8.0), p(8.0, 8.0), p(6.0, 7.0)], &[C; 4]).unwrap();
        let points3 = [p(8.567, 8.9), p(6.0, 8.0), p(8.123, 8.0), p(6.0, 7.0), p(8.567, 8.9)];
        let path3 = SymPath::with_kinds(&points3, &[C, C, D, N, N]).unwrap();
        let holes = SymPathWithHoles::new(path1.clone(), Some(vec![path2, path3]));
        assert_eq!(
            holes.to_string(),
            "N(5,5)--N(10,5)--N(10,10)--N(5,10)--N(5,5)  HOLE 0: C(6,7)--C(6,8)--C(8,8)--C(6,7)  HOLE 1: C(8.57,8.9)--C(6,8)--D(8.12,8)--N(6,7)--N(8.57,8.9)"
        );
        assert_eq!(holes.bounding_box(), path1.bounding_box());
        assert_eq!(SymPathWithHoles::new(path1.clone(), Some(Vec::new())).holes(), None);
        assert_eq!(SymPathWithHoles::new(path1, None).to_string(), "N(5,5)--N(10,5)--N(10,10)--N(5,10)--N(5,5)");

        let tri = |kinds: [PointKind; 4], y1: f32| {
            SymPath::with_kinds(&[p(5.0, 5.0), p(6.0, y1), p(7.0, 8.0), p(5.0, 5.0)], &kinds).unwrap()
        };
        let t1 = tri([N; 4], 3.0);
        let t3 = tri([N, B, B, N], 3.0);
        let ph1 = SymPathWithHoles::new(t1.clone(), None);
        assert_eq!(ph1, SymPathWithHoles::new(tri([N; 4], 3.0), None));
        assert_ne!(ph1, SymPathWithHoles::new(tri([N; 4], 4.0), None));
        assert_ne!(ph1, SymPathWithHoles::new(tri([N, N, D, N], 3.0), None));
        let ph5 = SymPathWithHoles::new(t1.clone(), Some(vec![t1.clone()]));
        let ph7 = SymPathWithHoles::new(t1.clone(), Some(vec![t1.clone(), t1.clone()]));
        assert_ne!(ph1, ph5);
        assert_ne!(ph5, ph1);
        assert_eq!(ph7, SymPathWithHoles::new(t1.clone(), Some(vec![t1.clone(), t1.clone()])));
        assert_ne!(ph5, ph7);
        assert_ne!(SymPathWithHoles::new(t1.clone(), Some(vec![t3, t1])), ph7);
        let mut m = Matrix::new();
        m.translate(1.0, 2.0);
        let moved = ph5.transform(&m);
        assert_eq!(moved.main_path().first_point(), p(6.0, 7.0));
        assert_eq!(moved.bounding_box().x, 6.0);
        assert_eq!(ph5.transform(&Matrix::new()), ph5);
    }

    /// Shape constructors, arcs and `BezierFromPoints`.
    #[test]
    fn shapes() {
        let r = RectangleF::new(1.0, 2.0, 3.0, 4.0);
        assert_eq!(SymPath::create_rectangle_path(r).to_string(), "C(1,2)--C(4,2)--C(4,6)--C(1,6)--C(1,2)");
        assert_eq!(SymPath::create_rounded_rectangle(r, 0.0).to_string(), "C(1,2)--C(1,6)--C(4,6)--C(4,2)--C(1,2)");
        let flat = SymPath::create_rounded_rectangle(RectangleF::new(1.0, 2.0, 0.0, 4.0), 1.0);
        assert_eq!(flat.to_string(), "C(1,2)--C(1,6)");
        let rounded = SymPath::create_rounded_rectangle(r, 5.0);
        assert_eq!(rounded.points().len(), 17);
        assert_eq!(rounded.first_point(), p(2.5, 2.0));
        let rotated = SymPath::create_rotated_rectangle_path(RectangleF::new(0.0, 0.0, 2.0, 1.0), 90.0);
        let near = |a: PointF, b: PointF| (a.x - b.x).abs() < 1e-5 && (a.y - b.y).abs() < 1e-5;
        assert!(near(rotated.points()[3], p(0.0, 1.0)));
        assert!(near(rotated.points()[1], p(1.0, 3.0)));
        assert_eq!(rotated.point_kinds(), [PointKind::Corner; 5]);

        let arc = SymPath::create_arc_path(p(0.0, 0.0), 10.0, 0.0, 90.0).unwrap().unwrap();
        assert_eq!(arc.first_point(), p(10.0, 0.0));
        assert!(arc.last_point().x.abs() < 0.02 && (arc.last_point().y - 10.0).abs() < 0.02);
        assert!((arc.length() - std::f32::consts::FRAC_PI_2 * 10.0).abs() < 0.05);
        assert!(SymPath::create_arc_path(p(0.0, 0.0), 10.0, 0.0, 0.0).unwrap().is_none());
        assert!(SymPath::create_arc_path(p(0.0, 0.0), 10.0, 360.0, 10.0).is_err());
        assert!(SymPath::create_arc_path(p(0.0, 0.0), 10.0, 0.0, 361.0).is_err());

        use PointKind::{BezierControl as B, Normal as N};
        let smooth = bezier_from_points(&[p(0.0, 0.0), p(10.0, 10.0), p(20.0, 0.0)]).unwrap();
        assert_eq!(smooth.point_kinds(), [N, B, B, N, B, B, N]);
        assert_eq!(smooth.points()[3], p(10.0, 10.0));
        assert_eq!(bezier_from_points(&[p(0.0, 0.0), p(1.0, 1.0)]).unwrap().points().len(), 2);
        assert!(bezier_from_points(&[p(0.0, 0.0)]).is_err());
    }

    /// Transform keeps kinds, flags and `LastPointSynthesized`; rectangle test of a Bezier path.
    #[test]
    fn transform_and_rect_test() {
        let mut m = Matrix::new();
        m.translate(1.0, 1.0);
        let path = p3_with_flags(&[1, 0, 0, 0, 0, 0, 2]);
        let moved = path.transform(&m);
        assert_eq!(moved.start_stop_flags(), path.start_stop_flags());
        assert_eq!(moved.first_point(), p(1.0, 1.0));
        assert_eq!(path.transform(&Matrix::new()), path);
        assert!(path.may_intersect_rect(RectangleF::new(39.0, 24.0, 2.0, 2.0)));
        assert!(!path.may_intersect_rect(RectangleF::new(100.0, 100.0, 2.0, 2.0)));
        assert!(path.flattened_points().len() > path.points().len());
    }

    use pp_graphics::cmyk_color::CmykColor;
    use pp_graphics::line_cap::LineCapMode;
    use pp_graphics::line_join::LineJoinMode;
    use pp_graphics::logging_graphics_target::{LoggingBitmapLoader, LoggingGraphicsTarget};
    use pp_graphics::recording_graphics_target::RecordingGraphicsTarget;
    use std::sync::Arc;

    /// A logging target with a pen and a brush created.
    fn target_with_pen_and_brush() -> (LoggingGraphicsTarget, GraphicsKey, GraphicsKey) {
        let mut g = LoggingGraphicsTarget::new();
        let (pen, brush) = (GraphicsKey::new(), GraphicsKey::new());
        g.create_pen(pen, CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0), 1.0, LineCapMode::Flat, LineJoinMode::Miter, 5.0)
            .unwrap();
        g.create_solid_brush(brush, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)).unwrap();
        (g, pen, brush)
    }

    /// The lines of a log after the two creation lines of `target_with_pen_and_brush`.
    fn drawn(g: &LoggingGraphicsTarget) -> Vec<String> {
        g.log().split_off(2)
    }

    /// Draw and fill of paths without Beziers and holes: polygon, polyline, transformed and filled polygon.
    #[test]
    fn draw_and_fill_straight_paths() {
        let (mut g, pen, brush) = target_with_pen_and_brush();
        let open = SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]).unwrap();
        let closed = SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 0.0)]).unwrap();
        open.draw(&mut g, pen).unwrap();
        closed.draw(&mut g, pen).unwrap();
        let mut mat = Matrix::new();
        mat.translate(5.0, 5.0);
        open.draw_transformed(&mut g, pen, &mat).unwrap();
        open.fill(&mut g, brush).unwrap();
        open.fill_transformed(&mut g, brush, &mat).unwrap();
        assert_eq!(
            drawn(&g),
            [
                "DrawPolyline pen1 (0,0) (10,0) (10,10)",
                "DrawPolygon pen1 (0,0) (10,0) (10,10) (0,0)",
                "DrawPolyline pen1 (5,5) (15,5) (15,15)",
                "FillPolygon brush2 (0,0) (10,0) (10,10) Alternate",
                "FillPolygon brush2 (5,5) (15,5) (15,15) Alternate",
            ]
        );
    }

    /// A path with Bezier segments is drawn and filled as path parts, split where the kinds change.
    #[test]
    fn draw_and_fill_bezier_path() {
        let (mut g, pen, brush) = target_with_pen_and_brush();
        let kinds = [
            PointKind::Normal,
            PointKind::BezierControl,
            PointKind::BezierControl,
            PointKind::Normal,
            PointKind::Normal,
        ];
        let pts = [p(0.0, 0.0), p(1.0, 1.0), p(2.0, 1.0), p(3.0, 0.0), p(4.0, 0.0)];
        let path = SymPath::with_kinds(&pts, &kinds).unwrap();
        path.draw(&mut g, pen).unwrap();
        path.fill(&mut g, brush).unwrap();
        assert_eq!(
            drawn(&g),
            [
                "DrawPathParts pen1 Start((0,0)) Beziers((1,1) (2,1) (3,0)) Lines((4,0))",
                "FillPathParts brush2 Start((0,0)) Beziers((1,1) (2,1) (3,0)) Lines((4,0)) Alternate",
            ]
        );
    }

    /// Fill with holes uses a path with a close after each ring; the path key creates the path once.
    #[test]
    fn fill_with_holes_and_path_key() {
        let (mut g, pen, brush) = target_with_pen_and_brush();
        let square = |a: f32, b: f32| SymPath::create_rectangle_path(RectangleF::new(a, a, b, b));
        let area = SymPathWithHoles::new(square(0.0, 10.0), Some(vec![square(2.0, 2.0)]));
        area.fill(&mut g, brush).unwrap();
        area.draw(&mut g, pen).unwrap();
        let key1 = area.get_path_key(&mut g).unwrap();
        let key2 = area.get_path_key(&mut g).unwrap();
        assert_eq!(key1, key2);
        let log = drawn(&g);
        assert_eq!(log.iter().filter(|l| l.starts_with("CreatePath")).count(), 1);
        assert_eq!(
            log[0],
            "FillPathParts brush2 Start((0,0)) Lines((10,0) (10,10) (0,10) (0,0)) Close() Start((2,2)) Lines((4,2) (4,4) (2,4) (2,2)) Close() Alternate"
        );
        assert_eq!(log[1], "DrawPolygon pen1 (0,0) (10,0) (10,10) (0,10) (0,0)");
        assert_eq!(log[2], "DrawPolygon pen1 (2,2) (4,2) (4,4) (2,4) (2,2)");
        // The key of a path is the same on every call and different for another path.
        let other = square(1.0, 1.0);
        assert_eq!(other.get_path_key(&mut g).unwrap(), other.get_path_key(&mut g).unwrap());
        assert_ne!(other.get_path_key(&mut g).unwrap(), square(1.0, 1.0).get_path_key(&mut g).unwrap());
    }

    /// Dashed lines: the dashes, the wrap around of the dash list and the offset to start.
    #[test]
    fn draw_dashed_lines() {
        let (mut g, pen, _) = target_with_pen_and_brush();
        let line = SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0)]).unwrap();
        line.draw_dashed(&mut g, pen, &[2.0, 3.0], 0.0).unwrap();
        assert_eq!(drawn(&g), ["DrawPolyline pen1 (0,0) (2,0)", "DrawPolyline pen1 (5,0) (7,0)"]);

        // Starting 2 into the pattern starts in the gap: gap 3, dash 2, gap 3 (ends at 8 + a dash of 2).
        let (mut g2, pen2, _) = target_with_pen_and_brush();
        line.draw_dashed(&mut g2, pen2, &[2.0, 3.0], 2.0).unwrap();
        assert_eq!(drawn(&g2), ["DrawPolyline pen1 (3,0) (5,0)", "DrawPolyline pen1 (8,0) (10,0)"]);

        // An offset to the right moves the dash points.
        let (mut g3, pen3, _) = target_with_pen_and_brush();
        line.draw_dashed_offset(&mut g3, pen3, &[2.0, 3.0], 0.0, 1.0, 5.0).unwrap();
        assert_eq!(drawn(&g3).len(), 2);
        assert_ne!(drawn(&g3)[0], "DrawPolyline pen1 (0,0) (2,0)");

        // Empty dash lists are an error.
        assert!(line.draw_dashed(&mut g, pen, &[], 0.0).is_err());
    }

    /// A recording of the draw calls of a path played back gives the same calls as drawing directly.
    #[test]
    fn recorded_path_drawing_matches_direct_drawing() {
        let path = SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]).unwrap();
        let area = SymPathWithHoles::new(SymPath::create_rectangle_path(RectangleF::new(0.0, 0.0, 9.0, 9.0)), None);
        let draw = |g: &mut dyn GraphicsTarget| {
            let (pen, brush) = (GraphicsKey::new(), GraphicsKey::new());
            g.create_pen(
                pen,
                CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0),
                1.0,
                LineCapMode::Flat,
                LineJoinMode::Miter,
                5.0,
            )
            .unwrap();
            g.create_solid_brush(brush, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)).unwrap();
            path.draw(g, pen).unwrap();
            area.fill(g, brush).unwrap();
            area.get_path_key(g).unwrap();
            path.draw_dashed(g, pen, &[3.0, 1.0], 0.0).unwrap();
        };
        let mut direct = LoggingGraphicsTarget::new();
        draw(&mut direct);
        let mut recorder = RecordingGraphicsTarget::new(Arc::new(LoggingBitmapLoader));
        draw(&mut recorder);
        recorder.end_recording().unwrap();
        let mut played = LoggingGraphicsTarget::new();
        recorder.playback(&mut played).unwrap();
        assert_eq!(direct.log(), played.log());
        assert!(direct.log().len() >= 6);
    }
}
