//! Tests of the view models of the dialogs of batch 5.2c-3 that have no C# test (all but
//! `PrintPreviewDialogViewModel`, whose tests are in `print_preview_dialog_tests.rs`). They check the logic of the C#
//! source read line by line, not the output of a C# oracle: they are not a port of C# tests (P21).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp, missing_docs)]

use pp_app_core::dialogs::{
    AddTextLineDialogViewModel, CreateGpxDialogViewModel, CreateImageFilesDialogViewModel,
    CreateKmlFilesDialogViewModel, CreateOcadFilesDialogViewModel, CreatePdfCoursesDialogViewModel,
    CreateRouteGadgetDialogViewModel, CustomSymbolTextDialogViewModel, EnterSymbolTextDialogViewModel, LanguageItem,
    LinePropertiesDialogViewModel, PageSetupDialogViewModel, PrintCoursesDialogViewModel,
    PrintDescriptionsDialogViewModel, PrintPunchesDialogViewModel, PunchCardLayoutDialogViewModel,
    PunchPatternDialogViewModel, SetPrintAreaDialogViewModel, SwitchLanguageDialogViewModel,
    TerrainSettingsDialogViewModel, TerrainSymbolRow, TextPropertiesDialogViewModel, UpdateAvailableDialogViewModel,
};
use pp_core::bitmap_creation::{BitmapCreationSettings, BitmapKind};
use pp_core::core_rectangle_printing::CorePrintingCountKind;
use pp_core::course_pdf::{CoursePdfSettings, PdfFileCreation};
use pp_core::course_printing::CoursePrintSettings;
use pp_core::description_formatter::TextLineKind;
use pp_core::description_printing::DescriptionPrintSettings;
use pp_core::dialog_settings::RouteGadgetCreationSettings;
use pp_core::event_db::{
    Course, CourseKind, DescriptionKind, EventDB, LineKind, PrintArea, PunchPattern, PunchcardFormat,
};
use pp_core::export_kml::{ExportKmlSettings, KmlFileCreation};
use pp_core::gpx_file::GpxCreationSettings;
use pp_core::map_display::ColorModel;
use pp_core::object_store::Id;
use pp_core::ocad_creation::OcadCreationSettings;
use pp_core::printing_abstractions::{
    PrintingMarginSize, PrintingPaperSize, PrintingPaperSizeWithMargins, printing_standards,
};
use pp_core::special_color::SpecialColor;
use pp_core::symbol_db::{SymbolDB, SymbolLanguage};
use pp_core::symbol_text::SymbolText;
use pp_core::undo::UndoMgr;
use pp_dotnet::dictionary::Dictionary;
use pp_graphics::logging_graphics_target::LoggingGraphicsTarget;
use pp_map::ocad::io::{MapFileFormat, MapFileFormatKind, OpenMapperSubKind};
use pp_terrain::inventory::SymbolInventoryRow;
use pp_terrain::roles::{SymbolGeometry, SymbolRole};
use std::sync::Arc;

/// An event with two courses.
fn event_with_two_courses() -> (EventDB, Vec<Id<Course>>) {
    let mut db = EventDB::new(UndoMgr::new(10));
    db.undo_mgr_mut().begin_command(61, "Command1").unwrap();
    let a = db.add_course(&Course::new(CourseKind::Normal, "A", 15000.0, 1)).unwrap();
    let b = db.add_course(&Course::new(CourseKind::Normal, "B", 15000.0, 2)).unwrap();
    db.undo_mgr_mut().end_command(61).unwrap();
    (db, vec![a, b])
}

// ----- PageSetup, PunchCardLayout -----

#[test]
fn page_setup_round_trips_standard_and_custom_sizes() {
    let mut vm = PageSetupDialogViewModel::default();
    let a4 = printing_standards::standard_paper_sizes()[2].clone();
    let landscape = PrintingPaperSize::with_orientation(true, &a4);
    vm.set_paper_size_with_margins(&PrintingPaperSizeWithMargins::new(
        landscape,
        PrintingMarginSize::new(10.0, 20.0, 30.0, 40.0),
    ));
    assert!(vm.landscape);
    assert_eq!((vm.paper_width, vm.paper_height), (827, 1169));
    assert_eq!(
        (vm.paper_margin_left, vm.paper_margin_top, vm.paper_margin_right, vm.paper_margin_bottom),
        (10, 20, 30, 40)
    );
    let back = vm.paper_size_with_margins();
    assert_eq!(back.paper_size.name(), "A4");
    assert!(back.paper_size.landscape());
    assert_eq!(back.margin_size.top_in_hundredths().round() as i32, 20);

    vm.paper_width = 800;
    vm.paper_height = 900;
    vm.landscape = false;
    let custom = vm.paper_size_with_margins();
    assert_eq!(custom.paper_size.name(), "Custom");
    assert!(!custom.paper_size.landscape());
}

