//! Data core of Purple Pen, ported from `PurplePen-LEVE/src/PurplePenCore` (C#), phase 2 of the migration.
//!
//! It loads, queries, changes (with undo and redo) and saves an event in the .ppen format, and computes
//! course views and text reports. Drawing, printing and the user interface are later phases.
//!
//! The acceptance criteria are the C# data tests of `PurplePen_Tests`, ported one to one (`tests/`), which
//! pass on the current C# code (see `rust/reference/CoreTests/RESULTADOS.md`), and the byte-identical
//! re-save of the reference events in `rust/reference/out/ppen`.
//!
//! Batch 1, part 1 (this state): the foundation.
//!
//! - [`undo`]: `UndoMgr` and `UndoableAction` (MapModel).
//! - [`object_store`]: `Id`, `ObjectStore` and `StorableObject`.
//! - [`xml_input`] and [`xml_output`]: the XML reader on `quick-xml` and the `XmlTextWriter` reproduction.
//! - [`special_color`], [`appearance`], [`util`]: colors of specials, appearance constants and data utilities.
//! - [`geometry`], [`matrix`], [`bezier`], [`sym_path`], [`color`], [`graphics_target`]: the stand-ins and re-exports for the
//!   `System.Drawing` and MapModel types (points, rectangles, matrices, paths, CMYK colors).
//! - [`errors`]: the .NET exceptions as error values.
//!
//! Phase 3, batch 13: the map display and the map side of the program.
//!
//! - [`map_display`]: `MapDisplay` (map, bitmap and PDF maps, intensity, anti-aliasing, lower purple, course map
//!   seam, routes, print area) over the `pp-graphics` traits; [`swop_color_converter`]: the SWOP CMYK model.
//! - [`map_util`]: `MapUtil` and `FindPurple`; [`core_map_util`]: `ValidateMapFile` over `pp-map`.
//! - [`image_resources`], [`logo_drawing`], [`route_overlay_line`] and [`terrain_manager`] (the terrain model of
//!   the event map, through `pp-terrain`).
//!
//! Phase 3, batch 15: the course layout and its formatting.
//!
//! - [`course_layout`]: `CourseLayout` (the course objects and layer colors, rendered into a map, hit testing,
//!   bounds, dump, equality); [`map_display`] draws it with `MapDisplay::set_course`.
//! - [`course_formatter`]: `CourseFormatter` (course views to course objects, number placement, leg paths,
//!   automatic cuts, text macros), with the seam of the description blocks (implemented in batch 16b).
//! - [`topology_formatter`]: `TopologyFormatter`; [`punches_renderer`]: `PunchesRenderer`.
//!
//! Phase 3, batch 16a: the description data and text layer.
//!
//! - [`symbol_db`]: `SymbolDB`, `Symbol` and `SymbolLanguage` (the embedded `symbols.xml` of the program, texts per
//!   language, standards 2004 and 2018, drawing and OCAD definitions of the symbols).
//! - [`textifier`]: `Textifier` (text descriptions); [`description_formatter`]: `DescriptionFormatter`,
//!   `DescriptionLine` and `CourseFormatter.GetCourseDescription`.
//! - [`description_localize`]: `DescriptionLocalize`, over the small XML document model [`xml_dom`];
//!   [`net_format`]: the .NET composite format of the symbol texts.
//!
//! Phase 3, batch 16b: [`description_renderer`]: `DescriptionRenderer` (description sheets drawn on a graphics
//! target or put into a map, hit testing) and `SymbolDBDescriptionSource`, the description blocks of the course
//! formatter; [`change_event::update_description_to_match_standard`].
//!
//! Phase 3, batch 16c: the exports. [`export_bitmap`] (`ExportBitmap`) and [`bitmap_creation`]
//! (`BitmapCreation`): courses as image files; [`ocad_creation`] (`OcadCreation`): courses as OCAD files;
//! [`export_kml`] (`ExportKml`); [`gpx_file`] (`GpxFile` and `CoordinateMapper`); [`export_driver`]: the part of
//! `Controller` that drives them (loading with the map, print areas, error messages).
//!
//! Phase 4, batch 4.1: printing without PDF and without the printer of the platform. [`printing_abstractions`]
//! (paper sizes, margins, the `PrintingTarget`, `Printable` and `DocumentPrinting` traits), [`print_manager`],
//! [`printable_rectangle`], [`recording_print_target`], [`course_page_layout`] and [`course_printing`] (courses
//! over the map), [`core_rectangle_printing`], [`description_printing`] and [`punch_printing`] (descriptions and
//! punch cards placed on pages).
//!
//! Phase 4, batch 4.3: [`pdf_print_target`] (`PdfPrintTarget`, printing to a PDF file through the
//! `pp_graphics::pdf_writer::PdfWriter` of the PDF back end).
//!
//! Phase 5, batch 5.2a: the interactive core. [`controller`] (`Controller`, the interfaces `IUserInterface` and
//! `ICommandMode`), [`selection_mgr`], [`selection_info`], [`selection_describer`], [`highlights`],
//! [`map_viewport_controller`], [`user_settings`], [`dialog_settings`], [`map_quality`], [`export_route_gadget`],
//! [`services`] (the service interfaces) and the texts [`command_name_text`] and [`selection_description_text`].

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod appearance;
pub mod bezier;
pub mod bitmap_creation;
pub mod change_event;
pub mod circle_gap;
pub mod climb_source;
pub mod color;
pub mod command_name_text;
pub mod controller;
pub mod core_map_util;
pub mod core_rectangle_printing;
pub mod course_formatter;
pub mod course_layout;
pub mod course_obj;
pub mod course_page_layout;
pub mod course_pdf;
pub mod course_printing;
pub mod course_view;
pub mod description_formatter;
pub mod description_localize;
pub mod description_printing;
pub mod description_renderer;
pub mod dialog_settings;
pub mod distance_climb_report;
pub mod errors;
pub mod event_db;
pub mod export_bitmap;
pub mod export_driver;
pub mod export_kml;
pub mod export_route_gadget;
pub mod export_xml;
pub mod geometry;
pub mod gpx_file;
pub mod graphics_target;
pub mod highlights;
pub mod image_resources;
pub mod leg_gap;
pub mod logo_drawing;
pub mod map_display;
pub mod map_quality;
pub mod map_util;
pub mod map_viewport_controller;
pub mod matrix;
pub mod misc_text;
pub mod move_all_computations;
pub mod net_format;
pub mod object_store;
pub mod ocad_creation;
pub mod pair;
pub mod pdf_map_file;
pub mod pdf_print_target;
pub mod print_manager;
pub mod printable_rectangle;
pub mod printing_abstractions;
pub mod progress;
pub mod punch_printing;
pub mod punches_renderer;
pub mod query_event;
pub mod recording_print_target;
pub mod relay_variations;
pub mod report_text;
pub mod reports;
pub mod route_overlay_line;
pub mod selection_describer;
pub mod selection_description_text;
pub mod selection_info;
pub mod selection_mgr;
pub mod services;
pub mod special_color;
pub mod status_bar_text;
pub mod swop_color_converter;
pub mod sym_path;
pub mod symbol_db;
pub mod symbol_text;
pub mod terrain_manager;
pub mod textifier;
pub mod textos;
pub mod topology_formatter;
pub mod undo;
pub mod user_settings;
pub mod util;
pub mod xml_dom;
pub mod xml_input;
pub mod xml_output;

