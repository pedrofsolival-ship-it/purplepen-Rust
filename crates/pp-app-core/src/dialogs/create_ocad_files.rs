//! `CreateOcadFilesDialogViewModel`: the courses and the format of the map files that are created.

use super::support::{CourseSelection, OutputChoice};
use crate::SharedController;
use pp_core::event_db::EventDB;
use pp_core::ocad_creation::OcadCreationSettings;
use pp_map::ocad::io::{MapFileFormat, MapFileFormatKind, OpenMapperSubKind};

/// `FileFormatOption`: a format that can be chosen.
#[derive(Debug, Clone)]
pub struct FileFormatOption {
    /// `DisplayName`.
    pub display_name: String,
    /// `Format`.
    pub format: MapFileFormat,
}

impl PartialEq for FileFormatOption {
    /// `Equals`: the same format.
    fn eq(&self, other: &FileFormatOption) -> bool {
        self.format == other.format
    }
}

/// `allFileFormats` (`MiscText.OCAD` is "OCAD" and `MiscText.OpenOrienteeringMapper` is "OOM").
fn all_file_formats() -> Vec<FileFormatOption> {
    let option = |name: String, format: MapFileFormat| FileFormatOption { display_name: name, format };
    let mut formats: Vec<FileFormatOption> = [6, 7, 8, 9, 10, 11, 12, 2018]
        .into_iter()
        .map(|v| option(format!("OCAD {v}"), MapFileFormat::new(MapFileFormatKind::Ocad, v)))
        .collect();
    for (version_text, version) in [("0.7", 6), ("0.8", 7), ("0.9", 9)] {
        for (extension, sub_kind) in [("omap", OpenMapperSubKind::OMap), ("xmap", OpenMapperSubKind::XMap)] {
            formats.push(option(
                format!("OOM {version_text} (.{extension})"),
                MapFileFormat::with_sub_kind(MapFileFormatKind::OpenMapper, sub_kind, version),
            ));
        }
    }
    formats
}

/// `CreateOcadFilesDialogViewModel`.
#[derive(Clone)]
pub struct CreateOcadFilesDialogViewModel {
    /// The controller, for the list of the courses (the `EventDB` of the `CourseSelector` of C#).
    pub controller: Option<SharedController>,
    /// `RestrictToFormat`.
    pub restrict_to_format: MapFileFormatKind,
    /// `DialogTitle`.
    pub dialog_title: String,
    /// The courses (`SelectedCourseDesignators`, `VariationChoicesPerCourse`).
    pub courses: CourseSelection,
    /// `SelectedFileFormat`.
    pub selected_file_format: Option<FileFormatOption>,
    /// `FilePrefix`.
    pub file_prefix: String,
    /// The folder (`UseFileDirectory` and the others).
    pub output: OutputChoice,
    /// `ColorOcadId`.
    pub color_ocad_id: i16,
    /// `Cyan`.
    pub cyan: f32,
    /// `Magenta`.
    pub magenta: f32,
    /// `Yellow`.
    pub yellow: f32,
    /// `Black`.
    pub black: f32,
    /// `PurpleOverprint`.
    pub purple_overprint: bool,
}

impl Default for CreateOcadFilesDialogViewModel {
    fn default() -> Self {
        CreateOcadFilesDialogViewModel {
            controller: None,
            restrict_to_format: MapFileFormatKind::None,
            dialog_title: String::new(),
            courses: CourseSelection::default(),
            selected_file_format: None,
            file_prefix: String::new(),
            output: OutputChoice::default(),
            color_ocad_id: 0,
            cyan: 0.0,
            magenta: 0.0,
            yellow: 0.0,
            black: 0.0,
            purple_overprint: false,
        }
    }
}

impl CreateOcadFilesDialogViewModel {
    /// `AvailableFileFormats`: all the formats, or those of `RestrictToFormat`.
    pub fn available_file_formats(&self) -> Vec<FileFormatOption> {
        let all = all_file_formats();
        if self.restrict_to_format == MapFileFormatKind::None {
            all
        } else {
            all.into_iter().filter(|f| f.format.kind == self.restrict_to_format).collect()
        }
    }

    /// `Settings` (getter).
    pub fn settings(&self, event_db: &EventDB) -> OcadCreationSettings {
        OcadCreationSettings {
            course_ids: self.courses.course_ids(),
            all_courses: self.courses.all_courses(event_db),
            file_format: self.selected_file_format.as_ref().map(|f| f.format).unwrap_or_default(),
            map_directory: self.output.use_map_directory,
            file_directory: self.output.use_file_directory,
            output_directory: self.output.output_directory.clone(),
            file_prefix: Some(self.file_prefix.clone()),
            color_ocad_id: self.color_ocad_id,
            cyan: self.cyan,
            magenta: self.magenta,
            yellow: self.yellow,
            black: self.black,
            purple_overprint: self.purple_overprint,
            variation_choices_per_course: self.courses.variation_choices.clone(),
        }
    }

    /// `Settings` (setter).
    pub fn set_settings(&mut self, event_db: &EventDB, value: &OcadCreationSettings) {
        self.courses.set(event_db, value.all_courses, &value.course_ids, &value.variation_choices_per_course);
        let available = self.available_file_formats();
        self.selected_file_format =
            available.iter().find(|f| f.format == value.file_format).or_else(|| available.first()).cloned();
        self.output.set(value.map_directory, value.file_directory, &value.output_directory);
        self.file_prefix = value.file_prefix.clone().unwrap_or_default();
        self.color_ocad_id = value.color_ocad_id;
        self.cyan = value.cyan;
        self.magenta = value.magenta;
        self.yellow = value.yellow;
        self.black = value.black;
        self.purple_overprint = value.purple_overprint;
    }
}