#[test]
fn punch_card_layout_keeps_the_order_options() {
    let mut vm = PunchCardLayoutDialogViewModel::default();
    assert_eq!((vm.boxes_down, vm.boxes_across), (3, 8));
    vm.is_order_rltb = true;
    let format = vm.punchcard_format();
    assert!(!format.left_to_right && format.top_to_bottom);
    assert_eq!((format.boxes_down, format.boxes_across), (3, 8));
    let mut other = PunchCardLayoutDialogViewModel::default();
    other.set_punchcard_format(&PunchcardFormat {
        left_to_right: true,
        top_to_bottom: false,
        boxes_across: 5,
        boxes_down: 4,
    });
    assert!(other.is_order_lrbt && !other.is_order_lrtb && !other.is_order_rltb && !other.is_order_rlbt);
    assert_eq!((other.boxes_down, other.boxes_across), (4, 5));
}

// ----- AddTextLine, UpdateAvailable, SwitchLanguage -----

#[test]
fn add_text_line_converts_lines_and_kinds() {
    let mut vm = AddTextLineDialogViewModel::default();
    assert!(vm.enable_this_course && vm.is_courses_enabled());
    assert_eq!(vm.text_line(), None);
    vm.set_text_line(Some("one|two"));
    assert_eq!(vm.text, "one\ntwo");
    assert_eq!(vm.text_line().as_deref(), Some("one|two"));
    vm.text = "a\r\nb\nc".to_string();
    assert_eq!(vm.text_line().as_deref(), Some("a|b|c"));
    for kind in [
        TextLineKind::BeforeCourseControl,
        TextLineKind::BeforeControl,
        TextLineKind::AfterCourseControl,
        TextLineKind::AfterControl,
    ] {
        vm.set_text_line_kind(kind);
        assert_eq!(vm.text_line_kind(), kind);
    }
    vm.set_text_line_kind(TextLineKind::AfterControl);
    assert_eq!((vm.position_index, vm.courses_index), (1, 1));
    vm.set_text_line(None);
    assert_eq!(vm.text, "");
}

#[test]
fn update_available_states_and_download_event() {
    let mut vm = UpdateAvailableDialogViewModel::default();
    assert!(vm.is_message_only() && !vm.can_download() && vm.is_indeterminate());
    vm.download();
    assert!(!vm.take_download_requested());
    vm.has_downloadable_file = true;
    assert!(vm.is_asking_to_download() && vm.can_download());
    vm.download();
    assert!(vm.take_download_requested());
    assert!(!vm.take_download_requested());
    vm.is_downloading = true;
    assert!(!vm.is_asking_to_download() && !vm.can_download());
    vm.progress_amount = Some(1.5);
    assert_eq!(vm.progress_value(), 1.0);
    vm.progress_amount = Some(-0.5);
    assert_eq!(vm.progress_value(), 0.0);
    assert!(!vm.is_indeterminate());
}

#[test]
fn switch_language_selects_by_code_then_by_prefix() {
    let languages = vec![
        LanguageItem::new("de", "Deutsch"),
        LanguageItem::new("en", "English"),
        LanguageItem::new("pt-PT", "Português"),
    ];
    assert_eq!(SwitchLanguageDialogViewModel::new("EN", languages.clone()).selected_language.as_deref(), Some("en"));
    assert_eq!(
        SwitchLanguageDialogViewModel::new("pt-BR", languages.clone()).selected_language.as_deref(),
        Some("pt-PT")
    );
    assert_eq!(SwitchLanguageDialogViewModel::new("fr", languages).selected_language, None);
    let default = SwitchLanguageDialogViewModel::default();
    assert_eq!(default.available_languages, vec![LanguageItem::new("en", "English")]);
    assert_eq!(default.selected_language.as_deref(), Some("en"));
}

// ----- The print dialogs -----

