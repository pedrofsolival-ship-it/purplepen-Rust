//! `CreateRouteGadgetDialogViewModel`: the files of the RouteGadget export.

use super::support::OutputChoice;
use pp_core::dialog_settings::RouteGadgetCreationSettings;

/// `CreateRouteGadgetDialogViewModel`.
#[derive(Debug, Clone)]
pub struct CreateRouteGadgetDialogViewModel {
    /// `FileBaseName`.
    pub file_base_name: String,
    /// The folder (`UseFileDirectory` and the others).
    pub output: OutputChoice,
    /// `XmlVersion`, 3 by default.
    pub xml_version: i32,
}

impl Default for CreateRouteGadgetDialogViewModel {
    fn default() -> Self {
        CreateRouteGadgetDialogViewModel {
            file_base_name: String::new(),
            output: OutputChoice::default(),
            xml_version: 3,
        }
    }
}

impl CreateRouteGadgetDialogViewModel {
    /// `IsOtherDirectoryVisible`.
    pub fn is_other_directory_visible(&self) -> bool {
        self.output.is_other_directory_visible()
    }

    /// `Settings` (getter).
    pub fn settings(&self) -> RouteGadgetCreationSettings {
        RouteGadgetCreationSettings {
            map_directory: self.output.use_map_directory,
            file_directory: self.output.use_file_directory,
            output_directory: self.output.output_directory.clone(),
            file_base_name: self.file_base_name.clone(),
            xml_version: self.xml_version,
        }
    }

    /// `Settings` (setter).
    pub fn set_settings(&mut self, value: &RouteGadgetCreationSettings) {
        self.output.set(value.map_directory, value.file_directory, &value.output_directory);
        self.file_base_name = value.file_base_name.clone();
        self.xml_version = value.xml_version;
    }
}
