//! Port of `AddCourseDialogViewModelTests.cs` (54 `[Test]` and 4 `[TestCase]` methods with 15 cases: 69 tests).
//! The names follow the C# methods; each `[TestCase]` case is one test. Setters stand for the property setters
//! of C#, `take_property_changes` for the subscription to `PropertyChanged`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::AddCourseDialogViewModel;
use pp_app_core::ui_text::AUTOMATIC_LENGTH;
use pp_core::event_db::{ControlLabelKind, CourseKind, DescriptionKind};

fn vm() -> AddCourseDialogViewModel {
    AddCourseDialogViewModel::default()
}

// ===== Default values =====

#[test]
fn course_name_defaults_to_empty() {
    assert_eq!(vm().course_name(), "");
}

#[test]
fn course_kind_defaults_to_normal() {
    assert_eq!(vm().course_kind(), CourseKind::Normal);
}

#[test]
fn can_change_course_kind_defaults_to_true() {
    assert!(vm().can_change_course_kind);
}

#[test]
fn print_scale_text_defaults_to_10000() {
    assert_eq!(vm().print_scale_text, "10000");
}

#[test]
fn available_print_scales_populated_by_constructor() {
    let vm = vm();
    assert!(!vm.available_print_scales.is_empty());
    assert!(vm.available_print_scales.iter().any(|s| s == "10000"));
}

#[test]
fn first_control_ordinal_defaults_to_1() {
    assert_eq!(vm().first_control_ordinal, 1);
}

#[test]
fn desc_kind_defaults_to_symbols() {
    assert_eq!(vm().desc_kind, DescriptionKind::Symbols);
}

#[test]
fn control_label_kind_defaults_to_sequence() {
    assert_eq!(vm().control_label_kind(), ControlLabelKind::Sequence);
}

// ===== Computed properties =====

#[test]
fn is_normal_course_true_when_normal() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Normal);
    assert!(vm.is_normal_course());
    assert!(!vm.is_score_course());
}

#[test]
fn is_score_course_true_when_score() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Score);
    assert!(vm.is_score_course());
    assert!(!vm.is_normal_course());
}

#[test]
fn normal_course_opacity_reflects_course_kind() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Normal);
    assert_eq!(vm.normal_course_opacity(), 1.0);
    vm.set_course_kind(CourseKind::Score);
    assert_eq!(vm.normal_course_opacity(), 0.0);
}

#[test]
fn score_course_opacity_reflects_course_kind() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Score);
    assert_eq!(vm.score_course_opacity(), 1.0);
    vm.set_course_kind(CourseKind::Normal);
    assert_eq!(vm.score_course_opacity(), 0.0);
}

#[test]
fn is_ok_enabled_false_when_name_empty() {
    assert!(!vm().is_ok_enabled());
}

#[test]
fn is_ok_enabled_true_when_name_set() {
    let mut vm = vm();
    vm.set_course_name("Test Course");
    assert!(vm.is_ok_enabled());
}

#[test]
fn is_ok_enabled_false_when_validation_errors() {
    let mut vm = vm();
    vm.set_course_name("Test Course");
    vm.set_climb_text("not a number");
    assert!(!vm.is_ok_enabled());
}

// ===== PropertyChanged notifications =====

#[test]
fn course_name_notifies_is_ok_enabled() {
    let mut vm = vm();
    vm.set_course_name("Test");
    assert!(vm.take_property_changes().contains(&"IsOkEnabled"));
}

#[test]
fn course_kind_notifies_computed_properties() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Score);
    let changed = vm.take_property_changes();
    for name in ["IsScoreCourse", "IsNormalCourse", "NormalCourseOpacity", "ScoreCourseOpacity", "IsOkEnabled"] {
        assert!(changed.contains(&name), "{name}");
    }
}

// ===== CourseKind switching: label kind clamping =====

#[test]
fn course_kind_to_normal_clamps_score_only_label_kinds() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Score);
    vm.set_control_label_kind(ControlLabelKind::SequenceAndScore);
    vm.set_course_kind(CourseKind::Normal);
    assert_eq!(vm.control_label_kind(), ControlLabelKind::Sequence);
}

#[test]
fn course_kind_to_normal_preserves_valid_label_kinds() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Score);
    vm.set_control_label_kind(ControlLabelKind::Code);
    vm.set_course_kind(CourseKind::Normal);
    assert_eq!(vm.control_label_kind(), ControlLabelKind::Code);
}

fn clamps_all_score_label_kinds(score_kind: ControlLabelKind) {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Score);
    vm.set_control_label_kind(score_kind);
    vm.set_course_kind(CourseKind::Normal);
    assert_eq!(vm.control_label_kind(), ControlLabelKind::Sequence);
}

#[test]
fn course_kind_to_normal_clamps_all_score_label_kinds_sequence_and_score() {
    clamps_all_score_label_kinds(ControlLabelKind::SequenceAndScore);
}

#[test]
fn course_kind_to_normal_clamps_all_score_label_kinds_code_and_score() {
    clamps_all_score_label_kinds(ControlLabelKind::CodeAndScore);
}

