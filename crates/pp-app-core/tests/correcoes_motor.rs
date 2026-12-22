//! The corrections of the engine: what the exports of the map leave out, the images of the event that are kept decoded,
//! the modes and the selection when the course changes, and the clicks that must not move an item.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::main_window::MainWindowViewModel;
use pp_core::change_event::{self, MapExchangeType};
use pp_core::controller::{Controller, DescriptionChangeKind, DescriptionValue, Pane};
use pp_core::core_map_util::MapFileValidator;
use pp_core::course_obj::{CourseObj, TextKind};
use pp_core::event_db::{ControlPoint, ControlPointKind, EmbeddedImage, LineKind, MapType, Special};
use pp_core::export_bitmap::ExportBitmap;
use pp_core::export_driver::ExportController;
use pp_core::export_route_gadget::ExportRouteGadget;
use pp_core::geometry::{PointF, RectangleF, create_inverted_rectangle_transform};
use pp_core::map_display::{MapDisplay, PdfConversionError, PdfMapConverter};
use pp_core::object_store::Id;
use pp_core::query_event;
use pp_core::route_choice::RouteColor;
use pp_core::route_overlay_line::RouteOverlayLine;
use pp_core::special_color::SpecialColor;
use pp_graphics::color::Color;
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// The size of a pixel in the clicks and drags, in map mm.
const PX: f32 = 0.1;

/// A copy of the demo event in a new folder (its map is missing).
fn demo_event(name: &str) -> PathBuf {
    let demo =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    let event = common::new_temp_folder(name).join("evento.ppen");
    std::fs::copy(demo, &event).unwrap();
    event
}

/// Runs a test with the controller of the main window and the demo event.
fn with_event<R>(name: &str, f: impl FnOnce(&mut Controller) -> R) -> R {
    let event = demo_event(name);
    let services = common::services_with(Arc::new(common::RecordingDialogs::default()));
    let vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&event.to_string_lossy(), false));
    f(&mut c)
}

/// The bytes of a PNG file of one color.
fn png(width: i32, height: i32) -> Vec<u8> {
    let loader = common::map_services().bitmap_loader;
    let bitmap = loader.create_empty_bitmap(width, height, Some(Color::from_rgb(200, 30, 30))).unwrap();
    let mut bytes = Vec::new();
    bitmap.write_to_stream(GraphicsBitmapFormat::Png, &mut bytes, 100).unwrap();
    bytes
}

/// Adds an image to the event, in one command.
fn add_image(c: &mut Controller, bytes: Vec<u8>) -> Id<Special> {
    let image = Arc::new(EmbeddedImage::from_bytes(bytes).unwrap());
    let db = c.event_db_mut();
    db.undo_mgr_mut().begin_command(77001, "image").unwrap();
    let rect = RectangleF::new(10.0, 20.0, 30.0, 30.0);
    let id = change_event::add_image_special(db, rect, image, "image.png").unwrap();
    db.undo_mgr_mut().end_command(77001).unwrap();
    id
}

// ----- The exports -----

/// What a map display draws on the screen, as a PNG file.
fn screen(display: &MapDisplay, rect: RectangleF) -> Vec<u8> {
    let mut bitmap = display.services().bitmap_loader.create_empty_bitmap(200, 200, None).unwrap();
    let transform = create_inverted_rectangle_transform(rect, RectangleF::new(0.0, 0.0, 200.0, 200.0));
    display.draw_bitmap(bitmap.as_mut(), &transform, None).unwrap();
    let mut bytes = Vec::new();
    bitmap.write_to_stream(GraphicsBitmapFormat::Png, &mut bytes, 100).unwrap();
    bytes
}

/// OM-01: the route choice lines of the screen are not in the exported images.
#[test]
fn the_exported_images_do_not_have_the_routes_of_the_screen() {
    let rect = RectangleF::new(0.0, 0.0, 50.0, 50.0);
    let plain = MapDisplay::new(common::map_services());
    let mut with_routes = plain.clone_display();
    let route = RouteOverlayLine::new(vec![PointF::new(5.0, 5.0), PointF::new(45.0, 40.0)], RouteColor::Best, true);
    with_routes.set_route_overlay(Some(vec![route]));
    assert_ne!(screen(&with_routes, rect), screen(&plain, rect), "the route is drawn on the screen");

    let export = |display: MapDisplay| {
        ExportBitmap::new(display).create_bitmap_bytes(rect, GraphicsBitmapFormat::Png, 100.0).unwrap().0
    };
    assert!(export(with_routes) == export(plain), "the exported image has the route");
}

