//! The data of the terrain viewer of the program (not in the C# code, which shows the model in an HTML page): a
//! grid of heights in ground meters sampled from the surface, the hypsometric colors and the hill shading.
//!
//! All the coordinates of the viewer are ground coordinates in meters (easting, northing), as in [`DemGrid`];
//! map points (mm on paper, Y up) are converted with [`GroundTransform::to_ground`](crate::ground::GroundTransform).

use super::dem::{DemGrid, NO_DATA};
use crate::levels::NO_LEVEL;
use crate::map_source::MapTerrainModel;
use crate::surface::TerrainSurface;

/// Side, in cells, of the grid of the 2D view.
pub const GRID_SIDE_2D: usize = 512;
/// Side, in cells, of the grid of the 3D view.
pub const GRID_SIDE_3D: usize = 200;

/// The grid of heights of a model for the viewer, with about `max_side` cells on its longer side, or `None` when
/// the model has no surface or no cell has a height.
///
/// The heights are in meters when `contour_interval_m > 0`, in contour intervals otherwise (see
/// [`DemGrid::sample`]). The surface is sampled with [`view_height_at`], without the outer triangles that
/// [`trim_outer_triangles`] leaves out, over the extent of the
/// surface points, in ground coordinates (`model.ground`); the cell size is the longer side of that extent divided
/// by `max_side`, and the result is passed through [`DemGrid::decimate`] as a guard.
pub fn view_grid(model: &MapTerrainModel, contour_interval_m: f64, max_side: usize) -> Option<DemGrid> {
    let surface = model.model.surface()?;
    if surface.points.is_empty() {
        return None;
    }
    let max_side = max_side.max(1);
    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;
    for point in &surface.points {
        let (gx, gy) = model.ground.to_ground(point.x as f32, point.y as f32);
        min_x = min_x.min(gx);
        max_x = max_x.max(gx);
        min_y = min_y.min(gy);
        max_y = max_y.max(gy);
    }
    let cell_size = (max_x - min_x).max(max_y - min_y) / max_side as f64;
    if !cell_size.is_finite() || cell_size <= 0.0 {
        return None;
    }
    let removed = trim_outer_triangles(&surface.tin, MAX_OUTER_EDGE_MM);
    let grid = DemGrid::sample(
        |x, y| view_height_at(surface, &removed, x, y),
        &surface.points,
        &model.ground,
        cell_size,
        contour_interval_m,
    )
    .decimate(max_side);
    if grid.valid_cells == 0 { None } else { Some(grid) }
}

/// Longest outer edge, in mm on paper, of a triangle of the TIN kept by the viewer: twice the contour spacing of
/// steep ground, ten times the spacing of the points along a contour.
pub const MAX_OUTER_EDGE_MM: f64 = 5.0;

/// The triangles of the TIN that the viewer leaves out (true for each one left out, in the order of
/// [`Tin::triangles`](crate::surface::Tin::triangles)): those that only bridge the concave parts of the outline.
///
/// The Delaunay triangulation covers the convex hull of its points. Where the outline of the contours is concave, at
/// the edges of the map, the hull is filled by long thin triangles that join contours far apart, often several
/// intervals apart and across the contours between them: their heights make bumps and hollows on slopes that only go
/// one way, and steps along the skyline. They are peeled from the outside, as a concave hull is: a triangle on the
/// outer edge is left out when its outer edge is its longest edge and is longer than `max_edge_mm`; the triangles
/// behind it are then on the outer edge and are looked at in turn. The climb measurement still uses the whole TIN, as
/// the C# program does.
pub fn trim_outer_triangles(tin: &crate::surface::Tin, max_edge_mm: f64) -> Vec<bool> {
    use std::collections::HashMap;
    let triangles = tin.triangles();
    let vertex = |t: &[f64; 9], k: usize| (t[3 * k].to_bits(), t[3 * k + 1].to_bits());
    let edge_key = |t: &[f64; 9], k: usize| {
        let (a, b) = (vertex(t, k), vertex(t, (k + 1) % 3));
        if a <= b { (a, b) } else { (b, a) }
    };
    let length = |t: &[f64; 9], k: usize| {
        let j = (k + 1) % 3;
        (t[3 * j] - t[3 * k]).hypot(t[3 * j + 1] - t[3 * k + 1])
    };
    // The triangles on each edge (one or two).
    let mut edges: HashMap<_, Vec<usize>> = HashMap::with_capacity(triangles.len() * 2);
    for (i, t) in triangles.iter().enumerate() {
        for k in 0..3 {
            edges.entry(edge_key(t, k)).or_default().push(i);
        }
    }
    let mut removed = vec![false; triangles.len()];
    let is_outer = |removed: &[bool], i: usize, k: usize| -> bool {
        edges.get(&edge_key(&triangles[i], k)).is_none_or(|on| on.iter().filter(|&&j| !removed[j]).count() <= 1)
    };
    let mut queue: Vec<usize> =
        (0..triangles.len()).filter(|&i| (0..3).any(|k| is_outer(&removed, i, k))).collect();
    while let Some(i) = queue.pop() {
        if removed[i] {
            continue;
        }
        let t = &triangles[i];
        let longest = (0..3).max_by(|&a, &b| length(t, a).total_cmp(&length(t, b))).unwrap_or(0);
        if !(length(t, longest) > max_edge_mm && is_outer(&removed, i, longest)) {
            continue;
        }
        removed[i] = true;
        for k in 0..3 {
            if let Some(on) = edges.get(&edge_key(t, k)) {
                queue.extend(on.iter().copied().filter(|&j| !removed[j]));
            }
        }
    }
    removed
}

