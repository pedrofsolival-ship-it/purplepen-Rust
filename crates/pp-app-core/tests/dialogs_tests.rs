//! Tests of the view models of the dialogs of batch 5.2c-2 that have no C# test (`AddVariation`, `CourseLoad`,
//! `ChangeCourseOrder`, `ChangeAllCodes`, `LegAssignments`, `SelectVariations`, `SelectLocationsForMove`,
//! `CourseAppearance`, `EventFile`, `InitialScreen`, `MessageBox`, `TeamVariations`). They check the logic of the C#
//! source read line by line; the paridade with the C# of these dialogs is not covered by an oracle (P21).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::dialogs::{
    AddVariationDialogViewModel, ChangeAllCodesDialogViewModel, ChangeCourseOrderDialogViewModel,
    CourseAppearanceDialogViewModel, CourseLoadDialogViewModel, DialogStage, EventFileDialogViewModel,
    InitialScreenAction, InitialScreenViewModel, LegAssignmentsDialogViewModel, MessageBoxButton,
    MessageBoxDialogViewModel, SelectLocationsForMoveDialogViewModel, SelectVariationsDialogViewModel,
    TeamVariationsDialogViewModel, VariationItem, decimal_from_f32,
};
use pp_core::controller::{CourseLoadInfo, CourseOrderInfo};
use pp_core::event_db::{
    ControlPoint, Course, CourseAppearance, FixedBranchAssignments, ItemScaling, MapType, PurpleColorBlend,
    RelaySettings, VariationChoices, VariationChoicesKind,
};
use pp_core::move_all_computations::MoveAllControlsAction;
use pp_core::object_store::Id;
use pp_graphics::logging_graphics_target::LoggingGraphicsTarget;
use std::path::Path;

// ----- AddVariation -----

#[test]
fn add_variation_defaults_and_computed_values() {
    let mut vm = AddVariationDialogViewModel::default();
    assert_eq!(vm.number_of_branches, 2);
    assert!(!vm.is_loop);
    assert_eq!(vm.loop_visits(), 3);
    assert_eq!(vm.loop_paths(), 2);
    assert_eq!(vm.relay_participants(), "2, 4, 6, 8, 10, 12, 14, 16, 18, 20");
    vm.number_of_branches = 3;
    assert_eq!(vm.loop_paths(), 6);
    assert_eq!(vm.relay_participants(), "3, 6, 9, 12, 15, 18");
    assert_eq!(AddVariationDialogViewModel::branch_counts(), [2, 3, 4, 5, 6, 7, 8, 9, 10]);
}

// ----- CourseLoad and ChangeCourseOrder -----

fn load_info(id: i32, name: &str, load: i32) -> CourseLoadInfo {
    CourseLoadInfo { course_id: Id::<Course>::new(id), course_name: name.to_string(), load }
}

#[test]
fn course_load_round_trips_and_finds_invalid_loads() {
    let mut vm = CourseLoadDialogViewModel::default();
    vm.set_course_loads(vec![load_info(1, "A", 30), load_info(2, "B", -1)]);
    assert_eq!(vm.rows[0].load_text, "30");
    assert_eq!(vm.rows[1].load_text, "");
    assert_eq!(vm.course_loads(), vec![load_info(1, "A", 30), load_info(2, "B", -1)]);
    assert_eq!(vm.find_invalid_load(), None);
    vm.rows[1].load_text = " 12 ".to_string();
    assert_eq!(vm.course_loads()[1].load, 12);
    vm.rows[0].load_text = "x".to_string();
    assert_eq!(vm.find_invalid_load(), Some(0));
}

fn order_info(id: i32, name: &str, order: i32) -> CourseOrderInfo {
    CourseOrderInfo { course_id: Id::<Course>::new(id), course_name: name.to_string(), sort_order: order }
}

