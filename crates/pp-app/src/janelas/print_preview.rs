//! `PrintPreviewDialog` with `PrintPageViewer` and `RecordedPageDrawing`: the pages recorded by a `RecordingPrintTarget`.
//! A toolbar (first, previous, "Page X of Y", next, last; "Fit Page", the zoom and a logarithmic zoom slider from 10 % to
//! 1000 %), the thumbnails of the pages on the left and the current page in a viewer with pan and zoom on the right.
//! PageUp and PageDown change the page.
//!
//! The page is a white sheet with a drop shadow on a grey background that surrounds it by 8 mm (`RecordedPageDrawing`); a
//! zoom of 100 % is the actual size (96 points per inch). The background, the shadow and the outline are painted by egui;
//! the contents of the sheet are drawn by the recording of the page on an offscreen Skia bitmap, on a helper thread (the
//! view never waits for a drawing), and shown as a picture of the visible part of the sheet; while a new drawing is
//! being made the last picture stays where it was, scaled by the new view. "Fit Page" stays in effect (it is made again
//! when the viewer or the page changes) until the user zooms in another way.

use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use egui::{
    Color32, Key, PointerButton, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
    Vec2, pos2, vec2,
};
use pp_app_core::dialogs::PrintPreviewDialogViewModel;
use pp_core::recording_print_target::RecordedPrintPage;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use pp_graphics::graphics_target::{BitmapGraphicsTarget, GraphicsTarget};
use pp_skia::graphics_target::SkiaBitmapGraphicsTarget;
use pp_ui::controlos::{Estado as EstadoControlo, EstiloBotao, anotar, botao, deslizador, dica, pintar_botao};
use pp_ui::tema::{Cores, metricas};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// Millimetres per hundredth of an inch (`RecordedPageDrawing.MmPerHundredth`).
const MM_POR_CENTESIMO: f32 = 0.254;
/// The grey background around the paper, in hundredths of an inch (`PaperMarginMm` is 8 mm).
const MARGEM: f32 = 8.0 / MM_POR_CENTESIMO;
/// The offset of the drop shadow (`ShadowOffsetMm` is 1.2 mm), in hundredths of an inch.
const SOMBRA: f32 = 1.2 / MM_POR_CENTESIMO;
/// Points of the screen per hundredth of an inch at 100 % (actual size at 96 dpi).
const PONTOS_POR_CENTESIMO: f32 = 0.96;
/// The range of the zoom (the zoom slider runs from 10 % to 1000 %).
const ZOOM_MIN: f32 = 0.1;
const ZOOM_MAX: f32 = 10.0;
/// The side of the square of a thumbnail (`ThumbnailSize`), the offset of its shadow and the height of a row of the list.
const LADO_MINIATURA: f32 = 110.0;
const SOMBRA_MINIATURA: f32 = 2.0;
const ALTURA_LINHA: f32 = 140.0;
/// The picture of the page is drawn with twice the pixels that it covers (the hairlines of the map are thinner than a pixel)
/// and the screen scales it down.
const SUPERAMOSTRAGEM: f32 = 2.0;
/// The largest side of the picture of the page, in pixels.
const MAXIMO_PIXEIS: f32 = 4096.0;

const FUNDO: Color32 = Color32::from_rgb(0xC8, 0xC8, 0xC8);
const CONTORNO: Color32 = Color32::from_rgb(0x90, 0x90, 0x90);

/// What a picture shows: the page and the part of the sheet (hundredths of an inch, in sixteenths) at a size in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Chave {
    pagina: usize,
    regiao: [i32; 4],
    pixeis: [i32; 2],
}

/// A picture of a part of a sheet that is on a texture.
struct Imagem {
    chave: Chave,
    regiao: Rect,
    textura: TextureHandle,
}

type Resultado = (Chave, Option<egui::ColorImage>);

