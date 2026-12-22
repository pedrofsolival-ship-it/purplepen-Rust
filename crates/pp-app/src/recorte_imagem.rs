//! The crop of an image of the event (not in the C# Purple Pen): a window shows the picture of the selected image, and
//! the part to keep is chosen by dragging the edges or the corners of a frame over it (or the whole frame), or by
//! typing how much is taken away on each side. «Crop» cuts the pixels of the picture and shrinks the item on the map
//! so that what remains stays where it was; the change is one command that can be undone.

use crate::paineis::AcaoPainel;
use egui::{Color32, Context, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use pp_core::event_db::{EmbeddedImage, Special};
use pp_core::object_store::Id as IdObjeto;
use pp_skia::skia_safe as sk;
use pp_ui::controlos::{EstiloBotao, botao};
use std::sync::Arc;

/// The largest side of the picture as it is shown in the window, in pixels of the texture.
const LADO_TEXTURA: i32 = 2048;
/// The smallest part of the picture that can be kept, as a fraction of each side.
const MINIMO: f32 = 0.02;
/// The distance at which an edge or a corner of the frame is caught, in points.
const ALCANCE: f32 = 8.0;

/// What the window keeps between frames.
#[derive(Clone)]
struct Estado {
    /// The image being cropped.
    item: IdObjeto<Special>,
    /// The picture as it was when the window opened (compared by identity).
    imagem: Arc<EmbeddedImage>,
    /// The part taken away on each side: left, top, right, bottom, as fractions of the width and the height.
    corte: [f32; 4],
    /// The edges moved by the drag under way: left, top, right, bottom (all four: the whole frame).
    arrasto: Option<[bool; 4]>,
    /// The picture shown and its size in pixels; `None` when it cannot be decoded.
    textura: Option<(egui::TextureHandle, [i32; 2])>,
    /// The crop failed.
    erro: bool,
}

fn id_estado() -> Id {
    Id::unique("pp-recorte-imagem")
}

/// Opens the window for an image.
pub fn abrir(ctx: &Context, item: IdObjeto<Special>, imagem: &Arc<EmbeddedImage>) {
    let textura = descodificar(&imagem.bytes)
        .map(|(img, tamanho)| (ctx.load_texture("pp-recorte-imagem", img, egui::TextureOptions::LINEAR), tamanho));
    let estado = Estado { item, imagem: Arc::clone(imagem), corte: [0.0; 4], arrasto: None, textura, erro: false };
    ctx.data_mut(|d| d.insert_temp(id_estado(), estado));
}

/// The window is open.
pub fn aberto(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Estado>(id_estado())).is_some()
}

/// Decodes a picture for the window: straight RGBA, made smaller when a side is above [`LADO_TEXTURA`]; with the size
/// of the picture itself.
fn descodificar(bytes: &[u8]) -> Option<(egui::ColorImage, [i32; 2])> {
    let imagem = pp_skia::bitmap::decode_bitmap(bytes)?;
    let (w, h) = (imagem.width(), imagem.height());
    if w <= 0 || h <= 0 {
        return None;
    }
    let escala = (LADO_TEXTURA as f32 / w.max(h) as f32).min(1.0);
    let (tw, th) = (((w as f32 * escala).round() as i32).max(1), ((h as f32 * escala).round() as i32).max(1));
    let info = sk::ImageInfo::new((tw, th), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let linha = info.min_row_bytes();
    let mut rgba = vec![0u8; linha * th as usize];
    let pixmap = sk::Pixmap::new(&info, &mut rgba, linha)?;
    let amostragem = sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Linear);
    if !imagem.scale_pixels(&pixmap, amostragem, sk::image::CachingHint::Allow) {
        return None;
    }
    drop(pixmap);
    Some((egui::ColorImage::from_rgba_premultiplied([tw as usize, th as usize], &rgba), [w, h]))
}

