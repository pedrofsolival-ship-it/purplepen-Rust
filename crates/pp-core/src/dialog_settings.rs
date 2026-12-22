//! `DialogSettings.cs` (phase 5, batch 5.2a): the settings of the export dialogs.
//!
//! Of the five classes of the C# file, four were ported with the code that uses them: `CoursePrintSettings`
//! ([`crate::course_printing::CoursePrintSettings`], phase 4), `CoursePdfSettings`
//! ([`crate::course_pdf::CoursePdfSettings`], phase 4), `OcadCreationSettings`
//! ([`crate::ocad_creation::OcadCreationSettings`], phase 3) and `BitmapCreationSettings`
//! ([`crate::bitmap_creation::BitmapCreationSettings`], phase 3); they are re-exported here. This batch adds
//! [`RouteGadgetCreationSettings`].

pub use crate::bitmap_creation::BitmapCreationSettings;
pub use crate::course_pdf::CoursePdfSettings;
pub use crate::course_printing::CoursePrintSettings;
pub use crate::ocad_creation::OcadCreationSettings;

/// The settings for creating the files for Livelox (after `LiveloxPublishSettings` of the WinForms C#).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveloxCreationSettings {
    /// Place the output files in the directory of the map.
    pub map_directory: bool,
    /// Place the output files in the directory of the event file.
    pub file_directory: bool,
    /// The output directory if `map_directory` and `file_directory` are false.
    pub output_directory: String,
    /// The base name of the files.
    pub file_base_name: String,
    /// The resolution of the image of the map, in pixels per metre of terrain.
    pub resolution: f64,
}

/// The settings for creating RouteGadget files (`RouteGadgetCreationSettings`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteGadgetCreationSettings {
    /// Place the output files in the directory of the map (`mapDirectory`).
    pub map_directory: bool,
    /// Place the output files in the directory of the event file (`fileDirectory`).
    pub file_directory: bool,
    /// The output directory if `map_directory` and `file_directory` are false (`outputDirectory`).
    pub output_directory: String,
    /// The base name of the files, which are `.xml` and `.gif` (`fileBaseName`).
    pub file_base_name: String,
    /// The version of IOF XML to use, 2 or 3 (`xmlVersion`).
    pub xml_version: i32,
}

impl Default for RouteGadgetCreationSettings {
    /// The initial values of the C# fields.
    fn default() -> RouteGadgetCreationSettings {
        RouteGadgetCreationSettings {
            map_directory: false,
            file_directory: false,
            output_directory: String::new(),
            file_base_name: String::new(),
            xml_version: 3,
        }
    }
}
