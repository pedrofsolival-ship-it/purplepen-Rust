//! The terrain surface as a thin-plate spline through a sample of the contour points (`TpsSurface.cs`).
//!
//! Batch A (Sonnet; the same task is given to Haiku in `pilot/tps_haiku.rs` for comparison).

use crate::surface::SurfacePoint;

/// Coordinates are scaled from mm to keep the kernel values moderate.
const SCALE: f64 = 0.01;
/// Small smoothing term on the diagonal that keeps the system well conditioned.
const SMOOTHING: f64 = 1e-4;

/// A thin-plate spline surface (`TpsSurface`).
#[derive(Debug, Clone)]
pub struct TpsSurface {
    xs: Vec<f64>,
    ys: Vec<f64>,
    weights: Vec<f64>,
    a0: f64,
    a1: f64,
    a2: f64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

/// The thin-plate kernel `r^2 ln r`, written with `r^2` to avoid a square root.
fn kernel(dx: f64, dy: f64) -> f64 {
    let squared = dx * dx + dy * dy;
    if squared <= 0.0 { 0.0 } else { 0.5 * squared * squared.ln() }
}

/// Solves a linear system by Gaussian elimination with partial pivoting. The row-major matrix has
/// `size` rows and `size + 1` columns (the right-hand side is the last column) and is destroyed.
/// Returns `None` if the system is singular.
fn solve(matrix: &mut [f64], size: usize) -> Option<Vec<f64>> {
    let width = size + 1;
    for column in 0..size {
        let mut pivot = column;
        for row in (column + 1)..size {
            if matrix[row * width + column].abs() > matrix[pivot * width + column].abs() {
                pivot = row;
            }
        }
        if matrix[pivot * width + column].abs() < 1e-14 {
            return None;
        }
        if pivot != column {
            for k in 0..width {
                matrix.swap(column * width + k, pivot * width + k);
            }
        }

        let (head, tail) = matrix.split_at_mut((column + 1) * width);
        let pivot_row = &head[column * width..];
        let inverse = 1.0 / pivot_row[column];
        for current in tail.chunks_exact_mut(width) {
            let factor = current[column] * inverse;
            if factor == 0.0 {
                continue;
            }
            for k in column..=size {
                current[k] -= factor * pivot_row[k];
            }
        }
    }

    let mut result = vec![0.0; size];
    for row in (0..size).rev() {
        let mut sum = matrix[row * width + size];
        for k in (row + 1)..size {
            sum -= matrix[row * width + k] * result[k];
        }
        result[row] = sum / matrix[row * width + row];
    }
    Some(result)
}

impl TpsSurface {
    /// Takes an evenly spaced sample of the contour and form line points; helper points are left out
    /// (`TpsSurface.Sample`). With `max_points == 0` the C# step is 1, so every usable point is kept; this
    /// port does the same instead of letting the division saturate to a huge step.
    pub fn sample(points: &[SurfacePoint], max_points: usize) -> Vec<SurfacePoint> {
        let usable = points.iter().filter(|p| p.chain >= -1).count();
        let step = if max_points == 0 { 1 } else { ((usable as f64 / max_points as f64).ceil() as usize).max(1) };
        let mut sample = Vec::new();
        let mut counter = 0usize;
        for point in points {
            if point.chain < -1 {
                continue;
            }
            if counter.is_multiple_of(step) {
                sample.push(*point);
            }
            counter += 1;
        }
        sample
    }

    /// Fits the spline to some points; none if there are fewer than three or the system is singular
    /// (`TpsSurface.Fit`).
    pub fn fit(points: &[SurfacePoint]) -> Option<TpsSurface> {
        let n = points.len();
        if n < 3 {
            return None;
        }

        let mut xs = vec![0.0; n];
        let mut ys = vec![0.0; n];
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for (i, p) in points.iter().enumerate() {
            xs[i] = p.x * SCALE;
            ys[i] = p.y * SCALE;
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }

        let size = n + 3;
        let width = size + 1;
        let mut matrix = vec![0.0; size * width];
        for i in 0..n {
            for j in (i + 1)..n {
                let value = kernel(xs[i] - xs[j], ys[i] - ys[j]);
                matrix[i * width + j] = value;
                matrix[j * width + i] = value;
            }
            matrix[i * width + i] = SMOOTHING;
            matrix[i * width + n] = 1.0;
            matrix[i * width + n + 1] = xs[i];
            matrix[i * width + n + 2] = ys[i];
            matrix[n * width + i] = 1.0;
            matrix[(n + 1) * width + i] = xs[i];
            matrix[(n + 2) * width + i] = ys[i];
            matrix[i * width + size] = points[i].z;
        }

        let result = solve(&mut matrix, size)?;
        Some(TpsSurface {
            xs,
            ys,
            weights: result[..n].to_vec(),
            a0: result[n],
            a1: result[n + 1],
            a2: result[n + 2],
            min_x,
            max_x,
            min_y,
            max_y,
        })
    }

    /// Number of sample points of the spline (`TpsSurface.PointCount`).
    pub fn point_count(&self) -> usize {
        self.xs.len()
    }

    /// Height of the spline at a point in mm, in contour intervals; NaN outside the bounding box of the
    /// sample points (`TpsSurface.HeightAt`).
    pub fn height_at(&self, x: f64, y: f64) -> f64 {
        if x < self.min_x || x > self.max_x || y < self.min_y || y > self.max_y {
            return f64::NAN;
        }
        let sx = x * SCALE;
        let sy = y * SCALE;
        let mut height = self.a0 + self.a1 * sx + self.a2 * sy;
        for i in 0..self.xs.len() {
            height += self.weights[i] * kernel(sx - self.xs[i], sy - self.ys[i]);
        }
        height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten points on a line, one of them a helper point (chain below -1).
    fn points() -> Vec<SurfacePoint> {
        (0..10).map(|i| SurfacePoint::new(f64::from(i), 0.0, 0.0, if i == 3 { -2 } else { 0 }, -1)).collect()
    }

    /// `max_points == 0` keeps every usable point, as the C# step of 1 does; helper points stay out.
    #[test]
    fn sample_with_zero_max_points_keeps_all_usable_points() {
        assert_eq!(TpsSurface::sample(&points(), 0).len(), 9);
        assert!(TpsSurface::sample(&[], 0).is_empty());
    }

    /// Ordinary limits still thin the sample evenly.
    #[test]
    fn sample_thins_evenly() {
        assert_eq!(TpsSurface::sample(&points(), 100).len(), 9);
        assert_eq!(TpsSurface::sample(&points(), 3).len(), 3);
    }
}