/// The rectangle of pixels kept by a crop of a picture of `tamanho` pixels, and the crop made exact for those pixels.
fn pixeis(corte: [f32; 4], tamanho: [i32; 2]) -> ([i32; 4], [f32; 4]) {
    let [w, h] = tamanho;
    let x0 = (corte[0] * w as f32).round() as i32;
    let y0 = (corte[1] * h as f32).round() as i32;
    let x1 = (w - (corte[2] * w as f32).round() as i32).max(x0 + 1).min(w);
    let y1 = (h - (corte[3] * h as f32).round() as i32).max(y0 + 1).min(h);
    let exato = [x0 as f32 / w as f32, y0 as f32 / h as f32, (w - x1) as f32 / w as f32, (h - y1) as f32 / h as f32];
    ([x0, y0, x1 - x0, y1 - y0], exato)
}

/// Draws the window while it is open; the crop, when «Crop» is pressed. The window closes when the selected item is no
/// longer the image (or its picture changed).
pub fn desenhar(
    ctx: &Context,
    selecionado: Option<IdObjeto<Special>>,
    imagem: Option<&Arc<EmbeddedImage>>,
) -> Option<AcaoPainel> {
    let mut estado: Estado = ctx.data(|d| d.get_temp(id_estado()))?;
    let mesma = selecionado == Some(estado.item) && imagem.is_some_and(|i| Arc::ptr_eq(i, &estado.imagem));
    if !mesma {
        ctx.data_mut(|d| d.remove::<Estado>(id_estado()));
        return None;
    }
    let mut fechar = false;
    let mut acao = None;
    let modal = egui::Modal::new(Id::unique("pp-recorte-imagem-janela")).show(ctx, |ui| {
        ui.set_max_width((ctx.content_rect().width() - 80.0).clamp(300.0, 640.0));
        ui.heading(crate::t("ImageCrop_title", "Crop Image"));
        ui.add_space(6.0);
        let Some((textura, tamanho)) = estado.textura.clone() else {
            ui.label(crate::t("ImageCrop_cannotRead", "The picture of this image cannot be read."));
            ui.add_space(10.0);
            if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                fechar = true;
            }
            return;
        };
        ui.add(
            egui::Label::new(crate::t(
                "ImageCrop_hint",
                "Drag the edges or the corners of the frame to choose the part of the picture to keep, or drag inside \
                 the frame to move it.",
            ))
            .wrap(),
        );
        ui.add_space(8.0);
        quadro(ui, &textura, tamanho, &mut estado);
        ui.add_space(8.0);
        let a_escrever = campos(ui, &mut estado.corte);
        let (px, exato) = pixeis(estado.corte, tamanho);
        ui.add_space(4.0);
        ui.label(
            crate::t("ImageCrop_size", "Picture kept: {0} × {1} pixels (of {2} × {3})")
                .replace("{0}", &px[2].to_string())
                .replace("{1}", &px[3].to_string())
                .replace("{2}", &tamanho[0].to_string())
                .replace("{3}", &tamanho[1].to_string()),
        );
        if estado.erro {
            ui.colored_label(
                ui.visuals().error_fg_color,
                crate::t("ImageCrop_failed", "The picture could not be cropped."),
            );
        }
        ui.add_space(12.0);
        let cortado = exato.iter().any(|&f| f > 0.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(cortado, egui::Button::new(crate::t("ImageCrop_reset", "Reset"))).clicked() {
                estado.corte = [0.0; 4];
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Also while a value is being typed: the click on the button applies it.
                let aplicar = ui.add_enabled_ui(cortado || a_escrever, |ui| {
                    botao(ui, crate::t("ImageCrop_apply", "Crop"), EstiloBotao::Primario).clicked()
                });
                if aplicar.inner {
                    let [x, y, w, h] = px;
                    match pp_skia::bitmap_io::crop_image_file(&estado.imagem.bytes, x, y, w, h)
                        .and_then(EmbeddedImage::from_bytes)
                    {
                        Some(nova) => {
                            acao = Some(AcaoPainel::RecortarImagem(estado.item, nova, exato));
                            fechar = true;
                        }
                        None => estado.erro = true,
                    }
                }
                if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                    fechar = true;
                }
            });
        });
    });
    if modal.should_close() {
        fechar = true;
    }
    if fechar {
        ctx.data_mut(|d| d.remove::<Estado>(id_estado()));
    } else {
        ctx.data_mut(|d| d.insert_temp(id_estado(), estado));
    }
    acao
}