/// The state of the viewer and of the thumbnails, kept between frames.
struct Local {
    /// Points of the screen per hundredth of an inch (0 before the first frame).
    escala: f32,
    /// The centre of the view, in hundredths of an inch from the top left corner of the paper.
    centro: Vec2,
    /// "Fit Page" is in effect.
    ajuste: bool,
    /// The page that the viewer shows (-1 before the first frame).
    pagina: i32,
    imagem: Option<Imagem>,
    pendente: Option<Chave>,
    envio: Sender<Resultado>,
    rececao: Receiver<Resultado>,
    miniaturas: HashMap<usize, TextureHandle>,
    pedidas: HashSet<usize>,
    envio_miniaturas: Sender<(usize, Option<egui::ColorImage>)>,
    rececao_miniaturas: Receiver<(usize, Option<egui::ColorImage>)>,
}

impl Default for Local {
    fn default() -> Self {
        let (envio, rececao) = channel();
        let (envio_miniaturas, rececao_miniaturas) = channel();
        Local {
            escala: 0.0,
            centro: Vec2::ZERO,
            ajuste: true,
            pagina: -1,
            imagem: None,
            pendente: None,
            envio,
            rececao,
            miniaturas: HashMap::new(),
            pedidas: HashSet::new(),
            envio_miniaturas,
            rececao_miniaturas,
        }
    }
}

/// Draws the part `regiao` of the sheet of a page (hundredths of an inch, y downward) on a bitmap of `w` by `h` pixels
/// (`RecordedPageDrawing.DrawPageContents`: white paper, anti-aliased). The colors are converted with the SWOP profile, as
/// the map viewer does (in C# the caller gives it for the CMYK model); the simple OCAD formula (the default of the Skia
/// back end) gives lighter, neon-like colors that differ from the map on the screen.
pub fn desenhar_pagina(pagina: &RecordedPrintPage, regiao: Rect, w: i32, h: i32) -> Option<egui::ColorImage> {
    let area = RectangleF::new(regiao.min.x, regiao.min.y, regiao.width(), regiao.height());
    let mut alvo = SkiaBitmapGraphicsTarget::new(
        w,
        h,
        false,
        Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0)),
        area,
        false,
        Some(pp_core::swop_color_converter::SwopColorConverter::instance()),
        1.0,
    )
    .ok()?;
    alvo.push_anti_aliasing(true).ok()?;
    pagina.draw(&mut alvo).ok()?;
    alvo.pop_anti_aliasing().ok()?;
    let bitmap = alvo.finish_bitmap().ok()?;
    let mut png = Vec::new();
    bitmap.write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100).ok()?;
    crate::menus::descodificar_png(&png)
}

/// The sheet of a page, in hundredths of an inch.
fn papel(pagina: &RecordedPrintPage) -> Rect {
    let t = pagina.paper_size().size_in_hundredths();
    Rect::from_min_size(Pos2::ZERO, vec2(t.width, t.height))
}

fn quantizar(r: Rect) -> [i32; 4] {
    [
        (r.min.x * 16.0).floor() as i32,
        (r.min.y * 16.0).floor() as i32,
        (r.max.x * 16.0).ceil() as i32,
        (r.max.y * 16.0).ceil() as i32,
    ]
}

/// A toolbar button with a drawn icon (`Button.toolbarIcon`): `pontos` are the vertices of a glyph in a 10 by 10 box.
fn botao_glifo(ui: &mut Ui, nome: &str, ativo: bool, glifos: &[&[(f32, f32)]]) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(30.0, metricas::ALTURA_CONTROLO), Sense::click());
    anotar(ui, nome, rect);
    let estado = if ativo { EstadoControlo::de(&r) } else { EstadoControlo::Inativo };
    let c = *Cores::do_ui(ui);
    pintar_botao(ui.painter(), rect, "", EstiloBotao::Normal, estado, r.has_focus(), &c);
    let cor = if ativo { c.button_fg } else { c.button_disabled_fg };
    let origem = rect.center() - vec2(5.0, 5.0);
    for g in glifos {
        let pontos: Vec<Pos2> = g.iter().map(|(x, y)| origem + vec2(*x, *y)).collect();
        ui.painter().add(egui::Shape::convex_polygon(pontos, cor, Stroke::NONE));
    }
    dica(ui, r.clone(), nome);
    ativo && r.clicked()
}

