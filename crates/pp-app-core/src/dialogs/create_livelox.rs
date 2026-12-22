//! `CreateLiveloxDialogViewModel`: the files for Livelox (new in Rust; the C# sent them to Livelox itself).

use super::support::OutputChoice;
use pp_core::dialog_settings::LiveloxCreationSettings;

/// The view model of the dialog that creates the files for Livelox.
#[derive(Debug, Clone, Default)]
pub struct CreateLiveloxDialogViewModel {
    /// The base name of the files.
    pub file_base_name: String,
    /// The folder.
    pub output: OutputChoice,
    /// The resolution of the image of the map, in pixels per metre of terrain.
    pub resolution: f64,
}

impl CreateLiveloxDialogViewModel {
    /// The smallest resolution, in pixels per metre.
    pub const MIN_RESOLUTION: f64 = 0.1;
    /// The largest resolution, in pixels per metre.
    pub const MAX_RESOLUTION: f64 = 10.0;

    /// The files can be created: the name can be the name of a file.
    pub fn can_create(&self) -> bool {
        let name = self.file_base_name.trim();
        !name.is_empty() && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
    }

    /// The settings chosen.
    pub fn settings(&self) -> LiveloxCreationSettings {
        LiveloxCreationSettings {
            map_directory: self.output.use_map_directory,
            file_directory: self.output.use_file_directory,
            output_directory: self.output.output_directory.clone(),
            file_base_name: self.file_base_name.trim().to_string(),
            resolution: self.resolution.clamp(Self::MIN_RESOLUTION, Self::MAX_RESOLUTION),
        }
    }

    /// Shows some settings.
    pub fn set_settings(&mut self, value: &LiveloxCreationSettings) {
        self.output.set(value.map_directory, value.file_directory, &value.output_directory);
        self.file_base_name = value.file_base_name.clone();
        self.resolution = value.resolution;
    }
}