/// The fields of the part taken away on each side, in percent; true while a value is being typed (it is applied when
/// the field is left).
fn campos(ui: &mut Ui, corte: &mut [f32; 4]) -> bool {
    let mut a_escrever = false;
    let nomes = [
        crate::t("ImageCrop_left", "Left"),
        crate::t("ImageCrop_top", "Top"),
        crate::t("ImageCrop_right", "Right"),
        crate::t("ImageCrop_bottom", "Bottom"),
    ];
    ui.label(crate::t("ImageCrop_removed", "Taken away on each side:"));
    egui::Grid::new("pp-recorte-campos").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
        for linha in [[0usize, 2], [1, 3]] {
            for i in linha {
                ui.label(nomes[i]);
                let oposto = (i + 2) % 4;
                let maximo = (100.0 * (1.0 - MINIMO - corte[oposto])).max(0.0);
                let mut v = corte[i] * 100.0;
                let r = ui.add_sized(
                    [80.0, 20.0],
                    pp_ui::numero::campo_decimal(&mut v, 1).range(0.0..=maximo).speed(0.2).suffix(" %"),
                );
                if r.changed() {
                    corte[i] = (v / 100.0).clamp(0.0, maximo / 100.0);
                }
                a_escrever |= r.has_focus();
            }
            ui.end_row();
        }
    });
    a_escrever
}

