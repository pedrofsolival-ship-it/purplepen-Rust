//! "Leave one contour out" cross validation of the TIN and the thin-plate spline (`CrossValidation.cs`).
//! Batch B (Sonnet).

use crate::dotnet_random::DotNetRandom;
use crate::levels::{LevelSolution, LevelStatus};
use crate::surface::{SurfacePoint, TerrainSurface, Tin};
use crate::tps::TpsSurface;

/// Number of points of a contour at which the surfaces are evaluated (`PointsPerContour`).
const POINTS_PER_CONTOUR: usize = 25;

/// Error statistics of one surface method, in contour intervals (`ErrorStatistics`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ErrorStatistics {
    /// Number of points evaluated.
    pub count: usize,
    /// Sum of the squared errors.
    pub sum_squares: f64,
    /// Sum of the absolute errors.
    pub sum_absolute: f64,
    /// Largest absolute error.
    pub max_absolute: f64,
}

impl ErrorStatistics {
    /// Adds one error (predicted height minus true level); NaN is ignored.
    pub fn add(&mut self, error: f64) {
        if error.is_nan() {
            return;
        }
        self.count += 1;
        self.sum_squares += error * error;
        self.sum_absolute += error.abs();
        self.max_absolute = self.max_absolute.max(error.abs());
    }

    /// Root mean square error, NaN if there are no points.
    pub fn rmse(&self) -> f64 {
        if self.count == 0 { f64::NAN } else { (self.sum_squares / self.count as f64).sqrt() }
    }

    /// Mean absolute error, NaN if there are no points.
    pub fn mean_absolute(&self) -> f64 {
        if self.count == 0 { f64::NAN } else { self.sum_absolute / self.count as f64 }
    }
}

/// The result of the cross validation (`CrossValidationResult`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrossValidationResult {
    /// Number of contours left out, one at a time.
    pub contours: usize,
    /// How many of them are the only contour of a hilltop or of a depression bottom.
    pub top_or_bottom_contours: usize,
    /// Number of sample points of the thin-plate spline.
    pub tps_points: usize,
    /// TIN, all contours of the sample.
    pub tin_all: ErrorStatistics,
    /// TIN, contours with neighbours on both sides.
    pub tin_between: ErrorStatistics,
    /// Thin-plate spline, all contours of the sample.
    pub tps_all: ErrorStatistics,
    /// Thin-plate spline, contours with neighbours on both sides.
    pub tps_between: ErrorStatistics,
}

impl CrossValidationResult {
    /// True if the TIN is the method to use: the spline must be at least 10 % better to be preferred
    /// (`CrossValidationResult.TinIsBetter`).
    pub fn tin_is_better(&self) -> bool {
        self.tps_all.rmse().is_nan() || self.tin_all.rmse() <= self.tps_all.rmse() * 1.10
    }
}

/// The chains left out by the cross validation: the resolved chains with a level, in chain order, shuffled
/// with `System.Random(seed)` (Fisher-Yates from the end) and cut to `max_contours`.
pub fn choose_chains(solution: &LevelSolution, max_contours: usize, seed: i32) -> Vec<usize> {
    let mut candidates: Vec<usize> = (0..solution.chains.len())
        .filter(|&i| solution.chains[i].has_level && solution.chains[i].status == LevelStatus::Resolved)
        .collect();
    let mut random = DotNetRandom::new(seed);
    for i in (1..candidates.len()).rev() {
        let j = random.next(i as i32 + 1) as usize;
        candidates.swap(i, j);
    }
    candidates.truncate(max_contours);
    candidates
}

/// Leaves contours out one at a time and measures how well each method predicts them (`CrossValidation.Run`).
pub fn run(surface: &TerrainSurface, max_contours: usize, tps_points: usize, seed: i32) -> CrossValidationResult {
    let solution = &surface.solution;
    let mut result = CrossValidationResult::default();
    let chosen = choose_chains(solution, max_contours, seed);

    let tps_sample = TpsSurface::sample(&surface.points, tps_points);
    result.tps_points = tps_sample.len();

    let has_single_chain =
        |face: i32| usize::try_from(face).is_ok_and(|f| solution.chains_of_face.get(f).is_some_and(|c| c.len() == 1));

    for &entry in &chosen {
        let level = &solution.chains[entry];
        let chain = &solution.network.chains[level.chain];
        let chain_index = chain.index as i32;
        let top_or_bottom = has_single_chain(chain.face_left) || has_single_chain(chain.face_right);
        result.contours += 1;
        if top_or_bottom {
            result.top_or_bottom_contours += 1;
        }

        // TIN without the contour, and without the helper points of the two faces it bounds.
        let remaining: Vec<SurfacePoint> = surface
            .points
            .iter()
            .filter(|p| {
                p.chain != chain_index && !(p.chain == -2 && (p.face == chain.face_left || p.face == chain.face_right))
            })
            .copied()
            .collect();
        let tin = Tin::build(&remaining);

        // Spline without the contour.
        let tps_remaining: Vec<SurfacePoint> = tps_sample.iter().filter(|p| p.chain != chain_index).copied().collect();
        let tps = TpsSurface::fit(&tps_remaining);

        let target = f64::from(level.level);
        let step = (chain.points.len() / POINTS_PER_CONTOUR).max(1);
        for point in chain.points.iter().step_by(step) {
            let tin_error = tin.height_at(point.x, point.y) - target;
            let tps_error = tps.as_ref().map_or(f64::NAN, |t| t.height_at(point.x, point.y) - target);
            if tin_error.is_nan() || tps_error.is_nan() {
                continue; // both methods are compared on the same points
            }
            result.tin_all.add(tin_error);
            result.tps_all.add(tps_error);
            if !top_or_bottom {
                result.tin_between.add(tin_error);
                result.tps_between.add(tps_error);
            }
        }
    }
    result
}
