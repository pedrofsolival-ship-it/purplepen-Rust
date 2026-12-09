//! `CourseLoadDialogViewModel`: the competitor load of each course.

use super::support::try_parse_int;
use pp_core::controller::CourseLoadInfo;

/// A row of the grid (`LoadRow`): the whole record and the text of the load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadRow {
    info: CourseLoadInfo,
    /// `LoadText`: empty for no load.
    pub load_text: String,
}

impl LoadRow {
    /// A row for a course (`new LoadRow(info)`).
    pub fn new(info: CourseLoadInfo) -> LoadRow {
        let load_text = if info.load < 0 { String::new() } else { info.load.to_string() };
        LoadRow { info, load_text }
    }

    /// `CourseName`.
    pub fn course_name(&self) -> &str {
        &self.info.course_name
    }

    /// `TryGetLoad`: the load (-1 for an empty text), or `None` if the text is not a whole number.
    pub fn try_get_load(&self) -> Option<i32> {
        let text = self.load_text.trim();
        if text.is_empty() {
            return Some(-1);
        }
        try_parse_int(text)
    }

    /// `ToCourseLoadInfo`: the record with the load of the text (0 if the text is not a number, as the `out`
    /// parameter of a failed `int.TryParse`).
    pub fn to_course_load_info(&self) -> CourseLoadInfo {
        CourseLoadInfo { load: self.try_get_load().unwrap_or(0), ..self.info.clone() }
    }
}

/// `CourseLoadDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CourseLoadDialogViewModel {
    /// `Rows`.
    pub rows: Vec<LoadRow>,
}

impl CourseLoadDialogViewModel {
    /// `CourseLoads` (get).
    pub fn course_loads(&self) -> Vec<CourseLoadInfo> {
        self.rows.iter().map(LoadRow::to_course_load_info).collect()
    }

    /// `CourseLoads` (set).
    pub fn set_course_loads(&mut self, value: Vec<CourseLoadInfo>) {
        self.rows = value.into_iter().map(LoadRow::new).collect();
    }

    /// `FindInvalidLoad`: the index of the first row whose load is not valid.
    pub fn find_invalid_load(&self) -> Option<usize> {
        self.rows.iter().position(|row| row.try_get_load().is_none())
    }
}
