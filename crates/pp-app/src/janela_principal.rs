//! The main window (`MainWindow.axaml` and `MainWindow.axaml.cs`, batch 5.5a): the menu, the toolbar, the course
//! tabs, the status bar with the zoom, the left column (descriptions, topology or Distance/Climb, and the selection
//! panel), the course part banner and the map.
//!
//! Each frame takes the view model only if the worker is idle ([`crate::nucleo::Nucleo::tentar`]): then the snapshot
//! is refreshed and the map routes its quick mouse events at once. What the user asks for is collected during the
//! frame and sent to the worker afterwards, in order.

use crate::menus::{self, Acao, ContextoMenus, Icones};
use crate::nucleo::{Instantaneo, Nucleo, Repintar, comunicar_erro};
use crate::paineis::{self, AcaoPainel, VisorDescricao};
use egui::{Align, Color32, Layout, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use pp_app_core::course_part_banner::CoursePartBannerViewModel;
use pp_app_core::description_viewer::{DescriptionData, SelectedLines};
use pp_app_core::lock_controller;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::controller::Pane;
use pp_core::description_renderer::HitTestResult;
use pp_core::map_display::MapServices;
use pp_ui::map_viewer::mouse::{FancyMouseEvent, route_fancy_event};
use pp_ui::map_viewer::{MapViewer, MapViewerSettings};
use std::cell::RefCell;
use std::collections::HashMap;

/// What the main window asks of the application after a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saida {
    /// Nothing.
    Nada,
    /// Close the program (`ExitRequested`).
    Fechar,
    /// Show the initial screen instead (`ReloadInitialScreenRequested`, `ShowInitialScreenInstead`).
    EcraInicial,
}

/// The default size of the window (`d:DesignWidth`, `d:DesignHeight` of the axaml, as the C# window opens).
pub const TAMANHO: Vec2 = Vec2::new(958.0, 600.0);
/// The smallest size of the main window: the menu bar fits on one line, and the toolbar, the course bar, the course
/// tabs and the status text wrap on to more lines, the menus scroll.
pub const TAMANHO_MINIMO: Vec2 = Vec2::new(600.0, 450.0);

/// The main window.
pub struct JanelaPrincipal {
    /// The view model and its worker.
    pub nucleo: Nucleo,
    /// The last snapshot.
    pub inst: Instantaneo,
    /// The map viewer (`mapViewer`).
    pub mapa: MapViewer,
    /// The topology viewer (`mapViewerTopology`).
    pub topologia: MapViewer,
    /// The description viewer.
    pub descricao: VisorDescricao,
    copia_descricao: (Option<DescriptionData>, Option<SelectedLines>),
    /// A click that opens the popup of a cell, kept until the view model is free (point 7 of the review: it was lost
    /// when the worker was busy in the frame of the click).
    popup_pendente: Option<PopupPendente>,
    faixa: CoursePartBannerViewModel,
    icones: Icones,
    servicos_mapa: MapServices,
    /// The screen rectangles of the parts named by the tests: "separador:N", "mapa".
    pub rects: HashMap<String, Rect>,
    /// The title last sent to the window.
    pub titulo_enviado: String,
    /// `ExitCommand` was confirmed: the window may close (`exitConfirmed`).
    pub sair_confirmado: bool,
    /// A file dialog of the system is open or about to open; set by the application before each frame.
    pub dialogo_do_sistema: bool,
    dialogo_do_sistema_antes: bool,
    foco: Foco,
}

/// The focus of the window, to know when it becomes active again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Foco {
    /// The window never had the focus.
    Inicial,
    /// The window has the focus.
    Com,
    /// Another window took the focus.
    Sem,
    /// A file dialog of this program took the focus.
    NoDialogo,
}

/// A click that opens the popup of a description cell, waiting for the view model.
struct PopupPendente {
    hit: HitTestResult,
    onde: Pos2,
    ppp: f32,
    /// The description that was clicked: the popup is not opened if it changed meanwhile.
    descricao: Option<DescriptionData>,
}

