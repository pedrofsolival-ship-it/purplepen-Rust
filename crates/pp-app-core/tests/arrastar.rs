//! The preview of a dragged item: it is rendered once, and only its place changes while the item is moved.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::main_window::MainWindowViewModel;
use pp_core::change_event;
use pp_core::controller::Pane;
use pp_core::event_db::EmbeddedImage;
use pp_core::geometry::{PointF, RectangleF};
use pp_core::highlights::MapViewerHighlight;
use pp_core::swop_color_converter::SwopColorConverter;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::{Matrix, bounds_of_transformed_rectangle};
use pp_graphics::graphics_target::{
    BitmapGraphicsTarget, BitmapGraphicsTargetProvider, ColorConverter, GraphicsBitmapFormat, GraphicsResult,
};
use pp_skia::SkiaBitmapGraphicsTargetProvider;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const PX: f32 = 0.1;

/// Counts the bitmaps made.
struct Contador(AtomicUsize);

impl BitmapGraphicsTargetProvider for Contador {
    fn create_bitmap_graphics_target(
        &self,
        width: i32,
        height: i32,
        initial_color: CmykColor,
        color_converter: Arc<dyn ColorConverter>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        SkiaBitmapGraphicsTargetProvider.create_bitmap_graphics_target(width, height, initial_color, color_converter)
    }
}

/// The box of the pixels drawn by a highlight at a scale.
fn caixa_desenhada(h: &dyn MapViewerHighlight, escala: f32) -> (i32, i32, i32, i32) {
    let (w, a) = (900, 700);
    let nada = CmykColor::from_cmyka(0.0, 0.0, 0.0, 0.0, 0.0);
    let cores = SwopColorConverter::instance();
    let mut g = SkiaBitmapGraphicsTargetProvider.create_bitmap_graphics_target(w, a, nada, cores).unwrap();
    h.draw_highlight(&mut *g, &transformacao(escala), 1.0).unwrap();
    let imagem = g.finish_bitmap().unwrap();
    let mut caixa = (w, a, -1, -1);
    let pixeis = (0..w).flat_map(|x| (0..a).map(move |y| (x, y)));
    for (x, y) in pixeis.filter(|&(x, y)| imagem.get_pixel(x, y).unwrap().a > 128) {
        caixa = (caixa.0.min(x), caixa.1.min(y), caixa.2.max(x + 1), caixa.3.max(y + 1));
    }
    caixa
}

fn transformacao(escala: f32) -> Matrix {
    Matrix::from_elements(escala, 0.0, 0.0, -escala, 20.3, 600.7)
}

#[test]
fn ao_mover_uma_imagem_ela_e_desenhada_uma_vez() {
    let contador = Arc::new(Contador(AtomicUsize::new(0)));
    let mut services = common::services_with(Arc::default());
    services.map.bitmap_graphics_target_provider = contador.clone();
    let vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(c.load_initial_file(&raiz.join("assets/Samples/Sample Event.ppen").to_string_lossy(), false));

    // An opaque image, so that its box is the one of the item.
    let (cor, cores) = (CmykColor::from_cmyk(0.0, 0.8, 0.8, 0.2), SwopColorConverter::instance());
    let mut g = SkiaBitmapGraphicsTargetProvider.create_bitmap_graphics_target(300, 300, cor, cores).unwrap();
    let mut png = Vec::new();
    assert!(g.finish_bitmap().unwrap().write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100).unwrap());
    let imagem = Arc::new(EmbeddedImage::from_bytes(png).unwrap());
    let db = c.event_db_mut();
    db.undo_mgr_mut().begin_command(77001, "image").unwrap();
    let id = change_event::add_image_special(db, RectangleF::new(10.0, 20.0, 60.0, 60.0), imagem, "a.png").unwrap();
    db.undo_mgr_mut().end_command(77001).unwrap();
    c.selection_mgr().select_special(id).unwrap();

    let inicio = PointF::new(30.0, 60.0);
    c.left_button_down(Pane::Map, inicio, PX);
    let desenhadas = |n| assert_eq!(contador.0.load(Ordering::SeqCst), n, "images drawn");
    contador.0.store(0, Ordering::SeqCst);
    for (vezes, escala) in [(1, 5.0), (2, 7.5)] {
        for i in 1..=5 {
            let fim = PointF::new(inicio.x + 2.03 * i as f32, inicio.y - 1.77 * i as f32);
            c.left_button_drag(Pane::Map, fim, inicio, PX);
            let h = c.get_highlights(Pane::Map).unwrap().swap_remove(0);
            let lugar = bounds_of_transformed_rectangle(h.get_highlight_bounds(), &transformacao(escala));
            let (l, t, r, b) = caixa_desenhada(&*h, escala);
            // (the bounds also have the rotation handle, above the image)
            let topo = lugar.bottom() - 60.0 * escala;
            for (a, b) in [(l, lugar.left()), (t, topo), (r, lugar.right()), (b, lugar.bottom())] {
                assert!((a as f32 - b).abs() <= 1.5, "{:?} is not at {lugar:?}", (l, t, r, b));
            }
        }
        desenhadas(vezes); // one for each scale
    }
}
