//! The crop of the map in the PDF files of the courses whose map is a PDF file (FMT-P01): the page of the map copied
//! into the file is clipped to the crop of the course.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use flate2::read::ZlibDecoder;
use pp_core::change_event;
use pp_core::course_pdf::{CoursePdf, CoursePdfSettings};
use pp_core::event_db::{CourseDesignator, MapCrop, MapType};
use pp_core::export_driver::ExportController;
use pp_core::map_display::{MapServices, PdfConversionError, PdfMapConverter};
use pp_core::object_store::Id;
use pp_core::progress::NoProgress;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::{PointF, RectangleF, SizeF};
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsTarget};
use pp_pdf::{PdfDocumentWriter, PdfWriter};
use pp_skia::test_support::purple_pen_fonts_dir;
use pp_skia::text::initialize_fonts;
use pp_skia::{
    SkiaBitmapGraphicsLoader, SkiaBitmapGraphicsTargetProvider, SkiaFileLoaderProvider, SkiaFontLoader, SkiaTextMetrics,
};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

/// The conversion of the PDF map, made beforehand.
struct Converted(String);

impl PdfMapConverter for Converted {
    fn convert_pdf(&self, _pdf_file_name: &str) -> Result<String, PdfConversionError> {
        Ok(self.0.clone())
    }
}

/// The page contents of a PDF file that draw a form (the page of the map), inflated.
fn contents_with_a_form(file: &Path) -> Vec<String> {
    let bytes = std::fs::read(file).unwrap();
    let find = |from: usize, what: &[u8]| bytes[from..].windows(what.len()).position(|w| w == what).map(|p| from + p);
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(keyword) = find(at, b"stream") {
        let start = keyword + b"stream".len();
        let end = find(start, b"endstream").expect("the end of the stream");
        at = end + b"endstream".len();
        // The keyword ends with a line feed, or a carriage return and a line feed.
        let data = &bytes[start..end];
        let data = data.strip_prefix(b"\r\n").or_else(|| data.strip_prefix(b"\n")).unwrap_or(data);
        let mut inflated = Vec::new();
        if ZlibDecoder::new(data).read_to_end(&mut inflated).is_err() {
            inflated = data.to_vec();
        }
        let text = String::from_utf8_lossy(&inflated).into_owned();
        if text.split_whitespace().any(|t| t == "Do") {
            found.push(text);
        }
    }
    found
}

/// The clips of a page content before the first form that it draws.
fn clips_of_the_map(content: &str) -> usize {
    content.split_whitespace().take_while(|t| *t != "Do").filter(|t| matches!(*t, "W" | "W*")).count()
}

#[test]
fn the_copied_page_of_a_pdf_map_is_clipped_to_the_crop() {
    let folder = std::env::temp_dir().join(format!("pp-pdf-crop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let name = |file: &str| folder.join(file).to_string_lossy().into_owned();

    // The map: a page of 2 inches with a black square, and its conversion.
    let mut writer = PdfDocumentWriter::new(&name("map.pdf"), "map", true);
    let mut page = writer.begin_page(SizeF::new(2.0, 2.0)).unwrap();
    let black = GraphicsKey::new();
    page.create_solid_brush(black, CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0)).unwrap();
    page.fill_rectangle(black, RectangleF::new(20.0, 20.0, 160.0, 160.0)).unwrap();
    writer.end_page(page).unwrap();
    std::fs::write(name("map.pdf"), writer.to_bytes().unwrap()).unwrap();

    initialize_fonts(&SkiaFontLoader, &purple_pen_fonts_dir()).unwrap();
    let services = MapServices {
        text_metrics: Arc::new(SkiaTextMetrics),
        file_loader_provider: Arc::new(SkiaFileLoaderProvider),
        bitmap_loader: Arc::new(SkiaBitmapGraphicsLoader),
        bitmap_graphics_target_provider: Arc::new(SkiaBitmapGraphicsTargetProvider),
        pdf_converter: Some(Arc::new(Converted(name("map.png")))),
    };
    let mut converted = services.bitmap_loader.create_empty_bitmap(200, 200, None).unwrap();
    converted.set_horizontal_resolution(100.0);
    converted.set_vertical_resolution(100.0);
    let mut png = Vec::new();
    converted.write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100).unwrap();
    std::fs::write(name("map.png"), png).unwrap();

    // The event over that map.
    let demo =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(demo, name("event.ppen")).unwrap();
    let mut controller = ExportController::new(services, "en-US").unwrap();
    controller.load_initial_file(&name("event.ppen")).unwrap();
    controller.change_map_file(MapType::PDF, &name("map.pdf"), 15000.0, 0.0).unwrap();
    assert_eq!(controller.map_display().map_type(), MapType::PDF);

    let export = |controller: &ExportController, output: &str| {
        let output = folder.join(output);
        std::fs::create_dir_all(&output).unwrap();
        let settings = CoursePdfSettings {
            course_ids: vec![Id::new(1)],
            output_directory: output.to_string_lossy().into_owned(),
            ..CoursePdfSettings::default()
        };
        let mut pdf = CoursePdf::new(
            controller,
            controller.map_display().clone_display(),
            settings,
            controller.get_course_appearance(),
            Arc::new(PdfWriter),
        );
        assert!(pdf.is_pdf_map());
        let (file, _) = pdf.get_files_to_create().unwrap().remove(0);
        pdf.create_pdfs(&mut NoProgress).unwrap();
        let contents = contents_with_a_form(Path::new(&file));
        assert_eq!(contents.len(), 1, "one page with the map");
        clips_of_the_map(&contents[0])
    };
    let whole = export(&controller, "whole");

    // A triangle of the map for all the courses.
    let triangle = vec![PointF::new(10.0, 10.0), PointF::new(40.0, 10.0), PointF::new(25.0, 40.0)];
    let db = controller.event_db_mut();
    db.undo_mgr_mut().begin_command(1, "Crop").unwrap();
    change_event::change_map_crop(db, &CourseDesignator::all_controls(), Some(MapCrop::polygon(triangle))).unwrap();
    db.undo_mgr_mut().end_command(1).unwrap();
    let cropped = export(&controller, "cropped");
    assert_eq!(cropped, whole + 1, "the map is clipped once more, to the crop");
    let _ = std::fs::remove_dir_all(&folder);
}