/// `TrackModifiers` of `MainWindow.axaml.cs`: Ctrl+Shift or Ctrl+Alt held shows the hidden "Debug" and "Translate
/// Description Text" menus of "Help" (`ShowHiddenHelpMenus`). The modifiers of the last key or mouse event of the
/// frame count as well as those of the frame (a click that opens "Help" carries them), as in the C#, where every key
/// event updates the state.
pub fn modificadores_ocultos(i: &egui::InputState) -> bool {
    let mut m = i.modifiers;
    for e in &i.events {
        match e {
            egui::Event::Key { modifiers, .. } | egui::Event::PointerButton { modifiers, .. } => m = *modifiers,
            _ => {}
        }
    }
    m.command && (m.shift || m.alt)
}

impl JanelaPrincipal {
    /// A main window for a view model, with its worker.
    pub fn new(vm: MainWindowViewModel, repintar: Repintar, servicos_mapa: MapServices) -> JanelaPrincipal {
        let inst = Instantaneo::de(&vm);
        let faixa = vm.course_part_banner.clone();
        JanelaPrincipal {
            nucleo: Nucleo::new(vm, repintar),
            inst,
            mapa: MapViewer::new(MapViewerSettings::MAIN),
            topologia: MapViewer::new(MapViewerSettings::TOPOLOGY),
            descricao: VisorDescricao::default(),
            copia_descricao: (None, None),
            popup_pendente: None,
            faixa,
            icones: Icones::default(),
            servicos_mapa,
            rects: HashMap::new(),
            titulo_enviado: String::new(),
            sair_confirmado: false,
            dialogo_do_sistema: false,
            dialogo_do_sistema_antes: false,
            foco: Foco::Inicial,
        }
    }

