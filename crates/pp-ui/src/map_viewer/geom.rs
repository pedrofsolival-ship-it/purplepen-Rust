//! The double precision geometry of the C# viewer: Avalonia's `Point`, `Rect` and `Matrix`, with the arithmetic of
//! the operations that `PanAndZoom`, `MapViewer` and `CachedDrawing` use (`Union`, `Intersect`, `Inflate`,
//! `Contains`, `Intersects`, matrix product and inverse), so that the viewport and the cache decisions come out as
//! in C#.
//!
//! A `Rect` has a positive width and height; in world coordinates its `top` is the smallest y (the bottom of the map
//! on screen), as in the C# code.

use pp_core::geometry::{PointF, RectangleF};

/// A point (`Avalonia.Point`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointD {
    /// X.
    pub x: f64,
    /// Y.
    pub y: f64,
}

impl PointD {
    /// A point.
    pub const fn new(x: f64, y: f64) -> PointD {
        PointD { x, y }
    }

    /// The single precision point (`Conv.ToPointF`).
    pub fn to_point_f(self) -> PointF {
        PointF::new(self.x as f32, self.y as f32)
    }

    /// The distance to another point (`Point.Distance`).
    pub fn distance(self, other: PointD) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

/// A rectangle (`Avalonia.Rect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectD {
    /// Left.
    pub x: f64,
    /// Top (smallest y).
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

impl RectD {
    /// A rectangle.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> RectD {
        RectD { x, y, width, height }
    }

    /// The rectangle between two corners (`new Rect(Point, Point)`).
    pub fn from_points(a: PointD, b: PointD) -> RectD {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        RectD::new(x, y, a.x.max(b.x) - x, a.y.max(b.y) - y)
    }

    /// The rectangle of a single precision rectangle (`Conv.ToAvRect`).
    pub fn from_rectangle_f(r: RectangleF) -> RectD {
        RectD::new(f64::from(r.x), f64::from(r.y), f64::from(r.width), f64::from(r.height))
    }

    /// The single precision rectangle (`Conv.ToRectangleF`).
    pub fn to_rectangle_f(self) -> RectangleF {
        RectangleF::new(self.x as f32, self.y as f32, self.width as f32, self.height as f32)
    }

    /// Left.
    pub fn left(&self) -> f64 {
        self.x
    }

    /// Top.
    pub fn top(&self) -> f64 {
        self.y
    }

    /// Right.
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    /// Bottom.
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// The center (`Center`).
    pub fn center(&self) -> PointD {
        PointD::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// `Contains(Point)`.
    pub fn contains_point(&self, p: PointD) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    /// `Contains(Rect)`.
    pub fn contains(&self, r: &RectD) -> bool {
        r.x >= self.x && r.y >= self.y && r.right() <= self.right() && r.bottom() <= self.bottom()
    }

    /// `Intersects(Rect)`.
    pub fn intersects(&self, r: &RectD) -> bool {
        r.x < self.right() && self.x < r.right() && r.y < self.bottom() && self.y < r.bottom()
    }

    /// `Intersect(Rect)`: the common part, or the empty rectangle `(0, 0, 0, 0)`.
    pub fn intersect(&self, r: &RectD) -> RectD {
        let new_left = if r.x > self.x { r.x } else { self.x };
        let new_top = if r.y > self.y { r.y } else { self.y };
        let new_right = if r.right() < self.right() { r.right() } else { self.right() };
        let new_bottom = if r.bottom() < self.bottom() { r.bottom() } else { self.bottom() };
        if new_right > new_left && new_bottom > new_top {
            RectD::new(new_left, new_top, new_right - new_left, new_bottom - new_top)
        } else {
            RectD::default()
        }
    }

    /// `Union(Rect)`: a rectangle with zero width and height does not count.
    pub fn union(&self, r: &RectD) -> RectD {
        if self.width == 0.0 && self.height == 0.0 {
            *r
        } else if r.width == 0.0 && r.height == 0.0 {
            *self
        } else {
            let x1 = self.x.min(r.x);
            let x2 = self.right().max(r.right());
            let y1 = self.y.min(r.y);
            let y2 = self.bottom().max(r.bottom());
            RectD::from_points(PointD::new(x1, y1), PointD::new(x2, y2))
        }
    }

    /// `Inflate(new Thickness(dx, dy))`.
    pub fn inflate(&self, dx: f64, dy: f64) -> RectD {
        RectD::new(self.x - dx, self.y - dy, self.width + dx + dx, self.height + dy + dy)
    }

    /// True when the rectangle has no area or is not finite (`IsEmptyRequest` of `CachedDrawing`).
    pub fn is_empty_or_not_finite(&self) -> bool {
        !self.width.is_finite() || !self.height.is_finite() || self.width <= 0.0 || self.height <= 0.0
    }
}

/// An affine matrix (`Avalonia.Matrix`, row vectors: `p' = p * M`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatrixD {
    /// Scale x.
    pub m11: f64,
    /// Skew y.
    pub m12: f64,
    /// Skew x.
    pub m21: f64,
    /// Scale y.
    pub m22: f64,
    /// Translation x.
    pub m31: f64,
    /// Translation y.
    pub m32: f64,
    /// The perspective term `M33` (`m13 = m23 = 0` always). The inverse of a matrix can have it one unit in the last
    /// place away from 1; Avalonia then transforms points through the single precision perspective path.
    pub m33: f64,
}

