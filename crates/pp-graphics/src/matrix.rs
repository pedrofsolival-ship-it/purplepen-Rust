//! The affine 2D transformation matrix of `Graphics2D/Matrix.cs`.
//!
//! The six elements are kept in `double`, as in the C# class, and points are transformed in `double` and
//! rounded to `float` at the end. The order of the operations of `Scale`, `Rotate`, `Translate` and the others
//! follows `MatrixOrder`: `Prepend` applies the new transformation first, `Append` applies it last.

use crate::geometry::PointF;

/// The order in which a new transformation is combined with the existing matrix (`MatrixOrder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixOrder {
    /// The new transformation is applied before the existing ones (the default of the C# overloads).
    Prepend,
    /// The new transformation is applied after the existing ones.
    Append,
}

/// An affine transformation: `x' = x * m11 + y * m21 + offset_x`, `y' = x * m12 + y * m22 + offset_y`.
#[derive(Debug, Clone, Copy)]
pub struct Matrix {
    /// Element m11.
    m11: f64,
    /// Element m12.
    m12: f64,
    /// Element m21.
    m21: f64,
    /// Element m22.
    m22: f64,
    /// Translation in x.
    offset_x: f64,
    /// Translation in y.
    offset_y: f64,
}

impl Default for Matrix {
    /// The identity matrix.
    fn default() -> Self {
        Matrix::new()
    }
}

impl PartialEq for Matrix {
    /// `Matrix.Equals`: all elements equal. As in the C# code, the offsets are compared against the
    /// single-precision `OffsetX` and `OffsetY` of the other matrix.
    fn eq(&self, other: &Matrix) -> bool {
        self.m11 == other.m11
            && self.m12 == other.m12
            && self.m21 == other.m21
            && self.m22 == other.m22
            && self.offset_x == f64::from(other.offset_x())
            && self.offset_y == f64::from(other.offset_y())
    }
}

impl Matrix {
    /// The identity matrix.
    pub fn new() -> Matrix {
        Matrix { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, offset_x: 0.0, offset_y: 0.0 }
    }

    /// A matrix from its six elements (`new Matrix(m11, m12, m21, m22, dx, dy)`).
    pub fn from_elements(m11: f32, m12: f32, m21: f32, m22: f32, dx: f32, dy: f32) -> Matrix {
        Matrix {
            m11: f64::from(m11),
            m12: f64::from(m12),
            m21: f64::from(m21),
            m22: f64::from(m22),
            offset_x: f64::from(dx),
            offset_y: f64::from(dy),
        }
    }

    /// A matrix from six `double` elements (the private constructor of the C# class).
    fn from_doubles(m11: f64, m12: f64, m21: f64, m22: f64, dx: f64, dy: f64) -> Matrix {
        Matrix { m11, m12, m21, m22, offset_x: dx, offset_y: dy }
    }

    /// The six elements as `float`: m11, m12, m21, m22, offset x, offset y (`Elements`).
    pub fn elements(&self) -> [f32; 6] {
        [self.m11 as f32, self.m12 as f32, self.m21 as f32, self.m22 as f32, self.offset_x as f32, self.offset_y as f32]
    }

    /// The translation in x (`OffsetX`).
    pub fn offset_x(&self) -> f32 {
        self.offset_x as f32
    }

    /// The translation in y (`OffsetY`).
    pub fn offset_y(&self) -> f32 {
        self.offset_y as f32
    }

    /// Resets to the identity (`Reset`).
    pub fn reset(&mut self) {
        *self = Matrix::new();
    }

    /// `this = this * matrix` (the new transformation is applied last).
    fn append(&mut self, m: &Matrix) {
        let m11 = self.m11 * m.m11 + self.m12 * m.m21;
        let m12 = self.m11 * m.m12 + self.m12 * m.m22;
        let m21 = self.m21 * m.m11 + self.m22 * m.m21;
        let m22 = self.m21 * m.m12 + self.m22 * m.m22;
        let offset_x = self.offset_x * m.m11 + self.offset_y * m.m21 + m.offset_x;
        let offset_y = self.offset_x * m.m12 + self.offset_y * m.m22 + m.offset_y;
        *self = Matrix::from_doubles(m11, m12, m21, m22, offset_x, offset_y);
    }

    /// `this = matrix * this` (the new transformation is applied first).
    fn prepend(&mut self, m: &Matrix) {
        let m11 = m.m11 * self.m11 + m.m12 * self.m21;
        let m12 = m.m11 * self.m12 + m.m12 * self.m22;
        let m21 = m.m21 * self.m11 + m.m22 * self.m21;
        let m22 = m.m21 * self.m12 + m.m22 * self.m22;
        let offset_x = m.offset_x * self.m11 + m.offset_y * self.m21 + self.offset_x;
        let offset_y = m.offset_x * self.m12 + m.offset_y * self.m22 + self.offset_y;
        *self = Matrix::from_doubles(m11, m12, m21, m22, offset_x, offset_y);
    }

