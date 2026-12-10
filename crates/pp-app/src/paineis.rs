//! The panels of the main window (batch 5.5a): the description viewer and its popup (`DescriptionViewer`,
//! `DescriptionPopup`), the selection panel (`SelectionPanel`), the Distance/Climb panel (`DistanceClimbPanel`) and
//! the course part banner (`CoursePartBanner`).
//!
//! The panels draw from copies of their view models taken by the main window, so they can be drawn while the worker
//! holds the view model; what the user does in them is returned as a [`AcaoPainel`], which the main window runs on
//! the worker (the controller may answer with a dialog).

use egui::{Color32, Pos2, Rect, RichText, Sense, TextureHandle, TextureOptions, Ui, Vec2};
use pp_app_core::course_part_banner::CoursePartBannerViewModel;
use pp_app_core::description_popup::{DescriptionPopupViewModel, PopupGridItemKind};
use pp_app_core::description_viewer::{
    DescriptionChangeCommandData, DescriptionData, DescriptionViewerViewModel, SelectedLines,
};
use pp_app_core::distance_climb::DistanceClimbViewModel;
use pp_core::controller::{DescriptionValue, VariationDescriber};
use pp_core::description_renderer::{DescriptionRenderer, HitTestKind, HitTestResult};
use pp_core::event_db::DescriptionKind;
use pp_core::geometry::{PointF, RectangleF};
use pp_core::map_display::MapServices;
use pp_core::selection_describer::{TextFormat, TextPart};
use pp_graphics::graphics_target::GraphicsBitmapFormat;
use pp_graphics::graphics_target::GraphicsTarget;
use pp_skia::SkiaGraphicsTarget;
use pp_skia::skia_safe as sk;

/// What the user did in a panel.
#[derive(Clone)]
pub enum AcaoPainel {
    /// A line of the description was selected (`SelectLineCommand`).
    SelecionarLinha(SelectedLines),
    /// A popup of the description gave a new value (`DescriptionChangeCommand`).
    MudarDescricao(DescriptionChangeCommandData),
    /// A click in the description that may open the popup: built by the main window with the view model.
    AbrirPopup(HitTestResult, Pos2),
    /// The banner chose a variation.
    Variacao(Option<VariationDescriber>),
    /// The banner chose a part (index of the list).
    Parte(i32),
    /// The part properties button.
    PropriedadesParte,
    /// A leg of the Distance/Climb panel.
    Perna(Option<usize>),
    /// "Apply to course".
    AplicarSubida,
    /// "Draw route".
    DesenharRota,
    /// "Save route".
    GravarRota,
    /// "Terrain model..." (`TerrainSettingsCommand`).
    Terreno,
    /// The delete button of a route option (index of the route in the leg).
    ApagarRota(usize),
    /// A climb entered by hand for a route option (`None`: the box was emptied).
    MudarSubidaRota(usize, Option<f64>),
    /// "Use computed" of a route option whose climb was entered by hand.
    UsarSubidaCalculada(usize),
}

// ---------------------------------------------------------------------------------------------------------------
// Selection panel
// ---------------------------------------------------------------------------------------------------------------

/// The selection panel (`SelectionPanel.CreateTextBlocks`): a title, bold headers, indented lines, on white.
pub fn painel_selecao(ui: &mut Ui, partes: &[TextPart]) {
    const BASE: f32 = 15.0;
    let fundo = pp_ui::tema::token_cor(ui.visuals().dark_mode, "PanelBackground");
    egui::Frame::new().fill(fundo).inner_margin(3.0).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = 0.0;
            let preto = ui.visuals().strong_text_color();
            let negrito = pp_ui::tema::fonte_negrito;
            let mut blocos: Vec<(f32, f32, Vec<RichText>)> = Vec::new();
            for parte in partes {
                if matches!(parte.format, TextFormat::Header | TextFormat::NewLine) || blocos.is_empty() {
                    blocos.push((0.0, 0.0, Vec::new()));
                }
                let Some(bloco) = blocos.last_mut() else { continue };
                let mut texto = parte.text.clone();
                if !bloco.2.is_empty() {
                    texto = format!(" {texto}");
                }
                let mut run = RichText::new(texto).size(BASE).color(preto);
                match parte.format {
                    TextFormat::Title => run = run.font(negrito(BASE * 1.15)),
                    TextFormat::Header => {
                        bloco.1 = 4.0;
                        run = run.font(negrito(BASE));
                    }
                    TextFormat::NewLine => bloco.0 = 12.0,
                    TextFormat::SameLine => {}
                }
                bloco.2.push(run);
            }
            for (recuo, acima, runs) in blocos {
                ui.add_space(acima);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(recuo);
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for r in runs {
                        ui.label(r);
                    }
                });
            }
        });
    });
}

// ---------------------------------------------------------------------------------------------------------------
// Course part banner
// ---------------------------------------------------------------------------------------------------------------