/// The picture with the frame of the part kept over it: the part taken away is dimmed.
fn quadro(ui: &mut Ui, textura: &egui::TextureHandle, tamanho: [i32; 2], estado: &mut Estado) {
    let disponivel = vec2(ui.available_width(), (ui.ctx().content_rect().height() * 0.55).clamp(160.0, 420.0));
    let proporcao = tamanho[0] as f32 / tamanho[1] as f32;
    let mut lado = vec2(disponivel.x, disponivel.x / proporcao);
    if lado.y > disponivel.y {
        lado = vec2(disponivel.y * proporcao, disponivel.y);
    }
    let (espaco, _) = ui.allocate_exact_size(vec2(ui.available_width(), lado.y), Sense::hover());
    let img = Rect::from_center_size(espaco.center(), lado);
    let resposta = ui.interact(img.expand(ALCANCE), ui.scope_id().with("pp-recorte-quadro"), Sense::drag());

    let c = &mut estado.corte;
    let caixa = |c: &[f32; 4]| {
        Rect::from_min_max(
            pos2(img.left() + c[0] * img.width(), img.top() + c[1] * img.height()),
            pos2(img.right() - c[2] * img.width(), img.bottom() - c[3] * img.height()),
        )
    };
    // The edges near a point: left, top, right, bottom; all four inside the frame (it is moved).
    let bordas = |p: Pos2, k: Rect| -> Option<[bool; 4]> {
        let dentro_x = p.x > k.left() - ALCANCE && p.x < k.right() + ALCANCE;
        let dentro_y = p.y > k.top() - ALCANCE && p.y < k.bottom() + ALCANCE;
        let b = [
            dentro_y && (p.x - k.left()).abs() <= ALCANCE,
            dentro_x && (p.y - k.top()).abs() <= ALCANCE,
            dentro_y && (p.x - k.right()).abs() <= ALCANCE,
            dentro_x && (p.y - k.bottom()).abs() <= ALCANCE,
        ];
        if b.iter().any(|&x| x) {
            Some(b)
        } else if k.contains(p) {
            Some([true; 4])
        } else {
            None
        }
    };
    let cursor = |b: [bool; 4]| match b {
        [true, true, true, true] => CursorIcon::Move,
        [true, true, false, false] | [false, false, true, true] => CursorIcon::ResizeNwSe,
        [false, true, true, false] | [true, false, false, true] => CursorIcon::ResizeNeSw,
        [true, false, false, false] | [false, false, true, false] => CursorIcon::ResizeHorizontal,
        _ => CursorIcon::ResizeVertical,
    };

    if resposta.drag_started()
        && let Some(p) = resposta.interact_pointer_pos()
    {
        estado.arrasto = bordas(p, caixa(c));
    }
    if resposta.dragged()
        && let Some(b) = estado.arrasto
    {
        let d = resposta.drag_delta();
        let (dx, dy) = (d.x / img.width(), d.y / img.height());
        if b == [true; 4] {
            // The whole frame moves, inside the picture.
            let dx = dx.clamp(-c[0], c[2]);
            let dy = dy.clamp(-c[1], c[3]);
            c[0] += dx;
            c[2] -= dx;
            c[1] += dy;
            c[3] -= dy;
        } else {
            if b[0] {
                c[0] = (c[0] + dx).clamp(0.0, 1.0 - MINIMO - c[2]);
            }
            if b[2] {
                c[2] = (c[2] - dx).clamp(0.0, 1.0 - MINIMO - c[0]);
            }
            if b[1] {
                c[1] = (c[1] + dy).clamp(0.0, 1.0 - MINIMO - c[3]);
            }
            if b[3] {
                c[3] = (c[3] - dy).clamp(0.0, 1.0 - MINIMO - c[1]);
            }
        }
        ui.ctx().set_cursor_icon(cursor(b));
    } else if let Some(p) = resposta.hover_pos()
        && let Some(b) = bordas(p, caixa(c))
    {
        ui.ctx().set_cursor_icon(cursor(b));
    }
    if resposta.drag_stopped() {
        estado.arrasto = None;
    }

    let pintor = ui.painter();
    // A light gray under the picture, for its transparent parts.
    pintor.rect_filled(img, 0.0, Color32::from_gray(235));
    pintor.image(textura.id(), img, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    let k = caixa(c);
    let sombra = Color32::from_black_alpha(140);
    for r in [
        Rect::from_min_max(img.left_top(), pos2(img.right(), k.top())),
        Rect::from_min_max(pos2(img.left(), k.bottom()), img.right_bottom()),
        Rect::from_min_max(pos2(img.left(), k.top()), pos2(k.left(), k.bottom())),
        Rect::from_min_max(pos2(k.right(), k.top()), pos2(img.right(), k.bottom())),
    ] {
        if r.width() > 0.0 && r.height() > 0.0 {
            pintor.rect_filled(r, 0.0, sombra);
        }
    }
    let cor = ui.visuals().selection.bg_fill;
    pintor.rect_stroke(k, 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);
    pintor.rect_stroke(k, 0.0, Stroke::new(1.0, cor), StrokeKind::Outside);
    // The handles: the corners and the middles of the edges.
    for p in [
        k.left_top(),
        k.center_top(),
        k.right_top(),
        k.right_center(),
        k.right_bottom(),
        k.center_bottom(),
        k.left_bottom(),
        k.left_center(),
    ] {
        let pega = Rect::from_center_size(p, Vec2::splat(8.0));
        pintor.rect_filled(pega, 1.0, Color32::WHITE);
        pintor.rect_stroke(pega, 1.0, Stroke::new(1.0, cor), StrokeKind::Inside);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_pixeis_cortados_e_o_corte_exato() {
        let (px, exato) = pixeis([0.1, 0.25, 0.0, 0.5], [200, 100]);
        assert_eq!(px, [20, 25, 180, 25]);
        assert_eq!(exato, [0.1, 0.25, 0.0, 0.5]);
    }

    #[test]
    fn fica_sempre_um_pixel() {
        let (px, _) = pixeis([0.6, 0.0, 0.6, 0.0], [10, 10]);
        assert_eq!((px[2], px[3]), (1, 10));
    }
}
