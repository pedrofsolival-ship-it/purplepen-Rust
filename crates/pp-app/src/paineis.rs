//! The panels of the main window (batch 5.5a): the description viewer and its popup (`DescriptionViewer`,
//! `DescriptionPopup`), the selection panel (`SelectionPanel`) and the course part banner (`CoursePartBanner`).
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
use pp_core::controller::item_geometry::ItemGeometry;
use pp_core::controller::{DescriptionValue, PrintAreaKind, VariationDescriber};
use pp_core::description_renderer::{DescriptionRenderer, HitTestKind, HitTestResult};
use pp_core::event_db::{ControlPoint, Course, DescriptionKind, MapCropShape};
use pp_core::geometry::{PointF, RectangleF};
use pp_core::map_display::MapServices;
use pp_core::object_store::Id;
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
    /// The route choice panel chose the best route of a leg (`None`: the shortest one, automatically).
    EscolherRota(Id<ControlPoint>, Id<ControlPoint>, Option<usize>),
    /// The route choice panel selected a route to show it on the map.
    SelecionarRota(Id<ControlPoint>, Id<ControlPoint>, usize),
    /// The route choice panel deleted a route.
    ApagarRota(Id<ControlPoint>, Id<ControlPoint>, usize),
    /// The route choice panel switched the option of the course that measures it along the best routes.
    AlternarComprimentoPorRotas,
    /// The map panel starts editing the crop of a level with a shape.
    EditarRecorte(PrintAreaKind, MapCropShape),
    /// The map panel applies the crop being edited.
    AplicarRecorte,
    /// The map panel stops editing the crop without saving it.
    CancelarRecorte,
    /// The map panel switches the crop of a level on or off.
    AtivarRecorte(PrintAreaKind, bool),
    /// The map panel removes the crop of a level.
    RemoverRecorte(PrintAreaKind),
    /// The map panel copies the crop of another course to a level.
    CopiarRecorte(PrintAreaKind, Id<Course>),
    /// The map panel fits the print area of a level to its crop.
    AjustarPaginaRecorte(PrintAreaKind),
    /// The map panel opens the window of the paper size and print area of a level.
    TamanhoPagina(PrintAreaKind),
    /// The selection panel gave an item a new position, size or angle.
    GeometriaItem(pp_core::controller::item_geometry::ItemGeometry),
    /// The «Keep proportions» box of the selection panel, also used by the handles on the map.
    ManterProporcoes(bool),
    /// The selection panel aligns the items selected together: left, center, right, top, middle or bottom.
    Alinhar(&'static str),
    /// The selection panel distributes the items selected together (true: horizontally).
    Distribuir(bool),
    /// The selection panel shows the selected item only on the course of the active tab (and on all controls).
    SoNestePercurso,
    /// The selection panel opens the window of the courses that show the selected item.
    EscolherPercursos,
    /// The window of the crop of an image cropped it: the image, its cropped picture, and the part of the old picture
    /// taken away on each side (left, top, right, bottom), as fractions.
    RecortarImagem(pp_core::object_store::Id<pp_core::event_db::Special>, pp_core::event_db::EmbeddedImage, [f32; 4]),
}

// ---------------------------------------------------------------------------------------------------------------
// Selection panel
// ---------------------------------------------------------------------------------------------------------------

/// The selection panel (`SelectionPanel.CreateTextBlocks`): a title, bold headers, indented lines, on white; with the
/// count of the items selected together (not in the C#). The tools of a selected item are in the course bar above the
/// map, and its position and size in a box over the lower left corner of the map.
pub fn painel_selecao(ui: &mut Ui, partes: &[TextPart], itens: usize) {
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
            if itens >= 2 {
                // Several items selected together (not in the C#).
                ui.add_space(10.0);
                let titulo = crate::t("ItemSelection_count", "{0} items selected").replace("{0}", &itens.to_string());
                ui.label(RichText::new(titulo).font(negrito(BASE)).color(preto));
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(crate::t(
                        "ItemSelection_hint",
                        "Drag one of them to move them all. Shift and a click adds an item or takes it out; Delete \
                         deletes them all.",
                    ))
                    .wrap(),
                );
            }
        });
    });
}