/// The course part banner (`CoursePartBanner.axaml`); `None` when nothing was chosen.
pub fn faixa_partes(ui: &mut Ui, b: &CoursePartBannerViewModel, livre: bool) -> Option<AcaoPainel> {
    if !b.banner_visible {
        return None;
    }
    let mut acao = None;
    egui::Frame::new().inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
        ui.add_enabled_ui(livre, |ui| {
            ui.horizontal(|ui| {
                if b.enable_variations {
                    ui.label(crate::t("CoursePartBanner_variationsLabel_Text", "Course Variation: "));
                    let atual = b.current_variation.as_ref().map(ToString::to_string).unwrap_or_default();
                    egui::ComboBox::from_id_salt("variationsComboBox").width(120.0).selected_text(atual).show_ui(
                        ui,
                        |ui| {
                            for v in &b.available_variations {
                                if ui.selectable_label(b.current_variation.as_ref() == Some(v), v.to_string()).clicked()
                                {
                                    acao = Some(AcaoPainel::Variacao(Some(v.clone())));
                                }
                            }
                        },
                    );
                }
                if b.enable_parts {
                    ui.label(crate::t("CoursePartBanner_coursePartLabel_Text", "Course Part: "));
                    let atual = usize::try_from(b.selected_part_index)
                        .ok()
                        .and_then(|i| b.available_parts.get(i))
                        .cloned()
                        .unwrap_or_default();
                    egui::ComboBox::from_id_salt("partComboBox").width(120.0).selected_text(atual).show_ui(ui, |ui| {
                        for (k, p) in b.available_parts.iter().enumerate() {
                            if ui.selectable_label(b.selected_part_index == k as i32, p).clicked() {
                                acao = Some(AcaoPainel::Parte(k as i32));
                            }
                        }
                    });
                }
                if b.enable_properties
                    && pp_ui::controlos::botao(
                        ui,
                        crate::t("CoursePartBanner_buttonProperties_Text", "Properties..."),
                        pp_ui::controlos::EstiloBotao::Normal,
                    )
                    .clicked()
                {
                    acao = Some(AcaoPainel::PropriedadesParte);
                }
            });
        });
    });
    acao
}

// ---------------------------------------------------------------------------------------------------------------
// Distance/Climb panel
// ---------------------------------------------------------------------------------------------------------------

