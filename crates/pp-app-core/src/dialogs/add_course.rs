//! `AddCourseDialogViewModel`: new course, duplicate course and course properties. The text fields are the state
//! (as in C#, where the climb, the length, the scale and the secondary title are text); the numeric properties
//! of C# (`PrintScale`, `Climb`, `Length`, `ScoreColumn`, `SecondaryTitlePipeDelimited`) are methods.

use super::support::{
    PropertyChanges, ValidationErrors, float_to_string, float_to_string_pattern, try_parse_decimal, try_parse_float,
};
use crate::ui_text;
use pp_core::event_db::{ControlLabelKind, CourseKind, DescriptionKind};
use pp_core::map_util::print_scale_list;
use pp_core::misc_text;
use pp_core::util::display_number;

/// New course, duplicate course and course properties (`AddCourseDialogViewModel`).
#[derive(Debug, Clone, PartialEq)]
pub struct AddCourseDialogViewModel {
    /// `DialogTitle`; `None` for the title of the new course dialog.
    pub dialog_title: Option<String>,
    /// `HelpTopic`.
    pub help_topic: String,
    /// `CanChangeCourseKind` (true by default).
    pub can_change_course_kind: bool,
    /// `SecondaryTitle` (lines separated by `\r\n`).
    pub secondary_title: String,
    /// `PrintScaleText`.
    pub print_scale_text: String,
    /// `AvailablePrintScales`.
    pub available_print_scales: Vec<String>,
    /// `DescKind`.
    pub desc_kind: DescriptionKind,
    /// `FirstControlOrdinal`.
    pub first_control_ordinal: i32,
    /// `ScoreColumnIndex`: 0 = A, 1 = B, 2 = H, 3 = none.
    pub score_column_index: i32,
    /// `HideFromReports`.
    pub hide_from_reports: bool,
    course_name: String,
    course_kind: CourseKind,
    control_label_kind: ControlLabelKind,
    climb_text: String,
    length_text: String,
    errors: ValidationErrors,
    changes: PropertyChanges,
}

impl Default for AddCourseDialogViewModel {
    /// The constructor of C#: the print scales of the designer and "10000".
    fn default() -> Self {
        AddCourseDialogViewModel {
            dialog_title: None,
            help_topic: "CourseAddCourse.htm".to_string(),
            can_change_course_kind: true,
            secondary_title: String::new(),
            print_scale_text: "10000".to_string(),
            available_print_scales: ["4000", "5000", "7500", "10000", "15000"].map(String::from).to_vec(),
            desc_kind: DescriptionKind::Symbols,
            first_control_ordinal: 1,
            score_column_index: 2,
            hide_from_reports: false,
            course_name: String::new(),
            course_kind: CourseKind::Normal,
            control_label_kind: ControlLabelKind::Sequence,
            climb_text: String::new(),
            length_text: String::new(),
            errors: ValidationErrors::default(),
            changes: PropertyChanges::default(),
        }
    }
}

impl AddCourseDialogViewModel {
    /// `InitializePrintScales`: the print scales offered for a map scale.
    pub fn initialize_print_scales(&mut self, map_scale: f32) {
        self.available_print_scales = print_scale_list(map_scale).into_iter().map(float_to_string).collect();
    }

    /// `ValidateClimb`: the error, or `None` when the climb is empty or a number 0-9999.
    pub fn validate_climb(value: &str) -> Option<String> {
        if value.is_empty() {
            return None;
        }
        match try_parse_decimal(value) {
            // As `climb < 0 || climb > 9999` of C#: NaN is not refused.
            Some(climb) if climb.is_nan() || (0.0..=9999.0).contains(&climb) => None,
            _ => Some(misc_text::BAD_CLIMB().to_string()),
        }
    }

    /// `ValidateLength`: the error, or `None` when the length is empty, "Automatic" or a number 0-100 km.
    pub fn validate_length(value: &str) -> Option<String> {
        if value.is_empty() || is_automatic(value) {
            return None;
        }
        match try_parse_decimal(value) {
            Some(length) if !(length <= 0.0 || length >= 100.0) => None,
            _ => Some(misc_text::BAD_LENGTH().to_string()),
        }
    }

    /// `CourseName`.
    pub fn course_name(&self) -> &str {
        &self.course_name
    }

    /// Sets `CourseName`; the field is required (`[Required]`), checked when its value changes.
    pub fn set_course_name(&mut self, value: &str) {
        if self.course_name == value {
            return;
        }
        self.course_name = value.to_string();
        self.changes.raise("CourseName");
        self.changes.raise("IsOkEnabled");
        let error = value.trim().is_empty().then(|| ui_text::COURSE_NAME_REQUIRED().to_string());
        self.errors.set("CourseName", error);
    }

    /// `CourseKind`.
    pub fn course_kind(&self) -> CourseKind {
        self.course_kind
    }

    /// Sets `CourseKind` (`OnCourseKindChanged`): a normal course only has the first 3 label kinds.
    pub fn set_course_kind(&mut self, value: CourseKind) {
        if self.course_kind == value {
            return;
        }
        self.course_kind = value;
        for name in [
            "CourseKind",
            "IsScoreCourse",
            "IsNormalCourse",
            "NormalCourseOpacity",
            "ScoreCourseOpacity",
            "IsOkEnabled",
        ] {
            self.changes.raise(name);
        }
        if value == CourseKind::Normal
            && matches!(
                self.control_label_kind,
                ControlLabelKind::SequenceAndScore | ControlLabelKind::CodeAndScore | ControlLabelKind::Score
            )
        {
            self.set_control_label_kind(ControlLabelKind::Sequence);
        }
    }

