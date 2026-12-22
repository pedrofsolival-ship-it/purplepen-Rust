//! The corrections of the engine that need functions added with them: the decoded image kept by the event, and the
//! decimal separator of the numbers shown.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::main_window::MainWindowViewModel;
use pp_core::description_formatter::DescriptionBox;
use pp_core::event_db::EmbeddedImage;
use pp_core::textifier::Textifier;
use pp_core::util;
use pp_graphics::color::Color;
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use std::path::Path;
use std::sync::Arc;

/// ROB-P04, FMT-P04: an image is decoded once, and one that cannot be decoded gives a placeholder and keeps its bytes.
#[test]
fn an_image_keeps_its_bitmap() {
    let loader = common::map_services().bitmap_loader;
    let source = loader.create_empty_bitmap(20, 10, Some(Color::from_rgb(200, 30, 30))).unwrap();
    let mut bytes = Vec::new();
    source.write_to_stream(GraphicsBitmapFormat::Png, &mut bytes, 100).unwrap();
    let image = EmbeddedImage::from_bytes(bytes).unwrap();
    let first = image.decoded(loader.as_ref()).unwrap();
    assert_eq!((first.pixel_width(), first.pixel_height()), (20, 10));
    assert!(Arc::ptr_eq(&first, &image.decoded(loader.as_ref()).unwrap()));
    assert_eq!(image.clone(), image, "equality is that of the bytes");

    let mut bytes = b"II\x2A\x00\x08\x00\x00\x00".to_vec();
    bytes.extend([0xFF; 40]);
    let broken = EmbeddedImage::from_bytes(bytes.clone()).unwrap();
    let placeholder = broken.decoded(loader.as_ref()).unwrap();
    assert!(placeholder.pixel_width() > 0 && placeholder.pixel_height() > 0);
    assert!(Arc::ptr_eq(&placeholder, &broken.decoded(loader.as_ref()).unwrap()));
    assert_eq!(broken.bytes, bytes);
}

/// REG-01: the numbers shown have the separator of the program; the event file does not change.
#[test]
fn the_numbers_shown_use_the_decimal_separator_of_the_program() {
    let folder = common::new_temp_folder("decimal-separator");
    let demo =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    let event = folder.join("evento.ppen");
    std::fs::copy(demo, &event).unwrap();
    let services = common::services_with(Arc::new(common::RecordingDialogs::default()));
    let vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&event.to_string_lossy(), false));
    let mut save = |name: &str| {
        let file = folder.join(name);
        c.event_db_mut().save(&file.to_string_lossy()).unwrap();
        std::fs::read(file).unwrap()
    };

    assert_eq!(util::display_decimal_separator(), ".", "the default");
    assert_eq!(util::get_length_in_km(3200.0, 3200.0, 1, true).unwrap(), "3.2 km");
    assert_eq!(util::display_number("1,234.5"), "1,234.5");
    let before = save("before.ppen");

    util::set_display_decimal_separator(",");
    assert_eq!(util::get_length_in_km(3200.0, 3200.0, 1, true).unwrap(), "3,2 km");
    assert_eq!(util::get_length_in_km(2220.0, 2220.0, 2, true).unwrap(), "2,22 km");
    assert_eq!(util::display_number("1,234.5"), "1\u{A0}234,5");
    // It is set once.
    util::set_display_decimal_separator(".");
    assert_eq!(util::display_decimal_separator(), ",");
    assert!(save("after.ppen") == before, "the event file changed");

    // The description of a course.
    c.select_tab(1).unwrap();
    let (lines, ..) = c.get_description().unwrap();
    let length = lines
        .iter()
        .flat_map(|l| l.boxes.iter().flatten())
        .find_map(|b| match b {
            DescriptionBox::Text(text) if text.ends_with(" km") => Some(text.clone()),
            _ => None,
        })
        .expect("the length of the course");
    assert!(length.contains(',') && !length.contains('.'), "{length}");

    // The size of a feature (column F), written in the text of the description.
    let textifier = Textifier::new(c.event_db(), c.symbol_db(), "en");
    assert_eq!(textifier.get_text_from_size("1.5", false, false, "", false, "").unwrap(), "1,5m");
}
