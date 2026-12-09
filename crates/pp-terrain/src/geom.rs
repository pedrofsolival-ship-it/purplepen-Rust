//! Small geometric types shared by the modules.

use serde::Deserialize;

/// A coordinate in double precision, in mm on paper, Y up (the NTS `Coordinate` of the C# code).
pub type Coord = geo::Coord<f64>;

/// A point in single precision as stored by the map model (`System.Drawing.PointF`), as `[x, y]`.
pub type PointF = [f32; 2];

/// Widens a single precision point to a double precision coordinate, exactly.
pub fn widen(point: PointF) -> Coord {
    Coord { x: f64::from(point[0]), y: f64::from(point[1]) }
}

/// A rectangle in single precision (`System.Drawing.RectangleF`), in mm on paper.
///
/// As in .NET, `top` is the smallest Y and `bottom` the largest; `right` and `bottom` are computed in
/// single precision (`x + width`, `y + height`), which matters for exact equivalence.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct RectF {
    /// Left edge (smallest X).
    pub x: f32,
    /// Smallest Y.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl RectF {
    /// Smallest X (`RectangleF.Left`).
    pub fn left(&self) -> f32 {
        self.x
    }

    /// Largest X (`RectangleF.Right`), computed in single precision.
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// Smallest Y (`RectangleF.Top`).
    pub fn top(&self) -> f32 {
        self.y
    }

    /// Largest Y (`RectangleF.Bottom`), computed in single precision.
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}
