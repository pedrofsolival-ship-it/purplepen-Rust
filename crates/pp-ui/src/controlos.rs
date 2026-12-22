//! Own controls in the Semi style: button (default, accent and toolbar), check box, radio button, slider, tab strip,
//! list item, tool tip, text field and data grid. Each control has a painting function that takes the state
//! explicitly (`pintar_*`), used by the live widget and by the gallery, which shows every state side by side.

use crate::tema::{Cores, fonte, fonte_media, fonte_negrito, metricas, tipografia};
use egui::{
    Align2, Area, Color32, CornerRadius, Frame, Id, Margin, Order, Painter, Pos2, Rect, Response, RichText, Role,
    Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

/// The text of a check box or radio button laid out in `rect` after the box: wrapped to the room left (a text that
/// fits stays on one line). Returns the galley, the top-left corner of the text and the middle height of its first
/// line, where the box goes.
fn texto_de_marca(p: &Painter, rect: Rect, texto: &str, cor: Color32) -> (Arc<egui::Galley>, Pos2, f32) {
    let x = rect.min.x + metricas::LADO_CAIXA + metricas::ESPACO_TEXTO;
    let largura = (rect.max.x - x + 1.0).max(1.0);
    let g = p.layout(texto.to_string(), fonte(tipografia::COMPACTO), cor, largura);
    let topo = rect.center().y - g.size().y / 2.0;
    let primeira = g.rows.first().map_or(g.size().y, |r| r.rect().height());
    (g.clone(), pos2(x, topo), topo + primeira / 2.0)
}

/// Visual state of a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Estado {
    /// At rest.
    Normal,
    /// Pointer over the control (`:pointerover`).
    Sobre,
    /// Pressed (`:pressed`).
    Premido,
    /// Disabled (`:disabled`).
    Inativo,
}

impl Estado {
    /// The state of a response.
    pub fn de(r: &Response) -> Estado {
        if !r.enabled() {
            Estado::Inativo
        } else if r.is_pointer_button_down_on() {
            Estado::Premido
        } else if r.hovered() {
            Estado::Sobre
        } else {
            Estado::Normal
        }
    }
}

fn raio(r: f32) -> CornerRadius {
    CornerRadius::same(r.round() as u8)
}

/// Style of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstiloBotao {
    /// The default button (outline, transparent fill).
    Normal,
    /// The accent button of the dialogs (`IsDefault`), solid.
    Primario,
    /// The toolbar button (no border, hover fill).
    Barra,
}

/// Size of a button for a text.
pub fn tamanho_botao(ui: &Ui, texto: &str, estilo: EstiloBotao) -> Vec2 {
    let g = galley_do_botao(ui.painter(), texto, estilo, Color32::WHITE);
    let (px, py) = match estilo {
        EstiloBotao::Barra => (8.0, 2.0),
        _ => (metricas::PREENCHIMENTO_BOTAO, 0.0),
    };
    vec2(
        g.size().x + 2.0 * px,
        (g.size().y + 2.0 * py).max(if estilo == EstiloBotao::Barra { 24.0 } else { metricas::ALTURA_CONTROLO }),
    )
}

fn galley_do_botao(p: &Painter, texto: &str, estilo: EstiloBotao, cor: Color32) -> Arc<egui::Galley> {
    let f = if estilo == EstiloBotao::Barra { fonte(tipografia::BARRA) } else { fonte_media(tipografia::COMPACTO) };
    p.layout_no_wrap(texto.to_string(), f, cor)
}

/// Paints a button in a state; `foco` adds the focus ring.
pub fn pintar_botao(p: &Painter, rect: Rect, texto: &str, estilo: EstiloBotao, estado: Estado, foco: bool, c: &Cores) {
    let (fundo, borda, texto_cor) = match (estilo, estado) {
        (EstiloBotao::Normal, Estado::Normal) => (c.button_bg, c.button_border, c.button_fg),
        (EstiloBotao::Normal, Estado::Sobre) => (c.button_hover_bg, c.button_hover_border, c.button_fg),
        (EstiloBotao::Normal, Estado::Premido) => (c.button_pressed_bg, c.button_pressed_border, c.button_fg),
        (EstiloBotao::Normal, Estado::Inativo) => (c.button_bg, c.button_disabled_border, c.button_disabled_fg),
        (EstiloBotao::Primario, Estado::Normal) => (c.solid_bg, c.solid_bg, c.solid_fg),
        (EstiloBotao::Primario, Estado::Sobre) => (c.solid_hover_bg, c.solid_hover_bg, c.solid_fg),
        (EstiloBotao::Primario, Estado::Premido) => (c.solid_pressed_bg, c.solid_pressed_bg, c.solid_fg),
        (EstiloBotao::Primario, Estado::Inativo) => (c.primary_disabled, c.primary_disabled, c.solid_fg),
        (EstiloBotao::Barra, Estado::Normal) => (Color32::TRANSPARENT, Color32::TRANSPARENT, c.text),
        (EstiloBotao::Barra, Estado::Sobre) => (c.toolbar_hover_bg, Color32::TRANSPARENT, c.text),
        (EstiloBotao::Barra, Estado::Premido) => (c.pressed_bg, Color32::TRANSPARENT, c.text),
        (EstiloBotao::Barra, Estado::Inativo) => (Color32::TRANSPARENT, Color32::TRANSPARENT, c.text_disabled),
    };
    let r = raio(if estilo == EstiloBotao::Barra { metricas::RAIO_ITEM } else { metricas::RAIO_CONTROLO });
    p.rect(rect, r, fundo, Stroke::new(1.0, borda), StrokeKind::Inside);
    let g = galley_do_botao(p, texto, estilo, texto_cor);
    p.galley(rect.center() - g.size() / 2.0, g, texto_cor);
    if foco {
        p.rect_stroke(
            rect.expand(2.0),
            raio(metricas::RAIO_CONTROLO + 2.0),
            Stroke::new(1.5, c.focus_border),
            StrokeKind::Outside,
        );
    }
}

