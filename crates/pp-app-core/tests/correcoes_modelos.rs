//! FMT-P10: as imagens do percurso exportadas como modelos (OCAD 6 a 10 e OpenOrienteering Mapper) ficam acima do
//! mapa, como no C# (`ImageCourseObj.AddToMap`, `drawAboveMap = true`). Abaixo do mapa, as áreas do mapa tapam-nas.

#![allow(clippy::unwrap_used)]

mod common;

use pp_core::course_layout::CourseLayout;
use pp_core::course_obj::{CourseLayer, CourseObj, MapRenderOptions};
use pp_core::event_db::CourseAppearance;
use pp_core::object_store::Id;
use pp_graphics::geometry::PointF;
use std::sync::Arc;

#[test]
fn as_imagens_exportadas_como_modelos_ficam_acima_do_mapa() {
    let services = common::map_services();
    let bitmap = services.bitmap_loader.create_empty_bitmap(20, 10, None).unwrap();
    let mut layout = CourseLayout::new();
    layout.set_layer_color(CourseLayer::MAIN_COURSE, 11, "Purple", 0.2, 1.0, 0.0, 0.0, false);
    let mut image = CourseObj::image(
        Id::new(1),
        1.0,
        &CourseAppearance::default(),
        [PointF::new(0.0, 0.0), PointF::new(20.0, 10.0)],
        "logotipo.png",
        Arc::from(bitmap),
    );
    image.layer = CourseLayer::MAIN_COURSE;
    layout.add_course_object(image);

    let options = MapRenderOptions { render_images_as_templates: true, ..MapRenderOptions::default() };
    let map = layout.render_to_map(&options, services.text_metrics.clone(), None).unwrap();

    let templates = map.templates();
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].absolute_file_name.as_deref(), Some("logotipo.png"));
    assert!(templates[0].draw_above_map, "a imagem ficou abaixo do mapa");
}