    /// The window became active again (`MainWindow_Activated`): it had the focus, another program took it, and it is
    /// back. The first focus does not count, nor the return from a file dialog of the system: the check of the map file
    /// may open one, and would run again each time it closes.
    fn foi_ativada(&mut self, ctx: &egui::Context) -> bool {
        // (a window that is not drawn meanwhile, as a minimized one, gets both changes in one frame)
        let (com_foco, perdeu) = ctx.input(|i| {
            (i.focused, !i.focused || i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false))))
        });
        // The dialog of the system is closed within the frame that opens it: its events come in the next one.
        let no_dialogo = self.dialogo_do_sistema || self.dialogo_do_sistema_antes;
        self.dialogo_do_sistema_antes = self.dialogo_do_sistema;
        if perdeu && self.foco == Foco::Com {
            self.foco = if no_dialogo { Foco::NoDialogo } else { Foco::Sem };
        }
        if !com_foco {
            return false;
        }
        let ativada = self.foco == Foco::Sem;
        self.foco = Foco::Com;
        ativada
    }

    /// Sends a command to the worker (the `Command` bindings).
    pub fn comando(&self, nome: &'static str, parametro: Option<&'static str>) {
        self.nucleo.enviar(Box::new(move |vm| {
            if let Err(e) = vm.execute_command(nome, parametro) {
                comunicar_erro(vm, nome, &e);
            }
        }));
    }

    /// Draws the window; `modal` is true while a modal dialog is open.
    pub fn desenhar(&mut self, ui: &mut Ui, modal: bool) -> Saida {
        let ctx = ui.ctx().clone();
        if self.foi_ativada(&ctx) {
            self.nucleo.enviar(Box::new(MainWindowViewModel::window_activated));
        }
        // Read before drawing: the Esc that closes a menu or a window closes it while it is drawn.
        let menu_aberto = egui::Popup::is_any_open(&ctx) || self.descricao.popup_aberto();
        let recorte_aberto = crate::recorte_imagem::aberto(&ctx);
        let mut acoes: Vec<Acao> = Vec::new();
        let mut paineis_acoes: Vec<AcaoPainel> = Vec::new();
        let adiados: RefCell<Vec<(Pane, FancyMouseEvent, f32)>> = RefCell::new(Vec::new());
        let adiar_fn = |pane: Pane, e: &FancyMouseEvent, px: f32| adiados.borrow_mut().push((pane, *e, px));
        let adiar: &dyn Fn(Pane, &FancyMouseEvent, f32) = &adiar_fn;
        let mut saida = Saida::Nada;
        let mut separador_novo: Option<i32> = None;
        let mut zoom_novo: Option<f32> = None;
        let mut vista_nova: Option<u8> = None;
        let mut pedir_inatividade = false;
        let mut popup: Option<(paineis::AcaoPainel, f32)> = None;
        let ocultos = ctx.input(modificadores_ocultos);
        let escuro = ui.visuals().dark_mode;
        let cor = |chave: &str| pp_ui::tema::token_cor(escuro, chave);
        {
            let mut guarda = if modal { None } else { self.nucleo.tentar() };
            if let Some(vm) = guarda.as_deref_mut() {
                pedir_inatividade |= vm.take_idle_event_request();
                vm.menu.show_hidden_help_menus = ocultos;
                if vm.exit_requested {
                    saida = Saida::Fechar;
                }
                if vm.reload_initial_screen_requested {
                    vm.reload_initial_screen_requested = false;
                    saida = Saida::EcraInicial;
                }
                self.inst = Instantaneo::de(vm);
                if self.copia_descricao.0 != vm.description_viewer.description_data {
                    self.copia_descricao.0.clone_from(&vm.description_viewer.description_data);
                }
                self.copia_descricao.1 = vm.description_viewer.selection;
                self.faixa.clone_from(&vm.course_part_banner);
            }
            // While the worker runs a short task (the idle update after an input), the window keeps its snapshot and
            // stays usable: what is asked is queued after the task. Only a modal dialog disables it.
            self.inst.livre = !modal;
            let inst = &self.inst;
            if self.titulo_enviado != inst.titulo {
                self.titulo_enviado = inst.titulo.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(inst.titulo.clone()));
            }

            // Menu, toolbar and course tabs (docked at the top).
            egui::Panel::top("pp-topo").frame(egui::Frame::new().fill(ui.visuals().panel_fill)).show(ui, |ui| {
                let mut cx = ContextoMenus { inst, icones: &mut self.icones, ocultos, acoes: &mut acoes };
                menus::desenhar_menu(ui, &mut cx);
                egui::Frame::new().inner_margin(egui::Margin::symmetric(2, 2)).show(ui, |ui| {
                    ui.set_min_height(24.0);
                    menus::desenhar_barra(ui, &mut cx);
                });
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().min.y, (1.0, cor("DarkGreyBorder")));
                ui.add_space(1.0);
                let nomes: Vec<&str> = inst.separadores.iter().map(String::as_str).collect();
                ui.add_enabled_ui(inst.livre, |ui| {
                    let (novo, rects) = separadores(ui, inst.separador, &nomes);
                    for (i, r) in rects.into_iter().enumerate() {
                        self.rects.insert(format!("separador:{i}"), r);
                    }
                    separador_novo = novo;
                });
            });

            // Status bar (docked at the bottom).
            // The status text wraps on to more lines when the window is narrow, instead of being cut off.
            egui::Panel::bottom("pp-estado")
                .min_size(26.0)
                .resizable(false)
                .frame(egui::Frame::new().fill(cor("StatusBarBackground")).inner_margin(egui::Margin::symmetric(4, 2)))
                .show(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        egui::Frame::new()
                            .stroke((1.0, cor("DarkGreyBorder")))
                            .corner_radius(2.0)
                            .inner_margin(egui::Margin::symmetric(4, 0))
                            .show(ui, |ui| {
                                ui.set_min_width(120.0);
                                ui.label(&inst.localizacao);
                            });
                        let mut valor = inst.zoom_deslizador;
                        ui.add_enabled_ui(inst.livre, |ui| {
                            if pp_ui::controlos::deslizador(ui, &mut valor, 0.0..=100.0, 140.0, 16.0).changed() {
                                zoom_novo = Some(valor);
                            }
                        });
                        ui.label(format!("Zoom: {:.0}%", inst.zoom * 100.0));
                        ui.separator();
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(&inst.estado).wrap());
                        });
                    });
                });

            // Left column: descriptions, topology or Distance/Climb, the three buttons, the selection panel.
            egui::Panel::left("pp-esquerda")
                .default_size(250.0)
                .size_range(166.0..=600.0)
                .resizable(true)
                .frame(egui::Frame::new())
                .show(ui, |ui| {
                    egui::Panel::bottom("pp-selecao")
                        .default_size(200.0)
                        .size_range(50.0..=600.0)
                        .resizable(true)
                        .frame(egui::Frame::new())
                        .show(ui, |ui| {
                            let itens = inst.itens_selecionados;
                            paineis::painel_selecao(ui, &inst.selecao, itens);
                        });
                    egui::Panel::bottom("pp-vistas")
                        .frame(egui::Frame::new().fill(cor("SubtleBarBackground")).inner_margin(2.0))
                        .show(ui, |ui| {
                            ui.add_enabled_ui(inst.livre, |ui| {
                                // The two `ButtonRadioButton`s of class `Small` and the route choice panel; the
                                // text wraps in a narrow column.
                                let opcoes = [
                                    (
                                        inst.mostrar_descricoes,
                                        crate::t("MainFrame_radioButtonDescriptions_Text", "Descriptions"),
                                        true,
                                    ),
                                    (
                                        inst.mostrar_topologia,
                                        crate::t("MainFrame_radioButtonTopology_Text", "Ordering"),
                                        inst.ativar_topologia,
                                    ),
                                    (inst.mostrar_rotas, crate::t("RoutePanel_button", "Routes"), inst.com_evento),
                                    (inst.mostrar_mapa, crate::t("MapPanel_button", "Map"), inst.com_evento),
                                ];
                                // Equal buttons when they fit; in a narrow column a button goes to the next line
                                // instead of breaking its text in the middle of a word.
                                let espaco = ui.spacing().item_spacing.x.min(4.0);
                                let n = opcoes.len() as f32;
                                let largura = ((ui.available_width() - (n - 1.0) * espaco) / n).floor();
                                // Below this width each button keeps the width of its text.
                                let largura = if largura >= 80.0 { largura } else { 0.0 };
                                ui.horizontal_wrapped(|ui| {
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                    ui.spacing_mut().button_padding = vec2(5.0, 1.0);
                                    ui.spacing_mut().item_spacing.x = espaco.min(4.0);
                                    for (k, (escolhida, texto, ativa)) in opcoes.into_iter().enumerate() {
                                        let b =
                                            egui::Button::selectable(escolhida, egui::RichText::new(texto).size(12.0));
                                        if ui.add_enabled(ativa, b.min_size(vec2(largura, 22.0))).clicked() {
                                            vista_nova = Some(k as u8);
                                        }
                                    }
                                });
                            });
                        });
                    egui::CentralPanel::no_frame().show(ui, |ui| {
                        self.rects.insert("painel-esquerdo".to_string(), ui.max_rect());
                        if inst.mostrar_rotas {
                            paineis_acoes.extend(crate::painel_rotas::painel_rotas(ui, inst));
                        } else if inst.mostrar_mapa {
                            paineis_acoes.extend(crate::painel_mapa::painel_mapa(ui, inst));
                        } else if inst.mostrar_topologia {
                            self.topologia.show_with(ui, guarda.as_deref_mut(), Some(adiar));
                        } else {
                            let (data, sel) = (&self.copia_descricao.0, self.copia_descricao.1);
                            if let Some(a) =
                                self.descricao.desenhar(ui, data.as_ref(), sel, &self.servicos_mapa, inst.livre)
                            {
                                if matches!(a, AcaoPainel::AbrirPopup(..)) {
                                    popup = Some((a, ctx.pixels_per_point()));
                                } else {
                                    paineis_acoes.push(a);
                                }
                            }
                        }
                    });
                });

            // The banner and the map.
            egui::CentralPanel::no_frame().show(ui, |ui| {
                let item = paineis::FerramentasItem {
                    geometria: inst.geometria.as_ref(),
                    imagem: inst.imagem.as_ref(),
                    itens: inst.itens_selecionados,
                    num_percurso: inst.com_evento && inst.separador > 0,
                };
                let faixa = paineis::faixa_partes(ui, &self.faixa, inst, &mut self.icones, &item);
                if let Some(a) = faixa.acao {
                    paineis_acoes.push(a);
                }
                acoes.extend(faixa.comandos.into_iter().map(|c| Acao::Comando(c, None)));
                match faixa.rect {
                    Some(r) => {
                        self.rects.insert("faixa-percurso".to_string(), r);
                    }
                    None => {
                        self.rects.remove("faixa-percurso");
                    }
                }
                let r = self.mapa.show_with(ui, guarda.as_deref_mut(), Some(adiar));
                self.rects.insert("mapa".to_string(), r.rect);
                if let Some(erro) = self.mapa.take_render_error() {
                    self.nucleo.enviar(Box::new(move |vm| {
                        crate::nucleo::comunicar_erro(
                            vm,
                            crate::nucleo::DESENHO,
                            &pp_core::controller::ControllerError(erro),
                        );
                    }));
                }
                // The position and size of the selected item, over the lower left corner of the map.
                if let Some(g) = inst.geometria.as_ref()
                    && let Some(a) = paineis::caixa_geometria(ui, r.rect, g, inst.livre)
                {
                    paineis_acoes.push(a);
                }
                if r.hovered() && ui.input(|i| i.pointer.is_moving() || i.pointer.any_down()) {
                    pedir_inatividade = true;
                }
            });

            // The popup of the description is built with the view model: in this frame if it is free, else in the
            // first frame where it is, for the description that was clicked.
            if let Some((AcaoPainel::AbrirPopup(hit, onde), ppp)) = popup.take() {
                self.popup_pendente = Some(PopupPendente { hit, onde, ppp, descricao: self.copia_descricao.0.clone() });
            }
            if let Some(vm) = guarda.as_deref_mut()
                && let Some(p) = self.popup_pendente.take()
                && vm.description_viewer.description_data == p.descricao
                && let Some(renderer) = self.descricao.renderer().cloned()
                && let Some(popup) = paineis::construir_popup(&mut vm.description_viewer, &p.hit, &renderer, p.ppp)
            {
                self.descricao.abrir_popup(popup, p.onde);
            }

            // The arrow keys scroll the map (`MainWindow_KeyDown`), except in a text field and in a menu
            // (`IsArrowKeyControl`).
            let na_barra = crate::teclas_menu::na_barra(&ctx);
            let com_setas = inst.livre && !menu_aberto && !na_barra && !recorte_aberto && !ctx.text_edit_focused();
            menus::setas_no_foco(&ctx, com_setas);
            if com_setas {
                let setas = ctx.input(|i| {
                    if !i.modifiers.is_none() {
                        return (0, 0);
                    }
                    let h = i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32;
                    let v = i.key_pressed(egui::Key::ArrowDown) as i32 - i.key_pressed(egui::Key::ArrowUp) as i32;
                    (h, v)
                });
                if setas != (0, 0) {
                    self.mapa.scroll_by_small_increments(setas.0, setas.1);
                }
            }
            if guarda.is_some() && ctx.input(|i| !i.events.is_empty()) {
                pedir_inatividade = true;
            }
        }
        // The window of the crop of an image (opened from the selection panel), over the main window.
        paineis_acoes.extend(crate::recorte_imagem::desenhar(
            &ctx,
            self.inst.geometria.map(|g| g.special_id),
            self.inst.imagem.as_ref(),
        ));
        if !recorte_aberto {
            menus::teclas(&ctx, &self.inst, &mut acoes, menu_aberto);
        }
        // The Shift key goes with the mouse events: with it, a click adds an item to the selection.
        // Alt goes with them too: with it, a dragged item is not drawn to the guides.
        let teclas = ctx.input(|i| (i.modifiers.shift, i.modifiers.alt));
        self.enviar(acoes, paineis_acoes, adiados.into_inner(), teclas, separador_novo, zoom_novo, vista_nova);
        if pedir_inatividade {
            self.nucleo.pedir_inatividade();
        }
        saida
    }

    /// Sends what the user asked for to the worker, in order: the mouse events first (they happened first).
    #[allow(clippy::too_many_arguments)]
    fn enviar(
        &self,
        acoes: Vec<Acao>,
        paineis_acoes: Vec<AcaoPainel>,
        adiados: Vec<(Pane, FancyMouseEvent, f32)>,
        (shift, alt): (bool, bool),
        separador: Option<i32>,
        zoom: Option<f32>,
        vista: Option<u8>,
    ) {
        if !adiados.is_empty() {
            self.nucleo.enviar(Box::new(move |vm| {
                vm.set_shift_held(shift);
                vm.set_alt_held(alt);
                for (pane, e, px) in adiados {
                    route_fancy_event(vm, pane, &e, px);
                }
            }));
        }
        if let Some(i) = separador {
            self.nucleo.enviar(Box::new(move |vm| {
                if let Err(e) = vm.set_selected_tab_index(i) {
                    comunicar_erro(vm, "course tab", &e);
                }
            }));
        }
        if let Some(z) = zoom {
            self.nucleo.enviar(Box::new(move |vm| vm.set_zoom_slider_value(z)));
        }
        if let Some(v) = vista {
            self.nucleo.enviar(Box::new(move |vm| {
                let r = match v {
                    0 => vm.set_show_descriptions(true),
                    1 => vm.set_show_topology(true),
                    2 => vm.set_show_routes(true),
                    _ => vm.set_show_map_panel(true),
                };
                if let Err(e) = r {
                    comunicar_erro(vm, "left panel", &e);
                }
            }));
        }
        for a in paineis_acoes {
            self.nucleo.enviar(Box::new(move |vm| executar_painel(vm, a)));
        }
        for Acao::Comando(nome, parametro) in acoes {
            self.comando(nome, parametro);
        }
    }
}