#[test]
fn print_courses_settings_round_trip() {
    let (db, ids) = event_with_two_courses();
    let mut vm = PrintCoursesDialogViewModel::default();
    assert!(!vm.is_preview_visible() && !vm.is_printer_visible() && vm.printer_name_display().is_empty());
    assert!(vm.begin_preview(Arc::new(pp_skia::SkiaBitmapGraphicsLoader)).is_none());
    let settings = CoursePrintSettings {
        all_courses: true,
        count: 0,
        crop_large_print_area: false,
        print_map_exchanges_on_one_map: true,
        printing_color_model: ColorModel::CMYK,
        ..CoursePrintSettings::default()
    };
    vm.set_settings(&db, &settings);
    assert_eq!(vm.courses.selected.len(), 2);
    assert_eq!((vm.copies, vm.multi_page_index, vm.color_model_index), (1, 1, 1));
    let back = vm.settings(&db);
    assert!(back.all_courses && back.print_map_exchanges_on_one_map && !back.crop_large_print_area);
    assert_eq!(back.course_ids, ids);
    assert_eq!((back.count, back.printing_color_model), (1, ColorModel::CMYK));
}

#[test]
fn print_descriptions_settings_and_paper_texts() {
    let (db, _) = event_with_two_courses();
    let mut vm = PrintDescriptionsDialogViewModel::default();
    assert_eq!(vm.help_topic(), "FilePrintDescriptions.htm");
    vm.is_pdf_creation = true;
    assert_eq!(vm.help_topic(), "FileCreatePdfDescriptions.htm");
    assert_eq!(
        (vm.paper_size_display(), vm.orientation_display(), vm.margins_display()),
        (String::new(), String::new(), String::new())
    );
    let a4 = printing_standards::standard_paper_sizes()[2].clone();
    vm.paper_size_with_margins = Some(PrintingPaperSizeWithMargins::new(a4, PrintingMarginSize::uniform(25.0)));
    assert_eq!(vm.paper_size_display(), "A4 (8.27\" x 11.69\")");
    assert_eq!(vm.orientation_display(), "Portrait");
    assert_eq!(vm.margins_display(), "All: 0.25\"");
    vm.culture = "pt-PT".to_string();
    assert_eq!(vm.paper_size_display(), "A4 (210mm x 297mm)");
    vm.paper_size_with_margins = Some(PrintingPaperSizeWithMargins::new(
        printing_standards::standard_paper_sizes()[2].clone(),
        PrintingMarginSize::new(10.0, 20.0, 30.0, 40.0),
    ));
    assert_eq!(vm.margins_display(), "Left: 3mm, Right: 8mm, Top: 5mm, Bottom: 10mm");

    let settings = DescriptionPrintSettings {
        all_courses: true,
        count_kind: CorePrintingCountKind::DescriptionCount,
        count: 3,
        box_size: 6.3,
        use_course_default: false,
        desc_kind: DescriptionKind::SymbolsAndText,
        ..DescriptionPrintSettings::default()
    };
    vm.set_settings(&db, &settings);
    assert!(vm.is_description_count_enabled());
    assert_eq!((vm.copies_index, vm.description_kind_index), (2, 3));
    assert_eq!(vm.box_size, 6.3);
    let back = vm.settings(&db);
    assert_eq!((back.count_kind, back.count, back.box_size), (CorePrintingCountKind::DescriptionCount, 3, 6.3));
    assert!(!back.use_course_default);
    assert_eq!(back.desc_kind, DescriptionKind::SymbolsAndText);
    vm.description_kind_index = 0;
    assert!(vm.settings(&db).use_course_default);
}

