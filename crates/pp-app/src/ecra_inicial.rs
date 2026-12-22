//! The initial screen (`InitialScreenWindow`, batch 5.5a): the logo, the four choices, OK and the donation notice.
//!
//! `OkCommand` may show the new event wizard or the file chooser, so it runs on a helper thread that waits for the
//! dialogs ([`crate::dialogos`]); the interface keeps drawing and receives the [`InitialScreenAction`].

use crate::dialogos::ServicoDialogos;
use crate::servicos::Configuracao;
use egui::{Align, Color32, Layout, RichText, TextureHandle, TextureOptions, Ui, Vec2};
use pp_app_core::dialogs::{InitialScreenAction, InitialScreenViewModel};
use pp_core::geometry::RectangleF;
use pp_core::map_display::MapServices;
use pp_core::user_settings::UserSettings;
use pp_skia::SkiaGraphicsTarget;
use pp_skia::skia_safe as sk;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// The size of the window (`Width`, `Height`).
pub const TAMANHO: Vec2 = Vec2::new(335.0, 445.0);
/// The size of the window while a dialog is drawn over the screen: the dialogs of C# are windows of their own (the new
/// event wizard is 560 x 380), larger than the initial screen.
pub const TAMANHO_COM_DIALOGO: Vec2 = Vec2::new(640.0, 520.0);
/// The title (`InitialScreen_Text`).
#[allow(non_snake_case)]
pub fn TITULO() -> &'static str {
    crate::t("InitialScreen_Text", "Welcome to Purple Pen")
}
/// The height of the logo (`logoPanel`).
const ALTURA_LOGO: f32 = 117.0;

/// The initial screen.
pub struct EcraInicial {
    /// The view model.
    pub vm: InitialScreenViewModel,
    logo: Option<(TextureHandle, u32)>,
    em_curso: Option<Receiver<(InitialScreenViewModel, InitialScreenAction)>>,
}

impl EcraInicial {
    /// The screen of the settings and the program folder of a configuration.
    pub fn new(cfg: &Configuracao) -> EcraInicial {
        let ultimo = UserSettings::current().last_loaded_file.unwrap_or_default();
        EcraInicial { vm: InitialScreenViewModel::new(&ultimo, &cfg.pasta_programa), logo: None, em_curso: None }
    }

    /// `OkCommand` is running (a dialog of it may be open).
    pub fn ocupado(&self) -> bool {
        self.em_curso.is_some()
    }

    /// Runs `OkCommand` on a helper thread.
    pub fn ok(&mut self, servico: &Arc<ServicoDialogos>) {
        if self.em_curso.is_some() {
            return;
        }
        let (envio, rececao) = channel();
        let mut vm = self.vm.clone();
        let servico = Arc::clone(servico);
        let iniciado = std::thread::Builder::new().name("pp-app-inicial".to_string()).spawn(move || {
            let acao = vm.ok(&*servico);
            let _ = envio.send((vm, acao));
        });
        if iniciado.is_ok() {
            self.em_curso = Some(rececao);
        }
    }