/// A button. Returns the response (`clicked()` when pressed).
pub fn botao(ui: &mut Ui, texto: &str, estilo: EstiloBotao) -> Response {
    let tam = tamanho_botao(ui, texto, estilo);
    let (rect, r) = ui.allocate_exact_size(tam, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), texto));
    anotar(ui, texto, rect);
    if ui.is_rect_visible(rect) {
        pintar_botao(ui.painter(), rect, texto, estilo, Estado::de(&r), r.has_focus(), Cores::do_ui(ui));
    }
    r.on_hover_cursor(egui::CursorIcon::Default)
}

/// A square toolbar button with an icon.
pub fn botao_icone(ui: &mut Ui, icone: crate::icones::Icone, lado: f32) -> Response {
    let tam = vec2(lado + 12.0, lado + 8.0);
    let (rect, r) = ui.allocate_exact_size(tam, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), icone.nome()));
    if ui.is_rect_visible(rect) {
        let c = Cores::do_ui(ui);
        let estado = Estado::de(&r);
        let fundo = match estado {
            Estado::Sobre => c.toolbar_hover_bg,
            Estado::Premido => c.pressed_bg,
            _ => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(rect, raio(metricas::RAIO_ITEM), fundo);
        let mut filho =
            ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(rect.center(), Vec2::splat(lado))));
        crate::icones::mostrar(&mut filho, icone, lado, estado != Estado::Inativo);
    }
    r
}

/// Paints a check box (`marcada`) in a state, with the label to its right.
pub fn pintar_caixa(p: &Painter, rect: Rect, texto: &str, marcada: bool, estado: Estado, foco: bool, c: &Cores) {
    let lado = metricas::LADO_CAIXA;
    let cor = if estado == Estado::Inativo { c.text_disabled } else { c.text };
    let (galeria, canto, meio) = texto_de_marca(p, rect, texto, cor);
    let caixa = Rect::from_min_size(pos2(rect.min.x, meio - lado / 2.0), Vec2::splat(lado));
    let (fundo, borda) = match (marcada, estado) {
        (true, Estado::Normal) => (c.check_bg, c.check_bg),
        (true, Estado::Sobre) => (c.check_hover_bg, c.check_hover_bg),
        (true, Estado::Premido) => (c.check_pressed_bg, c.check_pressed_bg),
        (true, Estado::Inativo) => (c.primary_disabled, c.primary_disabled),
        (false, Estado::Normal) => (Color32::TRANSPARENT, c.check_border),
        (false, Estado::Sobre | Estado::Premido) => (Color32::TRANSPARENT, c.check_hover_border),
        (false, Estado::Inativo) => (Color32::TRANSPARENT, c.button_disabled_border),
    };
    p.rect(caixa, raio(metricas::RAIO_CAIXA), fundo, Stroke::new(1.0, borda), StrokeKind::Inside);
    if marcada {
        let o = caixa.min;
        let pts = vec![o + vec2(3.8, 8.2), o + vec2(6.7, 11.0), o + vec2(12.2, 5.0)];
        p.add(egui::Shape::line(pts, Stroke::new(1.7, c.accent_on)));
    }
    if foco {
        p.rect_stroke(
            caixa.expand(2.0),
            raio(metricas::RAIO_CAIXA + 2.0),
            Stroke::new(1.5, c.focus_border),
            StrokeKind::Outside,
        );
    }
    p.galley(canto, galeria, cor);
}