/// FMT-P02: the image for RouteGadget serves all the courses, so the crop of the active one does not apply to it.
#[test]
fn the_route_gadget_image_is_not_cropped() {
    let event = demo_event("route-gadget-crop");
    let folder = event.parent().unwrap().to_path_buf();
    let mut ctrl = ExportController::new(common::map_services(), common::CULTURE).unwrap();
    ctrl.load_initial_file(&event.to_string_lossy()).unwrap();
    // A map of 20 mm, all red, inside the print areas.
    let map = folder.join("map.png");
    std::fs::write(&map, png(80, 80)).unwrap();
    ctrl.change_map_file(MapType::Bitmap, &map.to_string_lossy(), 15000.0, 101.6).unwrap();
    assert!(ctrl.map_display().map_bounds().width > 10.0);

    let export = |display: &MapDisplay, name: &str| {
        let file = folder.join(name);
        ExportRouteGadget::new(&ctrl, display).unwrap().export_gif(&file.to_string_lossy()).unwrap();
        std::fs::read(file).unwrap()
    };
    let whole = export(ctrl.map_display(), "whole.gif");
    let mut cropped = ctrl.map_display().clone_display();
    let corners = [(2.0, 2.0), (6.0, 2.0), (6.0, 6.0), (2.0, 6.0)];
    cropped.set_map_crop(Some(corners.iter().map(|&(x, y)| PointF::new(x, y)).collect()));
    let rect = cropped.map_bounds();
    assert_ne!(screen(&cropped, rect), screen(ctrl.map_display(), rect), "the crop shows on the screen");
    assert!(export(&cropped, "cropped.gif") == whole, "the image is cropped");
}

// ----- The images of the event -----

/// ROB-P04: a change to another item does not make a new bitmap of an image, so its object is still equal.
#[test]
fn an_image_is_decoded_once() {
    with_event("image-once", |c| {
        let id = add_image(c, png(20, 20));
        let object = |c: &mut Controller| -> CourseObj {
            c.get_course_layout().unwrap().iter().find(|o| o.special_id == id).expect("the image is shown").clone()
        };
        let before = object(c);
        // Another item: the course is formatted again.
        c.begin_add_rectangle_special_mode(false, SpecialColor::UPPER_PURPLE, LineKind::Single, 0.35, 0.0, 0.0, 0.0);
        c.left_button_click(Pane::Map, PointF::new(-60.0, 150.0), PX);
        let after = object(c);
        assert!(before == after, "the image was decoded again");
    });
}

/// FMT-P04, UPS-O01: an image that cannot be decoded does not keep the course from being drawn.
#[test]
fn an_unreadable_image_does_not_hide_the_course() {
    with_event("image-unreadable", |c| {
        let objects = c.get_course_layout().unwrap().iter().count();
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        bytes.extend([0; 32]);
        let id = add_image(c, bytes.clone());
        let layout = c.get_course_layout().expect("the course is formatted");
        assert!(layout.iter().any(|o| o.special_id == id), "the place of the image is shown");
        assert_eq!(layout.iter().count(), objects + 1);
        // The bytes are kept for the event file.
        assert_eq!(c.event_db().get_special(id).unwrap().image_bitmap.as_ref().unwrap().bytes, bytes);
    });
}

/// FMT-P03: the message about a TIFF file that is not supported says what to do.
#[test]
fn an_unsupported_tiff_map_has_an_explanation() {
    let folder = common::new_temp_folder("map-format");
    let file = folder.join("map.tif");
    // The signature of a TIFF file, with an image that cannot be read.
    let mut bytes = b"II\x2A\x00\x08\x00\x00\x00".to_vec();
    bytes.extend([0xFF; 40]);
    std::fs::write(&file, bytes).unwrap();
    let error = MapFileValidator::new(common::map_services()).validate(&file.to_string_lossy()).unwrap_err();
    assert!(error.contains("map.tif"), "{error}");
    assert!(error.contains("TIFF") && error.contains("PNG"), "{error}");
}

// ----- The modes and the selection -----

/// UPS-P01: deleting, making or duplicating a course ends the mode in course, which was begun for another course.
#[test]
fn changing_the_active_course_ends_the_mode() {
    with_event("modes-course", |c| {
        let begin = |c: &mut Controller| {
            c.begin_add_control_mode(ControlPointKind::Normal, MapExchangeType::None).unwrap();
            assert!(!c.is_default_mode());
        };
        c.select_tab(1).unwrap();
        let mut properties = c.get_current_course_properties().unwrap();

        begin(c);
        properties.course_name = "A".to_string();
        c.duplicate_current_course(&properties).unwrap();
        assert!(c.is_default_mode(), "after a duplicate");

        begin(c);
        properties.course_name = "B".to_string();
        c.new_course(&properties).unwrap();
        assert!(c.is_default_mode(), "after a new course");

        begin(c);
        assert!(c.delete_current_course().unwrap());
        assert!(c.is_default_mode(), "after a deletion");
    });
}