    /// Draws the screen; the action of OK when it is known.
    pub fn desenhar(
        &mut self,
        ui: &mut Ui,
        servico: &Arc<ServicoDialogos>,
        mapa: &MapServices,
    ) -> Option<InitialScreenAction> {
        let mut resultado = None;
        if let Some(rx) = &self.em_curso
            && let Ok((vm, acao)) = rx.try_recv()
        {
            self.vm = vm;
            self.em_curso = None;
            if !matches!(acao, InitialScreenAction::None) {
                resultado = Some(acao);
            }
        }
        let livre = self.em_curso.is_none();
        // A modal dialog waits over the screen (the clicks are stopped by the modal; the keys are not).
        let sob_dialogo = servico.ha_pedido() || servico.dono_desativado();
        if !livre && !sob_dialogo {
            // The helper thread is about to answer, and does not wake the interface.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
        let largura = ui.available_width();
        self.desenhar_logo(ui, mapa, largura);
        let escuro = ui.visuals().dark_mode;
        let cor = |chave: &str| pp_ui::tema::token_cor(escuro, chave);
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().min.y, (1.0, cor("DarkGreyBorder")));
        ui.add_space(1.0);
        egui::Panel::bottom("pp-inicial-aviso")
            .frame(egui::Frame::new().fill(cor("NoticeBackground")).inner_margin(12.0))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(crate::t(
                            "InitialScreen_label1_Text",
                            "Purple Pen is free software and may be copied and shared. Development of Purple Pen is \
                             supported only by your donations.",
                        ))
                        .color(cor("NoticeForeground")),
                    );
                    ui.add_space(8.0);
                    let r = ui.add(egui::Link::new(
                        RichText::new(crate::t("InitialScreen_donationLink_Text", "Make a donation"))
                            .strong()
                            .size(16.0)
                            .underline(),
                    ));
                    if r.clicked() {
                        crate::servicos::abrir_url(InitialScreenViewModel::DONATION_URL);
                    }
                });
            });
        let fundo = ui.visuals().panel_fill;
        egui::CentralPanel::no_frame().show(ui, |ui| {
            egui::Frame::new()
                .fill(fundo)
                .inner_margin(egui::Margin { left: 20, right: 16, top: 16, bottom: 12 })
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.add_enabled_ui(livre, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let grande = 15.0;
                        let opcao = |ui: &mut Ui, escolhida: bool, texto: &str| {
                            ui.radio(escolhida, RichText::new(texto).size(grande)).clicked()
                        };
                        let vm = &mut self.vm;
                        if opcao(
                            ui,
                            vm.create_new_selected,
                            crate::t("InitialScreen_createNewRadioButton_Text", "Create a new event..."),
                        ) {
                            escolher(vm, 0);
                        }
                        if opcao(
                            ui,
                            vm.open_existing_selected,
                            crate::t("InitialScreen_openExistingRadioButton_Text", "Open an existing event..."),
                        ) {
                            escolher(vm, 1);
                        }
                        let ultimo = match (&vm.last_loaded_file_base_name, vm.is_last_event_available) {
                            (Some(nome), true) => {
                                crate::t("MiscText_OpenLastEvent", "Open \"{0}\"").replace("{0}", nome)
                            }
                            _ => {
                                crate::t("InitialScreen_openLastRadioButton_Text", "Open last viewed event").to_string()
                            }
                        };
                        ui.add_enabled_ui(vm.is_last_event_available, |ui| {
                            if opcao(ui, vm.open_last_selected, &ultimo) {
                                escolher(vm, 2);
                            }
                        });
                        ui.add_enabled_ui(vm.is_sample_event_available, |ui| {
                            if opcao(
                                ui,
                                vm.open_sample_selected,
                                crate::t("InitialScreen_openSampleRadioButton_Text", "Open a sample event"),
                            ) {
                                escolher(vm, 3);
                            }
                        });
                        ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
                            let ok = pp_ui::controlos::botao(
                                ui,
                                crate::t("AboutForm_okButton_Text", "OK"),
                                pp_ui::controlos::EstiloBotao::Primario,
                            );
                            // Enter belongs to the modal dialog over the screen, when there is one (batch 5.7-2b: the
                            // Enter that closed a dialog also chose OK here and opened "Open an existing event").
                            if ok.clicked() || (!sob_dialogo && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                                self.ok(servico);
                            }
                        });
                    });
                });
        });
        resultado
    }

    fn desenhar_logo(&mut self, ui: &mut Ui, mapa: &MapServices, largura: f32) {
        let ppp = ui.ctx().pixels_per_point();
        let w = (largura * ppp).round().max(1.0) as u32;
        if self.logo.as_ref().is_none_or(|(_, lw)| *lw != w) {
            let h = (ALTURA_LOGO * ppp).round().max(1.0) as u32;
            if let Some(img) = desenhar_logo(mapa, w, h, ppp) {
                self.logo = Some((ui.ctx().load_texture("pp-logo", img, TextureOptions::LINEAR), w));
            }
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(largura, ALTURA_LOGO), egui::Sense::hover());
        ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
        if let Some((t, _)) = &self.logo {
            ui.painter().image(
                t.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}

/// Selects one of the four radio buttons (the `GroupName` of the window).
fn escolher(vm: &mut InitialScreenViewModel, i: usize) {
    vm.create_new_selected = i == 0;
    vm.open_existing_selected = i == 1;
    vm.open_last_selected = i == 2;
    vm.open_sample_selected = i == 3;
}

/// The logo (`LogoPanel_Paint`, `LogoDrawing.DrawPurplePenLogo`) at `ppp` physical pixels per point.
pub(crate) fn desenhar_logo(mapa: &MapServices, w: u32, h: u32, ppp: f32) -> Option<egui::ColorImage> {
    let info = sk::ImageInfo::new((w as i32, h as i32), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let mut sup = sk::surfaces::raster(&info, None, None)?;
    {
        let tela = sup.canvas();
        tela.clear(sk::Color::WHITE);
        tela.scale((ppp, ppp));
        let mut g = SkiaGraphicsTarget::new(tela, None, 1.0);
        let rect = RectangleF::new(0.0, 0.0, w as f32 / ppp, h as f32 / ppp);
        let _ = pp_core::logo_drawing::draw_purple_pen_logo(
            &mut g,
            rect,
            mapa.text_metrics.as_ref(),
            mapa.bitmap_loader.as_ref(),
        );
    }
    let linha = info.min_row_bytes();
    let mut rgba = vec![0u8; linha * h as usize];
    sup.read_pixels(&info, &mut rgba, linha, (0, 0)).then_some(())?;
    Some(egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba))
}