    /// Combines `m` with this matrix in the given order.
    fn combine(&mut self, m: &Matrix, order: MatrixOrder) {
        match order {
            MatrixOrder::Prepend => self.prepend(m),
            MatrixOrder::Append => self.append(m),
        }
    }

    /// `Multiply(matrix)`: prepends `matrix`.
    pub fn multiply(&mut self, matrix: &Matrix) {
        self.prepend(matrix);
    }

    /// `Multiply(matrix, order)`.
    pub fn multiply_order(&mut self, matrix: &Matrix, order: MatrixOrder) {
        self.combine(matrix, order);
    }

    /// `Translate(offsetX, offsetY)`: prepends the translation.
    pub fn translate(&mut self, offset_x: f32, offset_y: f32) {
        self.translate_order(offset_x, offset_y, MatrixOrder::Prepend);
    }

    /// `Translate(offsetX, offsetY, order)`.
    pub fn translate_order(&mut self, offset_x: f32, offset_y: f32, order: MatrixOrder) {
        let m = Matrix::from_doubles(1.0, 0.0, 0.0, 1.0, f64::from(offset_x), f64::from(offset_y));
        self.combine(&m, order);
    }

    /// `Scale(scaleX, scaleY)`: prepends the scaling.
    pub fn scale(&mut self, scale_x: f32, scale_y: f32) {
        self.scale_order(scale_x, scale_y, MatrixOrder::Prepend);
    }

    /// `Scale(scaleX, scaleY, order)`.
    pub fn scale_order(&mut self, scale_x: f32, scale_y: f32, order: MatrixOrder) {
        let m = Matrix::from_doubles(f64::from(scale_x), 0.0, 0.0, f64::from(scale_y), 0.0, 0.0);
        self.combine(&m, order);
    }

    /// `Shear(shearX, shearY)`: prepends the shear.
    pub fn shear(&mut self, shear_x: f32, shear_y: f32) {
        self.shear_order(shear_x, shear_y, MatrixOrder::Prepend);
    }

    /// `Shear(shearX, shearY, order)`.
    pub fn shear_order(&mut self, shear_x: f32, shear_y: f32, order: MatrixOrder) {
        let m = Matrix::from_doubles(1.0, f64::from(shear_y), f64::from(shear_x), 1.0, 0.0, 0.0);
        self.combine(&m, order);
    }

    /// `Rotate(angle)`: prepends a rotation by `angle` degrees.
    pub fn rotate(&mut self, angle: f32) {
        self.rotate_order(angle, MatrixOrder::Prepend);
    }

    /// `Rotate(angle, order)`.
    pub fn rotate_order(&mut self, angle: f32, order: MatrixOrder) {
        let theta = f64::from(angle) * std::f64::consts::PI / 180.0;
        let m = Matrix::from_doubles(theta.cos(), theta.sin(), -theta.sin(), theta.cos(), 0.0, 0.0);
        self.combine(&m, order);
    }

    /// `RotateAt(angle, point)`: prepends a rotation around a point.
    pub fn rotate_at(&mut self, angle: f32, point: PointF) {
        self.rotate_at_order(angle, point, MatrixOrder::Prepend);
    }

    /// `RotateAt(angle, point, order)`.
    pub fn rotate_at_order(&mut self, angle: f32, point: PointF, order: MatrixOrder) {
        match order {
            MatrixOrder::Prepend => {
                self.translate_order(point.x, point.y, MatrixOrder::Prepend);
                self.rotate_order(angle, MatrixOrder::Prepend);
                self.translate_order(-point.x, -point.y, MatrixOrder::Prepend);
            }
            MatrixOrder::Append => {
                self.translate_order(-point.x, -point.y, MatrixOrder::Append);
                self.rotate_order(angle, MatrixOrder::Append);
                self.translate_order(point.x, point.y, MatrixOrder::Append);
            }
        }
    }

    /// The determinant of the linear part.
    fn determinant(&self) -> f64 {
        self.m11 * self.m22 - self.m12 * self.m21
    }

    /// True when the matrix can be inverted (`IsInvertible`).
    pub fn is_invertible(&self) -> bool {
        self.determinant() != 0.0
    }

