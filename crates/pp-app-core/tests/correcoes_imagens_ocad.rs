//! FMT-P09: the images of the course are written next to the OCAD and OpenOrienteering Mapper files with their
//! original bytes when the format does not change, as in the C# program (`OcadCreation.BitmapsToWrite`,
//! `OriginalData`). Encoding them again for each course is slow and loses quality in JPEG.

#![allow(clippy::unwrap_used)]

mod common;

use pp_app_core::main_window::MainWindowViewModel;
use pp_core::change_event;
use pp_core::event_db::EmbeddedImage;
use pp_core::geometry::RectangleF;
use pp_core::object_store::Id;
use pp_core::ocad_creation::OcadCreationSettings;
use pp_graphics::color::Color;
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use pp_map::ocad::io::{MapFileFormat, MapFileFormatKind};
use std::path::Path;
use std::sync::Arc;

#[test]
fn as_imagens_sao_escritas_com_os_bytes_originais() {
    let demo =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    let folder = common::new_temp_folder("imagens-ocad");
    let event = folder.join("evento.ppen");
    std::fs::copy(demo, &event).unwrap();
    // A JPEG of low quality: encoded again with quality 100, its bytes would be others.
    let bitmap =
        common::map_services().bitmap_loader.create_empty_bitmap(40, 40, Some(Color::from_rgb(200, 30, 30))).unwrap();
    let mut original = Vec::new();
    bitmap.write_to_stream(GraphicsBitmapFormat::Jpeg, &mut original, 40).unwrap();

    let services = common::services_with(Arc::new(common::RecordingDialogs::default()));
    let vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&event.to_string_lossy(), false));
    let image = Arc::new(EmbeddedImage::from_bytes(original.clone()).unwrap());
    let db = c.event_db_mut();
    db.undo_mgr_mut().begin_command(77001, "image").unwrap();
    change_event::add_image_special(db, RectangleF::new(10.0, 20.0, 30.0, 30.0), image, "foto.jpg").unwrap();
    db.undo_mgr_mut().end_command(77001).unwrap();

    let mut settings = OcadCreationSettings {
        course_ids: vec![Id::none()],
        file_format: MapFileFormat::new(MapFileFormatKind::Ocad, 12),
        output_directory: folder.to_string_lossy().into_owned(),
        magenta: 1.0,
        ..OcadCreationSettings::default()
    };
    assert!(c.create_ocad_files(&mut settings));
    assert!(std::fs::read(folder.join("foto.jpg")).unwrap() == original, "a imagem foi codificada de novo");
}