#[test]
fn print_dialogs_page_setup_and_layout_in_two_halves() {
    let mut vm = PrintPunchesDialogViewModel::default();
    assert_eq!(vm.help_topic(), "FilePrintPunchCards.htm");
    assert!(vm.begin_change_margins().is_none());
    vm.paper_size_with_margins = Some(PrintingPaperSizeWithMargins::new(
        printing_standards::standard_paper_sizes()[5].clone(),
        PrintingMarginSize::uniform(50.0),
    ));
    let mut page_setup = vm.begin_change_margins().unwrap();
    assert_eq!((page_setup.paper_width, page_setup.paper_margin_left), (850, 50));
    page_setup.paper_margin_left = 75;
    page_setup.landscape = true;
    vm.end_change_margins(&page_setup);
    let paper = vm.paper_size_with_margins.clone().unwrap();
    assert!(paper.paper_size.landscape());
    assert_eq!(paper.margin_size.left_in_hundredths().round() as i32, 75);

    let mut layout = vm.begin_show_punch_card_layout();
    assert_eq!((layout.boxes_down, layout.boxes_across), (3, 8));
    vm.punchcard_format =
        Some(PunchcardFormat { left_to_right: false, top_to_bottom: true, boxes_across: 6, boxes_down: 2 });
    layout = vm.begin_show_punch_card_layout();
    assert!(layout.is_order_rltb);
    layout.boxes_across = 9;
    vm.end_show_punch_card_layout(&layout);
    assert_eq!(vm.punchcard_format.as_ref().unwrap().boxes_across, 9);

    let (db, _) = event_with_two_courses();
    assert_eq!((vm.count, vm.box_size), (1.0, 18.0));
    let settings = pp_core::punch_printing::CorePunchPrintSettings {
        all_courses: true,
        count: 2,
        box_size: 20.5,
        ..Default::default()
    };
    vm.set_settings(&db, &settings);
    let back = vm.settings(&db);
    assert_eq!((back.count, back.box_size, back.all_courses), (2, 20.5, true));
}

// ----- The create dialogs -----

#[test]
fn create_pdf_keeps_the_color_index_asymmetry_of_the_csharp() {
    let (db, _) = event_with_two_courses();
    let mut vm = CreatePdfCoursesDialogViewModel::default();
    assert!(vm.enable_change_cropping && vm.render_control_descriptions && vm.show_progress_dialog);
    let settings = CoursePdfSettings {
        all_courses: true,
        color_model: ColorModel::CMYK,
        file_creation: PdfFileCreation::FilePerCoursePart,
        dont_print_base_map: true,
        map_directory: false,
        file_directory: false,
        output_directory: "out".to_string(),
        file_prefix: Some("p".to_string()),
        ..CoursePdfSettings::default()
    };
    vm.set_settings(&db, &settings);
    assert_eq!((vm.color_model_index, vm.file_format_index, vm.print_base_map_index), (0, 2, 1));
    assert!(vm.output.use_other_directory && vm.is_other_directory_visible());
    let back = vm.settings(&db);
    // The setter maps CMYK to index 0 and the getter reads index 0 as RGB (as the C# does).
    assert_eq!(back.color_model, ColorModel::RGB);
    assert_eq!(back.file_creation, PdfFileCreation::FilePerCoursePart);
    assert_eq!((back.output_directory.as_str(), back.file_prefix.as_deref()), ("out", Some("p")));
    assert!(back.all_courses && back.dont_print_base_map);
}

#[test]
fn create_ocad_files_restricts_the_formats() {
    let (db, _) = event_with_two_courses();
    let mut vm = CreateOcadFilesDialogViewModel::default();
    assert_eq!(vm.available_file_formats().len(), 14);
    assert_eq!(vm.available_file_formats()[0].display_name, "OCAD 6");
    assert_eq!(vm.available_file_formats()[8].display_name, "OOM 0.7 (.omap)");
    vm.restrict_to_format = MapFileFormatKind::Ocad;
    assert_eq!(vm.available_file_formats().len(), 8);

    let mut settings = OcadCreationSettings {
        all_courses: true,
        file_format: MapFileFormat::with_sub_kind(MapFileFormatKind::OpenMapper, OpenMapperSubKind::XMap, 9),
        map_directory: true,
        cyan: 0.5,
        color_ocad_id: 7,
        purple_overprint: true,
        ..OcadCreationSettings::default()
    };
    vm.set_settings(&db, &settings);
    assert_eq!(vm.selected_file_format.as_ref().unwrap().display_name, "OCAD 6"); // not available: the first one
    vm.restrict_to_format = MapFileFormatKind::None;
    settings.file_format = MapFileFormat::new(MapFileFormatKind::Ocad, 2018);
    vm.set_settings(&db, &settings);
    assert_eq!(vm.selected_file_format.as_ref().unwrap().display_name, "OCAD 2018");
    let back = vm.settings(&db);
    assert_eq!(back.file_format, settings.file_format);
    assert!(back.map_directory && !back.file_directory && back.purple_overprint && back.all_courses);
    assert_eq!((back.cyan, back.color_ocad_id), (0.5, 7));
    assert_eq!(back.file_prefix.as_deref(), Some(""));
}

