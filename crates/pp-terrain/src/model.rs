//! The terrain model of a map and the climb measured along a path (`TerrainModel.cs`). Batch C (Sonnet).
//!
//! In the pilot the model is built from the extracted layers; the inventory, the roles and the ground
//! transform of a map file belong to phase 3.

use crate::geom::PointF;
use crate::layers::ExtractedLayers;
use crate::levels::{self, LevelOptions, LevelSolution, LevelStatus};
use crate::surface::TerrainSurface;

/// Distance between height samples along a path, on paper, in mm.
const SAMPLE_STEP_MM: f64 = 0.1;
/// Largest number of samples one path segment is cut into (1 km on paper); longer segments are sampled at
/// their two ends only.
const MAX_SAMPLE_PIECES: f64 = 10_000_000.0;
/// Rises and falls smaller than this many intervals are not counted.
const CLIMB_THRESHOLD: f64 = 0.2;
/// Assumed position error of a contour on paper (generalization), in mm.
const POSITION_ERROR_MM: f64 = 0.25;

/// The climb measured along a path, in contour intervals (`ClimbMeasure`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClimbMeasure {
    /// Total ascent along the path.
    pub climb: f64,
    /// Total descent along the path.
    pub descent: f64,
    /// Height of the end of the path minus the height of its start.
    pub height_difference: f64,
    /// Estimated uncertainty of the height difference between the ends of the path.
    pub uncertainty: f64,
    /// Fraction of the path that lies where the model has a height (1 = all of it).
    pub coverage: f64,
}

/// Where the level solution lives: inside the surface when one was built, on its own otherwise.
#[derive(Debug, Clone)]
enum Ground {
    /// A surface was built; it owns the solution.
    Surface(TerrainSurface),
    /// No contour has a level, so there is no surface.
    NoSurface(LevelSolution),
}

/// The terrain model of a map (`TerrainModel`).
#[derive(Debug, Clone)]
pub struct TerrainModel {
    /// The extracted layers.
    layers: ExtractedLayers,
    /// The surface with its solution, or the bare solution.
    ground: Ground,
    /// Number of contours with a level.
    levelled: usize,
    /// Number of contours without a level.
    unlevelled: usize,
    /// Number of contours whose level is a guess.
    ambiguous: usize,
}

impl TerrainModel {
    /// Builds the model from the extracted layers; every n-th contour is an index contour (`TerrainModel.Build`
    /// from the level solution on). The surface is built only if some contour has a level.
    pub fn build(layers: ExtractedLayers, index_every: i32) -> TerrainModel {
        let options = LevelOptions { index_every: index_every.max(1), ..Default::default() };
        let solution = levels::solve(&layers, &options);

        let mut levelled = 0;
        let mut unlevelled = 0;
        let mut ambiguous = 0;
        for level in &solution.chains {
            if !level.has_level {
                unlevelled += 1;
            } else {
                levelled += 1;
                if level.status == LevelStatus::Ambiguous {
                    ambiguous += 1;
                }
            }
        }

        let ground =
            if levelled > 0 { Ground::Surface(TerrainSurface::build(solution)) } else { Ground::NoSurface(solution) };
        TerrainModel { layers, ground, levelled, unlevelled, ambiguous }
    }

    /// The extracted layers.
    pub fn layers(&self) -> &ExtractedLayers {
        &self.layers
    }

    /// The levels of the contours.
    pub fn solution(&self) -> &LevelSolution {
        match &self.ground {
            Ground::Surface(surface) => &surface.solution,
            Ground::NoSurface(solution) => solution,
        }
    }

    /// The surface, or none if no contour has a level.
    pub fn surface(&self) -> Option<&TerrainSurface> {
        match &self.ground {
            Ground::Surface(surface) => Some(surface),
            Ground::NoSurface(_) => None,
        }
    }

    /// True if the model has a surface with triangles (`TerrainModel.IsUsable`).
    pub fn is_usable(&self) -> bool {
        self.surface().is_some_and(|s| !s.tin.triangles().is_empty())
    }

    /// Number of contours with a level.
    pub fn levelled_contours(&self) -> usize {
        self.levelled
    }

    /// Number of contours without a level.
    pub fn unlevelled_contours(&self) -> usize {
        self.unlevelled
    }

    /// Number of contours with a level whose status is ambiguous.
    pub fn ambiguous_contours(&self) -> usize {
        self.ambiguous
    }