    /// `ControlLabelKind`.
    pub fn control_label_kind(&self) -> ControlLabelKind {
        self.control_label_kind
    }

    /// Sets `ControlLabelKind`.
    pub fn set_control_label_kind(&mut self, value: ControlLabelKind) {
        if self.control_label_kind != value {
            self.control_label_kind = value;
            self.changes.raise("ControlLabelKind");
        }
    }

    /// `ClimbText`.
    pub fn climb_text(&self) -> &str {
        &self.climb_text
    }

    /// Sets `ClimbText`, validated when its value changes.
    pub fn set_climb_text(&mut self, value: &str) {
        if self.climb_text == value {
            return;
        }
        self.climb_text = value.to_string();
        self.changes.raise("ClimbText");
        if self.errors.set("ClimbText", Self::validate_climb(value)) {
            self.changes.raise("IsOkEnabled");
        }
    }

    /// `LengthText`.
    pub fn length_text(&self) -> &str {
        &self.length_text
    }

    /// Sets `LengthText`, validated when its value changes.
    pub fn set_length_text(&mut self, value: &str) {
        if self.length_text == value {
            return;
        }
        self.length_text = value.to_string();
        self.changes.raise("LengthText");
        if self.errors.set("LengthText", Self::validate_length(value)) {
            self.changes.raise("IsOkEnabled");
        }
    }

    /// `IsScoreCourse`.
    pub fn is_score_course(&self) -> bool {
        self.course_kind == CourseKind::Score
    }

    /// `IsNormalCourse`.
    pub fn is_normal_course(&self) -> bool {
        self.course_kind != CourseKind::Score
    }

    /// `NormalCourseOpacity`.
    pub fn normal_course_opacity(&self) -> f64 {
        if self.is_normal_course() { 1.0 } else { 0.0 }
    }

    /// `ScoreCourseOpacity`.
    pub fn score_course_opacity(&self) -> f64 {
        if self.is_score_course() { 1.0 } else { 0.0 }
    }

    /// `HasErrors`.
    pub fn has_errors(&self) -> bool {
        self.errors.has_errors()
    }

    /// `GetErrors(propertyName)`.
    pub fn get_errors(&self, property: &str) -> Vec<String> {
        self.errors.get_errors(property)
    }

    /// `IsOkEnabled`: a course name and no validation errors.
    pub fn is_ok_enabled(&self) -> bool {
        !self.course_name.is_empty() && !self.errors.has_errors()
    }

    /// The names of the properties raised (`PropertyChanged`) since the last call; clears the log.
    pub fn take_property_changes(&mut self) -> Vec<&'static str> {
        self.changes.take()
    }

    /// `ScoreColumn`: 0 = A, 1 = B, 7 = H, -1 = none (always -1 for a normal course).
    pub fn score_column(&self) -> i32 {
        if self.course_kind != CourseKind::Score {
            return -1;
        }
        match self.score_column_index {
            0 => 0,
            1 => 1,
            2 => 7,
            _ => -1,
        }
    }

    /// Sets `ScoreColumn`.
    pub fn set_score_column(&mut self, value: i32) {
        self.score_column_index = match value {
            0 => 0,
            1 => 1,
            7 => 2,
            _ => 3,
        };
    }

    /// `PrintScale`: 0 if the text is not a number.
    pub fn print_scale(&self) -> f32 {
        try_parse_float(&self.print_scale_text).unwrap_or(0.0)
    }

    /// Sets `PrintScale`.
    pub fn set_print_scale(&mut self, value: f32) {
        self.print_scale_text = float_to_string(value);
    }

    /// `Climb` in meters; negative when it is not specified.
    pub fn climb(&self) -> f32 {
        if self.climb_text.is_empty() {
            return -1.0;
        }
        try_parse_decimal(&self.climb_text).unwrap_or(-1.0)
    }

    /// Sets `Climb`; a negative value clears the text.
    pub fn set_climb(&mut self, value: f32) {
        let text = if value < 0.0 { String::new() } else { float_to_string(value) };
        self.set_climb_text(&text);
    }

    /// `Length` in meters; `None` is automatic.
    pub fn length(&self) -> Option<f32> {
        if self.length_text.is_empty() || is_automatic(&self.length_text) {
            return None;
        }
        try_parse_decimal(&self.length_text).map(|km| km * 1000.0)
    }

    /// Sets `Length`; `None` is automatic.
    pub fn set_length(&mut self, value: Option<f32>) {
        let text = match value {
            Some(meters) => display_number(&float_to_string_pattern(meters / 1000.0, "0.0##")),
            None => ui_text::AUTOMATIC_LENGTH().to_string(),
        };
        self.set_length_text(&text);
    }

    /// `SecondaryTitlePipeDelimited`: the lines joined by `|`, `None` if empty.
    pub fn secondary_title_pipe_delimited(&self) -> Option<String> {
        if self.secondary_title.is_empty() {
            return None;
        }
        Some(self.secondary_title.replace("\r\n", "|").replace('\n', "|"))
    }

    /// Sets `SecondaryTitlePipeDelimited`.
    pub fn set_secondary_title_pipe_delimited(&mut self, value: Option<&str>) {
        self.secondary_title = value.map(|v| v.replace('|', "\r\n")).unwrap_or_default();
    }
}

/// `string.Compare(value, MiscText.AutomaticLength, StringComparison.CurrentCultureIgnoreCase) == 0`.
fn is_automatic(value: &str) -> bool {
    value.to_lowercase() == ui_text::AUTOMATIC_LENGTH().to_lowercase()
}