#[test]
fn create_image_files_parses_the_dpi_strictly() {
    let (db, _) = event_with_two_courses();
    let mut vm = CreateImageFilesDialogViewModel::default();
    assert!(vm.world_file_enabled);
    assert_eq!(vm.dpi_text, "200");
    assert_eq!(CreateImageFilesDialogViewModel::available_file_formats().len(), 3);
    assert_eq!(vm.selected_file_format.as_ref().unwrap().kind, BitmapKind::Png);
    vm.dpi_text = "300".to_string();
    vm.color_model_index = 1;
    vm.world_file_index = 1;
    let settings = vm.settings(&db);
    assert_eq!((settings.dpi, settings.color_model, settings.world_file), (300.0, ColorModel::CMYK, true));
    vm.dpi_text = "1,000".to_string();
    assert_eq!(vm.settings(&db).dpi, 200.0);
    vm.dpi_text = "abc".to_string();
    assert_eq!(vm.settings(&db).dpi, 200.0);
    vm.set_settings(
        &db,
        &BitmapCreationSettings {
            dpi: 150.0,
            exported_bitmap_kind: BitmapKind::Gif,
            dont_print_base_map: true,
            ..Default::default()
        },
    );
    assert_eq!(vm.dpi_text, "150");
    assert_eq!(vm.selected_file_format.as_ref().unwrap().kind, BitmapKind::Gif);
    assert_eq!(vm.print_base_map_index, 1);
}

#[test]
fn create_kml_gpx_and_route_gadget_round_trip_settings() {
    let (db, ids) = event_with_two_courses();
    let mut kml = CreateKmlFilesDialogViewModel::default();
    assert_eq!(kml.file_creation, KmlFileCreation::FilePerCourse);
    kml.set_settings(
        &db,
        &ExportKmlSettings {
            course_ids: vec![ids[0]],
            file_creation: KmlFileCreation::SingleFile,
            file_directory: true,
            output_directory: "d".to_string(),
            file_prefix: Some("k".to_string()),
            ..ExportKmlSettings::default()
        },
    );
    assert!(kml.output.use_file_directory && !kml.output.use_other_directory);
    let back = kml.settings(&db);
    assert_eq!(
        (back.course_ids, back.all_courses, back.file_creation),
        (vec![ids[0]], false, KmlFileCreation::SingleFile)
    );
    assert_eq!(back.file_prefix.as_deref(), Some("k"));

    let mut gpx = CreateGpxDialogViewModel::default();
    gpx.set_settings(&GpxCreationSettings::default()); // no courses: all controls are added
    assert_eq!(gpx.selected_courses, vec![Id::<Course>::none()]);
    gpx.set_settings(&GpxCreationSettings {
        course_ids: ids.clone(),
        all_courses: true,
        code_prefix: Some("X".to_string()),
    });
    assert_eq!(
        gpx.settings(),
        GpxCreationSettings { course_ids: ids, all_courses: true, code_prefix: Some("X".to_string()) }
    );

    let mut gadget = CreateRouteGadgetDialogViewModel::default();
    assert_eq!(gadget.xml_version, 3);
    gadget.set_settings(&RouteGadgetCreationSettings {
        map_directory: false,
        file_directory: false,
        output_directory: "o".to_string(),
        file_base_name: "base".to_string(),
        xml_version: 2,
    });
    assert!(gadget.is_other_directory_visible());
    assert_eq!((gadget.settings().xml_version, gadget.settings().file_base_name), (2, "base".to_string()));
}

// ----- Text and line properties -----

