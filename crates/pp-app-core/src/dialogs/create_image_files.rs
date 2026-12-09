//! `CreateImageFilesDialogViewModel`: the courses and the format of the image files that are created.

use super::support::{CourseSelection, OutputChoice, float_to_string, try_parse_float_strict};
use crate::SharedController;
use pp_core::bitmap_creation::{BitmapCreationSettings, BitmapKind};
use pp_core::event_db::EventDB;
use pp_core::map_display::ColorModel;

/// `BitmapKindOption`: a format of image that can be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapKindOption {
    /// `DisplayName`.
    pub display_name: String,
    /// `Kind`.
    pub kind: BitmapKind,
}

/// `CreateImageFilesDialogViewModel`.
#[derive(Clone)]
pub struct CreateImageFilesDialogViewModel {
    /// The controller, for the list of the courses (the `EventDB` of the `CourseSelector` of C#).
    pub controller: Option<SharedController>,
    /// `WorldFileEnabled`.
    pub world_file_enabled: bool,
    /// The courses (`SelectedCourseDesignators`, `VariationChoicesPerCourse`).
    pub courses: CourseSelection,
    /// `SelectedFileFormat`.
    pub selected_file_format: Option<BitmapKindOption>,
    /// `FilePrefix`.
    pub file_prefix: String,
    /// The folder (`UseFileDirectory` and the others).
    pub output: OutputChoice,
    /// `DpiText`.
    pub dpi_text: String,
    /// `ColorModelIndex`: 0 RGB, 1 CMYK.
    pub color_model_index: i32,
    /// `WorldFileIndex`.
    pub world_file_index: i32,
    /// `PrintBaseMapIndex`.
    pub print_base_map_index: i32,
}

impl Default for CreateImageFilesDialogViewModel {
    fn default() -> Self {
        CreateImageFilesDialogViewModel {
            controller: None,
            world_file_enabled: true,
            courses: CourseSelection::default(),
            selected_file_format: Self::available_file_formats().into_iter().next(),
            file_prefix: String::new(),
            output: OutputChoice::default(),
            dpi_text: "200".to_string(),
            color_model_index: 0,
            world_file_index: 0,
            print_base_map_index: 0,
        }
    }
}

impl CreateImageFilesDialogViewModel {
    /// `AvailableFileFormats`.
    pub fn available_file_formats() -> Vec<BitmapKindOption> {
        vec![
            BitmapKindOption { display_name: "PNG".to_string(), kind: BitmapKind::Png },
            BitmapKindOption { display_name: "JPEG".to_string(), kind: BitmapKind::Jpeg },
            BitmapKindOption { display_name: "GIF".to_string(), kind: BitmapKind::Gif },
        ]
    }

    /// `DpiOptions`.
    pub fn dpi_options() -> [&'static str; 7] {
        ["100", "150", "200", "300", "400", "500", "600"]
    }

    /// `IsOtherDirectoryVisible`.
    pub fn is_other_directory_visible(&self) -> bool {
        self.output.is_other_directory_visible()
    }

    /// `Settings` (getter): a `DpiText` that is not a number gives 200.
    pub fn settings(&self, event_db: &EventDB) -> BitmapCreationSettings {
        let dpi = try_parse_float_strict(&self.dpi_text).unwrap_or(200.0);
        BitmapCreationSettings {
            course_ids: self.courses.course_ids(),
            all_courses: self.courses.all_courses(event_db),
            exported_bitmap_kind: self.selected_file_format.as_ref().map_or(BitmapKind::Png, |f| f.kind),
            dpi,
            color_model: if self.color_model_index == 1 { ColorModel::CMYK } else { ColorModel::RGB },
            world_file: self.world_file_index == 1,
            dont_print_base_map: self.print_base_map_index == 1,
            map_directory: self.output.use_map_directory,
            file_directory: self.output.use_file_directory,
            output_directory: self.output.output_directory.clone(),
            file_prefix: Some(self.file_prefix.clone()),
            variation_choices_per_course: self.courses.variation_choices.clone(),
            ..BitmapCreationSettings::default()
        }
    }

    /// `Settings` (setter).
    pub fn set_settings(&mut self, event_db: &EventDB, value: &BitmapCreationSettings) {
        self.courses.set(event_db, value.all_courses, &value.course_ids, &value.variation_choices_per_course);
        let available = Self::available_file_formats();
        self.selected_file_format =
            available.iter().find(|f| f.kind == value.exported_bitmap_kind).or_else(|| available.first()).cloned();
        self.dpi_text = float_to_string(value.dpi);
        self.color_model_index = i32::from(value.color_model == ColorModel::CMYK);
        self.world_file_index = i32::from(value.world_file);
        self.print_base_map_index = i32::from(value.dont_print_base_map);
        self.output.set(value.map_directory, value.file_directory, &value.output_directory);
        self.file_prefix = value.file_prefix.clone().unwrap_or_default();
    }
}