/// Runs an action of a panel with the view model (on the worker).
pub fn executar_painel(vm: &mut MainWindowViewModel, a: AcaoPainel) {
    let Some(shared) = vm.controller().cloned() else { return };
    let r = match a {
        AcaoPainel::SelecionarLinha(l) => vm.description_viewer.select_line(&mut lock_controller(&shared), Some(l)),
        AcaoPainel::MudarDescricao(d) => vm.description_viewer.description_change(&mut lock_controller(&shared), &d),
        AcaoPainel::AbrirPopup(..) => Ok(()),
        AcaoPainel::Variacao(v) => vm.course_part_banner.set_current_variation(&mut lock_controller(&shared), v),
        AcaoPainel::Parte(i) => vm.course_part_banner.set_selected_part_index(&mut lock_controller(&shared), i),
        AcaoPainel::PropriedadesParte => {
            let dialogos = vm.services().dialog_service.clone();
            // The dialog is shown with the lock held for its reads and change, as the view model asks.
            let mut c = lock_controller(&shared);
            vm.course_part_banner.properties_button_clicked(&mut c, dialogos.as_ref())
        }
        AcaoPainel::EscolherRota(c1, c2, i) => vm.set_best_route(c1, c2, i),
        AcaoPainel::SelecionarRota(c1, c2, i) => vm.select_route(c1, c2, i),
        AcaoPainel::ApagarRota(c1, c2, i) => vm.delete_route(c1, c2, i),
        AcaoPainel::AlternarComprimentoPorRotas => vm.toggle_route_choice_length(),
        AcaoPainel::EditarRecorte(nivel, forma) => vm.begin_edit_map_crop(nivel, forma),
        AcaoPainel::AplicarRecorte => vm.apply_map_crop(),
        AcaoPainel::CancelarRecorte => {
            vm.cancel_edit_map_crop();
            Ok(())
        }
        AcaoPainel::AtivarRecorte(nivel, ativo) => vm.set_map_crop_enabled(nivel, ativo),
        AcaoPainel::RemoverRecorte(nivel) => vm.remove_map_crop(nivel),
        AcaoPainel::CopiarRecorte(nivel, curso) => vm.copy_map_crop_from(nivel, curso),
        AcaoPainel::AjustarPaginaRecorte(nivel) => vm.fit_print_area_to_map_crop(nivel),
        AcaoPainel::TamanhoPagina(nivel) => match nivel {
            pp_core::controller::PrintAreaKind::OnePart => vm.set_print_area_this_part(),
            pp_core::controller::PrintAreaKind::OneCourse => vm.set_print_area_this_course(),
            pp_core::controller::PrintAreaKind::AllCourses => vm.set_print_area_all_courses(),
        },
        AcaoPainel::GeometriaItem(g) => vm.set_item_geometry(g),
        AcaoPainel::ManterProporcoes(manter) => vm.set_keep_proportions(manter),
        AcaoPainel::Alinhar(parametro) => vm.align_items(Some(parametro)),
        AcaoPainel::Distribuir(horizontal) => {
            vm.distribute_items(Some(if horizontal { "horizontal" } else { "vertical" }))
        }
        AcaoPainel::RecortarImagem(item, imagem, corte) => vm.crop_image(item, imagem, corte),
        AcaoPainel::SoNestePercurso => vm.show_selected_only_in_current_course(),
        AcaoPainel::EscolherPercursos => vm.execute_command("ChangeDisplayedCoursesCommand", None).map(|_| ()),
    };
    if let Err(e) = r {
        comunicar_erro(vm, "panel command", &e);
    }
}