    /// Inverts the matrix (`Invert`); an error when the determinant is zero (`InvalidOperationException`).
    /// The offset formulas are those of the C# code.
    pub fn invert(&mut self) -> Result<(), crate::errors::InvalidOperationException> {
        if !self.is_invertible() {
            return Err(crate::errors::InvalidOperationException::new("Transform is not invertible."));
        }
        let d = self.determinant();
        let m11 = self.m22;
        let m12 = -self.m12;
        let m21 = -self.m21;
        let m22 = self.m11;
        let offset_x = self.m21 * self.offset_y - self.m22 * self.offset_x;
        let offset_y = self.m12 * self.offset_x - self.m11 * self.offset_y;
        self.m11 = m11 / d;
        self.m12 = m12 / d;
        self.m21 = m21 / d;
        self.m22 = m22 / d;
        self.offset_x = offset_x / d;
        self.offset_y = offset_y / d;
        Ok(())
    }

    /// True when the matrix is the identity (`IsIdentity`).
    pub fn is_identity(&self) -> bool {
        self.m11 == 1.0
            && self.m12 == 0.0
            && self.m21 == 0.0
            && self.m22 == 1.0
            && self.offset_x == 0.0
            && self.offset_y == 0.0
    }

    /// Transforms one point (the private `TransformPoint`): computed in `double`, rounded to `float`.
    pub fn transform_point(&self, point: PointF) -> PointF {
        let x = f64::from(point.x);
        let y = f64::from(point.y);
        PointF::new(
            (x * self.m11 + y * self.m21 + self.offset_x) as f32,
            (x * self.m12 + y * self.m22 + self.offset_y) as f32,
        )
    }

    /// Transforms one vector, ignoring the translation (the private `TransformVector`).
    pub fn transform_vector(&self, point: PointF) -> PointF {
        let x = f64::from(point.x);
        let y = f64::from(point.y);
        PointF::new((x * self.m11 + y * self.m21) as f32, (x * self.m12 + y * self.m22) as f32)
    }

    /// Transforms the points in place (`TransformPoints`).
    pub fn transform_points(&self, points: &mut [PointF]) {
        for p in points.iter_mut() {
            *p = self.transform_point(*p);
        }
    }

    /// Transforms the vectors in place, ignoring the translation (`TransformVectors`).
    pub fn transform_vectors(&self, points: &mut [PointF]) {
        for p in points.iter_mut() {
            *p = self.transform_vector(*p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prepend and append differ: translate then scale.
    #[test]
    fn order_of_operations() {
        let mut m = Matrix::new();
        m.translate(10.0, 0.0);
        m.scale(2.0, 2.0);
        // Prepend: scale applies first, then translation.
        assert_eq!(m.transform_point(PointF::new(1.0, 1.0)), PointF::new(12.0, 2.0));

        let mut m = Matrix::new();
        m.translate(10.0, 0.0);
        m.scale_order(2.0, 2.0, MatrixOrder::Append);
        // Append: translation applies first, then scale.
        assert_eq!(m.transform_point(PointF::new(1.0, 1.0)), PointF::new(22.0, 2.0));
    }

    /// Rotation by 90 degrees (y axis down, as in System.Drawing), around a point, and identity checks.
    #[test]
    fn rotation_and_identity() {
        let mut m = Matrix::new();
        assert!(m.is_identity());
        m.rotate(90.0);
        let p = m.transform_point(PointF::new(1.0, 0.0));
        assert!((p.x - 0.0).abs() < 1e-6 && (p.y - 1.0).abs() < 1e-6);
        assert!(!m.is_identity());

        let mut m = Matrix::new();
        m.rotate_at(180.0, PointF::new(5.0, 5.0));
        let p = m.transform_point(PointF::new(6.0, 5.0));
        assert!((p.x - 4.0).abs() < 1e-5 && (p.y - 5.0).abs() < 1e-5);
    }

    /// Elements, offsets, vectors and inversion.
    #[test]
    fn elements_and_invert() {
        let mut m = Matrix::from_elements(2.0, 0.0, 0.0, 4.0, 3.0, 5.0);
        assert_eq!(m.elements(), [2.0, 0.0, 0.0, 4.0, 3.0, 5.0]);
        assert_eq!((m.offset_x(), m.offset_y()), (3.0, 5.0));
        assert_eq!(m.transform_vector(PointF::new(1.0, 1.0)), PointF::new(2.0, 4.0));
        assert!(m.is_invertible());
        m.invert().unwrap();
        assert_eq!(m.elements()[0], 0.5);
        assert_eq!(m.elements()[3], 0.25);
        let mut singular = Matrix::from_elements(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert!(singular.invert().is_err());
        singular.reset();
        assert!(singular.is_identity());
    }
}
