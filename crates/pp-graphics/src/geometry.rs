//! The geometry types of `System.Drawing` that the data core uses (`PointF`, `SizeF`, `RectangleF`, `Point`,
//! `Size`, `Rectangle`) and the functions of `Graphics2D/Geometry.cs`.
//!
//! All coordinates are `f32`, as in C#. Where the C# code widens to `double` (distances, angles, the
//! parametric position along a line) the Rust code widens in the same places, so that results agree bit for
//! bit apart from the last digit of `Math.Sin`, `Math.Cos`, `Math.Atan2` and `Math.Sqrt`, which come from the
//! platform math library.

pub use crate::matrix::{Matrix, MatrixOrder};

/// A point with `float` coordinates (`System.Drawing.PointF`). Equality compares both coordinates exactly.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointF {
    /// The x coordinate.
    pub x: f32,
    /// The y coordinate.
    pub y: f32,
}

impl PointF {
    /// Creates a point.
    pub const fn new(x: f32, y: f32) -> PointF {
        PointF { x, y }
    }

    /// The point (0, 0) (`PointF.Empty`).
    pub const EMPTY: PointF = PointF { x: 0.0, y: 0.0 };

    /// True when both coordinates are zero (`IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
}

/// A size with `float` dimensions (`System.Drawing.SizeF`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SizeF {
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl SizeF {
    /// Creates a size.
    pub const fn new(width: f32, height: f32) -> SizeF {
        SizeF { width, height }
    }

    /// The size (0, 0) (`SizeF.Empty`).
    pub const EMPTY: SizeF = SizeF { width: 0.0, height: 0.0 };

    /// True when both dimensions are zero (`IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }
}

/// A rectangle with `float` coordinates (`System.Drawing.RectangleF`). `right` and `bottom` are computed in
/// `float` as `x + width` and `y + height`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectangleF {
    /// The x coordinate of the upper left corner (`X`, `Left`).
    pub x: f32,
    /// The y coordinate of the upper left corner (`Y`, `Top`).
    pub y: f32,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl RectangleF {
    /// The rectangle with all four values zero (`RectangleF.Empty`).
    pub const EMPTY: RectangleF = RectangleF { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };

    /// Creates a rectangle from its location and size.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> RectangleF {
        RectangleF { x, y, width, height }
    }

    /// Creates a rectangle from a location and a size (`new RectangleF(location, size)`).
    pub const fn from_location_size(location: PointF, size: SizeF) -> RectangleF {
        RectangleF { x: location.x, y: location.y, width: size.width, height: size.height }
    }

    /// Creates a rectangle from its four edges (`RectangleF.FromLTRB`).
    pub fn from_ltrb(left: f32, top: f32, right: f32, bottom: f32) -> RectangleF {
        RectangleF { x: left, y: top, width: right - left, height: bottom - top }
    }

    /// The left edge.
    pub fn left(&self) -> f32 {
        self.x
    }

    /// The top edge.
    pub fn top(&self) -> f32 {
        self.y
    }

    /// The right edge, `x + width` in `float`.
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// The bottom edge, `y + height` in `float`.
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// The upper left corner (`Location`).
    pub fn location(&self) -> PointF {
        PointF::new(self.x, self.y)
    }

    /// The size (`Size`).
    pub fn size(&self) -> SizeF {
        SizeF::new(self.width, self.height)
    }

    /// True when the width or the height is zero or negative (`IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// True when the point is inside; the left and top edges are inside, the right and bottom are not
    /// (`Contains(PointF)`).
    pub fn contains_point(&self, p: PointF) -> bool {
        self.x <= p.x && p.x < self.x + self.width && self.y <= p.y && p.y < self.y + self.height
    }

    /// True when the other rectangle is entirely inside this one (`Contains(RectangleF)`).
    pub fn contains_rect(&self, rect: RectangleF) -> bool {
        self.x <= rect.x
            && rect.x + rect.width <= self.x + self.width
            && self.y <= rect.y
            && rect.y + rect.height <= self.y + self.height
    }

    /// True when the rectangles overlap (`IntersectsWith`).
    pub fn intersects_with(&self, rect: RectangleF) -> bool {
        rect.x < self.x + self.width
            && self.x < rect.x + rect.width
            && rect.y < self.y + self.height
            && self.y < rect.y + rect.height
    }

    /// The intersection of two rectangles, empty when they do not overlap (`RectangleF.Intersect`).
    pub fn intersect(a: RectangleF, b: RectangleF) -> RectangleF {
        let x1 = f32::max(a.x, b.x);
        let x2 = f32::min(a.x + a.width, b.x + b.width);
        let y1 = f32::max(a.y, b.y);
        let y2 = f32::min(a.y + a.height, b.y + b.height);
        if x2 >= x1 && y2 >= y1 { RectangleF::new(x1, y1, x2 - x1, y2 - y1) } else { RectangleF::EMPTY }
    }

    /// The smallest rectangle that contains both (`RectangleF.Union`).
    pub fn union(a: RectangleF, b: RectangleF) -> RectangleF {
        let x1 = f32::min(a.x, b.x);
        let x2 = f32::max(a.x + a.width, b.x + b.width);
        let y1 = f32::min(a.y, b.y);
        let y2 = f32::max(a.y + a.height, b.y + b.height);
        RectangleF::new(x1, y1, x2 - x1, y2 - y1)
    }

    /// Grows the rectangle by `x` on the left and right and by `y` at the top and bottom (`Inflate(x, y)`).
    pub fn inflate(&mut self, x: f32, y: f32) {
        self.x -= x;
        self.y -= y;
        self.width += 2.0 * x;
        self.height += 2.0 * y;
    }

    /// Moves the rectangle (`Offset(dx, dy)`).
    pub fn offset(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
    }
}

