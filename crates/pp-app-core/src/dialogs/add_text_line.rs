//! `AddTextLineDialogViewModel`: a line of text before or after a control, for this course or for all courses.

use pp_core::description_formatter::TextLineKind;

/// `AddTextLineDialogViewModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddTextLineDialogViewModel {
    /// `ObjectName`.
    pub object_name: String,
    /// `EnableThisCourse`.
    pub enable_this_course: bool,
    /// `Text` (lines separated by a new line).
    pub text: String,
    /// `PositionIndex`: 0 before the control, 1 after it.
    pub position_index: i32,
    /// `CoursesIndex`: 0 this course, 1 all courses.
    pub courses_index: i32,
}

impl Default for AddTextLineDialogViewModel {
    fn default() -> Self {
        AddTextLineDialogViewModel {
            object_name: String::new(),
            enable_this_course: true,
            text: String::new(),
            position_index: 0,
            courses_index: 0,
        }
    }
}

impl AddTextLineDialogViewModel {
    /// `IsCoursesEnabled`.
    pub fn is_courses_enabled(&self) -> bool {
        self.enable_this_course
    }

    /// `TextLine` (getter): the text with the new lines as a vertical bar, or `None` when it is empty.
    pub fn text_line(&self) -> Option<String> {
        if self.text.is_empty() { None } else { Some(self.text.replace("\r\n", "|").replace('\n', "|")) }
    }

    /// `TextLine` (setter).
    pub fn set_text_line(&mut self, value: Option<&str>) {
        self.text = value.map_or_else(String::new, |v| v.replace('|', "\n"));
    }

    /// `TextLineKind` (getter).
    pub fn text_line_kind(&self) -> TextLineKind {
        match (self.position_index == 0, self.courses_index == 0) {
            (true, true) => TextLineKind::BeforeCourseControl,
            (true, false) => TextLineKind::BeforeControl,
            (false, true) => TextLineKind::AfterCourseControl,
            (false, false) => TextLineKind::AfterControl,
        }
    }

    /// `TextLineKind` (setter).
    pub fn set_text_line_kind(&mut self, value: TextLineKind) {
        self.position_index =
            if matches!(value, TextLineKind::BeforeCourseControl | TextLineKind::BeforeControl) { 0 } else { 1 };
        self.courses_index =
            if matches!(value, TextLineKind::BeforeCourseControl | TextLineKind::AfterCourseControl) { 0 } else { 1 };
    }
}