/// Compile-time check of decision D13: the event database, the undo manager and the entities can be sent to
/// and shared between threads.
const _: () = {
    /// Compiles only for types that are `Send + Sync`.
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<event_db::EventDB>();
    assert_send_sync::<event_db::EventStores>();
    assert_send_sync::<undo::UndoMgr<event_db::EventStores>>();
    assert_send_sync::<undo::UndoMgr<()>>();
    assert_send_sync::<object_store::ObjectStore<event_db::ControlPoint>>();
    assert_send_sync::<event_db::Event>();
    assert_send_sync::<event_db::ControlPoint>();
    assert_send_sync::<event_db::Course>();
    assert_send_sync::<event_db::CourseControl>();
    assert_send_sync::<event_db::Leg>();
    assert_send_sync::<event_db::Special>();
    assert_send_sync::<course_view::CourseView>();
    assert_send_sync::<relay_variations::RelayVariations>();
    assert_send_sync::<map_display::MapDisplay>();
    assert_send_sync::<swop_color_converter::SwopColorConverter>();
    assert_send_sync::<terrain_manager::TerrainManager>();
    assert_send_sync::<symbol_db::SymbolDB>();
    assert_send_sync::<description_formatter::DescriptionLine>();
    assert_send_sync::<description_renderer::DescriptionRenderer>();
    assert_send_sync::<description_renderer::SymbolDBDescriptionSource>();
    assert_send_sync::<export_driver::ExportController>();
    // Phase 4, batch 4.1: the printing types.
    assert_send_sync::<printing_abstractions::PrintingPaperSizeWithMargins>();
    assert_send_sync::<core_rectangle_printing::CoreRectanglePrinting<'static>>();
    assert_send_sync::<core_rectangle_printing::CoreRectanglePositioner<'static>>();
    assert_send_sync::<description_printing::DescriptionPrinting<'static>>();
    assert_send_sync::<punch_printing::PunchPrinting<'static>>();
    assert_send_sync::<course_printing::CoursePrinting<'static>>();
    assert_send_sync::<course_page_layout::CoursePageLayout<'static>>();
    assert_send_sync::<recording_print_target::RecordingPrintTarget>();
    assert_send_sync::<recording_print_target::RecordedPrintPage>();
    assert_send_sync::<print_manager::PrintManager<'static>>();
    // Phase 4, batch 4.3.
    assert_send_sync::<pdf_print_target::PdfPrintTarget>();
    // Phase 4, batch 4.4.
    assert_send_sync::<pdf_map_file::PdfMapFile>();
    assert_send_sync::<pdf_map_file::PdfMapFileConverter>();
    // Phase 4, batch 4.5.
    assert_send_sync::<course_pdf::CoursePdf<'static>>();
    assert_send_sync::<course_pdf::CoursePdfSettings>();
};
