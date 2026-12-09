//! The sample of the dialogs that draw one (`SkiaDrawingView` of the text, line and appearance dialogs): the drawing of the
//! view model is made on an offscreen bitmap whose coordinates are millimetres over a region 10 mm tall, with a
//! supersampling of 2, and shown as a picture; it is drawn again only when the key of what it shows changes.

use super::Estado;
use egui::{Image, Ui, Vec2};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use pp_graphics::graphics_target::{BitmapGraphicsTarget, ColorConverter, GraphicsResult, GraphicsTarget};
use pp_skia::graphics_target::SkiaBitmapGraphicsTarget;
use std::sync::Arc;

/// The supersampling of the bitmap (`SampleSupersample`).
const SUPERAMOSTRAGEM: i32 = 2;

/// Draws the sample in a region of `tamanho` logical pixels; `chave` identifies what the sample shows (the picture is
/// drawn again when it changes).
pub fn mostrar(
    ui: &mut Ui,
    est: &mut Estado,
    sal: &str,
    tamanho: Vec2,
    chave: &str,
    desenhar: impl FnOnce(&mut dyn GraphicsTarget) -> GraphicsResult<()>,
) {
    let ppp = ui.ctx().pixels_per_point();
    let largura = (tamanho.x * ppp).round() as i32 * SUPERAMOSTRAGEM;
    let altura = (tamanho.y * ppp).round() as i32 * SUPERAMOSTRAGEM;
    let chave_completa = format!("{chave}|{largura}x{altura}");
    if est.amostra.as_ref().is_none_or(|(k, _)| *k != chave_completa) && largura > 0 && altura > 0 {
        est.amostra = renderizar(ui, sal, (largura, altura), desenhar).map(|t| (chave_completa, t));
    }
    let (rect, _) = ui.allocate_exact_size(tamanho, egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, egui::Color32::WHITE);
    if let Some((_, textura)) = &est.amostra {
        ui.put(rect, Image::new((textura.id(), tamanho)));
    }
}

fn renderizar(
    ui: &Ui,
    sal: &str,
    (largura, altura): (i32, i32),
    desenhar: impl FnOnce(&mut dyn GraphicsTarget) -> GraphicsResult<()>,
) -> Option<egui::TextureHandle> {
    let regiao = RectangleF::new(0.0, 0.0, 10.0 * largura as f32 / altura as f32, 10.0);
    let conversor: Arc<dyn ColorConverter> = pp_core::swop_color_converter::SwopColorConverter::instance();
    let mut alvo = SkiaBitmapGraphicsTarget::new(
        largura,
        altura,
        false,
        Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0)),
        regiao,
        false,
        Some(conversor),
        1.0,
    )
    .ok()?;
    desenhar(&mut alvo).ok()?;
    let bitmap = alvo.finish_bitmap().ok()?;
    let mut png = Vec::new();
    bitmap.write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100).ok()?;
    let cor = crate::menus::descodificar_png(&png)?;
    Some(ui.ctx().load_texture(format!("pp-amostra-{sal}"), cor, egui::TextureOptions::LINEAR))
}

/// A square image of `lado` pixels of the drawing of a symbol (the `GraphicsBitmapControl` of the list of the symbols),
/// on a transparent bitmap of the provider of the program.
pub fn imagem(
    ui: &Ui,
    nome: &str,
    lado: i32,
    desenhar: impl FnOnce(&mut dyn GraphicsTarget) -> GraphicsResult<()>,
) -> Option<egui::TextureHandle> {
    let provider = crate::servicos::servicos_mapa().bitmap_graphics_target_provider;
    let mut alvo = provider
        .create_bitmap_graphics_target(
            lado,
            lado,
            CmykColor::from_cmyka(0.0, 0.0, 0.0, 0.0, 0.0),
            Arc::new(pp_graphics::cmyk_color::DefaultColorConverter),
        )
        .ok()?;
    desenhar(alvo.as_mut()).ok()?;
    let bitmap = alvo.finish_bitmap().ok()?;
    let mut png = Vec::new();
    bitmap.write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100).ok()?;
    let cor = crate::menus::descodificar_png(&png)?;
    Some(ui.ctx().load_texture(format!("pp-simbolo-{nome}"), cor, egui::TextureOptions::LINEAR))
}
