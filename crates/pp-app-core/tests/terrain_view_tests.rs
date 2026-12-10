//! The data of the terrain viewer on the sample map that ships with Purple Pen: the grids of the 2D and 3D views, the
//! picture of the 2D view and the heights under a point.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::dialogs::TerrainViewDialogViewModel;
use pp_map::map::Map;
use pp_map::ocad::io::read_file;
use pp_skia::{SkiaFileLoader, SkiaTextMetrics};
use pp_terrain::export::dem::NO_DATA;
use pp_terrain::export::view::{GRID_SIDE_2D, GRID_SIDE_3D, grid_height_at, shaded_rgba, view_grid};
use pp_terrain::map_source::MapTerrainModel;
use std::sync::Arc;

/// The terrain model of the sample map, `None` when the map is not found.
fn sample_model() -> Option<MapTerrainModel> {
    let map_file = common::find_sample_map()?;
    common::map_services();
    let directory = map_file.parent().unwrap().to_string_lossy().into_owned();
    let loader = Arc::new(SkiaFileLoader::new(Some(&directory)));
    let mut map = Map::with_file_loader(Arc::new(SkiaTextMetrics), Some(loader));
    read_file(&map_file.to_string_lossy(), &mut map).unwrap();
    Some(MapTerrainModel::build(&map, None, 5))
}

#[test]
fn sample_map_gives_the_grids_of_the_viewer() {
    let Some(model) = sample_model() else {
        eprintln!("SampleMap.ocd was not found above the test folder.");
        return;
    };
    for side in [GRID_SIDE_2D, GRID_SIDE_3D] {
        let grid = view_grid(&model, 5.0, side).expect("a grid");
        assert!(grid.width.max(grid.height) <= side + 1, "{} x {}", grid.width, grid.height);
        assert!(grid.width.max(grid.height) >= side / 2, "{} x {}", grid.width, grid.height);
        assert_eq!(grid.values.len(), grid.width * grid.height);
        assert!(grid.valid_cells * 2 > grid.values.len(), "{} of {}", grid.valid_cells, grid.values.len());
        assert!(grid.min < grid.max);
        assert_eq!(grid.height_unit, "m");

        let rgba = shaded_rgba(&grid);
        assert_eq!(rgba.len(), grid.width * grid.height * 4);
        let opaque = rgba.chunks_exact(4).filter(|p| p[3] == 255).count();
        assert_eq!(opaque, grid.valid_cells);

        // The height at the center of a cell with a height is the height of that cell.
        let k = grid.values.iter().position(|v| *v != NO_DATA).unwrap();
        let (row, column) = (k / grid.width, k % grid.width);
        let x = grid.left + (column as f64 + 0.5) * grid.cell_size;
        let y = grid.top - (row as f64 + 0.5) * grid.cell_size;
        let h = grid_height_at(&grid, x, y).expect("a height");
        assert!((h - f64::from(grid.values[k])).abs() < 1e-3, "{h}");
        assert!(grid_height_at(&grid, grid.left - 10.0 * grid.cell_size, y).is_none());
    }

    // Without a contour interval the heights are in contour intervals: 5 times smaller.
    let meters = view_grid(&model, 5.0, GRID_SIDE_3D).unwrap();
    let intervals = view_grid(&model, 0.0, GRID_SIDE_3D).unwrap();
    assert!((f64::from(meters.max - meters.min) - 5.0 * f64::from(intervals.max - intervals.min)).abs() < 1e-2);
}

#[test]
fn height_unit_follows_the_contour_interval() {
    let mut vm = TerrainViewDialogViewModel { contour_interval_m: 2.5, ..TerrainViewDialogViewModel::default() };
    assert_eq!(vm.height_unit(), "m");
    vm.contour_interval_m = 0.0;
    assert_eq!(vm.height_unit(), "intervals");
}
