//! `AboutDialogViewModel`: the version and the bitness shown by the About dialog.

use crate::ui_text;

/// `AboutDialogViewModel`. Like the C# one, it is computed from the running program when it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutDialogViewModel {
    /// `PrettyVersion`: "4.0.0" or "4.0.0 Beta 2" (without the "Version" prefix, which the view adds).
    pub pretty_version: String,
    /// `BitnessText`: "64-bit (Standalone Setup)". The Windows Store distribution of C# (`MSSTORE`) does not exist in
    /// this program.
    pub bitness_text: String,
}

impl AboutDialogViewModel {
    /// `new AboutDialogViewModel()`: `Util.PrettyVersionString(VersionNumber.Current)` and the bitness of the process.
    pub fn new() -> AboutDialogViewModel {
        let bitness =
            if cfg!(target_pointer_width = "64") { ui_text::SIXTY_FOUR_BIT() } else { ui_text::THIRTY_TWO_BIT() };
        AboutDialogViewModel {
            pretty_version: pp_core::gpx_file::pretty_version_string(pp_graphics::version_number::CURRENT),
            bitness_text: format!("{bitness} ({})", ui_text::STANDALONE_SETUP()),
        }
    }

    /// The text of the version label (`MiscText_VersionLabel` applied to `PrettyVersion`).
    pub fn version_label(&self) -> String {
        ui_text::VERSION_LABEL.replace("{0}", &self.pretty_version)
    }
}

impl Default for AboutDialogViewModel {
    fn default() -> Self {
        AboutDialogViewModel::new()
    }
}