/// The room of a check box or radio button. The text goes on one line; when it does not fit in the width left in a
/// layout that wraps (a narrow dialog), it wraps to that width, so that nothing is cut.
fn linha_com_texto(ui: &mut Ui, texto: &str) -> (Rect, Response) {
    let extra = metricas::LADO_CAIXA + metricas::ESPACO_TEXTO;
    let mut g = ui.painter().layout_no_wrap(texto.to_string(), fonte(tipografia::COMPACTO), Color32::WHITE);
    let livre = ui.available_width() - extra;
    if ui.wrap_mode() == egui::TextWrapMode::Wrap && livre.is_finite() && livre >= 80.0 && g.size().x > livre {
        g = ui.painter().layout(texto.to_string(), fonte(tipografia::COMPACTO), Color32::WHITE, livre);
    }
    let tam = vec2(extra + g.size().x, metricas::ALTURA_CONTROLO.max(g.size().y));
    ui.allocate_exact_size(tam, Sense::click())
}

/// A check box. Returns the response; `changed()` when toggled.
pub fn caixa_marcar(ui: &mut Ui, marcada: &mut bool, texto: &str) -> Response {
    let (rect, mut r) = linha_com_texto(ui, texto);
    if r.clicked() {
        *marcada = !*marcada;
        r.mark_changed();
    }
    let valor = *marcada;
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), valor, texto));
    anotar(ui, texto, rect);
    if ui.is_rect_visible(rect) {
        pintar_caixa(ui.painter(), rect, texto, valor, Estado::de(&r), r.has_focus(), Cores::do_ui(ui));
    }
    r
}

/// Paints a radio button.
pub fn pintar_opcao(p: &Painter, rect: Rect, texto: &str, escolhida: bool, estado: Estado, foco: bool, c: &Cores) {
    let lado = metricas::LADO_CAIXA;
    let cor = if estado == Estado::Inativo { c.text_disabled } else { c.text };
    let (galeria, canto, meio) = texto_de_marca(p, rect, texto, cor);
    let centro = pos2(rect.min.x + lado / 2.0, meio);
    let (fundo, borda) = match (escolhida, estado) {
        (true, Estado::Normal) => (c.check_bg, c.check_bg),
        (true, Estado::Sobre) => (c.check_hover_bg, c.check_hover_bg),
        (true, Estado::Premido) => (c.check_pressed_bg, c.check_pressed_bg),
        (true, Estado::Inativo) => (c.primary_disabled, c.primary_disabled),
        (false, Estado::Normal) => (Color32::TRANSPARENT, c.radio_uncheck_border),
        (false, Estado::Sobre | Estado::Premido) => (Color32::TRANSPARENT, c.radio_uncheck_hover_border),
        (false, Estado::Inativo) => (Color32::TRANSPARENT, c.button_disabled_border),
    };
    p.circle(centro, lado / 2.0 - 0.5, fundo, Stroke::new(1.0, borda));
    if escolhida {
        p.circle_filled(centro, metricas::PONTO_OPCAO / 2.0, c.accent_on);
    }
    if foco {
        p.circle_stroke(centro, lado / 2.0 + 2.0, Stroke::new(1.5, c.focus_border));
    }
    p.galley(canto, galeria, cor);
}

/// A radio button; returns the response (`clicked()` when chosen).
pub fn botao_opcao(ui: &mut Ui, escolhida: bool, texto: &str) -> Response {
    let (rect, r) = linha_com_texto(ui, texto);
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), escolhida, texto));
    anotar(ui, texto, rect);
    if ui.is_rect_visible(rect) {
        pintar_opcao(ui.painter(), rect, texto, escolhida, Estado::de(&r), r.has_focus(), Cores::do_ui(ui));
    }
    r
}

/// Paints a slider (`fraccao` 0 to 1) with the thumb of side `lado`.
pub fn pintar_deslizador(p: &Painter, rect: Rect, fraccao: f32, lado: f32, estado: Estado, foco: bool, c: &Cores) {
    let meio = rect.center().y;
    let pista = Rect::from_min_max(
        pos2(rect.min.x, meio - metricas::PISTA_DESLIZADOR / 2.0),
        pos2(rect.max.x, meio + metricas::PISTA_DESLIZADOR / 2.0),
    );
    let x = rect.min.x + lado / 2.0 + fraccao.clamp(0.0, 1.0) * (rect.width() - lado);
    let inativo = estado == Estado::Inativo;
    p.rect_filled(pista, raio(2.0), c.slider_track_bg);
    let cheia = Rect::from_min_max(pista.min, pos2(x, pista.max.y));
    p.rect_filled(cheia, raio(2.0), if inativo { c.primary_disabled } else { c.slider_track_fg });
    let borda = match estado {
        Estado::Normal => c.slider_thumb_border,
        Estado::Sobre => c.primary_hover,
        Estado::Premido => c.primary_active,
        Estado::Inativo => c.primary_disabled,
    };
    let raio_botao = lado / 2.0 - metricas::BORDA_BOTAO_DESLIZADOR / 2.0;
    p.circle(pos2(x, meio), raio_botao, c.slider_thumb_bg, Stroke::new(metricas::BORDA_BOTAO_DESLIZADOR, borda));
    if foco {
        p.circle_stroke(pos2(x, meio), lado / 2.0 + 2.0, Stroke::new(1.5, c.focus_border));
    }
}

