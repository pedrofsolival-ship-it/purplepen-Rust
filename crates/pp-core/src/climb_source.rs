//! `IClimbSource` and `TerrainModelState` (lines 22 to 55 of `TerrainManager.cs`).
//!
//! The rest of `TerrainManager` (loading the terrain model from the map) is
//! [`crate::terrain_manager::TerrainManager`] (phase 3, batch 13), which implements [`IClimbSource`]; the tests
//! of the distance and climb report use a mock.

use crate::geometry::PointF;

/// The state of the terrain model (`TerrainModelState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TerrainModelState {
    /// The event has no OCAD map: there can be no terrain model (`NoOcadMap`).
    #[default]
    NoOcadMap,
    /// The contour interval has not been set for the event (`NotConfigured`).
    NotConfigured,
    /// The model is being built (`Building`).
    Building,
    /// The model is ready (`Ready`).
    Ready,
    /// The map has no contour lines that could be levelled (`NoContours`).
    NoContours,
    /// The model could not be built because the map file could not be read (`Failed`).
    Failed,
}

/// Something that can measure the climb along a path on the map (`IClimbSource`).
pub trait IClimbSource {
    /// Measures the climb along a path (`TryMeasureClimb`).
    ///
    /// `path` holds the vertices of the path, in map coordinates (mm). Returns `Some((climb, uncertainty))`
    /// with the total ascent along the path and its estimated uncertainty, both in meters (the C# `out`
    /// parameters). Returns `None` when the climb cannot be measured (no model, or the path is outside it).
    fn try_measure_climb(&self, path: &[PointF]) -> Option<(f32, f32)>;
}
