//! `TerrainViewDialogViewModel`: the terrain viewer of the program, with a 2D view (shaded relief) and a 3D view of
//! the terrain model of the map. Not in the C# code, which shows the model in an HTML page instead.

use pp_core::distance_climb_report::ViewerCourse;
use pp_terrain::map_source::MapTerrainModel;
use std::sync::Arc;

/// The tab shown by the terrain viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerrainViewTab {
    /// The shaded relief seen from above.
    #[default]
    Relief2D,
    /// The surface in perspective.
    Perspective3D,
}

/// The view model of the terrain viewer.
#[derive(Clone, Default)]
pub struct TerrainViewDialogViewModel {
    /// The model to show; `None` shows a message instead of the views.
    pub model: Option<Arc<MapTerrainModel>>,
    /// The contour interval of the event, in meters (0 when not set: the heights are then in contour intervals).
    pub contour_interval_m: f64,
    /// The courses of the event with the paths of their legs (mm on the map, Y up).
    pub courses: Vec<ViewerCourse>,
    /// The tab shown first.
    pub tab: TerrainViewTab,
}

impl TerrainViewDialogViewModel {
    /// The unit of the heights shown: "m" with a contour interval, "intervals" without.
    pub fn height_unit(&self) -> &'static str {
        if self.contour_interval_m > 0.0 { "m" } else { "intervals" }
    }
}
