//! `MoveAllComputations.cs` (phase 5, batch 5.2b): the transform of the "move all controls" command, from the
//! kind of move and the points that the user picked.

use crate::geometry::{self, PointF};
use crate::matrix::{Matrix, MatrixOrder};

/// The kind of "move all controls" action (`MoveAllControlsAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MoveAllControlsAction {
    /// No move (`None`).
    #[default]
    None,
    /// Move (`Move`).
    Move,
    /// Move and scale (`MoveScale`).
    MoveScale,
    /// Move and rotate (`MoveRotate`).
    MoveRotate,
    /// Move, rotate and scale (`MoveRotateScale`).
    MoveRotateScale,
}

/// The transform of a "move all controls" action (`MoveAllComputations`).
#[derive(Debug, Clone, PartialEq)]
pub struct MoveAllComputations {
    /// The kind of action (`action`).
    action: MoveAllControlsAction,
    /// The points that control it (`points`).
    points: Vec<PointF>,
    /// The offset in x (`xOffset`).
    x_offset: f32,
    /// The offset in y (`yOffset`).
    y_offset: f32,
    /// The scale (`scale`).
    scale: f64,
    /// The rotation in degrees (`rotation`).
    rotation: f64,
}

impl MoveAllComputations {
    /// The transform of an action and the points that control it: 2 points for a move, 4 points for a move with
    /// scale and/or rotation; the first of the second pair is a point after the first transform
    /// (`new MoveAllComputations(action, points)`). Missing points count as the origin.
    pub fn new(action: MoveAllControlsAction, points: &[PointF]) -> MoveAllComputations {
        if action == MoveAllControlsAction::None {
            return MoveAllComputations {
                action,
                points: Vec::new(),
                x_offset: 0.0,
                y_offset: 0.0,
                scale: 1.0,
                rotation: 0.0,
            };
        }

        let pt = |i: usize| points.get(i).copied().unwrap_or_default();
        let x_offset = pt(1).x - pt(0).x;
        let y_offset = pt(1).y - pt(0).y;

        let scale = if matches!(action, MoveAllControlsAction::MoveScale | MoveAllControlsAction::MoveRotateScale) {
            // Determine amount of scale.
            let dist1 = geometry::distance(pt(1), pt(2));
            let dist2 = geometry::distance(pt(1), pt(3));
            if dist1 == 0.0 || dist2 == 0.0 { 1.0 } else { (dist2 / dist1).abs() }
        } else {
            1.0
        };

        let rotation = if matches!(action, MoveAllControlsAction::MoveRotate | MoveAllControlsAction::MoveRotateScale) {
            // Determine amount of rotation.
            if pt(1) == pt(2) || pt(1) == pt(3) {
                0.0
            } else {
                let angle1 = f64::from(geometry::angle(pt(1), pt(2)));
                let angle2 = f64::from(geometry::angle(pt(1), pt(3)));
                geometry::ieee_remainder(angle2 - angle1, 360.0)
            }
        } else {
            0.0
        };

        MoveAllComputations { action, points: points.to_vec(), x_offset, y_offset, scale, rotation }
    }

    /// The offset in x (`XOffset`).
    pub fn x_offset(&self) -> f32 {
        self.x_offset
    }

    /// The offset in y (`YOffset`).
    pub fn y_offset(&self) -> f32 {
        self.y_offset
    }

    /// The scale (`Scale`).
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// The rotation in degrees (`Rotation`).
    pub fn rotation(&self) -> f64 {
        self.rotation
    }

    /// The transform: translate the first point to the origin, scale, rotate, translate to the second point
    /// (`Matrix`); the identity for no action.
    pub fn matrix(&self) -> Matrix {
        let mut matrix = Matrix::new();
        if self.action == MoveAllControlsAction::None {
            return matrix;
        }
        let pt = |i: usize| self.points.get(i).copied().unwrap_or_default();
        matrix.translate_order(-pt(0).x, -pt(0).y, MatrixOrder::Append);
        if self.scale != 1.0 {
            matrix.scale_order(self.scale as f32, self.scale as f32, MatrixOrder::Append);
        }
        if self.rotation != 0.0 {
            matrix.rotate_order(self.rotation as f32, MatrixOrder::Append);
        }
        matrix.translate_order(pt(1).x, pt(1).y, MatrixOrder::Append);
        matrix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_scale_rotate() {
        let none = MoveAllComputations::new(MoveAllControlsAction::None, &[]);
        assert_eq!(Matrix::new(), none.matrix());

        let points = [PointF::new(0.0, 0.0), PointF::new(10.0, 5.0), PointF::new(11.0, 5.0), PointF::new(10.0, 7.0)];
        let c = MoveAllComputations::new(MoveAllControlsAction::MoveRotateScale, &points);
        assert_eq!(10.0, c.x_offset());
        assert_eq!(5.0, c.y_offset());
        assert!((c.scale() - 2.0).abs() < 1e-9);
        assert!((c.rotation() - 90.0).abs() < 1e-4);
        let mut p = [PointF::new(1.0, 0.0)];
        c.matrix().transform_points(&mut p);
        assert!((p[0].x - 10.0).abs() < 1e-4 && (p[0].y - 7.0).abs() < 1e-4);
    }
}