/// The Distance/Climb panel (`DistanceClimbPanel.axaml`): the legs, the totals and terrain state, the route options of
/// the selected leg.
///
/// The whole panel scrolls, and the list of legs scrolls on its own within at most 45% of the height of the panel.
/// The header, the legs and the totals are three grids with the same fixed column widths, so that their columns line
/// up; the long texts wrap within the width of the panel.
pub fn painel_distancia(ui: &mut Ui, d: &DistanceClimbViewModel, livre: bool) -> Option<AcaoPainel> {
    let mut acao = None;
    let altura = ui.available_height();
    ui.add_enabled_ui(livre, |ui| {
        if !d.has_legs {
            texto(ui, crate::t("DistanceClimb_NoLegs", "This course has no legs to measure."));
            return;
        }
        // The scroll bar is always there: one that appears grows with an animation, and the panel would grow with it.
        egui::ScrollArea::vertical()
            .id_salt("pp-distancia")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                // Three columns of fixed widths for all the tables, the first one wider for the labels of the legs. Every
                // cell is exactly as wide as its column and its text wraps in it, and the rows are not `Grid`s (which lay
                // out a frame with the widths of the previous one): a wider row would widen the resizable panel, and the
                // columns, computed from its width, would widen it again at the next frame.
                // Whole pixels and one to spare: the rectangles are rounded, and a fraction too many grows the panel too.
                // The distance and the climb take a quarter each ("4,296 m", "Distância"), the label of the leg the rest
                // ("1 (42) → 2 (43)" fits at the default width of 250 pixels).
                let resto = (ui.available_width() - 2.0 * ESPACO_TABELA - 1.0).max(3.0);
                let numeros = (resto * 0.26).floor();
                let col = [(resto - 2.0 * numeros).floor(), numeros, numeros];

                fila(ui, false, |ui| {
                    celula(ui, col[0], |ui| {
                        texto(ui, RichText::new(crate::t("DistanceClimb_LegHeader", "Leg")).strong())
                    });
                    celula(ui, col[1], |ui| {
                        texto(ui, RichText::new(crate::t("DistanceClimb_DistanceHeader", "Distance")).strong())
                    });
                    celula(ui, col[2], |ui| {
                        texto(ui, RichText::new(crate::t("DistanceClimb_ClimbHeader", "Climb")).strong())
                    });
                });
                let fora = ui.available_width();
                // A floating scroll bar for the list: over the right of the climbs, it does not narrow the columns.
                ui.spacing_mut().scroll.floating = true;
                egui::ScrollArea::vertical().id_salt("pp-pernas").max_height(altura * 0.45).show(ui, |ui| {
                    // The scroll bar of the list takes its width from the last column: the others stay under the headers.
                    let barra = (fora - ui.available_width()).max(0.0);
                    let col = [col[0], col[1], (col[2] - barra).max(1.0)];
                    for (k, perna) in d.legs.iter().enumerate() {
                        fila(ui, k % 2 == 1, |ui| {
                            let escolhida = d.selected_leg == Some(k);
                            // A clickable text rather than a selectable button: the size and the padding of the
                            // buttons of the program would wrap the labels and make the rows tall.
                            let botao = celula(ui, col[0], |ui| perna_selecionavel(ui, escolhida, &perna.label));
                            if botao.clicked() {
                                acao = Some(AcaoPainel::Perna(if escolhida { None } else { Some(k) }));
                            }
                            celula(ui, col[1], |ui| texto(ui, &perna.distance_text));
                            celula(ui, col[2], |ui| texto(ui, &perna.climb_text));
                        });
                    }
                });
                ui.spacing_mut().scroll = ui.ctx().global_style().spacing.scroll;
                ui.separator();
                fila(ui, false, |ui| {
                    celula(ui, col[0], |ui| {
                        texto(ui, crate::t("DistanceClimb_TotalLabel", "Total along the best routes"))
                    });
                    celula(ui, col[1], |ui| texto(ui, &d.total_distance_text));
                    celula(ui, col[2], |ui| texto(ui, &d.total_climb_text));
                });
                if d.has_map_issue_leg {
                    texto(
                        ui,
                        format!(
                            "{} {}",
                            crate::t(
                                "DistanceClimb_MapIssueLabel",
                                "Map issue to start, along the marked route (not in the total)",
                            ),
                            d.map_issue_distance_text
                        ),
                    );
                }
                if d.has_legs_without_routes() {
                    texto(
                        ui,
                        format!(
                            "{} {}",
                            crate::t(
                                "DistanceClimb_LegsWithoutRoutesLabel",
                                "Legs without route options (measured in a straight line):",
                            ),
                            d.legs_without_routes
                        ),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    if !d.total_climb_uncertainty_text.is_empty() {
                        texto(
                            ui,
                            format!(
                                "{} {}",
                                crate::t("DistanceClimb_ComputedClimbLabel", "Computed climb, uncertainty"),
                                d.total_climb_uncertainty_text
                            ),
                        );
                    }
                    if ui
                        .add_enabled(
                            d.can_apply_climb_to_course,
                            egui::Button::new(crate::t("DistanceClimb_ApplyToCourseButton", "Apply to course")),
                        )
                        .on_hover_text(crate::t(
                            "DistanceClimb_ApplyToCourseToolTip",
                            "Sets the climb of the course (description sheet, reports, exports) to this total",
                        ))
                        .clicked()
                    {
                        acao = Some(AcaoPainel::AplicarSubida);
                    }
                });
                if d.can_configure_terrain() {
                    if d.is_terrain_not_configured() {
                        texto(
                            ui,
                            crate::t(
                                "DistanceClimb_TerrainNotConfigured",
                                "Set the contour interval to have the climb computed from the map.",
                            ),
                        );
                    }
                    if d.is_terrain_building() {
                        texto(
                            ui,
                            crate::t("DistanceClimb_TerrainBuilding", "Computing the terrain model of the map..."),
                        );
                    }
                    if d.is_terrain_unavailable() {
                        texto(
                            ui,
                            crate::t(
                                "DistanceClimb_TerrainUnavailable",
                                "The map has no contour lines that could be used.",
                            ),
                        );
                    }
                    if d.has_uncertain_contours() {
                        texto(
                            ui,
                            format!(
                                "{} {}",
                                crate::t(
                                    "DistanceClimb_UncertainContoursLabel",
                                    "Contours with a guessed level or none:"
                                ),
                                d.uncertain_contours
                            ),
                        );
                    }
                    if ui.button(crate::t("DistanceClimb_TerrainSettingsButton", "Terrain model...")).clicked() {
                        acao = Some(AcaoPainel::Terreno);
                    }
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::t("DistanceClimb_RoutesHeader", "Route options of the selected leg"))
                                .strong(),
                        )
                        .wrap(),
                    );
                    if !d.is_drawing_route {
                    if ui
                        .add_enabled(
                            d.can_draw_route,
                            egui::Button::new(crate::t("DistanceClimb_DrawRouteButton", "Draw route")),
                        )
                        .on_hover_text(crate::t(
                            "DistanceClimb_DrawRouteToolTip",
                            "Draw a route option on the selected leg: click each point, then double-click the mouse \
                             wheel to save it. Esc cancels.",
                        ))
                        .clicked()
                    {
                        acao = Some(AcaoPainel::DesenharRota);
                    }
                } else if ui
                    .add_enabled(
                        d.can_save_route,
                        egui::Button::new(crate::t("DistanceClimb_SaveRouteButton", "Save route")),
                    )
                    .on_hover_text(crate::t(
                        "DistanceClimb_SaveRouteToolTip",
                        "Save the route being drawn (or double-click the mouse wheel, or double-click the last point)",
                    ))
                    .clicked()
                {
                    acao = Some(AcaoPainel::GravarRota);
                }
                });
                if !d.has_selected_leg() {
                    texto(
                        ui,
                        crate::t("DistanceClimb_SelectLegHint", "Select a leg to see and draw its route options."),
                    );
                } else if d.routes.is_empty() {
                    texto(ui, crate::t("DistanceClimb_NoRoutesHint", "No route options yet. Use Draw route."));
                } else {
                    for r in &d.routes {
                        // One grid per route, with the columns of the legs, then a line of marks and buttons.
                        fila(ui, false, |ui| {
                            celula(ui, col[0], |ui| {
                                let (quadrado, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                                ui.painter().rect_filled(quadrado, 1.0, cor_hex(&r.color));
                                if r.is_best {
                                    ui.label(format!("{} \u{2605}", r.number())).on_hover_text(crate::t(
                                        "DistanceClimb_BestRouteToolTip",
                                        "Best route (the shortest)",
                                    ));
                                } else {
                                    ui.label(r.number().to_string());
                                }
                            });
                            celula(ui, col[1], |ui| texto(ui, &r.distance_text));
                            if let Some(valor) = celula(ui, col[2], |ui| caixa_subida(ui, r)) {
                                acao = Some(AcaoPainel::MudarSubidaRota(r.route_index, valor));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if r.is_manual {
                                texto(ui, crate::t("DistanceClimb_ManualMark", "entered by hand"));
                            } else if r.is_computed {
                                texto(ui, crate::t("DistanceClimb_AutoMark", "computed"));
                            }
                            if !r.uncertainty_text.is_empty() {
                                texto(ui, &r.uncertainty_text);
                            }
                            if r.is_manual
                                && ui
                                    .button(crate::t("DistanceClimb_ResetAutoButton", "Use computed"))
                                    .on_hover_text(crate::t(
                                        "DistanceClimb_ResetAutoToolTip",
                                        "Replace the climb entered by hand with the computed one",
                                    ))
                                    .clicked()
                            {
                                acao = Some(AcaoPainel::UsarSubidaCalculada(r.route_index));
                            }
                            if ui
                                .button(LIXO)
                                .on_hover_text(crate::t("DistanceClimb_DeleteRouteToolTip", "Delete this route option"))
                                .clicked()
                            {
                                acao = Some(AcaoPainel::ApagarRota(r.route_index));
                            }
                        });
                        ui.separator();
                    }
                }
            });
    });
    acao
}

