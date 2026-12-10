//! `IClimbSource` (from `TerrainManager.cs`).
//!
//! The terrain model that implemented it in the C# program is not part of this program (it lives in the
//! TerrainModel-fork-rust repository); the distance and climb report still takes an optional climb source, and its
//! tests use a mock.

use crate::geometry::PointF;

/// Something that can measure the climb along a path on the map (`IClimbSource`).
pub trait IClimbSource {
    /// Measures the climb along a path (`TryMeasureClimb`).
    ///
    /// `path` holds the vertices of the path, in map coordinates (mm). Returns `Some((climb, uncertainty))`
    /// with the total ascent along the path and its estimated uncertainty, both in meters (the C# `out`
    /// parameters). Returns `None` when the climb cannot be measured (no model, or the path is outside it).
    fn try_measure_climb(&self, path: &[PointF]) -> Option<(f32, f32)>;
}
