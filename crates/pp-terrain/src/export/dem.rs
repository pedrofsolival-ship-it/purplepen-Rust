//! A digital elevation model: a north-up grid of heights in ground coordinates, sampled from a surface
//! (`DemGrid.cs`). Batch C (Sonnet).

use crate::ground::GroundTransform;
use crate::surface::SurfacePoint;

/// Value of a cell without height (`DemGrid.NoData`).
pub const NO_DATA: f32 = -9999.0;

/// Largest number of cells a sampled grid may have (about 400 MB of heights); a larger request gives an
/// empty grid.
const MAX_CELLS: usize = 100_000_000;

/// A north-up grid of heights (`DemGrid`).
#[derive(Debug, Clone, PartialEq)]
pub struct DemGrid {
    /// Number of columns.
    pub width: usize,
    /// Number of rows.
    pub height: usize,
    /// Size of a cell, in ground meters.
    pub cell_size: f64,
    /// Easting of the left edge.
    pub left: f64,
    /// Northing of the top edge.
    pub top: f64,
    /// The heights, row by row from the top, `NO_DATA` where there is none.
    pub values: Vec<f32>,
    /// Unit of the heights: "m" or "contour intervals".
    pub height_unit: String,
    /// Smallest height.
    pub min: f32,
    /// Largest height.
    pub max: f32,
    /// Number of cells with a height.
    pub valid_cells: usize,
}

impl DemGrid {
    /// Samples a surface on a grid that covers the surface points (`DemGrid.Sample`). `height_at_map` gives the
    /// height at a map point in mm (NaN where there is none); heights are multiplied by the contour interval in
    /// meters when it is positive.
    pub fn sample<F: Fn(f64, f64) -> f64>(
        height_at_map: F,
        points: &[SurfacePoint],
        ground: &GroundTransform,
        cell_size: f64,
        contour_interval_meters: f64,
    ) -> DemGrid {
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for point in points {
            // The C# code narrows the point to single precision before converting it.
            let (gx, gy) = ground.to_ground(point.x as f32, point.y as f32);
            min_x = min_x.min(gx);
            max_x = max_x.max(gx);
            min_y = min_y.min(gy);
            max_y = max_y.max(gy);
        }

        let unit = if contour_interval_meters > 0.0 { "m" } else { "contour intervals" };
        let factor = if contour_interval_meters > 0.0 { contour_interval_meters } else { 1.0 };

        // Invalid input gives the empty grid: no points, a cell size that is not finite and positive, or
        // bounds and sizes that are not finite or need more than `MAX_CELLS` cells.
        if points.is_empty() || !(cell_size.is_finite() && cell_size > 0.0) {
            return DemGrid::empty(cell_size, unit);
        }
        let left = (min_x / cell_size).floor() * cell_size;
        let top = (max_y / cell_size).ceil() * cell_size;
        let raw_width = ((max_x - left) / cell_size).ceil();
        let raw_height = ((top - min_y) / cell_size).ceil();
        let too_large = |raw: f64| !raw.is_finite() || raw > MAX_CELLS as f64;
        if !(left.is_finite() && top.is_finite()) || too_large(raw_width) || too_large(raw_height) {
            return DemGrid::empty(cell_size, unit);
        }
        let width = cells_in(raw_width);
        let height = cells_in(raw_height);
        if width.checked_mul(height).is_none_or(|cells| cells > MAX_CELLS) {
            return DemGrid::empty(cell_size, unit);
        }
        let mut values = vec![NO_DATA; width * height];
        let mut min = f32::MAX;
        let mut max = f32::MIN;
        let mut valid_cells = 0;

        for row in 0..height {
            let gy = top - (row as f64 + 0.5) * cell_size;
            for column in 0..width {
                let gx = left + (column as f64 + 0.5) * cell_size;
                let (map_x, map_y) = ground.to_map(gx, gy);
                let cell_height = height_at_map(map_x, map_y);
                if !cell_height.is_nan() {
                    let value = (cell_height * factor) as f32;
                    min = min.min(value);
                    max = max.max(value);
                    valid_cells += 1;
                    values[row * width + column] = value;
                }
            }
        }

        DemGrid { width, height, cell_size, left, top, values, height_unit: unit.to_string(), min, max, valid_cells }
    }

    /// The grid returned for invalid input: 1 x 1 cells without height, at the origin, with the given cell
    /// size and unit.
    fn empty(cell_size: f64, unit: &str) -> DemGrid {
        DemGrid {
            width: 1,
            height: 1,
            cell_size,
            left: 0.0,
            top: 0.0,
            values: vec![NO_DATA],
            height_unit: unit.to_string(),
            min: f32::MAX,
            max: f32::MIN,
            valid_cells: 0,
        }
    }