impl Default for MatrixD {
    fn default() -> MatrixD {
        MatrixD::IDENTITY
    }
}

impl MatrixD {
    /// The identity.
    pub const IDENTITY: MatrixD = MatrixD { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 0.0, m32: 0.0, m33: 1.0 };

    /// `Matrix.CreateTranslation`.
    pub fn translation(x: f64, y: f64) -> MatrixD {
        MatrixD { m31: x, m32: y, ..MatrixD::IDENTITY }
    }

    /// `Matrix.CreateScale`.
    pub fn scale(x: f64, y: f64) -> MatrixD {
        MatrixD { m11: x, m22: y, ..MatrixD::IDENTITY }
    }

    /// `a * b` (first `a`, then `b`), with the terms of the 3 x 3 product of Avalonia (the perspective row is
    /// `0, 0, 1`).
    pub fn multiply(a: &MatrixD, b: &MatrixD) -> MatrixD {
        MatrixD {
            m11: a.m11 * b.m11 + a.m12 * b.m21,
            m12: a.m11 * b.m12 + a.m12 * b.m22,
            m21: a.m21 * b.m11 + a.m22 * b.m21,
            m22: a.m21 * b.m12 + a.m22 * b.m22,
            m31: a.m31 * b.m11 + a.m32 * b.m21 + a.m33 * b.m31,
            m32: a.m31 * b.m12 + a.m32 * b.m22 + a.m33 * b.m32,
            m33: a.m33 * b.m33,
        }
    }

    /// The determinant (`GetDeterminant`, with `m13 = m23 = 0`, `m33 = 1`).
    pub fn determinant(&self) -> f64 {
        self.m11 * (self.m22 * self.m33 - 0.0 * self.m32) - self.m12 * (self.m21 * self.m33 - 0.0 * self.m31)
            + 0.0 * (self.m21 * self.m32 - self.m22 * self.m31)
    }

    /// The inverse (`Invert`); the identity for a singular matrix (the C# would throw; the viewer never has one
    /// when it draws).
    pub fn invert(&self) -> MatrixD {
        let d = self.determinant();
        if d.abs() < 2.220_446_049_250_313e-16 {
            return MatrixD::IDENTITY;
        }
        let invdet = 1.0 / d;
        MatrixD {
            m11: (self.m22 * self.m33 - self.m32 * 0.0) * invdet,
            m12: (0.0 * self.m32 - self.m12 * self.m33) * invdet,
            m21: (0.0 * self.m31 - self.m21 * self.m33) * invdet,
            m22: (self.m11 * self.m33 - 0.0 * self.m31) * invdet,
            m31: (self.m21 * self.m32 - self.m22 * self.m31) * invdet,
            m32: (self.m31 * self.m12 - self.m11 * self.m32) * invdet,
            m33: (self.m11 * self.m22 - self.m21 * self.m12) * invdet,
        }
    }

    /// `Transform(Point)`.
    pub fn transform(&self, p: PointD) -> PointD {
        if self.m33 != 1.0 {
            // `ContainsPerspective`: Avalonia goes through `Matrix4x4` and `Vector3` in single precision.
            let (x, y) = (p.x as f32, p.y as f32);
            let tx = x * self.m11 as f32 + y * self.m21 as f32 + self.m31 as f32;
            let ty = x * self.m12 as f32 + y * self.m22 as f32 + self.m32 as f32;
            let tz = self.m33 as f32;
            let z = 1.0 / tz;
            return PointD::new(f64::from(tx * z), f64::from(ty * z));
        }
        let xadd = p.y * self.m21 + self.m31;
        let yadd = p.x * self.m12 + self.m32;
        PointD::new(p.x * self.m11 + xadd, p.y * self.m22 + yadd)
    }

    /// The single precision matrix of the graphics code (`MatrixFromAvMatrix` of `HighlightDrawing`).
    pub fn to_matrix(&self) -> pp_core::matrix::Matrix {
        pp_core::matrix::Matrix::from_elements(
            self.m11 as f32,
            self.m12 as f32,
            self.m21 as f32,
            self.m22 as f32,
            self.m31 as f32,
            self.m32 as f32,
        )
    }
}
