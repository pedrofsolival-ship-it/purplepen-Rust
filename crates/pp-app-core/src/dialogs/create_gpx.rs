//! `CreateGpxDialogViewModel`: the courses of the GPX export and the prefix of the codes.

use crate::SharedController;
use pp_core::event_db::Course;
use pp_core::gpx_file::GpxCreationSettings;
use pp_core::object_store::Id;

/// `CreateGpxDialogViewModel`.
#[derive(Clone, Default)]
pub struct CreateGpxDialogViewModel {
    /// The controller, for the list of the courses (the `EventDB` of the `CourseSelector` of C#).
    pub controller: Option<SharedController>,
    /// `SelectedCourses`.
    pub selected_courses: Vec<Id<Course>>,
    /// `AllCoursesSelected`.
    pub all_courses_selected: bool,
    /// `CodePrefix`.
    pub code_prefix: String,
}

impl CreateGpxDialogViewModel {
    /// `Settings` (getter).
    pub fn settings(&self) -> GpxCreationSettings {
        GpxCreationSettings {
            course_ids: self.selected_courses.clone(),
            all_courses: self.all_courses_selected,
            code_prefix: Some(self.code_prefix.clone()),
        }
    }

    /// `Settings` (setter). In C# the settings without `CourseIds` (null, the default of a new
    /// `GpxCreationSettings`) add all controls to the selection; in Rust the courses are a list, and an empty
    /// list stands for that null.
    pub fn set_settings(&mut self, value: &GpxCreationSettings) {
        if value.course_ids.is_empty() {
            let none = Id::<Course>::none();
            if !self.selected_courses.contains(&none) {
                self.selected_courses.push(none);
            }
        } else {
            self.selected_courses = value.course_ids.clone();
        }
        self.all_courses_selected = value.all_courses;
        self.code_prefix = value.code_prefix.clone().unwrap_or_default();
    }
}