/// The height of the surface at a map point (mm, Y up) for the viewer, in contour intervals; NaN where there is none.
///
/// It is the height of the TIN, NaN in the triangles left out (`removed`, from [`trim_outer_triangles`]) and in no
/// face of the contour network. The TIN is not constrained by the contours; where it still leaves the range of heights
/// of its face (base to base + 1 on a slope, base to base + 1/2 on a hilltop, base + 1/2 to base + 1 in a bottom), the
/// height is brought back into that range.
pub fn view_height_at(surface: &TerrainSurface, removed: &[bool], x: f64, y: f64) -> f64 {
    let Some((triangle, height)) = surface.tin.triangle_and_height_at(x, y) else {
        return f64::NAN;
    };
    if removed.get(triangle).copied().unwrap_or(false) {
        return f64::NAN;
    }
    let solution = &surface.solution;
    let Ok(face) = usize::try_from(solution.network.face_at(x, y)) else {
        return f64::NAN;
    };
    let base = solution.face_level.get(face).copied().unwrap_or(NO_LEVEL);
    if base == NO_LEVEL {
        return height;
    }
    // The levels of the lines of the face: the base below, base + 1 above.
    let (mut below, mut above) = (false, false);
    for &chain in solution.chains_of_face.get(face).map_or(&[][..], Vec::as_slice) {
        if let Some(level) = solution.chains.get(chain).filter(|level| level.has_level) {
            if level.level == base {
                below = true;
            } else {
                above = true;
            }
        }
    }
    let base = f64::from(base);
    let (low, high) = match (below, above) {
        (true, false) => (base, base + 0.5),
        (false, true) => (base + 0.5, base + 1.0),
        _ => (base, base + 1.0),
    };
    height.clamp(low, high)
}

/// The hypsometric color of a relative height `t` (0 = lowest, 1 = highest; clamped to 0..=1): dark green, light
/// green, yellow, brown and near white, interpolated linearly between these stops at 0, 0.25, 0.5, 0.75 and 1.
pub fn hypsometric_color(t: f64) -> [u8; 3] {
    const STOPS: [[f64; 3]; 5] =
        [[0.0, 90.0, 40.0], [140.0, 200.0, 110.0], [245.0, 235.0, 120.0], [150.0, 100.0, 60.0], [250.0, 250.0, 245.0]];
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let scaled = t * 4.0;
    let index = (scaled.floor() as usize).min(3);
    let fraction = scaled - index as f64;
    let (a, b) = (STOPS[index], STOPS[index + 1]);
    let mut color = [0u8; 3];
    for k in 0..3 {
        color[k] = (a[k] + (b[k] - a[k]) * fraction).round().clamp(0.0, 255.0) as u8;
    }
    color
}