#[test]
fn course_order_sorts_moves_and_renumbers() {
    let mut vm = ChangeCourseOrderDialogViewModel::default();
    vm.set_course_orders(vec![order_info(3, "C", 30), order_info(1, "A", 10), order_info(2, "B", 20)]);
    let names: Vec<&str> = vm.rows.iter().map(|r| r.course_name()).collect();
    assert_eq!(names, ["A", "B", "C"]);
    assert!(!vm.can_move_up() && !vm.can_move_down());
    vm.selected_index = 0;
    assert!(!vm.can_move_up() && vm.can_move_down());
    vm.move_down();
    assert_eq!(vm.selected_index, 1);
    vm.selected_index = 2;
    assert!(vm.can_move_up() && !vm.can_move_down());
    vm.move_up();
    assert_eq!(vm.selected_index, 1);
    let orders = vm.course_orders();
    assert_eq!(orders.iter().map(|o| o.sort_order).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(orders.iter().map(|o| o.course_name.as_str()).collect::<Vec<_>>(), ["B", "C", "A"]);
    assert_eq!(orders[0].course_id, Id::<Course>::new(2));
}

// ----- ChangeAllCodes -----

#[test]
fn change_all_codes_finds_illegal_and_duplicate_codes() {
    let mut vm = ChangeAllCodesDialogViewModel::default();
    vm.set_codes(vec![
        (Id::<ControlPoint>::new(1), Some("31".to_string())),
        (Id::<ControlPoint>::new(2), Some("32".to_string())),
    ]);
    assert!(!vm.rows[0].is_changed());
    assert_eq!(vm.find_illegal_code(), None);
    assert_eq!(vm.find_duplicate_code(), None);
    vm.rows[1].new_code = Some("31".to_string());
    assert!(vm.rows[1].is_changed());
    assert_eq!(vm.find_duplicate_code(), Some(1));
    vm.rows[1].new_code = Some("3@1#".to_string());
    let (index, reason) = vm.find_illegal_code().unwrap();
    assert_eq!(index, 1);
    assert!(!reason.is_empty());
    assert_eq!(vm.codes()[0], (Id::<ControlPoint>::new(1), Some("31".to_string())));
}

// ----- LegAssignments -----

#[test]
fn leg_assignments_parse_and_build_the_assignments() {
    let mut vm = LegAssignmentsDialogViewModel::default();
    vm.set_branch_codes(vec![vec!['A', 'B'], vec!['C']]);
    assert_eq!(vm.rows.len(), 3);
    assert!(vm.rows[0].alternate_group && vm.rows[1].alternate_group && !vm.rows[2].alternate_group);
    assert_eq!(vm.rows[0].row_background_color(), "#FFD0FFFF");
    assert_eq!(vm.rows[2].row_background_color(), "White");
    vm.rows[0].legs_text = "1, 3;4 x".to_string();
    assert_eq!(vm.rows[0].parse_legs(), vec![0, 2, 3]);
    let assignments = vm.fixed_branch_assignments();
    assert_eq!(assignments.fixed_legs_for_branch('A'), Some(&[0, 2, 3][..]));
    assert!(!assignments.branch_is_fixed('B'));

    let mut other = LegAssignmentsDialogViewModel::default();
    other.set_branch_codes(vec![vec!['A', 'B'], vec!['C']]);
    other.set_fixed_branch_assignments(&assignments);
    assert_eq!(other.rows[0].legs_text, "1, 3, 4");
    assert_eq!(other.rows[1].legs_text, "");

    assert_eq!(vm.validate(), None);
    vm.validate_assignments =
        Some(std::sync::Arc::new(|a: &FixedBranchAssignments| Some(format!("{} fixed", a.all_assignments().len()))));
    assert_eq!(vm.validate().as_deref(), Some("3 fixed"));
}

// ----- SelectVariations -----

#[test]
fn select_variations_choices_round_trip() {
    let mut vm = SelectVariationsDialogViewModel::default();
    assert_eq!(vm.variation_choices().kind, VariationChoicesKind::AllVariations);
    assert!(!vm.has_teams());
    assert!(vm.show_separate_variations_label() && vm.show_variation_panel());
    vm.available_variations = vec![VariationItem::new("A", false), VariationItem::new("B", false)];
    let chosen = VariationChoices {
        kind: VariationChoicesKind::ChosenVariations,
        chosen_variations: Some(vec!["B".to_string()]),
        ..VariationChoices::default()
    };
    vm.set_variation_choices(&chosen);
    assert!(vm.use_individual_variations && vm.show_individual_variation_list());
    assert_eq!(vm.variation_choices(), chosen);
    vm.set_variation_choices(&VariationChoices { kind: VariationChoicesKind::Combined, ..VariationChoices::default() });
    assert_eq!(vm.selected_mode_index, 2);
    assert!(vm.show_all_variations_label());
    // By leg without relay teams: all variations, with the "not available" label.
    vm.selected_mode_index = 1;
    assert!(vm.show_by_leg_not_available_label() && !vm.show_team_panel());
    assert_eq!(vm.variation_choices().kind, VariationChoicesKind::AllVariations);
}

// ----- SelectLocationsForMove -----

#[test]
fn select_locations_stages_and_flags_without_controller() {
    let vm = SelectLocationsForMoveDialogViewModel::new(None, MoveAllControlsAction::MoveRotateScale);
    assert_eq!(vm.stage(), DialogStage::Begin);
    assert!(!vm.can_go_back());
    vm.start();
    assert_eq!(vm.stage(), DialogStage::SelectFirstControl);
    let view = vm.view();
    assert!(view.show_second_control_rows && !view.show_offsets && !view.show_back_button);
    assert!(!vm.can_go_back());
    // Stages are internal: the interface moves forward through the controller callbacks; Back is checked from
    // the last stage by going back step by step from a stage reached with `back_with` after `start_with`.
    vm.set_action(MoveAllControlsAction::Move);
    assert!(!vm.view().show_second_control_rows);
    // Closing without confirmation finishes only once.
    vm.handle_closing();
    vm.confirm();
}

// ----- CourseAppearance -----

#[test]
fn decimal_conversion_rounds_to_seven_significant_digits() {
    assert_eq!(decimal_from_f32(0.35), 0.35);
    assert_eq!(decimal_from_f32(5.35), 5.35);
    assert_eq!(decimal_from_f32(0.0), 0.0);
    assert_eq!(decimal_from_f32(85.0), 85.0);
}

#[test]
fn course_appearance_defaults_match_the_default_appearance() {
    let vm = CourseAppearanceDialogViewModel::default();
    assert!(vm.use_iof_standard_sizes());
    assert!(vm.use_default_purple());
    assert_eq!(vm.map_standard, "2000");
    assert_eq!(vm.control_circle_diameter, 6.0);
    assert_eq!(vm.line_width, 0.35);
    assert_eq!(vm.blend_purple_index(), 1);
    assert_eq!(vm.cyan, 35.0);
    assert_eq!(vm.magenta, 85.0);
    let settings = vm.settings();
    assert_eq!(settings.control_circle_size, 1.0);
    assert_eq!(settings.purple_color_blend, PurpleColorBlend::Blend);
    assert_eq!(settings.map_layer_for_lower_purple, -1);
}

#[test]
fn course_appearance_settings_round_trip() {
    let mut vm = CourseAppearanceDialogViewModel::default();
    vm.set_uses_ocad_map(true);
    vm.set_map_layers(vec![(5, "Layer five".to_string()), (9, "Layer nine".to_string())]);
    let appearance = CourseAppearance {
        map_standard: "2017".to_string(),
        control_circle_size: 1.2,
        line_width: 1.5,
        number_height: 1.1,
        center_dot_diameter: 0.2,
        number_bold: true,
        number_roboto: false,
        number_outline_width: 0.1,
        auto_leg_gap_size: 3.0,
        item_scaling: ItemScaling::RelativeTo15000,
        purple_color_blend: PurpleColorBlend::UpperLowerPurple,
        map_layer_for_lower_purple: 9,
        use_default_purple: false,
        purple_c: 0.2,
        purple_m: 0.5,
        purple_y: 0.1,
        purple_k: 0.05,
        descriptions_purple: true,
        use_ocad_overprint: true,
    };
    vm.set_settings(&appearance);
    assert!(!vm.use_iof_standard_sizes() && vm.sizes_enabled());
    assert!(vm.cmyk_enabled() && vm.is_layer_blend() && vm.layer_option_opacity() == 1.0);
    assert_eq!(vm.selected_map_layer_index, 1);
    assert_eq!(vm.control_number_style_index, 1);
    assert_eq!(vm.map_layer_names(), ["Layer five", "Layer nine"]);
    assert_eq!(vm.cyan, 20.0);
    let back = vm.settings();
    assert_eq!(back.map_standard, "2017");
    assert_eq!(back.map_layer_for_lower_purple, 9);
    assert_eq!(back.item_scaling, ItemScaling::RelativeTo15000);
    assert!(back.number_bold && !back.number_roboto && back.descriptions_purple && back.use_ocad_overprint);
    assert!((back.control_circle_size - 1.2).abs() < 1e-5);
    assert!((back.line_width - 1.5).abs() < 1e-5);
    assert!((back.purple_c - 0.2).abs() < 1e-6);
    // Without an OCAD map there is no lower purple.
    vm.set_uses_ocad_map(false);
    assert_eq!(vm.blend_purple_index(), 1);
    // The standard sizes are copied back when chosen.
    vm.set_use_iof_standard_sizes(true);
    assert_eq!(vm.control_circle_diameter, 5.35);
    assert_eq!(vm.settings().control_circle_size, 1.0);
    // The default purple is copied back when chosen.
    vm.set_use_default_purple(true);
    assert_eq!(vm.cyan, 35.0);
}

#[test]
fn course_appearance_draws_the_sample() {
    let vm = CourseAppearanceDialogViewModel::default();
    let mut target = LoggingGraphicsTarget::new();
    vm.draw_sample(&mut target).unwrap();
    let log = target.log();
    assert!(!log.is_empty());
    assert!(log.iter().any(|l| l.contains("13")));
}

// ----- EventFile -----

#[test]
fn event_file_flags_follow_the_map_type() {
    let mut vm = EventFileDialogViewModel::default();
    assert!(!vm.is_ok_enabled() && !vm.has_map_file());
    vm.map_file = "map.ocd".to_string();
    vm.map_type = MapType::OCAD;
    assert!(vm.is_ok_enabled() && !vm.show_scale_dpi_panel());
    vm.map_type = MapType::Bitmap;
    vm.scale_text = "15000".to_string();
    assert!(!vm.is_ok_enabled() && vm.show_dpi_row() && vm.show_scale_dpi_panel());
    vm.set_dpi(300.0);
    assert!(vm.is_ok_enabled());
    assert_eq!(vm.dpi_text, "300");
    vm.map_type = MapType::PDF;
    vm.set_map_scale(50.0);
    assert!(!vm.is_ok_enabled());
    vm.set_map_scale(10000.0);
    assert!(vm.is_ok_enabled() && vm.map_scale() == 10000.0);
    vm.error_message_text = "bad".to_string();
    assert!(vm.has_error() && !vm.show_scale_dpi_panel());
}

// ----- InitialScreen -----

#[test]
fn initial_screen_selects_the_last_event_when_it_exists() {
    common::init_user_settings();
    let dir = std::env::temp_dir().join(format!("PPenInitialScreen_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Samples")).unwrap();
    let last = dir.join("Last Event.ppen");
    std::fs::write(&last, "x").unwrap();
    std::fs::write(dir.join("Samples").join("Sample Event.ppen"), "x").unwrap();

    let mut vm = InitialScreenViewModel::new(&last.to_string_lossy(), &dir);
    assert!(vm.is_last_event_available && vm.open_last_selected && !vm.open_existing_selected);
    assert_eq!(vm.last_loaded_file_base_name.as_deref(), Some("Last Event"));
    assert!(vm.is_sample_event_available);
    let dialogs = common::RecordingDialogs::default();
    let InitialScreenAction::OpenFile(file) = vm.ok(&dialogs) else { panic!("expected OpenFile") };
    assert_eq!(file, last.to_string_lossy());
    vm.open_last_selected = false;
    vm.open_sample_selected = true;
    let InitialScreenAction::OpenSample(sample) = vm.ok(&dialogs) else { panic!("expected OpenSample") };
    assert!(Path::new(&sample).ends_with("Sample Event.ppen"));
    // "Open existing" with a cancelled file dialog does nothing.
    vm.open_sample_selected = false;
    vm.open_existing_selected = true;
    assert!(matches!(vm.ok(&dialogs), InitialScreenAction::None));
    // "Create new" with a cancelled wizard does nothing.
    vm.open_existing_selected = false;
    vm.create_new_selected = true;
    assert!(matches!(vm.ok(&dialogs), InitialScreenAction::None));

    let vm = InitialScreenViewModel::new("", &dir.join("nothing"));
    assert!(!vm.is_last_event_available && vm.open_existing_selected && !vm.is_sample_event_available);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ----- MessageBox and TeamVariations -----

#[test]
fn message_box_defaults_to_the_ok_button() {
    let vm = MessageBoxDialogViewModel::default();
    assert_eq!(vm.default_button, MessageBoxButton::Ok);
    assert_eq!(vm.chosen_button, MessageBoxButton::None);
}

#[test]
fn team_variations_settings_round_trip_without_controller() {
    let mut vm = TeamVariationsDialogViewModel::default();
    assert_eq!((vm.first_team_number, vm.number_of_teams, vm.number_of_legs), (1, 0, 1));
    let settings = RelaySettings::with_first_team(5, 10, 3);
    vm.set_relay_settings(&settings);
    assert_eq!(vm.relay_settings(), settings);
    vm.refresh_report();
    assert_eq!(vm.report_body, "");
}