    /// Measures the climb along a path in mm on paper, Y up; none if the model is not usable or fewer than
    /// two samples of the path have a height (`TerrainModel.Measure`).
    pub fn measure(&self, path: &[PointF]) -> Option<ClimbMeasure> {
        let surface = self.surface()?;
        if !self.is_usable() || path.len() < 2 {
            return None;
        }

        let mut heights: Vec<f64> = Vec::new();
        let mut samples: usize = 0;
        let mut first_slope = 0.0;
        let mut last_slope = 0.0;

        for i in 1..path.len() {
            let ax = f64::from(path[i - 1][0]);
            let ay = f64::from(path[i - 1][1]);
            let bx = f64::from(path[i][0]);
            let by = f64::from(path[i][1]);
            let length = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
            let pieces = sample_pieces(length);
            let start = if i == 1 { 0 } else { 1 };
            for k in start..=pieces {
                let t = f64::from(k) / f64::from(pieces);
                let (x, y) = (ax + (bx - ax) * t, ay + (by - ay) * t);
                samples += 1;
                // A non-finite sample has no height (C# gets NaN from the lookup as well); skip the lookup.
                if !x.is_finite() || !y.is_finite() {
                    continue;
                }
                let (height, slope) = surface.tin.height_and_slope_at(x, y);
                if height.is_nan() {
                    continue;
                }
                if heights.is_empty() {
                    first_slope = slope;
                }
                last_slope = slope;
                heights.push(height);
            }
        }

        if heights.len() < 2 {
            return None;
        }

        let coverage = heights.len() as f64 / samples as f64;
        let (climb, descent) = sum_climb(&heights);
        let height_difference = heights[heights.len() - 1] - heights[0];

        // Each end: half an interval, combined with the effect of the position error of the contours on a slope.
        let first = (0.25 + (POSITION_ERROR_MM * first_slope) * (POSITION_ERROR_MM * first_slope)).sqrt();
        let last = (0.25 + (POSITION_ERROR_MM * last_slope) * (POSITION_ERROR_MM * last_slope)).sqrt();
        let uncertainty = (first * first + last * last).sqrt();
        Some(ClimbMeasure { climb, descent, height_difference, uncertainty, coverage })
    }

    /// True if the contour network was built reliably: the noding of the contours converged and skipped no
    /// segment. When false, the faces, levels and heights may be wrong and the result needs checking.
    pub fn is_network_reliable(&self) -> bool {
        let network = &self.solution().network;
        network.noding_converged && network.noding_skipped_segments == 0
    }

    /// Number of times a path crosses a levelled contour (`TerrainModel.CountContourCrossings`).
    pub fn count_contour_crossings(&self, path: &[PointF]) -> i32 {
        let solution = self.solution();
        let mut crossings = 0;
        for i in 1..path.len() {
            let ax = f64::from(path[i - 1][0]);
            let ay = f64::from(path[i - 1][1]);
            let bx = f64::from(path[i][0]);
            let by = f64::from(path[i][1]);
            for level in &solution.chains {
                if !level.has_level {
                    continue;
                }
                let Some(chain) = solution.network.chains.get(level.chain) else { continue };
                for pair in chain.points.windows(2) {
                    if segments_cross(ax, ay, bx, by, pair[0].x, pair[0].y, pair[1].x, pair[1].y) {
                        crossings += 1;
                    }
                }
            }
        }
        crossings
    }
}

/// Number of samples a segment of `length` mm is cut into, at least 1. C# gets 1 from `Math.Max(1, (int) x)` for
/// a NaN or infinite length (the cast gives a negative number); Rust saturates, so a non-finite length, or one
/// needing more than `MAX_SAMPLE_PIECES` pieces, also gives 1.
fn sample_pieces(length: f64) -> i32 {
    let raw = (length / SAMPLE_STEP_MM).ceil();
    if raw.is_finite() && (1.0..=MAX_SAMPLE_PIECES).contains(&raw) { raw as i32 } else { 1 }
}

/// Returns true if segment a-b properly crosses segment c-d. A segment end exactly on the other segment counts
/// on one side only, so that a path through a contour vertex is counted once.
#[allow(clippy::too_many_arguments)]
fn segments_cross(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, dx: f64, dy: f64) -> bool {
    let d1 = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    let d2 = (bx - ax) * (dy - ay) - (by - ay) * (dx - ax);
    let d3 = (dx - cx) * (ay - cy) - (dy - cy) * (ax - cx);
    let d4 = (dx - cx) * (by - cy) - (dy - cy) * (bx - cx);
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0))
}

/// Sums the ascents and descents of a height profile, ignoring rises and falls smaller than 0.2 intervals;
/// returns (climb, descent) (`TerrainModel.SumClimb`).
pub fn sum_climb(heights: &[f64]) -> (f64, f64) {
    let (Some(&start), Some(&final_height)) = (heights.first(), heights.last()) else {
        return (0.0, 0.0);
    };
    let mut climb = 0.0;
    let mut descent = 0.0;
    // +1 rising, -1 falling, 0 not yet known.
    let mut direction = 0;
    let mut low = start;
    let mut high = start;
    let mut pivot = start;

    for &height in heights {
        if direction == 0 {
            low = low.min(height);
            high = high.max(height);
            if height - low >= CLIMB_THRESHOLD {
                descent += start - low;
                direction = 1;
                pivot = low;
                high = height;
            } else if high - height >= CLIMB_THRESHOLD {
                climb += high - start;
                direction = -1;
                pivot = high;
                low = height;
            }
        } else if direction > 0 {
            high = high.max(height);
            if high - height >= CLIMB_THRESHOLD {
                climb += high - pivot;
                direction = -1;
                pivot = high;
                low = height;
            }
        } else {
            low = low.min(height);
            if height - low >= CLIMB_THRESHOLD {
                descent += pivot - low;
                direction = 1;
                pivot = low;
                high = height;
            }
        }
    }

    // The last stretch.
    if direction > 0 {
        climb += high - pivot;
    } else if direction < 0 {
        descent += pivot - low;
    } else if final_height > start {
        climb += final_height - start;
    } else {
        descent += start - final_height;
    }
    (climb, descent)
}