/// The label of a leg, which selects it: the selected one on the background of the selection.
fn perna_selecionavel(ui: &mut Ui, escolhida: bool, rotulo: &str) -> egui::Response {
    let visuais = ui.visuals();
    let (fundo, cor) = if escolhida {
        (visuais.selection.bg_fill, visuais.selection.stroke.color)
    } else {
        (Color32::TRANSPARENT, visuais.text_color())
    };
    let resposta = egui::Frame::new()
        .fill(fundo)
        .corner_radius(2.0)
        .inner_margin(egui::Margin::symmetric(3, 1))
        .show(ui, |ui| ui.add(egui::Label::new(RichText::new(rotulo).color(cor)).wrap().sense(Sense::click())))
        .inner;
    resposta.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row of a table, with the background of the odd rows (`faint_bg_color`, as a striped `Grid`).
fn fila<R>(ui: &mut Ui, listrada: bool, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    let fundo = if listrada { ui.visuals().faint_bg_color } else { Color32::TRANSPARENT };
    egui::Frame::new()
        .fill(fundo)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = ESPACO_TABELA;
                conteudo(ui)
            })
            .inner
        })
        .inner
}

/// The space between the columns of the tables of the Distance/Climb panel.
const ESPACO_TABELA: f32 = 4.0;

/// A cell of a table exactly `largura` wide: its contents are laid out from the left and wrap in it.
fn celula<R>(ui: &mut Ui, largura: f32, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    let disposicao = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
    ui.allocate_ui_with_layout(Vec2::new(largura, 0.0), disposicao, |ui| {
        ui.set_width(largura);
        conteudo(ui)
    })
    .inner
}

/// The glyph of the delete button.
const LIXO: &str = "\u{1F5D1}";

/// The editable climb of a route: the value being typed is kept in the memory of egui while the box has the focus,
/// and given when the focus leaves it (Enter, Tab or a click elsewhere; Esc goes back to the value of the route).
/// `Some(value)` when a new valid climb was entered.
fn caixa_subida(ui: &mut Ui, r: &pp_app_core::distance_climb::DistanceClimbRouteRow) -> Option<Option<f64>> {
    let id = egui::Id::unique(("pp-subida", r.route_index));
    let atual = r.climb.map(|c| format!("{c:.0}")).unwrap_or_default();
    let mut s = ui.data_mut(|m| m.get_temp::<String>(id)).unwrap_or_else(|| atual.clone());
    let resp = ui
        .add(egui::TextEdit::singleline(&mut s).desired_width(f32::INFINITY))
        .on_hover_text(crate::t("DistanceClimb_ClimbToolTip", "Climb along this route, in meters"));
    if resp.has_focus() {
        ui.data_mut(|m| m.insert_temp(id, s));
        return None;
    }
    ui.data_mut(|m| m.remove::<String>(id));
    if !resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Escape)) || s.trim() == atual {
        return None;
    }
    analisar_subida(&s).filter(|v| *v != r.climb)
}

/// A climb typed by hand: empty is no climb, a comma is a decimal point, an "m" at the end is allowed. `None` when the
/// text is not a climb (negative or not a number).
fn analisar_subida(texto: &str) -> Option<Option<f64>> {
    let t = texto.trim();
    let t = t.strip_suffix('m').unwrap_or(t).trim();
    if t.is_empty() {
        return Some(None);
    }
    let v: f64 = t.replace(',', ".").parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(Some(v))
}

/// A color "#RRGGBB" (grey when it is not one).
fn cor_hex(texto: &str) -> egui::Color32 {
    let h = texto.trim_start_matches('#');
    let canal = |k: usize| h.get(k..k + 2).and_then(|c| u8::from_str_radix(c, 16).ok());
    match (h.len(), canal(0), canal(2), canal(4)) {
        (6, Some(r), Some(g), Some(b)) => egui::Color32::from_rgb(r, g, b),
        _ => egui::Color32::GRAY,
    }
}

/// A text that wraps within the width available.
fn texto(ui: &mut Ui, t: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(t).wrap());
}

// ---------------------------------------------------------------------------------------------------------------
// Description viewer
// ---------------------------------------------------------------------------------------------------------------

/// The margin of the description, logical pixels (`margin`).
const MARGEM: f32 = 3.0;
/// The smallest cell, logical pixels (`minCellSize`).
const CELULA_MINIMA: f32 = 20.0;
/// The side of a popup cell and its chrome, logical pixels (`DescriptionPopup.CELLSIZE`, `BUTTON_CHROME_PER_SIDE`).
const CELULA_POPUP: f32 = 36.0;
const MOLDURA_POPUP: f32 = 4.0;

/// The rendered description, as a texture of its physical size.
struct Imagem {
    chave: (i32, i32, Option<(i32, i32)>),
    textura: TextureHandle,
}

/// An open popup of the description.
struct Popup {
    vm: DescriptionPopupViewModel,
    onde: Pos2,
    texturas: Vec<Option<TextureHandle>>,
    texto: String,
}

/// The description viewer (`DescriptionViewer`): the description drawn with the renderer of the core, the selected
/// lines, the hit test of a press, and the popup of the box pressed.
#[derive(Default)]
pub struct VisorDescricao {
    renderer: Option<DescriptionRenderer>,
    imagem: Option<Imagem>,
    /// The description, the size of the panel and the measured size of the last layout.
    ultima: Option<(DescriptionData, f32, f32, (f32, f32))>,
    popup: Option<Popup>,
}