#[test]
fn course_kind_to_normal_clamps_all_score_label_kinds_score() {
    clamps_all_score_label_kinds(ControlLabelKind::Score);
}

// ===== Climb validation =====

#[test]
fn climb_validation_empty_is_valid() {
    let mut vm = vm();
    vm.set_climb_text("");
    assert!(!vm.has_errors());
}

#[test]
fn climb_validation_valid_number_is_accepted() {
    let mut vm = vm();
    vm.set_climb_text("150");
    assert!(!vm.has_errors());
}

#[test]
fn climb_validation_non_numeric_is_invalid() {
    let mut vm = vm();
    vm.set_climb_text("abc");
    assert!(vm.has_errors());
    assert!(!vm.get_errors("ClimbText").is_empty());
}

#[test]
fn climb_validation_negative_is_invalid() {
    let mut vm = vm();
    vm.set_climb_text("-5");
    assert!(vm.has_errors());
}

#[test]
fn climb_validation_above_9999_is_invalid() {
    let mut vm = vm();
    vm.set_climb_text("10000");
    assert!(vm.has_errors());
}

fn climb_boundary_value_is_valid(value: &str) {
    let mut vm = vm();
    vm.set_climb_text(value);
    assert!(!vm.has_errors());
}

#[test]
fn climb_validation_boundary_values_are_valid_0() {
    climb_boundary_value_is_valid("0");
}

#[test]
fn climb_validation_boundary_values_are_valid_9999() {
    climb_boundary_value_is_valid("9999");
}

#[test]
fn climb_validation_boundary_values_are_valid_500_5() {
    climb_boundary_value_is_valid("500.5");
}

// ===== Length validation =====

#[test]
fn length_validation_empty_is_valid() {
    let mut vm = vm();
    vm.set_length_text("");
    assert!(!vm.has_errors());
}

#[test]
fn length_validation_automatic_is_valid() {
    let mut vm = vm();
    vm.set_length_text(AUTOMATIC_LENGTH());
    assert!(!vm.has_errors());
}

#[test]
fn length_validation_valid_number_is_accepted() {
    let mut vm = vm();
    vm.set_length_text("5.2");
    assert!(!vm.has_errors());
}

#[test]
fn length_validation_non_numeric_is_invalid() {
    let mut vm = vm();
    vm.set_length_text("xyz");
    assert!(vm.has_errors());
}

#[test]
fn length_validation_zero_is_invalid() {
    let mut vm = vm();
    vm.set_length_text("0");
    assert!(vm.has_errors());
}

#[test]
fn length_validation_100_or_more_is_invalid() {
    let mut vm = vm();
    vm.set_length_text("100");
    assert!(vm.has_errors());
}

// ===== CourseName validation =====

#[test]
fn course_name_validation_no_error_on_initial_empty() {
    assert!(!vm().has_errors());
}

#[test]
fn course_name_validation_clearing_name_produces_error() {
    let mut vm = vm();
    vm.set_course_name("Test");
    vm.set_course_name("");
    assert!(vm.has_errors());
    assert!(!vm.get_errors("CourseName").is_empty());
}

#[test]
fn course_name_validation_setting_name_clears_error() {
    let mut vm = vm();
    vm.set_course_name("Test");
    vm.set_course_name("");
    assert!(vm.has_errors());
    vm.set_course_name("Valid Name");
    assert!(!vm.has_errors());
}

// ===== Validation clears when errors are fixed =====

#[test]
fn climb_validation_fixing_value_clears_error() {
    let mut vm = vm();
    vm.set_climb_text("bad");
    assert!(vm.has_errors());
    vm.set_climb_text("100");
    assert!(!vm.has_errors());
}

#[test]
fn length_validation_fixing_value_clears_error() {
    let mut vm = vm();
    vm.set_length_text("bad");
    assert!(vm.has_errors());
    vm.set_length_text("5.0");
    assert!(!vm.has_errors());
}

// ===== IsOkEnabled interaction with validation =====

#[test]
fn is_ok_enabled_becomes_false_on_validation_error() {
    let mut vm = vm();
    vm.set_course_name("Test");
    assert!(vm.is_ok_enabled());
    vm.set_climb_text("invalid");
    assert!(!vm.is_ok_enabled());
}

#[test]
fn is_ok_enabled_becomes_true_when_error_fixed() {
    let mut vm = vm();
    vm.set_course_name("Test");
    vm.set_climb_text("invalid");
    assert!(!vm.is_ok_enabled());
    vm.set_climb_text("");
    assert!(vm.is_ok_enabled());
}

// ===== ScoreColumn convenience property =====

fn score_column_get_maps_index_to_model_value(index: i32, expected: i32) {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Score);
    vm.score_column_index = index;
    assert_eq!(vm.score_column(), expected);
}

#[test]
fn score_column_get_maps_index_to_model_value_0_0() {
    score_column_get_maps_index_to_model_value(0, 0);
}

