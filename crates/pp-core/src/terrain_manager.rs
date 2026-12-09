//! `TerrainManager` (lines 57 to 190 of `TerrainManager.cs`): keeps the terrain model of the event's map, a
//! surface inferred from the contour lines and slope ticks of the OCAD map file, used to compute the climb of legs
//! automatically. The model is built in the background, because it takes seconds, and rebuilt when the map file
//! or the terrain settings of the event change. The map file is read again for this (only read); the map shown
//! on screen is not touched.
//!
//! The C# starts the build with `Task.Run`; here it runs on a new thread, whose handle [`TerrainManager::update`]
//! returns so that a caller (a test) can wait for it. The map is read with the text metrics and file loaders of
//! [`TerrainServices`] (the C# `Services`).

use crate::climb_source::{IClimbSource, TerrainModelState};
use crate::event_db::{EventDB, MapType};
use crate::geometry::PointF;
use pp_graphics::graphics_target::TextMetrics;
use pp_map::map::{FileLoaderProvider, Map};
use pp_map::ocad::io::read_file;
use pp_terrain::map_source::MapTerrainModel;
use pp_terrain::roles::parse_roles;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::UNIX_EPOCH;

/// A path with less than this fraction inside the model is not measured (`MinimumCoverage`).
const MINIMUM_COVERAGE: f64 = 0.5;

/// What the terrain manager needs to read a map file (the C# `Services.TextMetricsProvider` and
/// `Services.FileLoaderProvider`).
#[derive(Clone)]
pub struct TerrainServices {
    /// Measures the text of the map.
    pub text_metrics: Arc<dyn TextMetrics>,
    /// Gives the file loader of the directory of the map.
    pub file_loader_provider: Arc<dyn FileLoaderProvider>,
}

/// A callback called, possibly on another thread, when a model has finished building (`modelChanged`).
pub type ModelChanged = Arc<dyn Fn() + Send + Sync>;

/// The state shared with the building threads (the fields that the C# guards with `sync`).
#[derive(Default)]
struct Shared {
    /// Identifies the map file and the settings the current state refers to (`currentKey`).
    current_key: Option<String>,
    /// The state of the model (`state`).
    state: TerrainModelState,
    /// The model (`model`).
    model: Option<Arc<MapTerrainModel>>,
    /// The contour interval of the event, in meters (`contourInterval`).
    contour_interval: f32,
}

/// Keeps the terrain model of the event's map up to date (`TerrainManager`).
pub struct TerrainManager {
    /// The shared state (`sync` and the fields it guards).
    shared: Arc<Mutex<Shared>>,
    /// Called when a model has finished building (`modelChanged`).
    model_changed: Option<ModelChanged>,
    /// The services that read the map.
    services: TerrainServices,
}

impl TerrainManager {
    /// A manager (`new TerrainManager(modelChanged)`).
    pub fn new(services: TerrainServices, model_changed: Option<ModelChanged>) -> TerrainManager {
        TerrainManager { shared: Arc::new(Mutex::new(Shared::default())), model_changed, services }
    }

    /// The shared state, also after a building thread panicked.
    fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
        shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The state of the model (`State`).
    pub fn state(&self) -> TerrainModelState {
        TerrainManager::lock(&self.shared).state
    }

    /// The model, or `None` if it is not ready (`Model`).
    pub fn model(&self) -> Option<Arc<MapTerrainModel>> {
        let shared = TerrainManager::lock(&self.shared);
        if shared.state == TerrainModelState::Ready { shared.model.clone() } else { None }
    }