impl VisorDescricao {
    /// The renderer used for the last frame (for `GetPopupMenu`).
    pub fn renderer(&self) -> Option<&DescriptionRenderer> {
        self.renderer.as_ref()
    }

    /// The pixel size of the content of a popup cell (`MeasureCellContentSize`).
    pub fn tamanho_celula_popup(ppp: f32) -> i32 {
        let celula = (CELULA_POPUP * ppp).round() as i32;
        let moldura = (MOLDURA_POPUP * ppp).round() as i32;
        celula - 2 * moldura
    }

    /// A popup is open.
    pub fn popup_aberto(&self) -> bool {
        self.popup.is_some()
    }

    /// Opens the popup built by the main window.
    pub fn abrir_popup(&mut self, vm: DescriptionPopupViewModel, onde: Pos2) {
        let texto = vm
            .menu_items
            .iter()
            .find_map(|i| match &i.kind {
                PopupGridItemKind::TextBox { input_text, .. } => Some(input_text.clone()),
                _ => None,
            })
            .unwrap_or_default();
        self.popup = Some(Popup { texturas: Vec::new(), vm, onde, texto });
    }

    /// Draws the viewer; `data` and `selecao` are copies of the view model.
    pub fn desenhar(
        &mut self,
        ui: &mut Ui,
        data: Option<&DescriptionData>,
        selecao: Option<SelectedLines>,
        servicos: &MapServices,
        livre: bool,
    ) -> Option<AcaoPainel> {
        let mut acao = None;
        let tamanho = ui.available_size();
        let (rect_total, _) = ui.allocate_exact_size(tamanho, Sense::hover());
        ui.painter().rect_filled(rect_total, 0.0, Color32::WHITE);
        let Some(data) = data else {
            self.popup = None;
            return None;
        };
        let renderer = self.renderer.get_or_insert_with(|| {
            let mut r = DescriptionRenderer::new(std::sync::Arc::clone(&servicos.text_metrics));
            r.set_icon_target_provider(Some(std::sync::Arc::clone(&servicos.bitmap_graphics_target_provider)));
            r.set_margin(MARGEM);
            r
        });
        // The layout (`UpdateView`) is done again only when the description or the size changed.
        let disposicao = (rect_total.width(), rect_total.height());
        let mudou = self.ultima.as_ref().is_none_or(|(d, w, h, _)| d != data || (*w, *h) != disposicao);
        if mudou {
            renderer.set_description_kind(DescriptionKind::Symbols);
            renderer.set_description(data.description.clone());
            let mut celula = CELULA_MINIMA.max((rect_total.width() - 0.1 - MARGEM * 2.0) / 8.0);
            renderer.set_cell_size(celula);
            let mut medida = renderer.measure();
            if medida.height > rect_total.height() - 1.0 {
                celula = CELULA_MINIMA.max((rect_total.width() - 0.1 - 8.0 - MARGEM * 2.0) / 8.0);
                renderer.set_cell_size(celula);
                medida = renderer.measure();
            }
            self.ultima = Some((data.clone(), disposicao.0, disposicao.1, (medida.width, medida.height)));
        }
        let (mw, mh) = self.ultima.as_ref().map_or((1.0, 1.0), |u| u.3);
        let medida = Vec2::new(mw, mh);
        let ppp = ui.ctx().pixels_per_point();
        let largura = (medida.x * ppp).ceil().max(1.0) as i32;
        let altura = (medida.y * ppp).ceil().max(1.0) as i32;
        let chave = (largura, altura, selecao.map(|s| (s.first_line, s.last_line)));
        if (mudou || self.imagem.as_ref().is_none_or(|i| i.chave != chave))
            && let Some(cor) = desenhar_descricao(renderer, selecao, (largura, altura), ppp)
        {
            let textura = ui.ctx().load_texture("pp-descricao", cor, TextureOptions::LINEAR);
            self.imagem = Some(Imagem { chave, textura });
        }
        egui::ScrollArea::vertical().id_salt("pp-descricao").show_viewport(
            &mut ui.new_child(egui::UiBuilder::new().max_rect(rect_total)),
            |ui, _| {
                let (rect, resposta) = ui.allocate_exact_size(Vec2::new(medida.x, medida.y), Sense::click());
                if let Some(img) = &self.imagem {
                    ui.painter().image(
                        img.textura.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                let premido = resposta.clicked() || resposta.secondary_clicked();
                if livre
                    && premido
                    && let Some(pos) = resposta.interact_pointer_pos()
                {
                    let local = pos - rect.min;
                    let hit = renderer.hit_test(PointF::new(local.x, local.y));
                    if hit.first_line >= 0 {
                        let ja = selecao.is_some_and(|s| s.first_line == hit.first_line);
                        if !ja {
                            acao = Some(AcaoPainel::SelecionarLinha(SelectedLines {
                                first_line: hit.first_line,
                                last_line: hit.last_line,
                            }));
                        }
                        if (resposta.secondary_clicked() || ja) && hit.kind != HitTestKind::None {
                            let canto = rect.min
                                + Vec2::new(
                                    hit.rect.left() + renderer.cell_size() * 0.5,
                                    hit.rect.top() + renderer.cell_size() * 0.75,
                                );
                            acao = Some(AcaoPainel::AbrirPopup(hit, canto));
                        }
                    }
                }
            },
        );
        if let Some(a) = self.desenhar_popup(ui) {
            acao = Some(a);
        }
        acao
    }

    /// Draws the open popup (`DescriptionPopup`): the grid of symbols, the "no symbol" button and the text box.
    fn desenhar_popup(&mut self, ui: &mut Ui) -> Option<AcaoPainel> {
        let popup = self.popup.as_mut()?;
        if popup.texturas.is_empty() {
            popup.texturas = popup
                .vm
                .menu_items
                .iter()
                .enumerate()
                .map(|(k, i)| match &i.kind {
                    PopupGridItemKind::Button { button_bitmap, .. } => {
                        let mut png = Vec::new();
                        button_bitmap.write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100).ok()?;
                        let cor = crate::menus::descodificar_png(&png)?;
                        Some(ui.ctx().load_texture(format!("pp-popup-{k}"), cor, TextureOptions::LINEAR))
                    }
                    _ => None,
                })
                .collect();
        }
        let mut escolha: Option<DescriptionValue> = None;
        let mut fechar = false;
        let area = egui::Area::new(egui::Id::unique("pp-popup-descricao"))
            .fixed_pos(popup.onde)
            .order(egui::Order::Foreground);
        let resposta = area.show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).fill(Color32::WHITE).inner_margin(3.0).show(ui, |ui| {
                let lado = CELULA_POPUP;
                let largura = lado * popup.vm.columns as f32;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(largura, lado * popup.vm.rows as f32), Sense::hover());
                for (k, item) in popup.vm.menu_items.iter().enumerate() {
                    let celula = Rect::from_min_size(
                        rect.min + Vec2::new(item.column as f32 * lado, item.row as f32 * lado),
                        Vec2::new(lado * item.column_span as f32, lado),
                    );
                    match &item.kind {
                        PopupGridItemKind::Separator => {
                            ui.painter().hline(celula.x_range(), celula.center().y, (1.0, Color32::GRAY));
                        }
                        PopupGridItemKind::Button { symbol, .. } => {
                            let r = ui.interact(celula, egui::Id::unique(("pp-popup-celula", k)), Sense::click());
                            if r.hovered() {
                                ui.painter().rect_filled(celula, 2.0, Color32::from_rgb(0xd8, 0xe6, 0xff));
                            }
                            if let Some(Some(t)) = popup.texturas.get(k) {
                                let interior = celula.shrink(MOLDURA_POPUP);
                                let img = Rect::from_min_size(
                                    interior.min,
                                    Vec2::new(interior.height() * t.aspect_ratio(), interior.height()),
                                );
                                ui.painter().image(
                                    t.id(),
                                    img,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            let r = r.on_hover_text(&item.info_text);
                            if r.clicked() {
                                escolha = Some(match symbol {
                                    Some(s) => DescriptionValue::Symbol(std::sync::Arc::clone(s)),
                                    None => DescriptionValue::Null,
                                });
                            }
                        }
                        PopupGridItemKind::TextBox { placeholder_text, .. } => {
                            let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(celula));
                            filho.horizontal(|ui| {
                                let r = ui.add(
                                    // The popup is white in both themes: the box too, or black text would sit on
                                    // the dark box of the dark theme.
                                    egui::TextEdit::singleline(&mut popup.texto)
                                        .hint_text(placeholder_text.as_str())
                                        .desired_width(celula.width() - 4.0)
                                        .text_color(Color32::BLACK)
                                        .background_color(Color32::WHITE),
                                );
                                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    escolha = Some(DescriptionValue::Text(popup.texto.clone()));
                                }
                            });
                        }
                    }
                }
                if let Some(item) =
                    popup.vm.menu_items.iter().find(|i| matches!(i.kind, PopupGridItemKind::TextBox { .. }))
                {
                    ui.label(RichText::new(&item.info_text).color(Color32::BLACK).small());
                }
            });
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) || resposta.response.clicked_elsewhere() {
            fechar = true;
        }
        let acao = escolha.map(|valor| {
            AcaoPainel::MudarDescricao(DescriptionChangeCommandData {
                change: popup.vm.description_change_data,
                new_value: valor,
            })
        });
        if acao.is_some() || fechar {
            self.popup = None;
        }
        acao
    }
}

