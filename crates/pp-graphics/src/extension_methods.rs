//! `RectangleFExtension` and `MatrixExtensions` of `Graphics2D/ExtensionMethods.cs`, as extension traits.

use crate::geometry::{PointF, RectangleF};
use crate::matrix::Matrix;
use pp_dotnet::fixed_point::format_f32;

/// The extension methods of `RectangleF`.
pub trait RectangleFExtension {
    /// The center of the rectangle (`Center`).
    fn center(&self) -> PointF;
    /// The top left corner (`TopLeft`).
    fn top_left(&self) -> PointF;
    /// The top right corner (`TopRight`).
    fn top_right(&self) -> PointF;
    /// The bottom right corner (`BottomRight`).
    fn bottom_right(&self) -> PointF;
    /// The bottom left corner (`BottomLeft`).
    fn bottom_left(&self) -> PointF;
    /// The text `[L=..,T=..,R=..,B=..]` with two decimals (`LTRBString`, invariant culture).
    fn ltrb_string(&self) -> String;
}

impl RectangleFExtension for RectangleF {
    /// The center of the rectangle.
    fn center(&self) -> PointF {
        PointF::new((self.left() + self.right()) / 2.0, (self.top() + self.bottom()) / 2.0)
    }

    /// The top left corner (the location).
    fn top_left(&self) -> PointF {
        self.location()
    }

    /// The top right corner.
    fn top_right(&self) -> PointF {
        PointF::new(self.right(), self.top())
    }

    /// The bottom right corner.
    fn bottom_right(&self) -> PointF {
        PointF::new(self.right(), self.bottom())
    }

    /// The bottom left corner.
    fn bottom_left(&self) -> PointF {
        PointF::new(self.left(), self.bottom())
    }

    /// The text `[L=..,T=..,R=..,B=..]` with two decimals.
    fn ltrb_string(&self) -> String {
        format!(
            "[L={},T={},R={},B={}]",
            format_f32(self.left(), 2),
            format_f32(self.top(), 2),
            format_f32(self.right(), 2),
            format_f32(self.bottom(), 2)
        )
    }
}

/// The extension methods of `Matrix`.
pub trait MatrixExtensions {
    /// Transforms one point (`Transform`).
    fn transform(&self, pt: PointF) -> PointF;
}

impl MatrixExtensions for Matrix {
    /// Transforms one point.
    fn transform(&self, pt: PointF) -> PointF {
        self.transform_point(pt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Corners, center, text and the matrix extension.
    #[test]
    fn extensions() {
        let r = RectangleF::new(1.0, 2.0, 4.0, 6.0);
        assert_eq!(r.center(), PointF::new(3.0, 5.0));
        assert_eq!(r.top_left(), PointF::new(1.0, 2.0));
        assert_eq!(r.top_right(), PointF::new(5.0, 2.0));
        assert_eq!(r.bottom_right(), PointF::new(5.0, 8.0));
        assert_eq!(r.bottom_left(), PointF::new(1.0, 8.0));
        assert_eq!(r.ltrb_string(), "[L=1.00,T=2.00,R=5.00,B=8.00]");
        let mut m = Matrix::new();
        m.translate(1.0, 2.0);
        assert_eq!(m.transform(PointF::new(1.0, 1.0)), PointF::new(2.0, 3.0));
    }
}