/// UPS-P01: a control selected without a course control has no fork to delete, and asking is not an error.
#[test]
fn a_control_without_a_course_control_has_no_fork() {
    with_event("fork-control", |c| {
        c.select_tab(1).unwrap();
        c.selection_mgr().select_control(Id::<ControlPoint>::new(3)).unwrap();
        assert!(c.can_delete_fork().is_ok());
    });
}

/// UPS-P02, ROB-P13: a split control selected in one variation is still selected, as an object of the course, when all
/// the variations are shown.
#[test]
fn the_selected_split_control_is_kept_in_all_the_variations() {
    with_event("split-selection", |c| {
        c.select_tab(1).unwrap();
        let course = c.selection_mgr().selection().unwrap().active_course_designator;
        let ids = query_event::enum_course_control_ids(c.event_db(), &course).unwrap();
        c.selection_mgr().select_course_control(ids[1]).unwrap();
        c.add_variation(false, 2).unwrap();
        let split = c.event_db().get_course_control(ids[1]).unwrap().split_course_controls.clone().unwrap();
        assert_eq!(split.len(), 2);

        // The variation that uses the second course control of the split.
        let variations = c.get_variations().unwrap();
        let found = variations[1..].iter().any(|v| {
            c.set_current_variation(v).unwrap();
            c.selection_mgr().select_course_control(split[1]).unwrap();
            c.selection_mgr().selection().unwrap().selected_course_control == split[1]
        });
        assert!(found, "no variation uses the second branch");

        c.set_current_variation(&variations[0]).unwrap();
        assert_eq!(c.selection_mgr().selection().unwrap().selected_course_control, split[0]);
        let selected = c.selection_mgr().selected_course_objects().unwrap().map_or(0, <[CourseObj]>::len);
        assert!(selected > 0, "the control is highlighted");
    });
}

// ----- The clicks on selected items -----

/// Adds a rectangle with a click (a 60 mm square from the point) and returns it.
fn rectangle(c: &mut Controller, at: PointF) -> Id<Special> {
    c.begin_add_rectangle_special_mode(false, SpecialColor::UPPER_PURPLE, LineKind::Single, 0.35, 0.0, 0.0, 0.0);
    c.left_button_click(Pane::Map, at, PX);
    c.selection_mgr().selection().unwrap().selected_special
}

/// The locations of an item.
fn locations(c: &Controller, id: Id<Special>) -> Vec<PointF> {
    c.event_db().get_special(id).unwrap().locations.clone()
}

/// A point on the left edge of a rectangle, away from its handles, and its top right corner.
fn edge_and_corner(c: &Controller, id: Id<Special>) -> (PointF, PointF) {
    let l = locations(c, id);
    let (bottom, top) = (l[0].y.min(l[1].y), l[0].y.max(l[1].y));
    let edge = PointF::new(l[0].x.min(l[1].x), bottom + (top - bottom) / 4.0);
    (edge, PointF::new(l[0].x.max(l[1].x), top))
}

/// A drag that ends at an offset from its start, passing by it.
fn drag(c: &mut Controller, from: PointF, offset: (f32, f32)) {
    let to = PointF::new(from.x + offset.0, from.y + offset.1);
    c.left_button_down(Pane::Map, from, PX);
    c.left_button_drag(Pane::Map, to, from, PX);
    c.left_button_end_drag(Pane::Map, to, from, PX);
    assert!(c.is_default_mode());
}

/// ROB-P05: a click with a tremor of one or two pixels on a selected item does not move it, nor draws it to the guides.
#[test]
fn a_click_with_a_tremor_does_not_move_the_selected_items() {
    with_event("tremor", |c| {
        // The edges of the second rectangle are 0.3 mm from the ones of the first, within the reach of the guides.
        let a = rectangle(c, PointF::new(-60.0, 150.0));
        let b = rectangle(c, PointF::new(40.0, 149.7));
        let (edge, corner) = edge_and_corner(c, b);
        let (a0, b0) = (locations(c, a), locations(c, b));
        let last_command = c.undo_mgr().undo_name().unwrap();

        c.left_button_click(Pane::Map, edge, PX);
        for (from, what) in [(edge, "the item"), (corner, "the handle")] {
            for offset in [(0.0, 0.0), (0.1, 0.0), (-0.1, 0.15)] {
                drag(c, from, offset);
                assert_eq!(locations(c, b), b0, "{what} {offset:?}");
                assert_eq!(c.undo_mgr().undo_name().unwrap(), last_command, "{what} {offset:?}");
            }
        }

        c.select_specials(&[a, b]).unwrap();
        drag(c, edge, (0.1, 0.1));
        assert_eq!((locations(c, a), locations(c, b)), (a0, b0.clone()), "several items");
        assert_eq!(c.undo_mgr().undo_name().unwrap(), last_command);
        assert_eq!(c.selected_specials(), vec![a, b], "they stay selected");

        // A longer drag moves the item, by all of its length.
        c.clear_selection();
        c.left_button_click(Pane::Map, edge, PX);
        c.set_alt_held(true);
        drag(c, edge, (0.5, 0.0));
        c.set_alt_held(false);
        assert!((locations(c, b)[0].x - b0[0].x - 0.5).abs() < 1e-3);
    });
}