/// What the course bar needs to show the tools of the selected items (not in the C#).
pub struct FerramentasItem<'a> {
    /// The position and size of the one item selected.
    pub geometria: Option<&'a ItemGeometry>,
    /// Its picture, when it is an image.
    pub imagem: Option<&'a std::sync::Arc<pp_core::event_db::EmbeddedImage>>,
    /// The number of items selected together (0 for one or none).
    pub itens: usize,
    /// The tab of a course is open (not all controls).
    pub num_percurso: bool,
}

impl FerramentasItem<'_> {
    /// An item (or several) is selected: the bar shows their tools instead of the route choice tools.
    pub fn ativas(&self) -> bool {
        self.geometria.is_some() || self.itens >= 2
    }
}

/// The tools of the selected items in the course bar (not in the C#): crop of an image, the courses that show the
/// item, align and distribute for several items.
fn ferramentas_item(ui: &mut Ui, f: &FerramentasItem<'_>) -> Option<AcaoPainel> {
    let mut acao = None;
    if let Some(g) = f.geometria {
        if let Some(imagem) = f.imagem.filter(|_| g.kind == pp_core::event_db::SpecialKind::Image) {
            let r = ui.button(crate::t("ImageCrop_button", "Crop Image...")).on_hover_text(crate::t(
                "ImageCrop_tip",
                "Keep only a part of the picture: the rest is cut away (Undo brings it back).",
            ));
            if r.clicked() {
                crate::recorte_imagem::abrir(ui.ctx(), g.special_id, imagem);
            }
            ui.separator();
        }
        let so = ui
            .add_enabled(f.num_percurso, egui::Button::new(crate::t("ItemCourses_onlyThis", "Only on This Course")))
            .on_hover_text(crate::t(
                "ItemCourses_onlyThis_tip",
                "Hide the item on the other courses. It stays on the All Controls tab, where it can still be selected.",
            ))
            .on_disabled_hover_text(crate::t("ItemCourses_onlyThis_disabled", "Open the tab of a course first."));
        if so.clicked() {
            acao = Some(AcaoPainel::SoNestePercurso);
        }
        let escolher = ui
            .button(crate::t("ItemCourses_choose", "Choose Courses..."))
            .on_hover_text(crate::t("ItemCourses_choose_tip", "Choose the courses on which the item is shown."));
        if escolher.clicked() {
            acao = Some(AcaoPainel::EscolherPercursos);
        }
    }
    if f.itens >= 2 {
        ui.menu_button(crate::t("ItemAlign_title", "Align"), |ui| {
            for (parametro, chave, ingles) in [
                ("left", "ItemAlign_left", "Left"),
                ("center", "ItemAlign_center", "Center"),
                ("right", "ItemAlign_right", "Right"),
                ("top", "ItemAlign_top", "Top"),
                ("middle", "ItemAlign_middle", "Middle"),
                ("bottom", "ItemAlign_bottom", "Bottom"),
            ] {
                if ui.button(crate::t(chave, ingles)).clicked() {
                    acao = Some(AcaoPainel::Alinhar(parametro));
                    ui.close();
                }
            }
        });
        ui.add_enabled_ui(f.itens >= 3, |ui| {
            ui.menu_button(crate::t("ItemDistribute_menu", "Distribute"), |ui| {
                if ui.button(crate::t("ItemDistribute_horizontal", "Horizontally")).clicked() {
                    acao = Some(AcaoPainel::Distribuir(true));
                    ui.close();
                }
                if ui.button(crate::t("ItemDistribute_vertical", "Vertically")).clicked() {
                    acao = Some(AcaoPainel::Distribuir(false));
                    ui.close();
                }
            })
            .response
            .on_disabled_hover_text(crate::t("ItemDistribute_title", "Distribute (three items or more)"));
        });
    }
    acao
}

