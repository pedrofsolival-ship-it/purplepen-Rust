//! `AllControlsPropertiesDialogViewModel`: the print scale and description kind of the all controls view.

use super::support::{float_to_string, try_parse_float};
use pp_core::event_db::DescriptionKind;
use pp_core::map_util::print_scale_list;

/// The properties of the all controls view (`AllControlsPropertiesDialogViewModel`).
#[derive(Debug, Clone, PartialEq)]
pub struct AllControlsPropertiesDialogViewModel {
    /// `PrintScaleText`.
    pub print_scale_text: String,
    /// `AvailablePrintScales`.
    pub available_print_scales: Vec<String>,
    /// `DescKind`.
    pub desc_kind: DescriptionKind,
}

impl Default for AllControlsPropertiesDialogViewModel {
    /// The constructor of C#: the scales 5000 to 15000 and "10000".
    fn default() -> Self {
        AllControlsPropertiesDialogViewModel {
            print_scale_text: "10000".to_string(),
            available_print_scales: ["5000", "7500", "10000", "15000"].map(String::from).to_vec(),
            desc_kind: DescriptionKind::Symbols,
        }
    }
}

impl AllControlsPropertiesDialogViewModel {
    /// `InitializePrintScales`: the scales are converted to `int` before they are shown.
    pub fn initialize_print_scales(&mut self, map_scale: f32) {
        self.available_print_scales =
            print_scale_list(map_scale).into_iter().map(|scale| (scale as i32).to_string()).collect();
    }

    /// `PrintScale`: 0 if the text is not a number.
    pub fn print_scale(&self) -> f32 {
        try_parse_float(&self.print_scale_text).unwrap_or(0.0)
    }

    /// Sets `PrintScale`.
    pub fn set_print_scale(&mut self, value: f32) {
        self.print_scale_text = float_to_string(value);
    }
}