/// The hill shading of the cell (`row`, `column`) of a grid, in 0..=1 (1 = facing the light), for a light from
/// `azimuth_deg` (clockwise from north) and `altitude_deg` above the horizon, with the heights multiplied by
/// `z_factor` (vertical exaggeration). The normal comes from central differences of the neighbours (one-sided at the
/// edges and next to cells without height); a cell without height, or without any neighbour with height, gives 1.
pub fn hillshade(grid: &DemGrid, row: usize, column: usize, azimuth_deg: f64, altitude_deg: f64, z_factor: f64) -> f64 {
    let value = |r: Option<usize>, c: Option<usize>| -> Option<f64> {
        let (r, c) = (r?, c?);
        if r >= grid.height || c >= grid.width {
            return None;
        }
        let v = *grid.values.get(r * grid.width + c)?;
        if v == NO_DATA { None } else { Some(f64::from(v) * z_factor) }
    };
    let Some(center) = value(Some(row), Some(column)) else {
        return 1.0;
    };
    let west = value(Some(row), column.checked_sub(1));
    let east = value(Some(row), column.checked_add(1));
    let north = value(row.checked_sub(1), Some(column));
    let south = value(row.checked_add(1), Some(column));
    if west.is_none() && east.is_none() && north.is_none() && south.is_none() {
        return 1.0;
    }
    // Slope along one axis from the neighbours at the lower and higher coordinate.
    let slope = |low: Option<f64>, high: Option<f64>| -> f64 {
        match (low, high) {
            (Some(l), Some(h)) => (h - l) / (2.0 * grid.cell_size),
            (Some(l), None) => (center - l) / grid.cell_size,
            (None, Some(h)) => (h - center) / grid.cell_size,
            (None, None) => 0.0,
        }
    };
    // X grows with the column, Y (north) grows as the row decreases.
    let dzdx = slope(west, east);
    let dzdy = slope(south, north);
    let norm = (dzdx * dzdx + dzdy * dzdy + 1.0).sqrt();
    let azimuth = azimuth_deg.to_radians();
    let altitude = altitude_deg.to_radians();
    let light = (azimuth.sin() * altitude.cos(), azimuth.cos() * altitude.cos(), altitude.sin());
    let shade = (-dzdx * light.0 - dzdy * light.1 + light.2) / norm;
    shade.clamp(0.0, 1.0)
}

