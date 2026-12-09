//! `EventFileDialogViewModel`: the map file of the event, with its scale and resolution.

use super::FileOpenSingleViewModel;
use super::support::{float_to_string, try_parse_float};
use crate::ui_text;
use pp_core::core_map_util::MapFileValidator;
use pp_core::event_db::MapType;
use pp_core::services::DialogService;

const MIN_SCALE: f32 = 100.0;
const MAX_SCALE: f32 = 1_000_000.0;
const MIN_DPI: f32 = 10.0;
const MAX_DPI: f32 = 10_000.0;

/// The map file of the event (`EventFileDialogViewModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventFileDialogViewModel {
    /// The map file (`MapFile`).
    pub map_file: String,
    /// The map type (`MapType`).
    pub map_type: MapType,
    /// The message when the map file cannot be read (`ErrorMessageText`).
    pub error_message_text: String,
    /// `ScaleText`.
    pub scale_text: String,
    /// `DpiText`.
    pub dpi_text: String,
}

impl EventFileDialogViewModel {
    /// `HasMapFile`.
    pub fn has_map_file(&self) -> bool {
        !self.map_file.is_empty()
    }

    /// `HasError`.
    pub fn has_error(&self) -> bool {
        self.has_map_file() && !self.error_message_text.is_empty()
    }

    /// `ShowScaleDpiPanel`.
    pub fn show_scale_dpi_panel(&self) -> bool {
        self.has_map_file() && !self.has_error() && (self.map_type == MapType::Bitmap || self.map_type == MapType::PDF)
    }

    /// `ShowDpiRow`.
    pub fn show_dpi_row(&self) -> bool {
        self.map_type == MapType::Bitmap
    }

    /// `IsOkEnabled`.
    pub fn is_ok_enabled(&self) -> bool {
        match self.map_type {
            MapType::OCAD => true,
            MapType::Bitmap => is_scale_valid(&self.scale_text) && is_dpi_valid(&self.dpi_text),
            MapType::PDF => is_scale_valid(&self.scale_text),
            _ => false,
        }
    }

    /// `MapScale` (get): 0 if the text is not a number.
    pub fn map_scale(&self) -> f32 {
        try_parse_float(&self.scale_text).unwrap_or(0.0)
    }

    /// `MapScale` (set).
    pub fn set_map_scale(&mut self, value: f32) {
        self.scale_text = float_to_string(value);
    }

    /// `Dpi` (get): 0 if the text is not a number.
    pub fn dpi(&self) -> f32 {
        try_parse_float(&self.dpi_text).unwrap_or(0.0)
    }

    /// `Dpi` (set).
    pub fn set_dpi(&mut self, value: f32) {
        self.dpi_text = float_to_string(value);
    }

    /// `SetInitialMapFile`: sets the map file and reads its type, scale and resolution.
    pub fn set_initial_map_file(&mut self, path: &str, validator: &MapFileValidator) {
        self.map_file = path.to_string();
        self.validate_map_file(validator);
    }

    /// `ChooseMapFileCommand`: asks for a map file and validates it.
    pub fn choose_map_file(&mut self, dialogs: &dyn DialogService, validator: &MapFileValidator) {
        let mut file_vm = FileOpenSingleViewModel {
            file_filters: ui_text::CHANGE_MAP_FILE_FILE_FILTER().to_string(),
            ..FileOpenSingleViewModel::default()
        };
        if dialogs.show_dialog(&mut file_vm)
            && let Some(file) = file_vm.selected_file
        {
            self.map_file = file;
            self.validate_map_file(validator);
        }
    }

    /// `ValidateMapFile`. A PDF has no intrinsic scale, so the scale text is left unchanged.
    pub fn validate_map_file(&mut self, validator: &MapFileValidator) {
        if self.map_file.is_empty() {
            self.map_type = MapType::None;
            self.error_message_text.clear();
            return;
        }
        match validator.validate(&self.map_file) {
            Ok(validation) => {
                let info = validation.info;
                self.map_type = info.map_type;
                self.error_message_text.clear();
                if info.map_type == MapType::OCAD {
                    self.set_map_scale(info.scale);
                } else if info.map_type == MapType::Bitmap {
                    self.set_dpi(info.dpi);
                }
            }
            Err(message) => {
                self.map_type = MapType::None;
                self.error_message_text = message;
            }
        }
    }
}

fn is_scale_valid(text: &str) -> bool {
    try_parse_float(text).is_some_and(|scale| (MIN_SCALE..=MAX_SCALE).contains(&scale))
}

fn is_dpi_valid(text: &str) -> bool {
    try_parse_float(text).is_some_and(|dpi| (MIN_DPI..=MAX_DPI).contains(&dpi))
}