/// A horizontal slider of the given width and thumb size (16 by default, 12 on the status bar).
pub fn deslizador(
    ui: &mut Ui,
    valor: &mut f32,
    intervalo: std::ops::RangeInclusive<f32>,
    largura: f32,
    lado: f32,
) -> Response {
    let (rect, mut r) = ui.allocate_exact_size(vec2(largura, lado.max(16.0)), Sense::click_and_drag());
    let (min, max) = (*intervalo.start(), *intervalo.end());
    if let Some(pos) = r.interact_pointer_pos()
        && (r.dragged() || r.clicked() || r.is_pointer_button_down_on())
    {
        let f = ((pos.x - rect.min.x - lado / 2.0) / (rect.width() - lado)).clamp(0.0, 1.0);
        let novo = min + f * (max - min);
        if (novo - *valor).abs() > f32::EPSILON {
            *valor = novo;
            r.mark_changed();
        }
    }
    let v = *valor;
    r.widget_info(|| WidgetInfo::slider(ui.is_enabled(), v as f64, ""));
    if ui.is_rect_visible(rect) {
        let f = if max > min { (v - min) / (max - min) } else { 0.0 };
        let estado = if r.dragged() { Estado::Premido } else { Estado::de(&r) };
        pintar_deslizador(ui.painter(), rect, f, lado, estado, r.has_focus(), Cores::do_ui(ui));
    }
    r
}

/// Paints one tab of a tab strip.
pub fn pintar_separador(p: &Painter, rect: Rect, texto: &str, escolhido: bool, estado: Estado, c: &Cores) {
    let (cor, f) = if escolhido {
        (c.tab_selected_fg, fonte_media(tipografia::COMPACTO))
    } else if estado == Estado::Sobre || estado == Estado::Premido {
        (c.tab_hover_fg, fonte(tipografia::COMPACTO))
    } else if estado == Estado::Inativo {
        (c.text_disabled, fonte(tipografia::COMPACTO))
    } else {
        (c.tab_fg, fonte(tipografia::COMPACTO))
    };
    p.text(rect.center() - vec2(0.0, 1.0), Align2::CENTER_CENTER, texto, f, cor);
    if escolhido {
        let linha = Rect::from_min_max(pos2(rect.min.x, rect.max.y - 2.0), rect.max);
        p.rect_filled(linha, raio(1.0), c.tab_pipe);
    }
}

/// A tab strip; returns the response of the strip (`changed()` when another tab is chosen).
pub fn separadores(ui: &mut Ui, escolhido: &mut usize, nomes: &[&str]) -> Response {
    let c = Cores::do_ui(ui);
    let (area, mut resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), metricas::ALTURA_CONTROLO + 4.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(area, 0.0, c.tab_strip_bg);
    p.rect_filled(
        Rect::from_min_max(pos2(area.min.x, area.max.y - metricas::SEPARADOR_LINHA), area.max),
        0.0,
        c.tab_separator,
    );
    let mut x = area.min.x + 2.0;
    for (i, nome) in nomes.iter().enumerate() {
        let g = p.layout_no_wrap((*nome).to_string(), fonte_media(tipografia::COMPACTO), c.text);
        let rect = Rect::from_min_size(
            pos2(x, area.min.y),
            vec2(g.size().x + 2.0 * metricas::SEPARADOR_PREENCHIMENTO.0, area.height()),
        );
        let r = ui.interact(rect, resp.id.with(i), Sense::click());
        if r.clicked() && *escolhido != i {
            *escolhido = i;
            resp.mark_changed();
        }
        pintar_separador(&p, rect, nome, *escolhido == i, Estado::de(&r), c);
        x = rect.max.x;
    }
    resp
}

/// Paints a list, tree or menu item (selected or not) in a state.
pub fn pintar_item(p: &Painter, rect: Rect, texto: &str, escolhido: bool, estado: Estado, c: &Cores) {
    pintar_item_cor(p, rect, texto, escolhido, estado, c, None);
}

/// Paints a list item whose text has its own color when it is not selected (`None`: the color of the theme).
pub fn pintar_item_cor(
    p: &Painter,
    rect: Rect,
    texto: &str,
    escolhido: bool,
    estado: Estado,
    c: &Cores,
    cor_texto: Option<Color32>,
) {
    let fundo = match (escolhido, estado) {
        (true, Estado::Sobre | Estado::Premido) => c.list_selected_hover_bg,
        (true, _) => c.list_selected_bg,
        (false, Estado::Sobre) => c.list_hover_bg,
        (false, Estado::Premido) => c.pressed_bg,
        (false, _) => Color32::TRANSPARENT,
    };
    p.rect_filled(rect, raio(metricas::RAIO_ITEM), fundo);
    let cor = match (escolhido, estado) {
        (_, Estado::Inativo) => c.text_disabled,
        (true, _) => c.list_selected_fg,
        _ => cor_texto.unwrap_or(c.text),
    };
    p.text(
        pos2(rect.min.x + metricas::ITEM_LISTA.0, rect.center().y),
        Align2::LEFT_CENTER,
        texto,
        fonte(tipografia::COMPACTO),
        cor,
    );
}