/// Builds the popup of a press with the view model of the description viewer (`PopupMenu`).
pub fn construir_popup(
    viewer: &mut DescriptionViewerViewModel,
    hit: &HitTestResult,
    renderer: &DescriptionRenderer,
    ppp: f32,
) -> Option<DescriptionPopupViewModel> {
    viewer.get_popup_menu(hit, renderer, VisorDescricao::tamanho_celula_popup(ppp)).ok().flatten()
}

/// Draws a description on white with its selection, at `ppp` physical pixels per logical pixel
/// (`DrawingView_Paint` and `DrawSelection`).
fn desenhar_descricao(
    renderer: &DescriptionRenderer,
    selecao: Option<SelectedLines>,
    (largura, altura): (i32, i32),
    ppp: f32,
) -> Option<egui::ColorImage> {
    let info = sk::ImageInfo::new((largura, altura), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let mut superficie = sk::surfaces::raster(&info, None, None)?;
    {
        let tela = superficie.canvas();
        tela.clear(sk::Color::WHITE);
        tela.scale((ppp, ppp));
        if let Some(s) = selecao
            && s.first_line >= 0
            && s.last_line >= 0
            && (s.last_line as usize) < renderer.description().len()
        {
            let r = renderer.line_bounds(s.first_line, s.last_line);
            let mut tinta = sk::Paint::default();
            tinta.set_color(sk::Color::from_rgb(0xff, 0xff, 0x00));
            tela.draw_rect(sk::Rect::from_xywh(r.left(), r.top(), r.width, r.height), &tinta);
        }
        let mut g = SkiaGraphicsTarget::new(tela, None, 1.0);
        let _ = g.push_anti_aliasing(true);
        let limite = renderer.measure();
        let _ = renderer.render_to_graphics(&mut g, RectangleF::new(0.0, 0.0, limite.width, limite.height));
        let _ = g.pop_anti_aliasing();
    }
    let linha = info.min_row_bytes();
    let mut rgba = vec![0u8; linha * altura as usize];
    if !superficie.read_pixels(&info, &mut rgba, linha, (0, 0)) {
        return None;
    }
    Some(egui::ColorImage::from_rgba_premultiplied([largura as usize, altura as usize], &rgba))
}

#[cfg(test)]
mod testes {
    use super::*;
    use egui::epaint::Shape;
    use pp_app_core::distance_climb::{DistanceClimbLegRow, DistanceClimbRouteRow};
    use pp_core::climb_source::TerrainModelState;
    use pp_core::distance_climb_report::{ClimbOrigin, LegDistanceMeasure};
    use pp_core::event_db::ControlPointKind;
    use pp_core::object_store::Id;

    /// A course of twelve legs, the second one selected with two route options, and every message of the panel shown.
    fn modelo() -> DistanceClimbViewModel {
        let legs = (0..12)
            .map(|k| {
                let mut perna = DistanceClimbLegRow::new(LegDistanceMeasure::new(
                    Id::new(k),
                    Id::new(k + 1),
                    Id::new(k),
                    Id::new(k + 1),
                    ControlPointKind::Normal,
                    ControlPointKind::Normal,
                    format!("{}", k + 30),
                    format!("{}", k + 31),
                    Vec::new(),
                    345.0 + 10.0 * k as f32,
                    true,
                    15.0,
                    ClimbOrigin::Computed,
                    5.0,
                ));
                // The label of the program: number and code of each end ("1 (31) → 2 (32)").
                perna.label = format!("{} ({}) → {} ({})", k, k + 30, k + 1, k + 31);
                perna
            })
            .collect();
        let routes = (0..2)
            .map(|k| {
                let mut r = DistanceClimbRouteRow::new(k);
                r.is_best = k == 0;
                r.distance_text = "410 m".to_string();
                r.climb = Some(20.0);
                // The second route has a climb entered by hand, the first one a computed climb.
                r.is_manual = k == 1;
                r.is_computed = k == 0;
                if k == 0 {
                    r.uncertainty_text = "± 3 m".to_string();
                }
                r
            })
            .collect();
        DistanceClimbViewModel {
            legs,
            routes,
            selected_leg: Some(1),
            has_legs: true,
            total_distance_text: "4,5 km".to_string(),
            total_climb_text: "≈ 180 m".to_string(),
            total_climb_uncertainty_text: "± 25 m".to_string(),
            terrain_state: TerrainModelState::NotConfigured,
            uncertain_contours: 9,
            legs_without_routes: 11,
            has_map_issue_leg: true,
            map_issue_distance_text: "120 m".to_string(),
            ..DistanceClimbViewModel::default()
        }
    }

    /// The texts drawn by the panel in a screen of the given width, with their rectangles.
    fn textos(largura: f32, d: &DistanceClimbViewModel) -> Vec<(String, Rect)> {
        correr(&egui::Context::default(), largura, d, Vec::new()).0
    }

    /// Clicks the first text equal to `alvo` and gives the action of the panel.
    fn clicar(largura: f32, d: &DistanceClimbViewModel, alvo: &str) -> Option<AcaoPainel> {
        let ctx = egui::Context::default();
        let (textos, _) = correr(&ctx, largura, d, Vec::new());
        let ponto = textos.iter().find(|(t, _)| t == alvo).map(|(_, r)| r.center()).unwrap_or_else(|| panic!("{alvo}"));
        let botao = |pressed| egui::Event::PointerButton {
            pos: ponto,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        correr(&ctx, largura, d, vec![egui::Event::PointerMoved(ponto), botao(true)]);
        correr(&ctx, largura, d, vec![botao(false)]).1
    }

    /// Runs the panel four passes (the grids measure their columns in the first ones), the events in the first one.
    /// Gives the texts drawn in the last pass and the last action.
    fn correr(
        ctx: &egui::Context,
        largura: f32,
        d: &DistanceClimbViewModel,
        eventos: Vec<egui::Event>,
    ) -> (Vec<(String, Rect)>, Option<AcaoPainel>) {
        pp_ui::aplicar(ctx, pp_ui::Modo::Claro);
        let mut entrada = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(largura, 3000.0))),
            events: eventos,
            ..Default::default()
        };
        let mut saida = None;
        let mut acao = None;
        for _ in 0..4 {
            let mut s = ctx.run_ui(entrada.clone(), |ui| {
                if let Some(a) = painel_distancia(ui, d, true) {
                    acao = Some(a);
                }
            });
            entrada.events.clear();
            // No renderer takes the textures of the fonts.
            s.textures_delta.clear();
            saida = Some(s);
        }
        fn juntar(forma: &Shape, textos: &mut Vec<(String, Rect)>) {
            match forma {
                Shape::Text(t) => textos.push((t.galley.text().to_string(), t.visual_bounding_rect())),
                Shape::Vec(v) => v.iter().for_each(|f| juntar(f, textos)),
                _ => {}
            }
        }
        let mut textos = Vec::new();
        for forma in saida.map(|s| s.shapes).unwrap_or_default() {
            juntar(&forma.shape, &mut textos);
        }
        (textos, acao)
    }

    /// The widths of a resizable left panel of `largura` pixels that shows the Distance/Climb panel, frame by frame,
    /// with the style of the program.
    fn larguras_no_painel(d: &DistanceClimbViewModel, largura: f32, modo: pp_ui::Modo) -> Vec<f32> {
        let ctx = egui::Context::default();
        pp_ui::aplicar(&ctx, modo);
        let entrada = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 1000.0))),
            ..Default::default()
        };
        let mut larguras = Vec::new();
        for _ in 0..12 {
            let mut s = ctx.run_ui(entrada.clone(), |ui| {
                let r = egui::Panel::left("teste-esquerda")
                    .default_size(largura)
                    .size_range(166.0..=600.0)
                    .resizable(true)
                    .frame(egui::Frame::new())
                    .show(ui, |ui| {
                        egui::Frame::new().inner_margin(4.0).show(ui, |ui| {
                            painel_distancia(ui, d, true);
                        });
                    });
                larguras.push(r.response.rect.width());
            });
            s.textures_delta.clear();
        }
        larguras
    }

    /// The panel does not widen the resizable column that holds it (it grew at each frame: its columns were computed
    /// from its width, and a cell, a row or a scroll bar wider than them widened it).
    #[test]
    fn o_painel_nao_alarga_a_coluna() {
        let com_rotas = modelo();
        let mut sem_rotas = modelo();
        sem_rotas.selected_leg = None;
        sem_rotas.routes.clear();
        for d in [&com_rotas, &sem_rotas] {
            for largura in [166.0, 250.0] {
                for modo in [pp_ui::Modo::Claro, pp_ui::Modo::Escuro] {
                    let larguras = larguras_no_painel(d, largura, modo);
                    assert!(larguras.iter().all(|l| (l - largura).abs() < 0.01), "{largura}: {larguras:?}");
                }
            }
        }
    }

    /// The marks and buttons of the routes are drawn; the reset button only for the climb entered by hand.
    #[test]
    fn as_rotas_mostram_marcas_e_botoes() {
        let d = modelo();
        let textos = textos(250.0, &d);
        let conta = |alvo: &str| textos.iter().filter(|(t, _)| t == alvo).count();
        assert_eq!(conta("computed"), 1);
        assert_eq!(conta("entered by hand"), 1);
        assert_eq!(conta("± 3 m"), 1);
        assert_eq!(conta("Use computed"), 1);
        assert_eq!(conta(LIXO), 2);
    }

    /// The buttons of the routes give their actions.
    #[test]
    fn os_botoes_das_rotas_dao_as_acoes() {
        let d = modelo();
        assert!(matches!(clicar(250.0, &d, "Use computed"), Some(AcaoPainel::UsarSubidaCalculada(1))));
        assert!(matches!(clicar(250.0, &d, LIXO), Some(AcaoPainel::ApagarRota(0))));
    }

    /// A climb typed in the box of a route is given when Enter is pressed.
    #[test]
    fn a_subida_escrita_na_caixa_e_dada_com_enter() {
        let d = modelo();
        let ctx = egui::Context::default();
        let (textos, _) = correr(&ctx, 250.0, &d, Vec::new());
        let ponto = textos.iter().find(|(t, _)| t == "20").map(|(_, r)| r.center()).unwrap_or_else(|| panic!("20"));
        let botao = |pressed| egui::Event::PointerButton {
            pos: ponto,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let tecla = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        correr(&ctx, 250.0, &d, vec![egui::Event::PointerMoved(ponto), botao(true)]);
        correr(&ctx, 250.0, &d, vec![botao(false)]);
        let teclas = vec![tecla(egui::Key::End), tecla(egui::Key::Backspace), tecla(egui::Key::Backspace)];
        assert!(correr(&ctx, 250.0, &d, teclas).1.is_none());
        assert!(correr(&ctx, 250.0, &d, vec![egui::Event::Text("35,5".into())]).1.is_none());
        let acao = correr(&ctx, 250.0, &d, vec![tecla(egui::Key::Enter)]).1;
        assert!(matches!(acao, Some(AcaoPainel::MudarSubidaRota(0, Some(v))) if v == 35.5));
    }

    #[test]
    fn a_subida_escrita_a_mao_e_analisada() {
        assert_eq!(analisar_subida("12"), Some(Some(12.0)));
        assert_eq!(analisar_subida(" 12,5 m "), Some(Some(12.5)));
        assert_eq!(analisar_subida("7.5m"), Some(Some(7.5)));
        assert_eq!(analisar_subida(""), Some(None));
        assert_eq!(analisar_subida("abc"), None);
        assert_eq!(analisar_subida("-3"), None);
    }

    #[test]
    fn as_cores_das_rotas_sao_lidas() {
        assert_eq!(cor_hex("#FF8C00"), egui::Color32::from_rgb(0xFF, 0x8C, 0x00));
        assert_eq!(cor_hex("xyz"), egui::Color32::GRAY);
    }

    /// In a narrow panel every text stays inside it (the long ones wrap).
    #[test]
    fn os_textos_ficam_dentro_de_um_painel_estreito() {
        let d = modelo();
        for largura in [166.0, 250.0] {
            let textos = textos(largura, &d);
            assert!(textos.len() > 40, "{} texts", textos.len());
            for (texto, r) in &textos {
                assert!(r.max.x <= largura + 0.5, "{texto:?} ends at {} in {largura}", r.max.x);
            }
        }
    }

    /// The headers stand over the columns of the legs and of the totals (to 2 pixels: the texts are measured by their
    /// glyphs, whose side bearings differ).
    #[test]
    fn as_colunas_alinham() {
        let d = modelo();
        let textos = textos(300.0, &d);
        let x = |procurado: &str| -> Vec<f32> {
            textos.iter().filter(|(t, _)| t == procurado).map(|(_, r)| r.min.x).collect()
        };
        let distancia = x("Distance")[0];
        let subida = x("Climb")[0];
        assert!(distancia > 10.0 && subida > distancia);
        assert!(x(&d.legs[0].distance_text).iter().all(|v| (v - distancia).abs() < 2.0));
        assert!(x(&d.total_distance_text).iter().all(|v| (v - distancia).abs() < 2.0));
        assert!(x(&d.total_climb_text).iter().all(|v| (v - subida).abs() < 2.0));
        assert!(x(&d.legs[0].climb_text).iter().all(|v| (v - subida).abs() < 2.0));
    }
}