#[test]
fn text_and_line_properties_defaults_and_colors() {
    let text = TextPropertiesDialogViewModel::default();
    assert_eq!((text.font_name.as_str(), text.font_size, text.help_topic.as_str()), ("Arial", 5.0, "EditAddText.htm"));
    assert!(text.allow_special_text_insert && !text.is_ok_enabled() && text.is_font_size_enabled());
    assert_eq!(text.current_cmyk_color(), pp_graphics::cmyk_color::CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0));
    let mut purple =
        TextPropertiesDialogViewModel { user_text: "x".to_string(), font_size_automatic: true, ..Default::default() };
    purple.color = Some(SpecialColor::UPPER_PURPLE);
    assert!(purple.is_ok_enabled() && !purple.is_font_size_enabled());
    assert_eq!(purple.current_cmyk_color(), purple.purple_color);
    assert_eq!(purple.expand_text("a"), "a");

    let mut line = LinePropertiesDialogViewModel::default();
    assert_eq!((line.line_width, line.gap_size, line.dash_size, line.corner_radius), (0.01, 0.01, 0.1, 0.0));
    assert!(line.radius_row_visible() && line.line_kind_row_visible());
    assert!(!line.gap_size_visible() && !line.dash_size_visible() && line.gap_size_increment() == 0.1);
    line.set_line_kind(LineKind::Double);
    assert_eq!(line.selected_line_kind_index, 1);
    assert!(line.gap_size_visible() && !line.dash_size_visible() && line.gap_size_increment() == 0.01);
    line.set_line_kind(LineKind::Dashed);
    assert!(line.gap_size_visible() && line.dash_size_visible());
    assert_eq!(line.line_kind(), LineKind::Dashed);
}

#[test]
fn line_properties_draws_the_samples() {
    let mut vm = LinePropertiesDialogViewModel { show_radius: false, ..Default::default() };
    for kind in [LineKind::Single, LineKind::Double, LineKind::Dashed] {
        vm.set_line_kind(kind);
        let mut target = LoggingGraphicsTarget::new();
        vm.draw_sample(&mut target).unwrap();
        assert!(!target.log().is_empty());
    }
    vm.show_radius = true;
    vm.corner_radius = 2.0;
    let mut with_corner = LoggingGraphicsTarget::new();
    vm.draw_sample(&mut with_corner).unwrap();
    vm.corner_radius = 0.0;
    let mut without_corner = LoggingGraphicsTarget::new();
    vm.draw_sample(&mut without_corner).unwrap();
    assert_ne!(with_corner.log(), without_corner.log());
}

// ----- Terrain settings -----

#[test]
fn terrain_settings_values_roles_and_analysis_halves() {
    let mut vm = TerrainSettingsDialogViewModel::default();
    assert_eq!((vm.contour_interval_meters(), vm.index_every_value()), (0.0, 5));
    vm.contour_interval = Some(-3.0);
    vm.index_every = Some(0.5);
    assert_eq!((vm.contour_interval_meters(), vm.index_every_value()), (0.0, 1));
    vm.contour_interval = Some(2.5);
    vm.index_every = None;
    assert_eq!((vm.contour_interval_meters(), vm.index_every_value()), (2.5, 5));

    let mut contour = SymbolInventoryRow::new("101.0", "Contour", SymbolGeometry::Line, false);
    contour.object_count = 4;
    let tree = SymbolInventoryRow::new("418.0", "Tree", SymbolGeometry::Point, false);
    vm.symbols =
        vec![TerrainSymbolRow::new(&contour, SymbolRole::Contour), TerrainSymbolRow::new(&tree, SymbolRole::None)];
    assert_eq!(vm.symbols[0].geometry_glyph(), "─");
    assert_eq!(vm.symbols[1].geometry_glyph(), "●");
    assert_eq!(vm.symbols[0].role(), SymbolRole::Contour);
    assert_eq!(vm.roles_text(), "101.0=Contour");

    assert!(!vm.can_run_analysis() && vm.begin_run_analysis().is_none());
    vm.analysis_available = true;
    let (roles, index) = vm.begin_run_analysis().unwrap();
    assert_eq!((roles.as_str(), index), ("101.0=Contour", 5));
    assert!(vm.is_analyzing && !vm.can_run_analysis() && vm.begin_run_analysis().is_none());
    vm.end_run_analysis(None);
    assert!(!vm.is_analyzing && vm.analysis_failed && !vm.has_analysis);
}

// ----- Punch patterns -----