/// A list box item that fills the width; `recuo` indents it (tree level times 20).
pub fn item_lista(ui: &mut Ui, escolhido: bool, texto: &str, recuo: f32) -> Response {
    item_lista_cor(ui, escolhido, texto, recuo, None)
}

/// A list box item like [`item_lista`], whose text is red (`ErrorForeground`) when `erro` and it is not selected
/// (the codes without a punch pattern).
pub fn item_lista_erro(ui: &mut Ui, escolhido: bool, texto: &str, recuo: f32, erro: bool) -> Response {
    let cor = erro.then(|| Cores::do_ui(ui).error_fg);
    item_lista_cor(ui, escolhido, texto, recuo, cor)
}

fn item_lista_cor(ui: &mut Ui, escolhido: bool, texto: &str, recuo: f32, cor: Option<Color32>) -> Response {
    let h = ui.painter().layout_no_wrap(texto.to_string(), fonte(tipografia::COMPACTO), Color32::WHITE).size().y
        + 2.0 * metricas::ITEM_LISTA.1;
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), h.max(20.0)), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::ListItem, ui.is_enabled(), escolhido, texto));
    anotar(ui, texto, rect);
    if ui.is_rect_visible(rect) {
        let mut area = rect;
        area.min.x += recuo;
        pintar_item_cor(ui.painter(), area, texto, escolhido, Estado::de(&r), Cores::do_ui(ui), cor);
    }
    r
}

/// Paints the tool tip (dark in both modes) with its text at `pos`.
pub fn pintar_dica(ui: &mut Ui, id: Id, pos: Pos2, texto: &str) {
    Area::new(id).order(Order::Tooltip).fixed_pos(pos).interactable(false).constrain(true).show(ui.ctx(), |ui| {
        quadro_dica(ui, texto);
    });
}

/// The tool tip box (dark in both modes), laid out in `ui`: used by the live tool tip and by the gallery.
pub fn quadro_dica(ui: &mut Ui, texto: &str) {
    let c = *Cores::do_ui(ui);
    {
        Frame::new()
            .fill(c.tooltip_bg)
            .stroke(Stroke::new(1.0, c.tooltip_border))
            .corner_radius(raio(metricas::RAIO_CONTROLO))
            .inner_margin(Margin::symmetric(metricas::DICA_PREENCHIMENTO.0 as i8, metricas::DICA_PREENCHIMENTO.1 as i8))
            .show(ui, |ui| {
                ui.set_max_width(metricas::DICA_LARGURA_MAXIMA);
                ui.label(RichText::new(texto).color(c.tooltip_fg).font(fonte(tipografia::COMPACTO)));
            });
    }
}

/// Shows the tool tip of `resp` after 0.4 s of hovering, with the Semi look. Returns `resp` for chaining.
pub fn dica(ui: &mut Ui, resp: Response, texto: &str) -> Response {
    let chave = resp.id.with("dica-inicio");
    if resp.hovered() {
        let agora = ui.input(|i| i.time);
        let inicio = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(chave, || agora));
        if agora - inicio >= 0.4 {
            let pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(resp.rect.center_bottom()) + vec2(8.0, 18.0);
            pintar_dica(ui, resp.id.with("dica"), pos, texto);
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    } else {
        ui.data_mut(|d| d.remove::<f64>(chave));
    }
    resp
}

/// Paints the frame of a text field in a state (`foco`: the focus border).
pub fn pintar_campo(p: &Painter, rect: Rect, estado: Estado, foco: bool, erro: bool, c: &Cores) {
    let (fundo, borda) = if erro {
        (c.error_box_bg, c.danger)
    } else if foco {
        (c.text_box_hover_bg, c.text_box_focus_border)
    } else {
        match estado {
            Estado::Sobre | Estado::Premido => (c.text_box_hover_bg, c.text_box_hover_border),
            Estado::Inativo => (c.text_box_bg, c.button_disabled_border),
            Estado::Normal => (c.text_box_bg, c.text_box_border),
        }
    };
    p.rect(rect, raio(metricas::RAIO_CONTROLO), fundo, Stroke::new(1.0, borda), StrokeKind::Inside);
}