/// The position and size of the selected item in a box over the lower left corner of the map, see-through so that the
/// map shows under it (not in the C#).
pub fn caixa_geometria(ui: &Ui, mapa: Rect, g: &ItemGeometry, livre: bool) -> Option<AcaoPainel> {
    let mut acao = None;
    let escuro = ui.visuals().dark_mode;
    let fundo = pp_ui::tema::token_cor(escuro, "PanelBackground").gamma_multiply(0.72);
    egui::Area::new(egui::Id::unique("pp-caixa-geometria"))
        .order(egui::Order::Middle)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(mapa.left_bottom() + egui::vec2(8.0, -8.0))
        .constrain_to(mapa)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(fundo)
                .stroke(egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.6)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    ui.spacing_mut().interact_size.y = 20.0;
                    ui.add_enabled_ui(livre, |ui| acao = campos_geometria(ui, g));
                });
        });
    acao
}

/// The values being typed in the position and size fields, kept between frames.
#[derive(Clone, Copy)]
struct RascunhoGeometria {
    /// The item as the fields last saw it.
    base: ItemGeometry,
    /// Left, top, width, height and angle, as typed.
    valores: [f32; 5],
    /// The proportions are kept when the width or the height changes.
    proporcoes: bool,
    /// A field was being typed in or dragged in the last frame.
    editando: bool,
}

/// The fields of the position and size of the selected item: the change is sent when a field is left (Enter, Tab,
/// a click elsewhere) or a drag over a number ends, so that each change is one undo.
fn campos_geometria(ui: &mut Ui, g: &ItemGeometry) -> Option<AcaoPainel> {
    let chave = ui.make_persistent_id("pp-geometria-item");
    let valores_de = |g: &ItemGeometry| [g.left, g.top, g.width, g.height, g.angle.unwrap_or(0.0)];
    let guardado: Option<RascunhoGeometria> = ui.data(|d| d.get_temp(chave));
    let mut r = match guardado {
        Some(r) if r.base.special_id == g.special_id && (r.editando || r.base == *g) => r,
        Some(r) if r.base.special_id == g.special_id => {
            RascunhoGeometria { base: *g, valores: valores_de(g), proporcoes: g.keep_proportions, editando: false }
        }
        _ => RascunhoGeometria { base: *g, valores: valores_de(g), proporcoes: g.keep_proportions, editando: false },
    };

    let dica = crate::t(
        "ItemGeometry_tip",
        "Top left corner of the item, in millimeters on the map. Type a value and press Enter, or drag over the number.",
    );

    // Two fields a line: X and Y, width and height, then the angle and «Keep proportions».
    let mut enviar = false;
    let mut editando = false;
    let com_tamanho = g.can_change_width || g.can_change_height;
    let mut acao = None;
    let mut campo =
        |ui: &mut Ui, i: usize, chave_texto: &str, ingles: &'static str, ativo: bool, r: &mut RascunhoGeometria| {
            ui.label(crate::t(chave_texto, ingles)).on_hover_text(dica);
            let (velocidade, decimais, sufixo) = if i == 4 { (1.0, 1, "°") } else { (0.1, 2, " mm") };
            let valor =
                egui::DragValue::new(&mut r.valores[i]).speed(velocidade).fixed_decimals(decimais).suffix(sufixo);
            let resp = ui.add_enabled_ui(ativo, |ui| ui.add_sized([92.0, 20.0], valor)).inner;
            if resp.changed() && r.proporcoes && g.can_change_width && g.can_change_height {
                if i == 2 {
                    r.valores[3] = r.valores[2] * g.height / g.width;
                } else if i == 3 {
                    r.valores[2] = r.valores[3] * g.width / g.height;
                }
            }
            editando |= resp.has_focus() || resp.dragged();
            enviar |= resp.drag_stopped() || resp.lost_focus();
        };
    egui::Grid::new("pp-geometria-grelha").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
        campo(ui, 0, "ItemGeometry_x", "X", true, &mut r);
        campo(ui, 1, "ItemGeometry_y", "Y", true, &mut r);
        ui.end_row();
        if com_tamanho {
            campo(ui, 2, "ItemGeometry_width", "Width", g.can_change_width, &mut r);
            campo(ui, 3, "ItemGeometry_height", "Height", g.can_change_height, &mut r);
            ui.end_row();
        }
        if g.angle.is_some() {
            campo(ui, 4, "ItemGeometry_angle", "Angle", true, &mut r);
            ui.end_row();
        }
    });
    // The box is shared with the handles on the map; images always keep their proportions.
    if g.can_change_width && g.can_change_height {
        let imagem = g.kind == pp_core::event_db::SpecialKind::Image;
        let mut manter = g.keep_proportions;
        let caixa = egui::Checkbox::new(&mut manter, crate::t("ItemGeometry_keepProportions", "Keep proportions"));
        if ui.add_enabled(!imagem, caixa).changed() {
            acao = Some(AcaoPainel::ManterProporcoes(manter));
        }
        r.proporcoes = manter;
    }

    r.editando = editando;
    if enviar && r.valores != valores_de(g) {
        let [left, top, width, height, angulo] = r.valores;
        acao = Some(AcaoPainel::GeometriaItem(ItemGeometry {
            left,
            top,
            width,
            height,
            angle: g.angle.map(|_| angulo),
            ..*g
        }));
    }
    ui.data_mut(|d| d.insert_temp(chave, r));
    acao
}