/// The picture of the 2D view: `width * height * 4` bytes of RGBA (not premultiplied), row by row from the top,
/// the hypsometric color of each cell darkened by its hill shading (`color * (0.35 + 0.65 * shade)`), light from the
/// northwest (315°) at 45°, `z_factor` 1; cells without height are fully transparent (0, 0, 0, 0).
pub fn shaded_rgba(grid: &DemGrid) -> Vec<u8> {
    let range = f64::from(grid.max - grid.min);
    let mut out = Vec::with_capacity(grid.width * grid.height * 4);
    for row in 0..grid.height {
        for column in 0..grid.width {
            let value = grid.values.get(row * grid.width + column).copied().unwrap_or(NO_DATA);
            if value == NO_DATA {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let t = if range > 0.0 { f64::from(value - grid.min) / range } else { 0.0 };
            let color = hypsometric_color(t);
            let shade = hillshade(grid, row, column, 315.0, 45.0, 1.0);
            let factor = 0.35 + 0.65 * shade;
            for channel in color {
                out.push((f64::from(channel) * factor).round().clamp(0.0, 255.0) as u8);
            }
            out.push(255);
        }
    }
    out
}

/// The height of the grid at a ground point by bilinear interpolation of the cell centers, `None` outside the grid
/// or where one of the four cells has no height (the nearest cell is used when only it has one).
pub fn grid_height_at(grid: &DemGrid, x: f64, y: f64) -> Option<f64> {
    if grid.width == 0 || grid.height == 0 || grid.cell_size <= 0.0 {
        return None;
    }
    let u = (x - grid.left) / grid.cell_size;
    let v = (grid.top - y) / grid.cell_size;
    if !(u >= 0.0 && u <= grid.width as f64 && v >= 0.0 && v <= grid.height as f64) {
        return None;
    }
    // Position in units of cells, relative to the center of cell (0, 0), clamped to the outermost centers.
    let fx = (u - 0.5).clamp(0.0, (grid.width - 1) as f64);
    let fy = (v - 0.5).clamp(0.0, (grid.height - 1) as f64);
    let c0 = fx.floor() as usize;
    let r0 = fy.floor() as usize;
    let c1 = (c0 + 1).min(grid.width - 1);
    let r1 = (r0 + 1).min(grid.height - 1);
    let tx = fx - c0 as f64;
    let ty = fy - r0 as f64;
    let at = |r: usize, c: usize| -> Option<f64> {
        let v = *grid.values.get(r * grid.width + c)?;
        if v == NO_DATA { None } else { Some(f64::from(v)) }
    };
    if let (Some(a), Some(b), Some(c), Some(d)) = (at(r0, c0), at(r0, c1), at(r1, c0), at(r1, c1)) {
        let top = a + (b - a) * tx;
        let bottom = c + (d - c) * tx;
        return Some(top + (bottom - top) * ty);
    }
    // Some cell has no height: the nearest cell, when it has one.
    let r = if ty >= 0.5 { r1 } else { r0 };
    let c = if tx >= 0.5 { c1 } else { c0 };
    at(r, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_from(width: usize, height: usize, f: impl Fn(usize, usize) -> f32) -> DemGrid {
        let mut values = Vec::new();
        for row in 0..height {
            for column in 0..width {
                values.push(f(row, column));
            }
        }
        DemGrid {
            width,
            height,
            cell_size: 2.0,
            left: 100.0,
            top: 300.0,
            values,
            height_unit: "m".to_string(),
            min: 0.0,
            max: width as f32,
            valid_cells: width * height,
        }
    }

    /// A dense square of points with one point far away: the long thin triangles that join the far point to the
    /// square are left out, the triangles of the square are kept.
    #[test]
    fn trim_outer_triangles_peels_the_bridges() {
        use crate::surface::{SurfacePoint, Tin};
        let mut points = Vec::new();
        for i in 0..=10 {
            for j in 0..=10 {
                points.push(SurfacePoint::new(f64::from(i), f64::from(j), 0.0, 0, -1));
            }
        }
        points.push(SurfacePoint::new(5.0, 40.0, 3.0, 0, -1));
        let tin = Tin::build(&points);
        let removed = trim_outer_triangles(&tin, MAX_OUTER_EDGE_MM);
        for (t, gone) in tin.triangles().iter().zip(&removed) {
            let far = t[1] > 20.0 || t[4] > 20.0 || t[7] > 20.0;
            assert_eq!(*gone, far, "{t:?}");
        }
        assert_eq!(removed.iter().filter(|gone| !**gone).count(), 200);
    }

    #[test]
    fn hypsometric_color_stops() {
        let first = hypsometric_color(0.0);
        let middle = hypsometric_color(0.5);
        let last = hypsometric_color(1.0);
        assert_eq!(first, [0, 90, 40]);
        assert_eq!(middle, [245, 235, 120]);
        assert_eq!(last, [250, 250, 245]);
        assert_eq!(hypsometric_color(-3.0), first);
        assert_eq!(hypsometric_color(7.0), last);
    }

    #[test]
    fn hillshade_of_plane_and_flat() {
        let plane = grid_from(10, 10, |_, c| c as f32);
        let reference = hillshade(&plane, 1, 1, 315.0, 45.0, 1.0);
        for row in 1..9 {
            for column in 1..9 {
                let shade = hillshade(&plane, row, column, 315.0, 45.0, 1.0);
                assert!((shade - reference).abs() < 1e-12);
            }
        }
        let flat = grid_from(10, 10, |_, _| 5.0);
        let shade = hillshade(&flat, 4, 4, 315.0, 30.0, 1.0);
        assert!((shade - 30f64.to_radians().sin()).abs() < 1e-12);
    }

    #[test]
    fn hillshade_without_data_is_one() {
        let mut grid = grid_from(3, 3, |_, c| c as f32);
        grid.values[4] = NO_DATA;
        assert_eq!(hillshade(&grid, 1, 1, 315.0, 45.0, 1.0), 1.0);
    }

    #[test]
    fn shaded_rgba_size_and_transparency() {
        let mut grid = grid_from(10, 10, |_, c| c as f32);
        grid.values[13] = NO_DATA;
        let rgba = shaded_rgba(&grid);
        assert_eq!(rgba.len(), 10 * 10 * 4);
        assert_eq!(&rgba[13 * 4..13 * 4 + 4], &[0, 0, 0, 0]);
        assert_eq!(rgba[3], 255);
    }

    #[test]
    fn grid_height_at_interpolates() {
        let plane = grid_from(10, 10, |_, c| c as f32);
        // Center of column c is at x = 100 + (c + 0.5) * 2; the height at x between centers is linear.
        let height = grid_height_at(&plane, 100.0 + 4.5 * 2.0 + 0.5, 290.0);
        assert!(height.is_some_and(|h| (h - 4.25).abs() < 1e-9));
        // Clamped between the edge and the outermost center.
        assert_eq!(grid_height_at(&plane, 100.2, 290.0), Some(0.0));
        assert_eq!(grid_height_at(&plane, 99.0, 290.0), None);
        assert_eq!(grid_height_at(&plane, 110.0, 301.0), None);
        assert_eq!(grid_height_at(&plane, 110.0, 279.0), None);
    }
}