/// A single line text field with the Semi frame. `sal` identifies it between frames.
pub fn campo_texto(
    ui: &mut Ui,
    sal: impl egui::AsIdSalt,
    texto: &mut String,
    largura: f32,
    dica_vazio: &str,
) -> Response {
    let chave = format!("campo:{}", format!("{sal:?}").trim_matches('"'));
    let id = ui.scope_id().with(sal);
    let (rect, _) = ui.allocate_exact_size(vec2(largura, metricas::ALTURA_CONTROLO), Sense::hover());
    anotar(ui, &chave, rect);
    let c = *Cores::do_ui(ui);
    let foco = ui.memory(|m| m.has_focus(id));
    let estado = if !ui.is_enabled() {
        Estado::Inativo
    } else if ui.rect_contains_pointer(rect) {
        Estado::Sobre
    } else {
        Estado::Normal
    };
    pintar_campo(ui.painter(), rect, estado, foco, false, &c);
    let edit = TextEdit::singleline(texto)
        .id(id)
        .frame(Frame::NONE.inner_margin(Margin::symmetric(8, 4)))
        .hint_text(RichText::new(dica_vazio).color(c.placeholder))
        .font(fonte(tipografia::COMPACTO))
        .desired_width(largura);
    let r = ui.put(rect, edit);
    // The frame is painted again over the field: the border stays visible whatever the text edit paints.
    let foco_agora = r.has_focus();
    ui.painter().rect_stroke(
        rect,
        raio(metricas::RAIO_CONTROLO),
        Stroke::new(
            1.0,
            if foco_agora {
                c.text_box_focus_border
            } else if estado == Estado::Sobre {
                c.text_box_hover_border
            } else {
                c.text_box_border
            },
        ),
        StrokeKind::Inside,
    );
    r
}

/// A data grid with a header and rows (not virtualized: for the lists of the dialogs). `larguras` are the column
/// widths; `escolhida` the selected row. Returns true when the selection changed.
pub fn grelha(
    ui: &mut Ui,
    sal: impl egui::AsIdSalt,
    colunas: &[(&str, f32)],
    linhas: &[Vec<String>],
    escolhida: &mut Option<usize>,
) -> bool {
    let c = *Cores::do_ui(ui);
    let id = ui.scope_id().with(sal);
    let largura: f32 = colunas.iter().map(|c| c.1).sum();
    let mut mudou = false;
    // The application sets RowHeight and ColumnHeaderHeight to 24 and GridLinesVisibility to All (ChangeAllCodesDialog);
    // the header is transparent with a semi-bold text, the cell text has a margin of 16 (Semi DataGrid theme).
    let (cab, _) = ui.allocate_exact_size(vec2(largura, metricas::LINHA_GRELHA), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(Rect::from_min_max(pos2(cab.min.x, cab.max.y - 1.0), cab.max), 0.0, c.border);
    let mut x = cab.min.x;
    for (nome, l) in colunas {
        if x > cab.min.x {
            p.rect_filled(Rect::from_min_max(pos2(x - 1.0, cab.min.y), pos2(x, cab.max.y)), 0.0, c.border);
        }
        p.text(
            pos2(x + metricas::MARGEM_CELULA, cab.center().y),
            Align2::LEFT_CENTER,
            *nome,
            fonte_negrito(tipografia::COMPACTO),
            c.text,
        );
        x += l;
    }
    for (i, linha) in linhas.iter().enumerate() {
        let (rect, r) = ui.allocate_exact_size(vec2(largura, metricas::LINHA_GRELHA), Sense::click());
        let r = ui.interact(rect, id.with(i), Sense::click()).union(r);
        if r.clicked() {
            *escolhida = Some(i);
            mudou = true;
        }
        let sel = *escolhida == Some(i);
        let fundo = if sel {
            if r.hovered() { c.list_selected_hover_bg } else { c.list_selected_bg }
        } else if r.hovered() {
            c.list_hover_bg
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, 0.0, fundo);
        p.rect_filled(Rect::from_min_max(pos2(rect.min.x, rect.max.y - 1.0), rect.max), 0.0, c.border);
        let mut x = rect.min.x;
        for k in 1..colunas.len() {
            let xv = rect.min.x + colunas[..k].iter().map(|c| c.1).sum::<f32>();
            p.rect_filled(Rect::from_min_max(pos2(xv - 1.0, rect.min.y), pos2(xv, rect.max.y)), 0.0, c.border);
        }
        for ((_, l), celula) in colunas.iter().zip(linha) {
            let clip = p.with_clip_rect(Rect::from_min_max(pos2(x, rect.min.y), pos2(x + l, rect.max.y)));
            clip.text(
                pos2(x + metricas::MARGEM_CELULA, rect.center().y),
                Align2::LEFT_CENTER,
                celula,
                fonte(tipografia::COMPACTO),
                if sel { c.list_selected_fg } else { c.text },
            );
            x += l;
        }
    }
    mudou
}

/// Paints the help button (`HelpButton` of `App.axaml`: a ring around a question mark, 26 px at its design size) in a
/// state; the colors are those of its control theme (`:pointerover`, `:pressed`, `:disabled`).
pub fn pintar_ajuda(p: &Painter, rect: Rect, estado: Estado, c: &Cores) {
    let (fg, bg) = match estado {
        Estado::Normal => (c.primary, c.input_active_bg),
        Estado::Sobre => (c.primary_hover, c.menu_hover_bg),
        Estado::Premido => (c.primary_active, c.primary_light),
        Estado::Inativo => (c.text_disabled, c.input_active_bg),
    };
    let k = rect.width() / 26.0;
    let pt = |x: f32, y: f32| rect.min + vec2(x, y) * k;
    p.circle(pt(13.0, 13.0), 12.14 * k, bg, Stroke::new(1.72 * k, fg));
    // The hook and the stem of the question mark (stroke 2.0, round caps and joins).
    let pts: Vec<Pos2> = crate::svg_path::ler("M 9.91,10.39 A 3.09,3.09 0 1 1 13,13.48 L 13,15.61")
        .unwrap_or_default()
        .into_iter()
        .flat_map(|s| s.pontos)
        .map(|(x, y)| pt(x as f32, y as f32))
        .collect();
    for q in [pts.first(), pts.last()].into_iter().flatten() {
        p.circle_filled(*q, k, fg);
    }
    p.add(egui::Shape::line(pts, Stroke::new(2.0 * k, fg)));
    p.circle_filled(pt(13.0, 18.4), k, fg);
}

/// The help button, 26 x 26 (`HelpButton` control theme). Returns the response.
pub fn botao_ajuda(ui: &mut Ui) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "?"));
    anotar(ui, "?", rect);
    if ui.is_rect_visible(rect) {
        pintar_ajuda(ui.painter(), rect, Estado::de(&r), Cores::do_ui(ui));
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------------------------------------------------------------------------------------------------------------------
// Observation of the controls (for the tests without window) and the editable data grid (batch 5.5b)
// ---------------------------------------------------------------------------------------------------------------------

/// Turns on (or off) the recording of the rectangle of each button, check box, radio button, list item and text field
/// drawn in this context, under its text (the tests without window click on them through [`rect_de`]).
pub fn observar(ctx: &egui::Context, ligado: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("pp-observar"), ligado));
}

