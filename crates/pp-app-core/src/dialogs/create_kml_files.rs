//! `CreateKmlFilesDialogViewModel`: the courses and the files of the KML export.

use super::support::{CourseSelection, OutputChoice};
use crate::SharedController;
use pp_core::event_db::EventDB;
use pp_core::export_kml::{ExportKmlSettings, KmlFileCreation};

/// `CreateKmlFilesDialogViewModel`.
#[derive(Clone, Default)]
pub struct CreateKmlFilesDialogViewModel {
    /// The controller, for the list of the courses (the `EventDB` of the `CourseSelector` of C#).
    pub controller: Option<SharedController>,
    /// The courses (`SelectedCourseDesignators`, `VariationChoicesPerCourse`).
    pub courses: CourseSelection,
    /// `FileCreation` (one file for all the courses or one file per course).
    pub file_creation: KmlFileCreation,
    /// `FilePrefix`.
    pub file_prefix: String,
    /// The folder (`UseFileDirectory` and the others).
    pub output: OutputChoice,
}

impl CreateKmlFilesDialogViewModel {
    /// `IsOtherDirectoryVisible`.
    pub fn is_other_directory_visible(&self) -> bool {
        self.output.is_other_directory_visible()
    }

    /// `Settings` (getter).
    pub fn settings(&self, event_db: &EventDB) -> ExportKmlSettings {
        ExportKmlSettings {
            course_ids: self.courses.course_ids(),
            all_courses: self.courses.all_courses(event_db),
            file_creation: self.file_creation,
            map_directory: self.output.use_map_directory,
            file_directory: self.output.use_file_directory,
            output_directory: self.output.output_directory.clone(),
            file_prefix: Some(self.file_prefix.clone()),
            variation_choices_per_course: self.courses.variation_choices.clone(),
        }
    }

    /// `Settings` (setter).
    pub fn set_settings(&mut self, event_db: &EventDB, value: &ExportKmlSettings) {
        self.courses.set(event_db, value.all_courses, &value.course_ids, &value.variation_choices_per_course);
        self.file_creation = value.file_creation;
        self.output.set(value.map_directory, value.file_directory, &value.output_directory);
        self.file_prefix = value.file_prefix.clone().unwrap_or_default();
    }
}