/// A size with integer dimensions (`System.Drawing.Size`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    /// The width.
    pub width: i32,
    /// The height.
    pub height: i32,
}

impl Size {
    /// Creates a size.
    pub const fn new(width: i32, height: i32) -> Size {
        Size { width, height }
    }
}

/// A point with integer coordinates (`System.Drawing.Point`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    /// The x coordinate.
    pub x: i32,
    /// The y coordinate.
    pub y: i32,
}

impl Point {
    /// Creates a point.
    pub const fn new(x: i32, y: i32) -> Point {
        Point { x, y }
    }
}

/// A rectangle with integer coordinates (`System.Drawing.Rectangle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rectangle {
    /// The x coordinate of the upper left corner.
    pub x: i32,
    /// The y coordinate of the upper left corner.
    pub y: i32,
    /// The width.
    pub width: i32,
    /// The height.
    pub height: i32,
}

impl Rectangle {
    /// Creates a rectangle from its location and size.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Rectangle {
        Rectangle { x, y, width, height }
    }

    /// Creates a rectangle from its four edges (`Rectangle.FromLTRB`).
    pub fn from_ltrb(left: i32, top: i32, right: i32, bottom: i32) -> Rectangle {
        Rectangle { x: left, y: top, width: right.wrapping_sub(left), height: bottom.wrapping_sub(top) }
    }

    /// The left edge.
    pub fn left(&self) -> i32 {
        self.x
    }

    /// The top edge.
    pub fn top(&self) -> i32 {
        self.y
    }

    /// The right edge, `x + width`.
    pub fn right(&self) -> i32 {
        self.x.wrapping_add(self.width)
    }

    /// The bottom edge, `y + height`.
    pub fn bottom(&self) -> i32 {
        self.y.wrapping_add(self.height)
    }
}

/// Converts a point to integer coordinates, rounding each half to even (`Geometry.PointFromPointF`).
pub fn point_from_pointf(pointf: PointF) -> Point {
    Point::new(round_to_i32(f64::from(pointf.x)), round_to_i32(f64::from(pointf.y)))
}

/// `(int)Math.Round(value)`: round half to even, then convert with saturation.
fn round_to_i32(value: f64) -> i32 {
    value.round_ties_even() as i32
}

/// Converts an angle in radians, where 0 is to the right, to degrees, where 0 is up
/// (`Geometry.RadiansToDegrees`).
pub fn radians_to_degrees(radians: f64) -> f64 {
    let mut radians = radians - std::f64::consts::PI / 2.0;
    if radians < 0.0 {
        radians += std::f64::consts::PI * 2.0;
    }
    radians * (180.0 / std::f64::consts::PI)
}

/// Converts degrees, where 0 is up, to radians, where 0 is to the right (`Geometry.DegreesToRadians`).
pub fn degrees_to_radians(degrees: f64) -> f64 {
    let radians = degrees * std::f64::consts::PI / 180.0;
    radians + std::f64::consts::PI / 2.0
}

/// The distance between two points, computed in `double` (`Geometry.Distance`).
pub fn distance(pt1: PointF, pt2: PointF) -> f64 {
    let delta1 = f64::from(pt2.x) - f64::from(pt1.x);
    let delta2 = f64::from(pt2.y) - f64::from(pt1.y);
    (delta1 * delta1 + delta2 * delta2).sqrt()
}

/// The distance between two points as a `float` (`Geometry.DistanceF`).
pub fn distance_f(pt1: PointF, pt2: PointF) -> f32 {
    distance(pt1, pt2) as f32
}

/// The square of the distance between two points, in `double` (`Geometry.DistanceSquared`).
pub fn distance_squared(pt1: PointF, pt2: PointF) -> f64 {
    let delta1 = f64::from(pt2.x) - f64::from(pt1.x);
    let delta2 = f64::from(pt2.y) - f64::from(pt1.y);
    delta1 * delta1 + delta2 * delta2
}

/// The point halfway between two points (`Geometry.MidPoint`).
pub fn mid_point(pt1: PointF, pt2: PointF) -> PointF {
    PointF::new((pt1.x + pt2.x) / 2.0, (pt1.y + pt2.y) / 2.0)
}

/// The point a given distance from `pt1` towards `pt2` (`Geometry.DistanceAlongLine`).
pub fn distance_along_line(pt1: PointF, pt2: PointF, distance_along: f64) -> PointF {
    let ratio = distance_along / distance(pt1, pt2);
    PointF::new(
        (f64::from(pt1.x) + f64::from(pt2.x - pt1.x) * ratio) as f32,
        (f64::from(pt1.y) + f64::from(pt2.y - pt1.y) * ratio) as f32,
    )
}