/// The key under which a text field is recorded: `campo:` and its salt.
pub fn chave_campo(sal: &str) -> String {
    format!("campo:{sal}")
}

/// The rectangle recorded for a control in the last frame in which it was drawn (see [`observar`]).
pub fn rect_de(ctx: &egui::Context, texto: &str) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(Id::unique(("pp-rect", texto.to_string()))))
}

/// Forgets the rectangle recorded for a control, so that [`rect_de`] only finds it again if the next frame draws it
/// enabled (the tests wait for a control that is drawn and enabled in the last frame; batch 5.7-2c, M8).
pub fn esquecer_rect(ctx: &egui::Context, texto: &str) {
    ctx.data_mut(|d| d.remove::<Rect>(Id::unique(("pp-rect", texto.to_string()))));
}

/// Records the rectangle of a control under a name (see [`observar`]); a view of another crate can record its own.
pub fn anotar(ui: &Ui, texto: &str, rect: Rect) {
    let ligado = ui.ctx().data(|d| d.get_temp::<bool>(Id::unique("pp-observar"))).unwrap_or(false);
    if ligado && ui.is_enabled() {
        ui.ctx().data_mut(|d| d.insert_temp(Id::unique(("pp-rect", texto.to_string())), rect));
    }
}

/// An editable data grid with a header (the tables of "change all codes", "course load" and "leg assignments"; also
/// for the dialogs of batch 5.5c). `colunas` are the title, the width and whether the cells of the column are
/// edited in place (a text box in the cell, as the cell editor of the `DataGrid` of Avalonia); `linhas` are the texts,
/// edited in place; `fundos` the optional background of each row; `escolhida` the selected row, which follows the
/// focus. Returns true when a text changed.
pub fn grelha_editavel(
    ui: &mut Ui,
    sal: impl egui::AsIdSalt,
    colunas: &[(&str, f32, bool)],
    linhas: &mut [Vec<String>],
    fundos: &[Option<Color32>],
    escolhida: &mut Option<usize>,
) -> bool {
    let c = *Cores::do_ui(ui);
    let id = ui.scope_id().with(sal);
    let largura: f32 = colunas.iter().map(|c| c.1).sum();
    let mut mudou = false;
    let (cab, _) = ui.allocate_exact_size(vec2(largura, metricas::LINHA_GRELHA), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(Rect::from_min_max(pos2(cab.min.x, cab.max.y - 1.0), cab.max), 0.0, c.border);
    let mut x = cab.min.x;
    for (nome, l, _) in colunas {
        if x > cab.min.x {
            p.rect_filled(Rect::from_min_max(pos2(x - 1.0, cab.min.y), pos2(x, cab.max.y)), 0.0, c.border);
        }
        p.text(
            pos2(x + metricas::MARGEM_CELULA, cab.center().y),
            Align2::LEFT_CENTER,
            *nome,
            fonte_negrito(tipografia::COMPACTO),
            c.text,
        );
        x += l;
    }
    for (i, linha_i) in linhas.iter_mut().enumerate() {
        let (rect, r) = ui.allocate_exact_size(vec2(largura, metricas::LINHA_GRELHA), Sense::click());
        if r.clicked() {
            *escolhida = Some(i);
        }
        let sel = *escolhida == Some(i);
        let fundo = match fundos.get(i).copied().flatten() {
            Some(f) if !sel => f,
            _ if sel => c.list_selected_bg,
            _ => Color32::TRANSPARENT,
        };
        p.rect_filled(rect, 0.0, fundo);
        p.rect_filled(Rect::from_min_max(pos2(rect.min.x, rect.max.y - 1.0), rect.max), 0.0, c.border);
        let mut x = rect.min.x;
        for (k, (_, l, editavel)) in colunas.iter().enumerate() {
            if k > 0 {
                p.rect_filled(Rect::from_min_max(pos2(x - 1.0, rect.min.y), pos2(x, rect.max.y)), 0.0, c.border);
            }
            let celula = Rect::from_min_max(pos2(x, rect.min.y), pos2(x + l, rect.max.y - 1.0));
            if let Some(texto) = linha_i.get_mut(k) {
                if *editavel {
                    let eid = id.with((i, k));
                    let edit = TextEdit::singleline(texto)
                        .id(eid)
                        .frame(Frame::NONE.inner_margin(Margin::symmetric((metricas::MARGEM_CELULA - 1.0) as i8, 2)))
                        .font(fonte(tipografia::COMPACTO))
                        .desired_width(*l);
                    let re = ui.put(celula, edit);
                    anotar(ui, &format!("celula:{i}:{k}"), celula);
                    if re.gained_focus() {
                        *escolhida = Some(i);
                    }
                    if re.changed() {
                        mudou = true;
                    }
                    if re.has_focus() || re.lost_focus() {
                        reservar_enter(ui.ctx());
                    }
                    if re.has_focus() {
                        p.rect_stroke(
                            celula.shrink(1.0),
                            0.0,
                            Stroke::new(1.0, c.text_box_focus_border),
                            StrokeKind::Inside,
                        );
                    }
                } else {
                    p.with_clip_rect(celula).text(
                        pos2(x + metricas::MARGEM_CELULA, rect.center().y),
                        Align2::LEFT_CENTER,
                        &*texto,
                        fonte(tipografia::COMPACTO),
                        if sel { c.list_selected_fg } else { c.text },
                    );
                }
            }
            x += l;
        }
    }
    mudou
}

/// A widget that uses the Enter key (a multi-line text box, the cell editor of a table) says so in the frame in which it
/// has the focus, so that the default button of a dialog does not take the same key press (`reservar_enter`).
pub fn reservar_enter(ctx: &egui::Context) {
    let passagem = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(Id::unique("pp-enter-reservado"), passagem));
}