/// The course tabs (`TabStrip` with the `LineTabStrip` theme): the tab chosen, if another, and the rectangles. When the
/// tabs do not fit in the width of the window they go on to more rows, so that no course is out of reach.
fn separadores(ui: &mut Ui, escolhido: i32, nomes: &[&str]) -> (Option<i32>, Vec<Rect>) {
    use pp_ui::controlos::{Estado, pintar_separador};
    use pp_ui::tema::{Cores, fonte_media, metricas, tipografia};
    let c = Cores::do_ui(ui);
    let altura_linha = metricas::ALTURA_CONTROLO + 4.0;
    let largura = ui.available_width();
    // The width of each tab, then its row and position.
    let p = ui.painter().clone();
    let larguras: Vec<f32> = nomes
        .iter()
        .map(|nome| {
            let g = p.layout_no_wrap((*nome).to_string(), fonte_media(tipografia::COMPACTO), c.text);
            g.size().x + 2.0 * metricas::SEPARADOR_PREENCHIMENTO.0
        })
        .collect();
    let mut posicoes = Vec::with_capacity(nomes.len());
    let (mut x, mut linha) = (2.0_f32, 0_usize);
    for &w in &larguras {
        if x > 2.0 && x + w > largura {
            x = 2.0;
            linha += 1;
        }
        posicoes.push((x, linha));
        x += w;
    }
    let linhas = linha + 1;
    let (area, resp) = ui.allocate_exact_size(vec2(largura, altura_linha * linhas as f32), Sense::hover());
    p.rect_filled(area, 0.0, c.tab_strip_bg);
    for l in 0..linhas {
        let base = area.min.y + altura_linha * (l + 1) as f32;
        p.rect_filled(
            Rect::from_min_max(pos2(area.min.x, base - metricas::SEPARADOR_LINHA), pos2(area.max.x, base)),
            0.0,
            c.tab_separator,
        );
    }
    let mut novo = None;
    let mut rects = Vec::new();
    for (i, nome) in nomes.iter().enumerate() {
        let (x, l) = posicoes[i];
        let rect = Rect::from_min_size(
            pos2(area.min.x + x, area.min.y + altura_linha * l as f32),
            vec2(larguras[i], altura_linha),
        );
        let r = ui.interact(rect, resp.id.with(i), Sense::click());
        if r.clicked() && escolhido != i as i32 {
            novo = Some(i as i32);
        }
        pintar_separador(&p, rect, nome, escolhido == i as i32, Estado::de(&r), c);
        rects.push(rect);
    }
    (novo, rects)
}

/// A point of the map in screen coordinates (tests): the map rectangle and the transform of the viewer.
pub fn ponto_no_ecra(janela: &JanelaPrincipal, x: f32, y: f32) -> Option<Pos2> {
    let r = janela.rects.get("mapa")?;
    let p = janela.mapa.pan_zoom.world_to_pixel(pp_ui::map_viewer::geom::PointD::new(f64::from(x), f64::from(y)));
    Some(r.min + vec2(p.x as f32, p.y as f32))
}

/// The color of a token of the theme.
pub fn cor_tema(ui: &Ui, chave: &str) -> Color32 {
    pp_ui::tema::token_cor(ui.visuals().dark_mode, chave)
}