#[test]
fn punch_pattern_saves_the_pattern_of_each_code() {
    let mut patterns: Dictionary<String, Option<PunchPattern>> = Dictionary::new();
    patterns.insert("10".to_string(), None);
    patterns.insert("2".to_string(), None);
    patterns.insert(
        "A".to_string(),
        Some({
            let mut p = PunchPattern::new(7);
            p.set(0, 0, true);
            p
        }),
    );
    let mut vm = PunchPatternDialogViewModel::default();
    vm.set_all_punch_patterns(patterns);
    let codes: Vec<&str> = vm.code_items().iter().map(|i| i.code.as_str()).collect();
    assert_eq!(codes, ["2", "10", "A"]);
    assert_eq!(vm.selected_code_item(), Some(0));
    assert!(vm.dots().unwrap().is_empty() && !vm.code_items()[0].has_pattern);
    assert!(vm.code_items()[2].has_pattern);

    vm.set_dot(1, 1, true);
    assert!(vm.code_items()[0].has_pattern);
    vm.set_selected_code_item(Some(2));
    assert!(vm.dots().unwrap().get(0, 0));
    vm.set_selected_code_item(Some(0));
    assert!(vm.dots().unwrap().get(1, 1));
    vm.set_dot(1, 1, false);
    assert!(!vm.code_items()[0].has_pattern);
    let all = vm.all_punch_patterns();
    assert!(all.get(&"2".to_string()).unwrap().is_none());
    assert!(all.get(&"A".to_string()).unwrap().as_ref().unwrap().get(0, 0));
    assert_eq!(all.len(), 3);

    vm.punchcard_format =
        Some(PunchcardFormat { left_to_right: true, top_to_bottom: false, boxes_across: 7, boxes_down: 2 });
    let mut layout = vm.begin_show_format();
    assert!(layout.is_order_lrbt);
    layout.boxes_down = 5;
    vm.end_show_format(&layout);
    assert_eq!(vm.punchcard_format.as_ref().unwrap().boxes_down, 5);
}

// ----- The symbol texts -----

fn test_language() -> SymbolLanguage {
    SymbolLanguage::new("Test", "xx", true, false, true, Some(&["m", "f"]), true, Some(&["c1", "c2", "c3"]))
}

#[test]
fn enter_symbol_text_builds_and_reads_the_grid() {
    let db = Arc::new(SymbolDB::from_embedded("2004").unwrap());
    let mut vm = EnterSymbolTextDialogViewModel::default();
    vm.set_symbol_db(Some(db));
    vm.set_language(Some(test_language()));
    assert_eq!(vm.gender_choices, ["m", "f"]);
    assert_eq!(vm.case_choices.len(), 4);
    assert!(vm.case_choices[0].is_unchanged && vm.case_choices[1].value == "c1");
    vm.show_gender_list = true;
    vm.show_case_list = true;
    vm.set_symbol_texts(vec![SymbolText {
        lang: "xx".to_string(),
        gender: "f".to_string(),
        case_of_modified: "c2".to_string(),
        ..Default::default()
    }]);
    assert_eq!(vm.selected_gender.as_deref(), Some("f"));
    assert_eq!(vm.selected_case_choice.as_ref().unwrap().value, "c2");
    assert_eq!(vm.rows.len(), 1);

    vm.set_show_plural_forms(true);
    vm.set_show_gender_forms(true);
    vm.set_show_case_forms(true);
    assert_eq!(vm.rows.len(), 2 * 2 * 3);
    assert!(vm.number_column_visible() && vm.gender_column_visible() && vm.case_column_visible());
    let first: Vec<_> = vm.rows[..4].iter().map(|r| (r.plural, r.gender.as_str(), r.noun_case.as_str())).collect();
    assert_eq!(first, [(false, "m", "c1"), (false, "m", "c2"), (false, "m", "c3"), (false, "f", "c1")]);
    assert!(vm.rows[6].plural && vm.rows[6].gender == "m");

    vm.translate_fill_in = true;
    vm.rows[0].text = "a*".to_string();
    assert_eq!(vm.find_row_missing_star().map(|r| r.text.clone()), Some(String::new()));
    let texts = vm.symbol_texts();
    assert_eq!(texts.len(), 12);
    assert_eq!(texts[0].text, "a{0}");
    assert!(texts.iter().all(|t| t.lang == "xx" && t.case_of_modified == "c2"));
    assert_eq!((texts[0].gender.as_str(), texts[0].case.as_str(), texts[0].plural), ("m", "c1", false));
    assert!(texts[6].plural);
}