/// True when a widget reserved the Enter key in this frame (see [`reservar_enter`]).
pub fn enter_reservado(ctx: &egui::Context) -> bool {
    let passagem = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(Id::unique("pp-enter-reservado"))) == Some(passagem)
}

/// The text shortened in the middle ("C:/Users/...folder/map.ocd") to fit in a width: a third of the characters kept is
/// its beginning and the rest its end, where the name of a file is. A text that fits is not changed.
fn encurtar_no_meio(p: &Painter, texto: &str, largura: f32) -> String {
    let cabe =
        |t: &str| p.layout_no_wrap(t.to_string(), fonte(tipografia::COMPACTO), Color32::WHITE).size().x <= largura;
    if cabe(texto) {
        return texto.to_string();
    }
    let letras: Vec<char> = texto.chars().collect();
    let cortado = |n: usize| {
        let inicio = n / 3;
        let mut t: String = letras[..inicio].iter().collect();
        t.push_str("...");
        t.extend(&letras[letras.len() - (n - inicio)..]);
        t
    };
    // The largest number of characters that fits, by bisection.
    let (mut menos, mut mais) = (0, letras.len());
    while menos + 1 < mais {
        let meio = (menos + mais) / 2;
        if cabe(&cortado(meio)) {
            menos = meio;
        } else {
            mais = meio;
        }
    }
    cortado(menos)
}

/// A read-only text field (`TextBox IsReadOnly="True"`): the frame of a text field with the text. A text wider than the
/// field (a long path) is shortened in the middle and shown whole in the tool tip.
pub fn campo_leitura(ui: &mut Ui, texto: &str, largura: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(largura, metricas::ALTURA_CONTROLO), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), texto));
    let c = *Cores::do_ui(ui);
    pintar_campo(ui.painter(), rect, Estado::Normal, false, false, &c);
    let visivel = encurtar_no_meio(ui.painter(), texto, rect.width() - 16.0);
    ui.painter().with_clip_rect(rect.shrink(1.0)).text(
        pos2(rect.min.x + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        &visivel,
        fonte(tipografia::COMPACTO),
        c.text,
    );
    if visivel == texto { r } else { dica(ui, r, texto) }
}