#[test]
fn score_column_get_maps_index_to_model_value_1_1() {
    score_column_get_maps_index_to_model_value(1, 1);
}

#[test]
fn score_column_get_maps_index_to_model_value_2_7() {
    score_column_get_maps_index_to_model_value(2, 7);
}

#[test]
fn score_column_get_maps_index_to_model_value_3_minus1() {
    score_column_get_maps_index_to_model_value(3, -1);
}

#[test]
fn score_column_returns_negative_one_for_normal_course() {
    let mut vm = vm();
    vm.set_course_kind(CourseKind::Normal);
    vm.score_column_index = 0;
    assert_eq!(vm.score_column(), -1);
}

fn score_column_set_maps_model_value_to_index(model_value: i32, expected_index: i32) {
    let mut vm = vm();
    vm.set_score_column(model_value);
    assert_eq!(vm.score_column_index, expected_index);
}

#[test]
fn score_column_set_maps_model_value_to_index_0_0() {
    score_column_set_maps_model_value_to_index(0, 0);
}

#[test]
fn score_column_set_maps_model_value_to_index_1_1() {
    score_column_set_maps_model_value_to_index(1, 1);
}

#[test]
fn score_column_set_maps_model_value_to_index_7_2() {
    score_column_set_maps_model_value_to_index(7, 2);
}

#[test]
fn score_column_set_maps_model_value_to_index_minus1_3() {
    score_column_set_maps_model_value_to_index(-1, 3);
}

#[test]
fn score_column_set_maps_model_value_to_index_5_3() {
    score_column_set_maps_model_value_to_index(5, 3);
}

// ===== PrintScale convenience property =====

#[test]
fn print_scale_get_parses_text() {
    let mut vm = vm();
    vm.print_scale_text = "15000".to_string();
    assert_eq!(vm.print_scale(), 15000.0);
}

#[test]
fn print_scale_get_returns_zero_for_invalid_text() {
    let mut vm = vm();
    vm.print_scale_text = "abc".to_string();
    assert_eq!(vm.print_scale(), 0.0);
}

#[test]
fn print_scale_set_updates_text() {
    let mut vm = vm();
    vm.set_print_scale(7500.0);
    assert_eq!(vm.print_scale_text, "7500");
}

// ===== Climb convenience property =====

#[test]
fn climb_get_returns_negative_one_for_empty() {
    let mut vm = vm();
    vm.set_climb_text("");
    assert_eq!(vm.climb(), -1.0);
}

#[test]
fn climb_get_parses_text() {
    let mut vm = vm();
    vm.set_climb_text("250");
    assert_eq!(vm.climb(), 250.0);
}

#[test]
fn climb_set_clears_text_for_negative() {
    let mut vm = vm();
    vm.set_climb(-1.0);
    assert_eq!(vm.climb_text(), "");
}

#[test]
fn climb_set_updates_text() {
    let mut vm = vm();
    vm.set_climb(300.0);
    assert_eq!(vm.climb_text(), "300");
}

// ===== Length convenience property =====

#[test]
fn length_get_returns_null_for_empty() {
    let mut vm = vm();
    vm.set_length_text("");
    assert_eq!(vm.length(), None);
}

#[test]
fn length_get_returns_null_for_automatic() {
    let mut vm = vm();
    vm.set_length_text(AUTOMATIC_LENGTH());
    assert_eq!(vm.length(), None);
}

#[test]
fn length_get_converts_km_to_meters() {
    let mut vm = vm();
    vm.set_length_text("5.2");
    assert_eq!(vm.length(), Some(5200.0));
}

#[test]
fn length_set_converts_meters_to_km() {
    let mut vm = vm();
    vm.set_length(Some(3500.0));
    assert_eq!(vm.length_text(), "3.5");
}

#[test]
fn length_set_uses_automatic_for_null() {
    let mut vm = vm();
    vm.set_length(None);
    assert_eq!(vm.length_text(), AUTOMATIC_LENGTH());
}

// ===== SecondaryTitlePipeDelimited =====

#[test]
fn secondary_title_pipe_delimited_get_returns_null_for_empty() {
    let mut vm = vm();
    vm.secondary_title = String::new();
    assert_eq!(vm.secondary_title_pipe_delimited(), None);
}

#[test]
fn secondary_title_pipe_delimited_get_converts_newlines_to_pipes() {
    let mut vm = vm();
    vm.secondary_title = "Line 1\r\nLine 2\r\nLine 3".to_string();
    assert_eq!(vm.secondary_title_pipe_delimited().as_deref(), Some("Line 1|Line 2|Line 3"));
}

#[test]
fn secondary_title_pipe_delimited_set_converts_pipes_to_newlines() {
    let mut vm = vm();
    vm.set_secondary_title_pipe_delimited(Some("Line 1|Line 2"));
    assert_eq!(vm.secondary_title, "Line 1\r\nLine 2");
}

#[test]
fn secondary_title_pipe_delimited_set_null_clears_title() {
    let mut vm = vm();
    vm.set_secondary_title_pipe_delimited(None);
    assert_eq!(vm.secondary_title, "");
}