// ---------------------------------------------------------------------------------------------------------------
// Course part banner
// ---------------------------------------------------------------------------------------------------------------

/// A route choice tool of the course bar.
struct FerramentaRota {
    /// The command of the main window.
    comando: &'static str,
    /// The short label: key and English text.
    rotulo: (&'static str, &'static str),
    /// The tooltip: key and English text.
    dica: (&'static str, &'static str),
    /// What to do first when the tool is disabled: key and English text, if it has one.
    dica_desativada: Option<(&'static str, &'static str)>,
    /// The icon.
    icone: &'static str,
    /// The binding of its on state, if it has one.
    ligado: Option<&'static str>,
}

/// The route choice tools of the course bar.
const FERRAMENTAS_ROTA: [FerramentaRota; 3] = [
    FerramentaRota {
        comando: "AddRouteChoiceCommand",
        rotulo: ("RouteChoiceBar_draw", "Draw Route"),
        dica: ("MainFrame_addRouteChoiceToolStripButton_ToolTipText", "Draw Route Choice on the Selected Leg (Ctrl+R)"),
        dica_desativada: Some((
            "RouteChoiceBar_drawDisabledTip",
            "Select a leg first: click the line between two controls on the map.",
        )),
        icone: "png:routeChoiceDraw.png",
        ligado: Some("AddRouteChoiceChecked"),
    },
    FerramentaRota {
        comando: "SelectRouteChoiceCommand",
        rotulo: ("RouteChoiceBar_select", "Select Route"),
        dica: ("MainFrame_selectRouteChoiceToolStripButton_ToolTipText", "Select Route Choice Line (Ctrl+Shift+R)"),
        dica_desativada: None,
        icone: "png:routeChoiceSelect.png",
        ligado: Some("SelectRouteChoiceChecked"),
    },
    FerramentaRota {
        comando: "ToggleShowRouteChoicesCommand",
        rotulo: ("RouteChoiceBar_show", "Show Routes"),
        dica: ("MainFrame_showRouteChoicesToolStripButton_ToolTipText", "Show or Hide Route Choices"),
        dica_desativada: None,
        icone: "png:routeChoiceShow.png",
        ligado: Some("ShowRouteChoicesChecked"),
    },
];

/// The choice of the route choice lines that are shown: all, those of the selected leg, or those of the selected leg and
/// of the legs before and after it.
fn modo_das_rotas(ui: &mut Ui, inst: &crate::nucleo::Instantaneo, saida: &mut SaidaFaixa) {
    const MODOS: [(&str, &str, &str, &str); 3] = [
        ("ShowAllRouteChoicesCommand", "RouteShowAllChecked", "RouteChoiceBar_modeAll", "All routes"),
        ("ShowSelectedRouteChoicesCommand", "RouteShowSelectedChecked", "RouteChoiceBar_modeSelected", "Selected leg"),
        (
            "ShowNeighborRouteChoicesCommand",
            "RouteShowNeighborsChecked",
            "RouteChoiceBar_modeNeighbors",
            "Selected leg, before and after",
        ),
    ];
    let atual = MODOS
        .iter()
        .find(|m| crate::menus::ligacao(m.1, inst, false).unwrap_or(false))
        .map(|m| crate::t(m.2, m.3))
        .unwrap_or_default();
    egui::ComboBox::from_id_salt("pp-modo-rotas")
        .selected_text(atual)
        .show_ui(ui, |ui| {
            for (comando, ligado, chave, texto) in MODOS {
                let marcado = crate::menus::ligacao(ligado, inst, false).unwrap_or(false);
                if ui.selectable_label(marcado, crate::t(chave, texto)).clicked() && !marcado {
                    saida.comandos.push(comando);
                }
            }
        })
        .response
        .on_hover_text(crate::t(
            "RouteChoiceBar_modeTip",
            "Which route choices are shown. With none selected, all are shown.",
        ));
}