#[test]
fn custom_symbol_text_lists_symbols_and_resets_to_the_standard() {
    let db = Arc::new(SymbolDB::from_embedded("2004").unwrap());
    let mut vm = CustomSymbolTextDialogViewModel::default();
    assert_eq!(vm.lang_id(), "en");
    assert!(vm.show_customize_controls() && !vm.show_symbol_name_editor() && !vm.can_change_text());
    vm.set_symbol_db(Some(db.clone()));
    assert!(!vm.languages().is_empty());
    let names: Vec<String> = vm.languages().iter().map(|l| l.name.to_lowercase()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    assert_eq!(vm.symbols()[0].id, "6.1");
    assert_eq!(vm.symbols()[1].id, "6.2");
    assert!(vm.symbols()[2..].iter().all(|s| matches!(db.symbol(&s.id).unwrap().kind(), 'D' | 'E' | 'H')));
    assert_eq!(vm.selected_symbol(), Some(0));
    assert!(vm.can_change_text());

    vm.set_lang_id("en");
    assert_eq!(vm.lang_id(), "en");
    let mut custom: Dictionary<String, Vec<SymbolText>> = Dictionary::new();
    custom.insert(
        "6.1".to_string(),
        vec![SymbolText { lang: "en".to_string(), text: "mine {0}".to_string(), ..Default::default() }],
    );
    let mut keys: Dictionary<String, bool> = Dictionary::new();
    keys.insert("6.1".to_string(), true);
    vm.set_custom_symbol_texts(custom);
    vm.set_custom_symbol_key(keys);
    assert!(vm.is_text_customized("6.1") && vm.symbols()[0].is_customized && !vm.symbols()[1].is_customized);
    assert!(vm.is_text_customized_for_selected && vm.reset_enabled && vm.show_key_enabled && vm.show_key_checked);
    assert_eq!(vm.current_text, "mine *");

    vm.reset_to_standard();
    assert!(!vm.is_text_customized("6.1") && vm.custom_symbol_texts().is_empty() && vm.custom_symbol_key().is_empty());
    assert!(!vm.reset_enabled && !vm.show_key_enabled && !vm.symbols()[0].is_customized);

    let mut tool = CustomSymbolTextDialogViewModel::default();
    tool.use_as_localize_tool = true;
    tool.set_symbol_db(Some(db.clone()));
    assert!(tool.show_symbol_name_editor() && tool.symbols().len() > vm.symbols().len());
    assert_eq!(tool.symbols().len(), db.all_symbols().len());
    tool.symbol_name_text = "Nome".to_string();
    tool.commit_current_edits();
    assert_eq!(tool.symbol_names().len(), 1);
    assert_eq!(tool.symbol_name_list()[0].1[0].text, "Nome");
}

// ----- Set print area (without a controller) -----

#[test]
fn set_print_area_keeps_the_fields_and_closes_once() {
    let mut vm = SetPrintAreaDialogViewModel::default();
    vm.set_print_area(&PrintArea {
        auto_print_area: true,
        restrict_to_page_size: true,
        page_width: 827,
        page_height: 1169,
        page_margins: 50,
        page_landscape: true,
        ..PrintArea::default()
    });
    assert!(vm.automatic() && vm.fix_size_to_paper() && vm.landscape());
    assert_eq!((vm.paper_width(), vm.paper_height(), vm.paper_margin()), (827, 1169, 50));
    vm.set_paper_margin(10);
    vm.set_automatic(false);
    let area = vm.print_area();
    assert!(!area.auto_print_area && area.restrict_to_page_size);
    assert_eq!((area.page_margins, area.page_width), (10, 827));
    // A page size of zero keeps the previous paper (the C# test `value.pageWidth > 0 && value.pageHeight > 0`).
    vm.set_print_area(&PrintArea { page_width: 0, page_height: 0, page_margins: 99, ..PrintArea::default() });
    assert_eq!((vm.paper_width(), vm.paper_margin()), (827, 10));

    let closed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&closed);
    let dispose = vm.make_dispose(move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    assert!(!vm.is_finished());
    dispose();
    assert!(vm.is_finished());
    assert_eq!(closed.load(std::sync::atomic::Ordering::SeqCst), 1);
    // The window closing after the end of the mode does nothing.
    vm.handle_closing();
    assert!(vm.is_finished());

    let mut closing = SetPrintAreaDialogViewModel::default();
    let counter = Arc::clone(&closed);
    let dispose = closing.make_dispose(move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    closing.handle_closing(); // the user closes the window: the mode is cancelled, the window is not closed again
    dispose();
    assert!(closing.is_finished());
    assert_eq!(closed.load(std::sync::atomic::Ordering::SeqCst), 1);
}