// ----- The codes of the controls -----

/// UPS-P07: a code placed at an angle is farther from the control when the numbers are larger, by half of what the text
/// grows.
#[test]
fn the_size_of_the_numbers_counts_in_the_place_of_the_codes() {
    with_event("code-size", |c| {
        let id = Id::<ControlPoint>::new(3);
        let db = c.event_db_mut();
        db.undo_mgr_mut().begin_command(77002, "code").unwrap();
        change_event::change_all_controls_code_location(db, id, true, 0.0).unwrap();
        db.undo_mgr_mut().end_command(77002).unwrap();
        let x = c.event_db().get_control(id).unwrap().location.x;
        let mut distance = |number_height: f32| {
            let mut appearance = c.get_course_appearance();
            appearance.number_height = number_height;
            c.set_course_appearance(&appearance).unwrap();
            let layout = c.get_course_layout().unwrap();
            let center = layout.iter().filter(|o| o.control_id == id).find_map(|o| match o.as_text()?.kind {
                TextKind::Code { center_point } => Some(center_point),
                _ => None,
            });
            center.expect("the code is shown").x - x
        };
        let (normal, large) = (distance(1.0), distance(2.0));
        assert!(large > normal + 0.5, "{normal} {large}");
    });
}

// ----- The numbers of the description -----

/// REG-01: the length typed in the description can have a decimal comma, the one that the description shows with the
/// program in Portuguese; read as a separator of thousands, 3,2 km would be 32 km.
#[test]
fn the_length_of_the_description_can_have_a_decimal_comma() {
    with_event("length-comma", |c| {
        c.select_tab(1).unwrap();
        let course = c.selection_mgr().selection().unwrap().active_course_designator.course_id();
        for (text, meters) in [("3.2", 3200.0), ("3,2", 3200.0), ("4,5 km", 4500.0)] {
            let value = DescriptionValue::Text(text.to_string());
            c.description_change(DescriptionChangeKind::Length, 1, 1, &value).unwrap();
            let length = c.event_db().get_course(course).unwrap().override_course_length.unwrap();
            assert!((length - meters).abs() < 0.01, "{text}: {length}");
        }
    });
}

// ----- The changed map -----

/// A converter of PDF maps that counts its calls and can fail.
struct CountingConverter {
    png: String,
    calls: AtomicUsize,
    fails: AtomicBool,
}

impl PdfMapConverter for CountingConverter {
    fn convert_pdf(&self, _pdf_file_name: &str) -> Result<String, PdfConversionError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.fails.load(Ordering::SeqCst) {
            Err(PdfConversionError::Failed("no".to_string()))
        } else {
            Ok(self.png.clone())
        }
    }
}

/// UPS-P10: a map file that changed and can no longer be read is read once, not twice.
#[test]
fn a_changed_map_is_read_once() {
    let event = demo_event("changed-map");
    let folder = event.parent().unwrap();
    let (pdf, image) = (folder.join("map.pdf"), folder.join("map.png"));
    std::fs::write(&pdf, b"a PDF file that only the converter of the test reads").unwrap();
    std::fs::write(&image, png(80, 80)).unwrap();
    let converter = Arc::new(CountingConverter {
        png: image.to_string_lossy().into_owned(),
        calls: AtomicUsize::new(0),
        fails: AtomicBool::new(false),
    });
    let mut services = common::services_with(Arc::new(common::RecordingDialogs::default()));
    services.map.pdf_converter = Some(converter.clone());
    let vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&event.to_string_lossy(), false));
    c.change_map_file(MapType::PDF, &pdf.to_string_lossy(), 15000.0, 0.0).unwrap();
    assert_eq!(c.map_display().map_type(), MapType::PDF);

    converter.calls.store(0, Ordering::SeqCst);
    c.check_for_changed_map_file();
    assert_eq!(converter.calls.load(Ordering::SeqCst), 0, "the map did not change");

    converter.fails.store(true, Ordering::SeqCst);
    let later = SystemTime::now() + Duration::from_secs(60);
    std::fs::File::options().write(true).open(&pdf).unwrap().set_modified(later).unwrap();
    c.check_for_changed_map_file();
    assert_eq!(converter.calls.load(Ordering::SeqCst), 1);
}