/// What the course bar gives back: the action of the part banner, the commands of the route choice tools, and the
/// rectangle of the bar when it is shown.
#[derive(Default)]
pub struct SaidaFaixa {
    /// The action of the course part banner.
    pub acao: Option<AcaoPainel>,
    /// The route choice commands clicked.
    pub comandos: Vec<&'static str>,
    /// The rectangle of the bar, when it is shown.
    pub rect: Option<Rect>,
}

/// The course bar above the map: the route choice tools (as the course layout bar of Condes) when a course is open,
/// then the course part banner (`CoursePartBanner.axaml`) when it is visible.
pub fn faixa_partes(
    ui: &mut Ui,
    b: &CoursePartBannerViewModel,
    inst: &crate::nucleo::Instantaneo,
    icones: &mut crate::menus::Icones,
    item: &FerramentasItem<'_>,
) -> SaidaFaixa {
    let livre = inst.livre;
    // Tab 0 is the all controls view, which has no legs.
    let com_percurso = inst.com_evento && inst.separador > 0;
    let mut saida = SaidaFaixa::default();
    let com_item = item.ativas();
    if !b.banner_visible && !com_percurso && !com_item {
        return saida;
    }
    let mut acao = None;
    let resposta = egui::Frame::new().inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
        ui.add_enabled_ui(livre, |ui| {
            // In a narrow window the controls go on to a second line instead of being cut off; a button keeps its
            // text on one line.
            ui.horizontal_wrapped(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                if com_item {
                    // A selected item: its tools take the place of the route choice tools.
                    if let Some(a) = ferramentas_item(ui, item) {
                        acao = Some(a);
                    }
                    if b.banner_visible {
                        ui.separator();
                    }
                } else if com_percurso {
                    for f in &FERRAMENTAS_ROTA {
                        let comando = f.comando;
                        let ativa = inst.pode(comando);
                        let ligado = f.ligado.is_some_and(|l| crate::menus::ligacao(l, inst, false).unwrap_or(false));
                        let rotulo = crate::t(f.rotulo.0, f.rotulo.1);
                        let mut botao = match icones.imagem(ui, f.icone, ativa, inst) {
                            Some(img) => egui::Button::image_and_text(img, rotulo),
                            None => egui::Button::new(rotulo),
                        };
                        botao = botao.selected(ligado);
                        let mut r = ui.add_enabled(ativa, botao).on_hover_text(crate::t(f.dica.0, f.dica.1));
                        if !ativa && let Some(motivo) = f.dica_desativada {
                            r = r.on_disabled_hover_text(crate::t(motivo.0, motivo.1));
                        }
                        if r.clicked() {
                            saida.comandos.push(comando);
                        }
                    }
                    // While a route is being drawn, a button saves it (the same as Enter).
                    if crate::menus::ligacao("AddRouteChoiceChecked", inst, false).unwrap_or(false) {
                        let concluir = ui
                            .add_enabled(
                                inst.pode("FinishRouteChoiceCommand"),
                                egui::Button::new(crate::t("RouteChoiceBar_finish", "Finish Route")),
                            )
                            .on_hover_text(crate::t(
                                "RouteChoiceBar_finishTip",
                                "Save the route choice being drawn (Enter). Backspace removes the last vertex; Esc cancels.",
                            ));
                        if concluir.clicked() {
                            saida.comandos.push("FinishRouteChoiceCommand");
                        }
                    }
                    if inst.mostrar_rotas {
                        modo_das_rotas(ui, inst, &mut saida);
                    }
                    if b.banner_visible {
                        ui.separator();
                    }
                }
                if !b.banner_visible {
                    return;
                }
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
    saida.acao = acao;
    saida.rect = Some(resposta.response.rect);
    saida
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