    /// Makes the model follow the map and the terrain settings of the event (`Update`). Starts building a new
    /// model in the background if they changed since the last call and returns the handle of the building thread;
    /// otherwise does nothing and returns `None`.
    pub fn update(&self, event_db: &EventDB) -> Option<JoinHandle<()>> {
        let ev = event_db.get_event();
        let map_file = ev.map_file_name.clone().unwrap_or_default();
        let mut immediate = TerrainModelState::Building;

        let key = if ev.map_type != MapType::OCAD || map_file.is_empty() || !Path::new(&map_file).is_file() {
            immediate = TerrainModelState::NoOcadMap;
            "none".to_string()
        } else if ev.contour_interval <= 0.0 {
            immediate = TerrainModelState::NotConfigured;
            "unset".to_string()
        } else {
            // The contour interval only scales the result, so it is not part of the key.
            let metadata = std::fs::metadata(&map_file).ok();
            let modified = metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            let length = metadata.map_or(0, |m| m.len());
            format!(
                "{}|{modified}|{length}|{}|{}",
                map_file.to_lowercase(),
                ev.index_contour_every,
                ev.terrain_roles.as_deref().unwrap_or("")
            )
        };

        {
            let mut shared = TerrainManager::lock(&self.shared);
            shared.contour_interval = ev.contour_interval;
            if shared.current_key.as_deref() == Some(key.as_str()) {
                return None;
            }
            shared.current_key = Some(key.clone());
            shared.state = immediate;
            shared.model = None;
            if immediate != TerrainModelState::Building {
                return None;
            }
        }

        let roles = parse_roles(ev.terrain_roles.as_deref().unwrap_or(""));
        let index_every = ev.index_contour_every;
        let shared = Arc::clone(&self.shared);
        let model_changed = self.model_changed.clone();
        let services = self.services.clone();
        Some(std::thread::spawn(move || {
            // Read the map file and build the model (`BuildInBackground`). Any failure to read or model the map
            // leaves the event without automatic climb; the program goes on.
            let (built, result) = match load_map(&map_file, &services) {
                Ok(map) => {
                    let built = MapTerrainModel::build(&map, Some(&roles), index_every);
                    let state =
                        if built.model.is_usable() { TerrainModelState::Ready } else { TerrainModelState::NoContours };
                    (Some(Arc::new(built)), state)
                }
                Err(_) => (None, TerrainModelState::Failed),
            };
            {
                let mut shared = TerrainManager::lock(&shared);
                if shared.current_key.as_deref() != Some(key.as_str()) {
                    return; // The map or the settings changed meanwhile; another build is on its way.
                }
                shared.model = built;
                shared.state = result;
            }
            if let Some(model_changed) = model_changed {
                model_changed();
            }
        }))
    }
}

/// Reads a map file into a new map, for the terrain model; the file is only read (`LoadMap`).
pub fn load_map(map_file: &str, services: &TerrainServices) -> Result<Map, String> {
    let directory = Path::new(map_file).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let loader = services.file_loader_provider.get_file_loader_for_directory(&directory);
    let mut map = Map::with_file_loader(Arc::clone(&services.text_metrics), Some(loader));
    read_file(map_file, &mut map).map_err(|e| e.message)?;
    Ok(map)
}

impl IClimbSource for TerrainManager {
    /// Measures the climb along a path with the current model and contour interval (`TryMeasureClimb`): `None`
    /// without a ready model or contour interval, or when less than half of the path is inside the model.
    fn try_measure_climb(&self, path: &[PointF]) -> Option<(f32, f32)> {
        let (current, interval) = {
            let shared = TerrainManager::lock(&self.shared);
            let current = if shared.state == TerrainModelState::Ready { shared.model.clone() } else { None };
            (current, shared.contour_interval)
        };
        let current = current?;
        if interval <= 0.0 {
            return None;
        }
        let points: Vec<[f32; 2]> = path.iter().map(|p| [p.x, p.y]).collect();
        let measure = current.model.measure(&points)?;
        if measure.coverage < MINIMUM_COVERAGE {
            return None;
        }
        Some(((measure.climb * f64::from(interval)) as f32, (measure.uncertainty * f64::from(interval)) as f32))
    }
}