/// The view; `Some(true)` when the dialog is closed with Close.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PrintPreviewDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("PrintPreviewDialog_Text", "Print Preview"), 0.0);
    let ecra = ui.ctx().content_rect();
    let largura = (ecra.width() - 80.0).clamp(500.0, 900.0);
    let altura = (ecra.height() - 100.0).clamp(400.0, 700.0);
    ui.set_width(largura);
    let local = est.local::<Local>();

    // PageUp and PageDown (`Window.KeyBindings`).
    if ui.input(|i| i.key_pressed(Key::PageUp)) {
        vm.previous_page();
    }
    if ui.input(|i| i.key_pressed(Key::PageDown)) {
        vm.next_page();
    }

    barra(ui, vm, local, largura);
    ui.add_space(8.0);
    let area = altura - 100.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.allocate_ui(vec2(170.0, area), |ui| miniaturas(ui, vm, local, srv, area));
        ui.allocate_ui(vec2(largura - 176.0, area), |ui| {
            visualizador(ui, vm, local, srv, vec2(largura - 178.0, area - 2.0))
        });
    });
    ui.add_space(12.0);
    let mut fim = super::botao_a_direita(ui, crate::t("CloseButton", "Close"), EstiloBotao::Primario).then_some(true);
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
        fim = Some(true);
    }
    fim
}

/// The toolbar: the navigation of the pages on the left, the zoom on the right.
fn barra(ui: &mut Ui, vm: &mut PrintPreviewDialogViewModel, l: &mut Local, largura: f32) {
    ui.allocate_ui_with_layout(
        vec2(largura, metricas::ALTURA_CONTROLO),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let recuar = vm.can_go_back();
            let avancar = vm.can_go_forward();
            if botao_glifo(
                ui,
                crate::t("PrintPreviewDialog_firstPageButton_ToolTip", "First page"),
                recuar,
                &[&[(0.0, 0.0), (2.0, 0.0), (2.0, 10.0), (0.0, 10.0)], &[(10.0, 0.0), (3.0, 5.0), (10.0, 10.0)]],
            ) {
                vm.first_page();
            }
            if botao_glifo(
                ui,
                crate::t("PrintPreviewDialog_previousPageButton_ToolTip", "Previous page"),
                recuar,
                &[&[(9.0, 0.0), (1.0, 5.0), (9.0, 10.0)]],
            ) {
                vm.previous_page();
            }
            let (rect, _) = ui.allocate_exact_size(vec2(96.0, metricas::ALTURA_CONTROLO), Sense::hover());
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                crate::t("PrintPreviewDialog_pageNumberLabel_Text", "Page {0} of {1}")
                    .replace("{0}", &vm.current_page_number().to_string())
                    .replace("{1}", &vm.page_count().to_string()),
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            );
            if botao_glifo(
                ui,
                crate::t("PrintPreviewDialog_nextPageButton_ToolTip", "Next page"),
                avancar,
                &[&[(1.0, 0.0), (9.0, 5.0), (1.0, 10.0)]],
            ) {
                vm.next_page();
            }
            if botao_glifo(
                ui,
                crate::t("PrintPreviewDialog_lastPageButton_ToolTip", "Last page"),
                avancar,
                &[&[(0.0, 0.0), (7.0, 5.0), (0.0, 10.0)], &[(8.0, 0.0), (10.0, 0.0), (10.0, 10.0), (8.0, 10.0)]],
            ) {
                vm.last_page();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(vm.has_pages(), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let zoom = (l.escala / PONTOS_POR_CENTESIMO).clamp(ZOOM_MIN, ZOOM_MAX);
                    let mut v = ((zoom.log10() - ZOOM_MIN.log10()) / (ZOOM_MAX.log10() - ZOOM_MIN.log10()) * 100.0)
                        .clamp(0.0, 100.0);
                    if deslizador(ui, &mut v, 0.0..=100.0, 140.0, 12.0).changed() && l.escala > 0.0 {
                        let novo = 10f32.powf(ZOOM_MIN.log10() + v / 100.0 * (ZOOM_MAX.log10() - ZOOM_MIN.log10()));
                        l.escala = novo * PONTOS_POR_CENTESIMO;
                        l.ajuste = false;
                    }
                    let (rect, _) = ui.allocate_exact_size(vec2(48.0, metricas::ALTURA_CONTROLO), Sense::hover());
                    ui.painter().text(
                        rect.right_center(),
                        egui::Align2::RIGHT_CENTER,
                        format!("{:.0}%", l.escala / PONTOS_POR_CENTESIMO * 100.0),
                        egui::TextStyle::Body.resolve(ui.style()),
                        ui.visuals().text_color(),
                    );
                    if botao(ui, crate::t("PrintPreviewDialog_fitPageButton_Text", "Fit Page"), EstiloBotao::Normal)
                        .clicked()
                    {
                        l.ajuste = true;
                    }
                });
            });
        },
    );
}