/// The angle in degrees of the line from `pt1` to `pt2`, 0 to the right (`Geometry.Angle(pt1, pt2)`); 0 when
/// the points are equal.
pub fn angle(pt1: PointF, pt2: PointF) -> f32 {
    if pt1 == pt2 {
        0.0
    } else {
        (f64::from(pt2.y - pt1.y).atan2(f64::from(pt2.x - pt1.x)) * 360.0 / (std::f64::consts::PI * 2.0)) as f32
    }
}

/// The angle in degrees at `pt2` between `pt1` and `pt3`, from 0 to 180 (`Geometry.Angle(pt1, pt2, pt3)`);
/// 0 when `pt2` equals one of the others.
pub fn angle3(pt1: PointF, pt2: PointF, pt3: PointF) -> f32 {
    if pt1 == pt2 || pt2 == pt3 {
        return 0.0;
    }
    let mut angle = (f64::from(pt1.y - pt2.y).atan2(f64::from(pt1.x - pt2.x))
        - f64::from(pt3.y - pt2.y).atan2(f64::from(pt3.x - pt2.x)))
    .abs();
    if angle > std::f64::consts::PI {
        angle = (std::f64::consts::PI * 2.0) - angle;
    }
    (angle * 360.0 / (std::f64::consts::PI * 2.0)) as f32
}

/// The point at the given distance and angle (degrees, 0 to the right) from `pt` (`Geometry.MoveDistance`).
pub fn move_distance(pt: PointF, distance: f32, angle: f32) -> PointF {
    let radians = f64::from(angle) / 360.0 * (std::f64::consts::PI * 2.0);
    PointF::new(
        (f64::from(pt.x) + f64::from(distance) * radians.cos()) as f32,
        (f64::from(pt.y) + f64::from(distance) * radians.sin()) as f32,
    )
}

/// `Math.IEEERemainder` as implemented by .NET: `x - y * n` where `n` is `x / y` rounded to the nearest
/// integer, ties to even.
pub fn ieee_remainder(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() || x.is_infinite() || y == 0.0 {
        return f64::NAN;
    }
    if y.is_infinite() {
        return x;
    }
    let regular_mod = x % y;
    if regular_mod.is_nan() {
        return f64::NAN;
    }
    if regular_mod == 0.0 && x.is_sign_negative() {
        return -0.0;
    }
    let sign_x = if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    };
    let alternative = regular_mod - (y.abs() * sign_x);
    if alternative.abs() == regular_mod.abs() {
        let division = x / y;
        let rounded = division.round_ties_even();
        if rounded.abs() > division.abs() { alternative } else { regular_mod }
    } else if alternative.abs() < regular_mod.abs() {
        alternative
    } else {
        regular_mod
    }
}

/// The difference between two directions in radians as an angle between 0 and PI
/// (`Geometry.AngleAbsoluteDifferenceRadians`).
pub fn angle_absolute_difference_radians(angle1: f64, angle2: f64) -> f64 {
    ieee_remainder(angle1 - angle2, std::f64::consts::PI).abs()
}

/// The product of two matrices, `m1` then `m2` (`Geometry.Multiply`).
pub fn multiply(m1: &Matrix, m2: &Matrix) -> Matrix {
    let mut result = *m1;
    result.multiply_order(m2, MatrixOrder::Append);
    result
}

/// Transforms one point (`Geometry.TransformPoint`).
pub fn transform_point(pt: PointF, matrix: &Matrix) -> PointF {
    matrix.transform_point(pt)
}

/// Transforms points without changing the input (`Geometry.TransformPoints`).
pub fn transform_points(pts: &[PointF], matrix: &Matrix) -> Vec<PointF> {
    let mut transformed = pts.to_vec();
    matrix.transform_points(&mut transformed);
    transformed
}

/// Transforms a distance along the x axis (`Geometry.TransformDistance`).
pub fn transform_distance(src: f32, mat: &Matrix) -> f32 {
    let mut pts = [PointF::new(0.0, 0.0), PointF::new(src, 0.0)];
    mat.transform_points(&mut pts);
    distance(pts[0], pts[1]) as f32
}

/// Transforms an angle in degrees (0 is up) with a matrix (`Geometry.TransformAngle`).
pub fn transform_angle(angle_in_degrees: f32, transform: &Matrix) -> f32 {
    let elements = transform.elements();
    if elements[1] == 0.0 && elements[2] == 0.0 {
        return angle_in_degrees;
    }
    let angle_in_radians = f64::from(degrees_to_radians(f64::from(angle_in_degrees)) as f32);
    let origin = PointF::default();
    let pt = PointF::new(angle_in_radians.cos() as f32, angle_in_radians.sin() as f32);
    let transformed_origin = transform_point(origin, transform);
    let transformed_pt = transform_point(pt, transform);
    let transformed_angle =
        f64::from(transformed_pt.y - transformed_origin.y).atan2(f64::from(transformed_pt.x - transformed_origin.x));
    radians_to_degrees(transformed_angle) as f32
}

/// Transforms a rectangle that must not be rotated (`Geometry.TransformRectangle`).
pub fn transform_rectangle(mat: &Matrix, src: RectangleF) -> RectangleF {
    let mut pts = [src.location(), PointF::new(src.right(), src.bottom())];
    mat.transform_points(&mut pts);
    rect_from_points(pts[0].x, pts[0].y, pts[1].x, pts[1].y)
}