#[cfg(test)]
mod tests {
    use super::sum_climb;

    /// A monotone rise counts fully as climb.
    #[test]
    fn rise_only() {
        let (climb, descent) = sum_climb(&[0.0, 0.5, 1.0]);
        assert!((climb - 1.0).abs() < 1e-12 && descent == 0.0);
    }

    /// Wiggles below the threshold are ignored.
    #[test]
    fn small_wiggles_ignored() {
        let (climb, descent) = sum_climb(&[0.0, 0.1, 0.0, 0.1, 0.0]);
        assert_eq!((climb, descent), (0.0, 0.0));
    }

    /// A rise followed by a fall is split into climb and descent.
    #[test]
    fn rise_then_fall() {
        let (climb, descent) = sum_climb(&[0.0, 1.0, 0.0]);
        assert!((climb - 1.0).abs() < 1e-12 && (descent - 1.0).abs() < 1e-12);
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;
    use crate::geom::RectF;
    use crate::layers::TerrainLine;
    use crate::roles::SymbolRole;

    /// A square contour of half side `half` around (50, 50), closed.
    fn square(id: i32, half: f32) -> TerrainLine {
        let (a, b) = (50.0 - half, 50.0 + half);
        let points = vec![[a, a], [b, a], [b, b], [a, b], [a, a]];
        TerrainLine {
            id,
            symbol_id: "101.0".to_string(),
            role: SymbolRole::Contour,
            closed: true,
            vertex_count: points.len(),
            length_mm: f64::from(8.0 * half),
            points,
        }
    }

    /// A model of nested square contours, used to test invalid input.
    fn nested_model() -> TerrainModel {
        let layers = ExtractedLayers {
            map_bounds: RectF { x: 0.0, y: 0.0, width: 100.0, height: 100.0 },
            unusable: 0,
            contours: (1..=4).map(|i| square(i, 5.0 * i as f32)).collect(),
            ticks: Vec::new(),
            anchors: Vec::new(),
            inventory_lines: Vec::new(),
            inventory_points: Vec::new(),
            excluded: Vec::new(),
        };
        TerrainModel::build(layers, 5)
    }

    /// A clean network is reliable; a flag set by the noder makes the model unreliable.
    #[test]
    fn network_reliability_follows_the_noder() {
        let mut model = nested_model();
        assert!(model.is_network_reliable());
        let network = match &mut model.ground {
            Ground::Surface(surface) => &mut surface.solution.network,
            Ground::NoSurface(solution) => &mut solution.network,
        };
        network.noding_converged = false;
        assert!(!model.is_network_reliable());
        let network = match &mut model.ground {
            Ground::Surface(surface) => &mut surface.solution.network,
            Ground::NoSurface(solution) => &mut solution.network,
        };
        network.noding_converged = true;
        network.noding_skipped_segments = 2;
        assert!(!model.is_network_reliable());
    }

    /// Infinite and NaN vertices neither hang nor panic; their samples simply have no height.
    #[test]
    fn measure_survives_non_finite_vertices() {
        let model = nested_model();
        assert!(model.is_usable());
        let good = model.measure(&[[40.0, 50.0], [60.0, 50.0]]);
        assert!(good.is_some());
        for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            let path = [[40.0, 50.0], [bad, 50.0], [60.0, 50.0]];
            let result = model.measure(&path);
            if let Some(m) = result {
                assert!(m.coverage > 0.0 && m.coverage < 1.0);
            }
            let _ = model.measure(&[[bad, bad], [bad, bad]]);
            let _ = model.measure(&[[40.0, 50.0], [bad, bad]]);
        }
        assert!(model.measure(&[[40.0, 50.0], [1e30, 50.0]]).is_none_or(|m| m.coverage < 1.0));
    }

    /// The number of pieces falls back to 1 for non-finite or absurd lengths and is unchanged otherwise.
    #[test]
    fn sample_pieces_is_safe() {
        assert_eq!(sample_pieces(0.0), 1);
        assert_eq!(sample_pieces(1.0), 10);
        assert_eq!(sample_pieces(f64::INFINITY), 1);
        assert_eq!(sample_pieces(f64::NAN), 1);
        assert_eq!(sample_pieces(1e300), 1);
    }
}