/// The list of thumbnails (`RecordedPageThumbnail`): only the rows that are shown ask for their picture.
fn miniaturas(ui: &mut Ui, vm: &mut PrintPreviewDialogViewModel, l: &mut Local, srv: &Arc<ServicoDialogos>, area: f32) {
    while let Ok((k, imagem)) = l.rececao_miniaturas.try_recv() {
        if let Some(imagem) = imagem {
            let textura = ui.ctx().load_texture(format!("pp-miniatura-{k}"), imagem, TextureOptions::LINEAR);
            l.miniaturas.insert(k, textura);
        }
    }
    let n = vm.page_count().max(0) as usize;
    let atual = vm.current_page_index();
    let mut escolhida = None;
    let ppp = ui.ctx().pixels_per_point();
    let (moldura, _) = ui.allocate_exact_size(vec2(170.0, area), Sense::hover());
    ui.painter().rect_filled(moldura, 3.0, ui.visuals().extreme_bg_color);
    ui.painter().rect_stroke(
        moldura,
        3.0,
        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        StrokeKind::Inside,
    );
    let mut filho = ui.new_child(
        egui::UiBuilder::new().max_rect(moldura.shrink(1.0)).layout(egui::Layout::top_down(egui::Align::Min)),
    );
    ScrollArea::vertical().id_salt("thumbnailList").auto_shrink([false, false]).show_rows(
        &mut filho,
        ALTURA_LINHA,
        n,
        |ui, linhas| {
            for k in linhas {
                let (linha, resposta) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ALTURA_LINHA), Sense::click());
                anotar(ui, &format!("Page {}", k + 1), linha);
                if k as i32 == atual {
                    ui.painter().rect_filled(linha, 3.0, ui.visuals().selection.bg_fill);
                } else if resposta.hovered() {
                    ui.painter().rect_filled(linha, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                if resposta.clicked() {
                    escolhida = Some(k);
                }
                let Some(pagina) = vm.pages().get(k) else { continue };
                let quadrado = Rect::from_center_size(linha.center() - vec2(0.0, 8.0), Vec2::splat(LADO_MINIATURA));
                let papel_pagina = papel(pagina);
                let disponivel = LADO_MINIATURA - SOMBRA_MINIATURA - 1.0;
                let fator = (disponivel / papel_pagina.width()).min(disponivel / papel_pagina.height());
                let tamanho = papel_pagina.size() * fator;
                let folha =
                    Rect::from_center_size(quadrado.center() - vec2(SOMBRA_MINIATURA, SOMBRA_MINIATURA) / 2.0, tamanho);
                let p = ui.painter();
                p.rect_filled(folha.translate(Vec2::splat(SOMBRA_MINIATURA)), 0.0, Color32::from_black_alpha(0x50));
                p.rect_filled(folha, 0.0, Color32::WHITE);
                if let Some(textura) = l.miniaturas.get(&k) {
                    p.image(textura.id(), folha, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                } else if l.pedidas.insert(k) {
                    let pagina = pagina.clone();
                    let envio = l.envio_miniaturas.clone();
                    let servico = Arc::clone(srv);
                    let (w, h) = (
                        (tamanho.x * ppp * SUPERAMOSTRAGEM).ceil().max(1.0) as i32,
                        (tamanho.y * ppp * SUPERAMOSTRAGEM).ceil().max(1.0) as i32,
                    );
                    std::thread::spawn(move || {
                        let imagem = desenhar_pagina(&pagina, papel(&pagina), w, h);
                        let _ = envio.send((k, imagem));
                        servico.acordar();
                    });
                }
                ui.painter().rect_stroke(folha, 0.0, Stroke::new(1.0, CONTORNO), StrokeKind::Inside);
                ui.painter().text(
                    pos2(linha.center().x, linha.bottom() - 10.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{}", pagina.page_number()),
                    egui::TextStyle::Body.resolve(ui.style()),
                    ui.visuals().text_color(),
                );
            }
        },
    );
    if let Some(k) = escolhida {
        vm.set_current_page_index(k as i32);
    }
}

/// The viewer of the current page (`PrintPageViewer`).
fn visualizador(
    ui: &mut Ui,
    vm: &mut PrintPreviewDialogViewModel,
    l: &mut Local,
    srv: &Arc<ServicoDialogos>,
    tamanho: Vec2,
) {
    let (vp, resposta) = ui.allocate_exact_size(tamanho, Sense::click_and_drag());
    let pintor = ui.painter_at(vp);
    let borda = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let indice = vm.current_page_index();
    let Some(pagina) = vm.current_page().cloned() else {
        pintor.rect_filled(vp, 3.0, ui.visuals().panel_fill);
        pintor.text(
            vp.center(),
            egui::Align2::CENTER_CENTER,
            crate::t("PrintPreviewDialog_noPagesLabel_Text", "There are no pages to show."),
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().text_color(),
        );
        pintor.rect_stroke(vp, 3.0, Stroke::new(1.0, borda), StrokeKind::Inside);
        return;
    };
    let folha = papel(&pagina);
    let limites = folha.expand(MARGEM);
    let mudou_pagina = l.pagina != indice;
    if mudou_pagina {
        l.pagina = indice;
        l.imagem = None;
        l.pendente = None;
    }
    if l.escala <= 0.0 {
        l.escala = PONTOS_POR_CENTESIMO;
        l.ajuste = true;
    }

    // The mouse: the wheel zooms around the pointer, a drag pans.
    let ponteiro = resposta.hover_pos();
    let (roda, pinca) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
    let fator = if ponteiro.is_some() { (1.0 + 0.2 * roda / 50.0).max(0.1) * pinca } else { 1.0 };
    if (fator - 1.0).abs() > f32::EPSILON {
        let ancora = ponteiro.unwrap_or(vp.center());
        let antes = l.centro + (ancora - vp.center()) / l.escala;
        l.escala = (l.escala * fator).clamp(ZOOM_MIN * PONTOS_POR_CENTESIMO, ZOOM_MAX * PONTOS_POR_CENTESIMO);
        l.centro = antes - (ancora - vp.center()) / l.escala;
        l.ajuste = false;
    }
    if resposta.dragged_by(PointerButton::Primary) || resposta.dragged_by(PointerButton::Middle) {
        l.centro -= resposta.drag_delta() / l.escala;
    }

    // "Fit Page", and the view of a new page (its top).
    if l.ajuste {
        l.escala = (vp.width() / limites.width()).min(vp.height() / limites.height()).max(1e-4);
        l.centro = limites.center().to_vec2();
    } else if mudou_pagina {
        l.centro.y = limites.min.y + vp.height() / 2.0 / l.escala;
    }
    // The scrolling is constrained: the page cannot leave the view, and it is centred when it is smaller than the view.
    let metade = vp.size() / 2.0 / l.escala;
    l.centro.x = if limites.width() <= 2.0 * metade.x {
        limites.center().x
    } else {
        l.centro.x.clamp(limites.min.x + metade.x, limites.max.x - metade.x)
    };
    l.centro.y = if limites.height() <= 2.0 * metade.y {
        limites.center().y
    } else {
        l.centro.y.clamp(limites.min.y + metade.y, limites.max.y - metade.y)
    };

    let ecra = |p: Pos2| vp.center() + (p.to_vec2() - l.centro) * l.escala;
    let ecra_rect = |r: Rect| Rect::from_min_max(ecra(r.min), ecra(r.max));
    pintor.rect_filled(vp, 0.0, FUNDO);
    let folha_ecra = ecra_rect(folha);
    pintor.rect_filled(folha_ecra.translate(Vec2::splat(SOMBRA * l.escala)), 0.0, Color32::from_black_alpha(0x50));
    pintor.rect_filled(folha_ecra, 0.0, Color32::WHITE);

    // The picture of the visible part of the sheet.
    while let Ok((chave, imagem)) = l.rececao.try_recv() {
        if l.pendente == Some(chave) {
            l.pendente = None;
        }
        if let Some(imagem) = imagem
            && chave.pagina as i32 == indice
        {
            let r = Rect::from_min_max(
                pos2(chave.regiao[0] as f32 / 16.0, chave.regiao[1] as f32 / 16.0),
                pos2(chave.regiao[2] as f32 / 16.0, chave.regiao[3] as f32 / 16.0),
            );
            let textura = ui.ctx().load_texture("pp-pagina", imagem, TextureOptions::LINEAR);
            l.imagem = Some(Imagem { chave, regiao: r, textura });
        }
    }
    let visivel = Rect::from_min_max(
        (l.centro - vp.size() / 2.0 / l.escala).to_pos2(),
        (l.centro + vp.size() / 2.0 / l.escala).to_pos2(),
    )
    .intersect(folha);
    if visivel.is_positive() {
        let ppp = ui.ctx().pixels_per_point();
        let regiao = quantizar(visivel);
        let r = Rect::from_min_max(
            pos2(regiao[0] as f32 / 16.0, regiao[1] as f32 / 16.0),
            pos2(regiao[2] as f32 / 16.0, regiao[3] as f32 / 16.0),
        );
        let px = [
            (r.width() * l.escala * ppp * SUPERAMOSTRAGEM).ceil().clamp(1.0, MAXIMO_PIXEIS) as i32,
            (r.height() * l.escala * ppp * SUPERAMOSTRAGEM).ceil().clamp(1.0, MAXIMO_PIXEIS) as i32,
        ];
        let desejada = Chave { pagina: indice as usize, regiao, pixeis: px };
        let atual = l.imagem.as_ref().map(|i| i.chave);
        if atual != Some(desejada) && l.pendente.is_none() {
            l.pendente = Some(desejada);
            let envio = l.envio.clone();
            let servico = Arc::clone(srv);
            let pagina = pagina.clone();
            std::thread::spawn(move || {
                let imagem = desenhar_pagina(&pagina, r, px[0], px[1]);
                let _ = envio.send((desejada, imagem));
                servico.acordar();
            });
        }
        if l.pendente.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        }
    }
    if let Some(imagem) = &l.imagem {
        pintor.image(
            imagem.textura.id(),
            ecra_rect(imagem.regiao),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    pintor.rect_stroke(folha_ecra, 0.0, Stroke::new(1.0, CONTORNO), StrokeKind::Outside);
    pintor.rect_stroke(vp, 3.0, Stroke::new(1.0, borda), StrokeKind::Inside);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use pp_core::printing_abstractions::{PrintingPaperSize, PrintingTarget};
    use pp_core::recording_print_target::RecordingPrintTarget;
    use pp_core::swop_color_converter::SwopColorConverter;
    use pp_graphics::graphics_target::GraphicsKey;
    use pp_skia::bitmap::SkiaBitmapGraphicsLoader;

    /// The preview shows the colors of the map on the screen (SWOP), not those of the OCAD formula, which are lighter.
    #[test]
    fn the_preview_has_the_colors_of_the_map_on_the_screen() {
        let cyan = CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0);
        let mut target = RecordingPrintTarget::with_pdf_dpi(Arc::new(SkiaBitmapGraphicsLoader));
        target
            .print_page(1, &PrintingPaperSize::custom(100.0, 100.0), &mut |g| {
                let brush = GraphicsKey::new();
                g.create_solid_brush(brush, cyan)?;
                g.fill_rectangle(brush, RectangleF::new(0.0, 0.0, 100.0, 100.0))?;
                Ok(())
            })
            .unwrap();
        let page = &target.pages()[0];
        let image = desenhar_pagina(page, papel(page), 20, 20).unwrap();
        let screen = SwopColorConverter::instance().cmyk_to_rgb_color(cyan);
        assert_eq!(image[(10, 10)], Color32::from_rgb(screen.r, screen.g, screen.b));
    }
}