/// The bounds of the corners of a transformed rectangle (`Geometry.BoundsOfTransformedRectangle`).
pub fn bounds_of_transformed_rectangle(rect: RectangleF, transform: &Matrix) -> RectangleF {
    let corners = [
        PointF::new(rect.left(), rect.top()),
        PointF::new(rect.right(), rect.top()),
        PointF::new(rect.left(), rect.bottom()),
        PointF::new(rect.right(), rect.bottom()),
    ];
    let corners = transform_points(&corners, transform);
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for c in &corners {
        if c.x < min_x {
            min_x = c.x;
        }
        if c.x > max_x {
            max_x = c.x;
        }
        if c.y < min_y {
            min_y = c.y;
        }
        if c.y > max_y {
            max_y = c.y;
        }
    }
    RectangleF::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// The bounds of a rectangle rotated around a point (`Geometry.BoundsOfRotatedRectangle`).
pub fn bounds_of_rotated_rectangle(rect: RectangleF, rotate_at: PointF, angle: f32) -> RectangleF {
    if angle == 0.0 {
        rect
    } else {
        let mut m = Matrix::new();
        m.rotate_at(angle, rotate_at);
        bounds_of_transformed_rectangle(rect, &m)
    }
}

/// The matrix that maps one rectangle (y up) onto another (`Geometry.CreateRectangleTransform`).
pub fn create_rectangle_transform(source: RectangleF, dest: RectangleF) -> Matrix {
    let source_size = source.size();
    let dest_size = dest.size();
    let mut m = Matrix::new();
    m.translate(-source.left(), -source.top());
    m.scale_order(dest_size.width / source_size.width, dest_size.height / source_size.height, MatrixOrder::Append);
    m.translate_order(dest.left(), dest.top(), MatrixOrder::Append);
    m
}

/// The matrix that maps a rectangle with y down onto one with y up (`Geometry.CreateInvertedRectangleTransform`).
pub fn create_inverted_rectangle_transform(source: RectangleF, dest: RectangleF) -> Matrix {
    let source_size = source.size();
    let dest_size = dest.size();
    let mut m = Matrix::new();
    m.translate(-source.left(), -source.top());
    m.scale_order(dest_size.width / source_size.width, -dest_size.height / source_size.height, MatrixOrder::Append);
    m.translate_order(dest.left(), dest.bottom(), MatrixOrder::Append);
    m
}

/// A copy of the rectangle grown by `delta` on every side (`Geometry.InflateRect`).
pub fn inflate_rect(rect: RectangleF, delta: f32) -> RectangleF {
    let mut r = rect;
    r.inflate(delta, delta);
    r
}

/// Scales a rectangle. Reproduces the C# code, which uses `Bottom` as the new y (`Geometry.ScaleRect`).
pub fn scale_rect(rect: RectangleF, scale: f32) -> RectangleF {
    RectangleF::new(rect.left() * scale, rect.bottom() * scale, rect.width * scale, rect.height * scale)
}

/// The center of a rectangle (`Geometry.RectCenter`).
pub fn rect_center(rect: RectangleF) -> PointF {
    PointF::new((rect.left() + rect.right()) / 2.0, (rect.top() + rect.bottom()) / 2.0)
}

/// The rectangle with two opposite corners (`Geometry.RectFromPoints(x1, y1, x2, y2)`).
pub fn rect_from_points(x1: f32, y1: f32, x2: f32, y2: f32) -> RectangleF {
    let left = f32::min(x1, x2);
    let right = f32::max(x1, x2);
    let top = f32::min(y1, y2);
    let bottom = f32::max(y1, y2);
    RectangleF::new(left, top, right - left, bottom - top)
}

/// The rectangle with two opposite corners (`Geometry.RectFromPoints(pt1, pt2)`).
pub fn rect_from_points_pt(pt1: PointF, pt2: PointF) -> RectangleF {
    rect_from_points(pt1.x, pt1.y, pt2.x, pt2.y)
}

/// The rectangle with a given center and size (`Geometry.RectangleFromCenterSize`).
pub fn rectangle_from_center_size(center: PointF, size: SizeF) -> RectangleF {
    RectangleF::new(center.x - size.width / 2.0, center.y - size.height / 2.0, size.width, size.height)
}

/// Rounds each edge of a rectangle to the nearest integer, half to even (`Geometry.RoundRectangle`).
pub fn round_rectangle(rect: RectangleF) -> Rectangle {
    Rectangle::from_ltrb(
        round_to_i32(f64::from(rect.left())),
        round_to_i32(f64::from(rect.top())),
        round_to_i32(f64::from(rect.right())),
        round_to_i32(f64::from(rect.bottom())),
    )
}

/// The distance of a point from a rectangle, zero inside (`Geometry.DistanceFromRectangle`).
pub fn distance_from_rectangle(rect: RectangleF, point: PointF) -> f32 {
    let mut dist_x = 0.0f32;
    let mut dist_y = 0.0f32;
    if point.x < rect.left() {
        dist_x = rect.left() - point.x;
    } else if point.x > rect.right() {
        dist_x = point.x - rect.right();
    }
    if point.y < rect.top() {
        dist_y = rect.top() - point.y;
    } else if point.y > rect.bottom() {
        dist_y = point.y - rect.bottom();
    }
    if dist_x == 0.0 {
        dist_y
    } else if dist_y == 0.0 {
        dist_x
    } else {
        f64::from(dist_x * dist_x + dist_y * dist_y).sqrt() as f32
    }
}

/// A rectangle of the given size centered on another rectangle (`Geometry.CenteredRectangle`).
pub fn centered_rectangle(size: SizeF, center_on: RectangleF) -> RectangleF {
    let center =
        PointF::new((center_on.left() + center_on.right()) / 2.0, (center_on.top() + center_on.bottom()) / 2.0);
    let upper_left = PointF::new(center.x - size.width / 2.0, center.y - size.height / 2.0);
    RectangleF::from_location_size(upper_left, size)
}

/// True when `container` is strictly outside `contained` in at least one dimension (`Geometry.IsLargerRect`).
pub fn is_larger_rect(container: RectangleF, contained: RectangleF) -> bool {
    container.left() < contained.left()
        || container.right() > contained.right()
        || container.top() < contained.top()
        || container.bottom() > contained.bottom()
}

/// Rounds up to the next multiple of `pixel_size` from `origin`.
fn increase_to_integral_multiple(x: f32, pixel_size: f64, origin: f32) -> f32 {
    (((f64::from(x - origin) / pixel_size).ceil() * pixel_size) + f64::from(origin)) as f32
}

/// Rounds down to the previous multiple of `pixel_size` from `origin`.
fn decrease_to_integral_multiple(x: f32, pixel_size: f64, origin: f32) -> f32 {
    (((f64::from(x - origin) / pixel_size).floor() * pixel_size) + f64::from(origin)) as f32
}

/// Grows a rectangle so that all edges are an exact multiple of `pixel_size` from `origin`
/// (`Geometry.InflateToPixelBoundaries`).
pub fn inflate_to_pixel_boundaries(rect: RectangleF, pixel_size: f64, origin: PointF) -> RectangleF {
    RectangleF::from_ltrb(
        decrease_to_integral_multiple(rect.left(), pixel_size, origin.x),
        decrease_to_integral_multiple(rect.top(), pixel_size, origin.y),
        increase_to_integral_multiple(rect.right(), pixel_size, origin.x),
        increase_to_integral_multiple(rect.bottom(), pixel_size, origin.y),
    )
}

/// True when all edges of two rectangles are within `tolerance` (`Geometry.SimilarRectangles`).
pub fn similar_rectangles(r1: RectangleF, r2: RectangleF, tolerance: f32) -> bool {
    (r1.left() - r2.left()).abs() <= tolerance
        && (r1.right() - r2.right()).abs() <= tolerance
        && (r1.top() - r2.top()).abs() <= tolerance
        && (r1.bottom() - r2.bottom()).abs() <= tolerance
}

/// Finds the two Bezier control points around `p2` (`Geometry.FindControlPoints`).
pub fn find_control_points(p1: PointF, p2: PointF, p3: PointF) -> (PointF, PointF) {
    if p1 == p3 {
        (p2, p2)
    } else {
        let a = angle(p1, p3);
        let c1 = move_distance(p2, distance_f(p2, p1) / 3.0, a + 180.0);
        let c2 = move_distance(p2, distance_f(p2, p3) / 3.0, a);
        (c1, c2)
    }
}

/// Finds the end control point nearest `p1` on the way to `c2` and `p2` (`Geometry.FindEndControlPoint`).
pub fn find_end_control_point(p1: PointF, p2: PointF, c2: PointF) -> PointF {
    if p1 == p2 || p2 == c2 {
        return p1;
    }
    let angle_control = angle(p2, c2);
    let angle_point = angle(p2, p1);
    move_distance(p1, distance_f(p1, p2) / 3.0, angle_point - (angle_control - angle_point) + 180.0)
}

/// The point on the infinite line through `start` and `end` closest to `point`; (NaN, NaN) when the line is a
/// point (`Geometry.ClosestPointOnLine`).
pub fn closest_point_on_line(start: PointF, end: PointF, point: PointF) -> PointF {
    if end.x == start.x && end.y == start.y {
        return PointF::new(f32::NAN, f32::NAN);
    }
    let u = f64::from(
        ((point.x - start.x) * (end.x - start.x) + (point.y - start.y) * (end.y - start.y))
            / ((end.x - start.x) * (end.x - start.x) + (end.y - start.y) * (end.y - start.y)),
    );
    PointF::new(
        (f64::from(start.x) + u * f64::from(end.x - start.x)) as f32,
        (f64::from(start.y) + u * f64::from(end.y - start.y)) as f32,
    )
}

/// The distance of a point from an infinite line (`Geometry.DistanceFromLine`).
pub fn distance_from_line(start: PointF, end: PointF, point: PointF) -> f32 {
    distance_f(closest_point_on_line(start, end, point), point)
}

/// The point on the segment from `start` to `end` closest to `point` (`Geometry.ClosestPointOnLineSegment`).
pub fn closest_point_on_line_segment(start: PointF, end: PointF, point: PointF) -> PointF {
    if end.x == start.x && end.y == start.y {
        return start;
    }
    let (sx, sy) = (f64::from(start.x), f64::from(start.y));
    let (ex, ey) = (f64::from(end.x), f64::from(end.y));
    let (px, py) = (f64::from(point.x), f64::from(point.y));
    let u = ((px - sx) * (ex - sx) + (py - sy) * (ey - sy)) / ((ex - sx) * (ex - sx) + (ey - sy) * (ey - sy));
    if u < 0.0 {
        start
    } else if u > 1.0 {
        end
    } else {
        PointF::new((f64::from(start.x) + u * (ex - sx)) as f32, (f64::from(start.y) + u * (ey - sy)) as f32)
    }
}

/// True when the point is within `error` of the segment (`Geometry.IsPointOnLineSegment`).
pub fn is_point_on_line_segment(start: PointF, end: PointF, point: PointF, error: f32) -> bool {
    let closest = closest_point_on_line_segment(start, end, point);
    distance(closest, point) < f64::from(error)
}

/// The distance of a point from a segment (`Geometry.DistanceFromLineSegment`).
pub fn distance_from_line_segment(start: PointF, end: PointF, point: PointF) -> f32 {
    distance_f(closest_point_on_line_segment(start, end, point), point)
}

/// Whether segments AB and CD intersect and where (`Geometry.LineSegmentsIntersect` with the out parameter).
/// The point is (NaN, NaN) when there is no single intersection point (no intersection, or collinear).
pub fn line_segments_intersect_point(a: PointF, b: PointF, c: PointF, d: PointF) -> (bool, PointF) {
    let none = PointF::new(f32::NAN, f32::NAN);
    let c_m_p = PointF::new(c.x - a.x, c.y - a.y);
    let r = PointF::new(b.x - a.x, b.y - a.y);
    let s = PointF::new(d.x - c.x, d.y - c.y);

    let c_m_pxr = c_m_p.x * r.y - c_m_p.y * r.x;
    let c_m_pxs = c_m_p.x * s.y - c_m_p.y * s.x;
    let rxs = r.x * s.y - r.y * s.x;

    if c_m_pxr == 0.0 {
        // Collinear: they intersect if they overlap; no intersection point.
        let overlap = ((c.x - a.x < 0.0) != (c.x - b.x < 0.0)) || ((c.y - a.y < 0.0) != (c.y - b.y < 0.0));
        return (overlap, none);
    }
    if rxs == 0.0 {
        return (false, none); // parallel
    }
    let rxsr = 1.0 / rxs;
    let t = c_m_pxs * rxsr;
    let u = c_m_pxr * rxsr;
    let intersects = (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u);
    if intersects { (true, PointF::new(a.x + r.x * t, a.y + r.y * t)) } else { (false, none) }
}

/// Whether segments AB and CD intersect (`Geometry.LineSegmentsIntersect`).
pub fn line_segments_intersect(a: PointF, b: PointF, c: PointF, d: PointF) -> bool {
    line_segments_intersect_point(a, b, c, d).0
}

/// Whether a segment touches a rectangle (`Geometry.LineSegmentIntersectsRect`).
pub fn line_segment_intersects_rect(pt1: PointF, pt2: PointF, rect: RectangleF) -> bool {
    if rect.contains_point(pt1) || rect.contains_point(pt2) {
        return true;
    }
    if !rect.intersects_with(rect_from_points_pt(pt1, pt2)) {
        return false;
    }
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    line_segments_intersect(pt1, pt2, PointF::new(l, t), PointF::new(r, t))
        || line_segments_intersect(pt1, pt2, PointF::new(r, t), PointF::new(r, b))
        || line_segments_intersect(pt1, pt2, PointF::new(r, b), PointF::new(l, b))
        || line_segments_intersect(pt1, pt2, PointF::new(l, b), PointF::new(l, t))
}

/// `Math.Sign` of a float (0 for zero; NaN, which throws in .NET, gives 0).
fn sign(value: f32) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

/// True when two points are on the same side of the line through `line1` and `line2`
/// (`Geometry.SameSideOfLine`).
pub fn same_side_of_line(line1: PointF, line2: PointF, point1: PointF, point2: PointF) -> bool {
    let u = (point1.x - line1.x) * (line1.y - line2.y) + (point1.y - line1.y) * (line2.x - line1.x);
    let v = (point2.x - line1.x) * (line1.y - line2.y) + (point2.y - line1.y) * (line2.x - line1.x);
    u == 0.0 || v == 0.0 || sign(u) == sign(v)
}

/// True when the point is inside the triangle (`Geometry.InsideTriangle`).
pub fn inside_triangle(t1: PointF, t2: PointF, t3: PointF, point: PointF) -> bool {
    same_side_of_line(t1, t2, t3, point) && same_side_of_line(t2, t3, t1, point) && same_side_of_line(t1, t3, t2, point)
}

/// The miter amount for a subtended angle in degrees (`Geometry.MiterFactor`).
pub fn miter_factor(subtended_angle: f32) -> f32 {
    let subtended_angle = subtended_angle.abs();
    if subtended_angle > 0.0 && subtended_angle < 180.0 {
        (1.0 / (f64::from(subtended_angle) * std::f64::consts::PI / 360.0).sin()).abs() as f32
    } else {
        1.0
    }
}

/// Millimetres to inches (`Geometry.InchesFromMm`).
pub fn inches_from_mm(mm: f32) -> f32 {
    mm / 25.4
}

/// Millimetres to hundredths of an inch (`Geometry.HundredthsInchesFromMm`).
pub fn hundredths_inches_from_mm(mm: f32) -> f32 {
    mm / 25.4 * 100.0
}

/// Millimetres to points (`Geometry.PointsFromMm`).
pub fn points_from_mm(mm: f32) -> f32 {
    mm / 25.4 * 72.0
}

/// Inches to millimetres (`Geometry.MmFromInches`).
pub fn mm_from_inches(inches: f32) -> f32 {
    inches * 25.4
}

/// Hundredths of an inch to millimetres (`Geometry.MmFromHundredthInches`).
pub fn mm_from_hundredth_inches(hundredth_inches: f32) -> f32 {
    hundredth_inches / 100.0 * 25.4
}

/// Points to millimetres (`Geometry.MmFromPoints`).
pub fn mm_from_points(points: f32) -> f32 {
    points / 72.0 * 25.4
}

/// The bounding box of a set of points; for no points the C# sentinel values give a rectangle with
/// `FromLTRB(MaxValue, MaxValue, MinValue, MinValue)` (`Geometry.BoundingBoxOfPoints`).
pub fn bounding_box_of_points(pts: &[PointF]) -> RectangleF {
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in pts {
        if p.x < min_x {
            min_x = p.x;
        }
        if p.x > max_x {
            max_x = p.x;
        }
        if p.y < min_y {
            min_y = p.y;
        }
        if p.y > max_y {
            max_y = p.y;
        }
    }
    RectangleF::from_ltrb(min_x, min_y, max_x, max_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Round test of `UtilTests` and the .NET semantics of Right and Bottom.
    #[test]
    fn rectangles_and_rounding() {
        let r = RectangleF::new(1.3, 1.0, 5.3, 5.6);
        let t = round_rectangle(r);
        assert_eq!((t.left(), t.top(), t.right(), t.bottom()), (1, 1, 7, 7));
        // Right is computed in f32.
        let r = RectangleF::new(0.1, 0.2, 0.3, 0.4);
        assert_eq!(r.right(), 0.1f32 + 0.3f32);
        assert!(RectangleF::new(0.0, 0.0, 0.0, 5.0).is_empty());
        assert!(RectangleF::new(0.0, 0.0, 2.0, 2.0).contains_point(PointF::new(0.0, 0.0)));
        assert!(!RectangleF::new(0.0, 0.0, 2.0, 2.0).contains_point(PointF::new(2.0, 1.0)));
        let u = RectangleF::union(RectangleF::new(0.0, 0.0, 1.0, 1.0), RectangleF::new(2.0, 3.0, 1.0, 1.0));
        assert_eq!(u, RectangleF::new(0.0, 0.0, 3.0, 4.0));
        assert_eq!(
            RectangleF::intersect(RectangleF::new(0.0, 0.0, 2.0, 2.0), RectangleF::new(5.0, 5.0, 1.0, 1.0)),
            RectangleF::EMPTY
        );
        let mut i = RectangleF::new(1.0, 1.0, 2.0, 2.0);
        i.inflate(1.0, 2.0);
        assert_eq!(i, RectangleF::new(0.0, -1.0, 4.0, 6.0));
        assert_eq!(rect_center(RectangleF::new(0.0, 0.0, 4.0, 2.0)), PointF::new(2.0, 1.0));
        assert_eq!(rect_from_points(5.0, 1.0, 2.0, 7.0), RectangleF::new(2.0, 1.0, 3.0, 6.0));
        assert_eq!(
            rectangle_from_center_size(PointF::new(1.0, 1.0), SizeF::new(4.0, 2.0)),
            RectangleF::new(-1.0, 0.0, 4.0, 2.0)
        );
    }

    /// Angles, distances and moves.
    #[test]
    fn angles_and_distances() {
        assert_eq!(distance(PointF::new(0.0, 0.0), PointF::new(3.0, 4.0)), 5.0);
        assert_eq!(distance_f(PointF::new(0.0, 0.0), PointF::new(3.0, 4.0)), 5.0);
        assert_eq!(angle(PointF::new(0.0, 0.0), PointF::new(0.0, 5.0)), 90.0);
        assert_eq!(angle(PointF::new(1.0, 1.0), PointF::new(1.0, 1.0)), 0.0);
        assert_eq!(angle3(PointF::new(1.0, 0.0), PointF::new(0.0, 0.0), PointF::new(0.0, 1.0)), 90.0);
        let moved = move_distance(PointF::new(1.0, 1.0), 2.0, 0.0);
        assert_eq!(moved, PointF::new(3.0, 1.0));
        assert_eq!(mid_point(PointF::new(0.0, 0.0), PointF::new(4.0, 2.0)), PointF::new(2.0, 1.0));
        assert_eq!(distance_along_line(PointF::new(0.0, 0.0), PointF::new(10.0, 0.0), 2.5), PointF::new(2.5, 0.0));
        assert!((angle_absolute_difference_radians(3.0, 0.1) - (std::f64::consts::PI - 2.9)).abs() < 1e-12);
        assert!(
            (angle_absolute_difference_radians(std::f64::consts::PI * 1.5, 0.0) - std::f64::consts::PI / 2.0).abs()
                < 1e-12
        );
    }

    /// Lines and segments.
    #[test]
    fn lines_and_segments() {
        let a = PointF::new(0.0, 0.0);
        let b = PointF::new(10.0, 0.0);
        assert_eq!(closest_point_on_line_segment(a, b, PointF::new(4.0, 3.0)), PointF::new(4.0, 0.0));
        assert_eq!(closest_point_on_line_segment(a, b, PointF::new(-4.0, 3.0)), a);
        assert_eq!(closest_point_on_line_segment(a, b, PointF::new(14.0, 3.0)), b);
        assert_eq!(distance_from_line_segment(a, b, PointF::new(4.0, 3.0)), 3.0);
        assert!(closest_point_on_line(a, a, b).x.is_nan());
        assert!(is_point_on_line_segment(a, b, PointF::new(5.0, 0.005), 0.01));
        let (hit, p) = line_segments_intersect_point(a, b, PointF::new(5.0, -1.0), PointF::new(5.0, 1.0));
        assert!(hit);
        assert_eq!(p, PointF::new(5.0, 0.0));
        assert!(!line_segments_intersect(a, b, PointF::new(0.0, 1.0), PointF::new(10.0, 1.0)));
        assert!(line_segment_intersects_rect(
            PointF::new(-5.0, 5.0),
            PointF::new(15.0, 5.0),
            RectangleF::new(0.0, 0.0, 10.0, 10.0)
        ));
        assert!(inside_triangle(
            PointF::new(0.0, 0.0),
            PointF::new(10.0, 0.0),
            PointF::new(0.0, 10.0),
            PointF::new(2.0, 2.0)
        ));
        assert!(!inside_triangle(
            PointF::new(0.0, 0.0),
            PointF::new(10.0, 0.0),
            PointF::new(0.0, 10.0),
            PointF::new(9.0, 9.0)
        ));
        assert_eq!(distance_from_rectangle(RectangleF::new(0.0, 0.0, 2.0, 2.0), PointF::new(5.0, 6.0)), 5.0);
    }

    /// Transformations with matrices.
    #[test]
    fn transformations() {
        let mut m = Matrix::new();
        m.scale(2.0, 3.0);
        m.translate_order(1.0, 1.0, MatrixOrder::Append);
        assert_eq!(transform_point(PointF::new(1.0, 1.0), &m), PointF::new(3.0, 4.0));
        let pts = [PointF::new(1.0, 1.0), PointF::new(2.0, 0.0)];
        assert_eq!(transform_points(&pts, &m), vec![PointF::new(3.0, 4.0), PointF::new(5.0, 1.0)]);
        assert_eq!(pts[0], PointF::new(1.0, 1.0));
        assert_eq!(transform_distance(5.0, &m), 10.0);
        let t = create_rectangle_transform(
            RectangleF::new(0.0, 0.0, 10.0, 10.0),
            RectangleF::new(100.0, 100.0, 20.0, 20.0),
        );
        assert_eq!(transform_point(PointF::new(5.0, 5.0), &t), PointF::new(110.0, 110.0));
        let b = bounds_of_transformed_rectangle(RectangleF::new(0.0, 0.0, 2.0, 1.0), &m);
        assert_eq!(b, RectangleF::new(1.0, 1.0, 4.0, 3.0));
        assert_eq!(multiply(&Matrix::new(), &m), m);
        assert_eq!(transform_angle(45.0, &Matrix::new()), 45.0);
        assert_eq!(point_from_pointf(PointF::new(2.5, 3.5)), Point::new(2, 4));
    }

    /// Bezier control points of a straight sequence lie on the line.
    #[test]
    fn control_points_and_conversions() {
        let (c1, c2) = find_control_points(PointF::new(0.0, 0.0), PointF::new(3.0, 0.0), PointF::new(6.0, 0.0));
        assert!((c1.x - 2.0).abs() < 1e-5 && c1.y.abs() < 1e-5);
        assert!((c2.x - 4.0).abs() < 1e-5 && c2.y.abs() < 1e-5);
        assert_eq!(
            find_end_control_point(PointF::new(1.0, 1.0), PointF::new(1.0, 1.0), PointF::new(2.0, 2.0)),
            PointF::new(1.0, 1.0)
        );
        assert_eq!(miter_factor(180.0), 1.0);
        assert!((miter_factor(90.0) - std::f32::consts::SQRT_2).abs() < 1e-6);
        assert_eq!(mm_from_inches(1.0), 25.4);
        let bb = bounding_box_of_points(&[PointF::new(1.0, 5.0), PointF::new(-2.0, 3.0)]);
        assert_eq!(bb, RectangleF::new(-2.0, 3.0, 3.0, 2.0));
        let inflated = inflate_to_pixel_boundaries(RectangleF::new(0.3, 0.3, 1.0, 1.0), 0.5, PointF::new(0.0, 0.0));
        assert_eq!(inflated, RectangleF::new(0.0, 0.0, 1.5, 1.5));
        assert!(similar_rectangles(RectangleF::new(0.0, 0.0, 1.0, 1.0), RectangleF::new(0.01, 0.0, 1.0, 1.0), 0.02));
        assert!(is_larger_rect(RectangleF::new(0.0, 0.0, 5.0, 5.0), RectangleF::new(1.0, 1.0, 2.0, 2.0)));
        assert_eq!(
            centered_rectangle(SizeF::new(2.0, 2.0), RectangleF::new(0.0, 0.0, 10.0, 10.0)),
            RectangleF::new(4.0, 4.0, 2.0, 2.0)
        );
        assert_eq!(scale_rect(RectangleF::new(1.0, 2.0, 3.0, 4.0), 2.0), RectangleF::new(2.0, 12.0, 6.0, 8.0));
    }
}