    /// A coarser grid with at most `max_side` cells on each side (`DemGrid.Decimate`). With `max_side == 0`
    /// C# gets a negative step from the infinite quotient and returns the grid unchanged; so does this port.
    pub fn decimate(&self, max_side: usize) -> DemGrid {
        if max_side == 0 {
            return self.clone();
        }
        let step = (self.width.max(self.height) as f64 / max_side as f64).ceil() as usize;
        if step <= 1 {
            return self.clone();
        }

        // Each new cell takes the value of the first old cell it covers; the edges are moved so that the center
        // of the new cell is the center of that old cell.
        let cell_size = self.cell_size * step as f64;
        let width = self.width.div_ceil(step);
        let height = self.height.div_ceil(step);
        let mut values = Vec::with_capacity(width * height);
        let mut valid_cells = 0;
        for row in 0..height {
            for column in 0..width {
                let value = self.values.get(row * step * self.width + column * step).copied().unwrap_or(NO_DATA);
                values.push(value);
                if value != NO_DATA {
                    valid_cells += 1;
                }
            }
        }
        DemGrid {
            width,
            height,
            cell_size,
            left: self.left + 0.5 * self.cell_size - 0.5 * cell_size,
            top: self.top - 0.5 * self.cell_size + 0.5 * cell_size,
            values,
            height_unit: self.height_unit.clone(),
            min: self.min,
            max: self.max,
            valid_cells,
        }
    }
}

/// Number of cells that cover a length given in cells, at least 1 (`Math.Max(1, (int) Math.Ceiling(...))`).
fn cells_in(length: f64) -> usize {
    (length.ceil() as usize).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sampling a flat surface gives a grid of the expected size, and decimation keeps the cell centers.
    #[test]
    fn sample_and_decimate() {
        let ground = GroundTransform::new(None, 1000.0);
        let points = [SurfacePoint::new(0.0, 0.0, 0.0, 0, -1), SurfacePoint::new(10.0, 6.0, 0.0, 0, -1)];
        let grid = DemGrid::sample(|_, _| 2.0, &points, &ground, 1.0, 5.0);
        assert_eq!((grid.width, grid.height), (10, 6));
        assert_eq!(grid.height_unit, "m");
        assert_eq!((grid.min, grid.max, grid.valid_cells), (10.0, 10.0, 60));
        let small = grid.decimate(5);
        assert_eq!((small.width, small.height), (5, 3));
        assert!((small.cell_size - 2.0).abs() < 1e-12);
        assert!((small.left + 0.5).abs() < 1e-12 && (small.top - 6.5).abs() < 1e-12);
        assert_eq!(grid.decimate(100), grid);
    }

    /// Invalid input gives the empty 1 x 1 grid instead of a panic or an allocation failure.
    #[test]
    fn sample_with_invalid_input_gives_the_empty_grid() {
        let ground = GroundTransform::new(None, 1000.0);
        let good = [SurfacePoint::new(0.0, 0.0, 0.0, 0, -1), SurfacePoint::new(10.0, 6.0, 0.0, 0, -1)];
        let check = |grid: &DemGrid| {
            assert_eq!((grid.width, grid.height, grid.valid_cells), (1, 1, 0));
            assert_eq!(grid.values, vec![NO_DATA]);
        };
        for cell_size in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            check(&DemGrid::sample(|_, _| 2.0, &good, &ground, cell_size, 5.0));
        }
        // A tiny cell size would need more than the limit of cells.
        check(&DemGrid::sample(|_, _| 2.0, &good, &ground, 1e-9, 5.0));
        // Non-finite and empty point sets.
        let infinite = [SurfacePoint::new(0.0, 0.0, 0.0, 0, -1), SurfacePoint::new(f64::INFINITY, 6.0, 0.0, 0, -1)];
        check(&DemGrid::sample(|_, _| 2.0, &infinite, &ground, 1.0, 5.0));
        let nan = [SurfacePoint::new(f64::NAN, f64::NAN, 0.0, 0, -1)];
        check(&DemGrid::sample(|_, _| 2.0, &nan, &ground, 1.0, 5.0));
        check(&DemGrid::sample(|_, _| 2.0, &[], &ground, 1.0, 0.0));
    }

    /// `max_side == 0` returns the grid unchanged, as the C# code does.
    #[test]
    fn decimate_with_zero_max_side_is_the_identity() {
        let ground = GroundTransform::new(None, 1000.0);
        let points = [SurfacePoint::new(0.0, 0.0, 0.0, 0, -1), SurfacePoint::new(10.0, 6.0, 0.0, 0, -1)];
        let grid = DemGrid::sample(|_, _| 2.0, &points, &ground, 1.0, 5.0);
        assert_eq!(grid.decimate(0), grid);
    }
}
