//! `AboutDialog` ("About Purple Pen"): the logo (`SkiaDrawingView`, drawn by `LogoDrawing.DrawPurplePenLogo`), the version,
//! the copyright and the disclaimer, and the buttons Help, "View Full License", "Credits" and OK. "View Full License" opens
//! the license dialog on top of this one and "Credits" opens the help topic, as the code-behind of the C# does.

use super::{Estado, cabecalho, lancar, trazer_de_volta};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Color32, Layout, Margin, RichText, TextureHandle, TextureOptions, Ui, Vec2};
use pp_app_core::dialogs::{AboutDialogViewModel, LicenseDialogViewModel};
use pp_core::services::DialogService;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda};
use pp_ui::tema::{fonte, tipografia};
use std::sync::Arc;

/// `Width` of the window.
const LARGURA: f32 = 447.0;
/// `Height` of the window.
const ALTURA: f32 = 439.0;
/// `Height` of the logo panel.
const ALTURA_LOGO: f32 = 146.0;

/// `AboutForm_copyrightLabel_Text`.
const DIREITOS: &str = "Copyright \u{A9} by Peter Golde";
/// `AboutForm_freeLabel_Text`.
#[allow(non_snake_case)]
fn LIVRE() -> &'static str {
    crate::t("AboutForm_freeLabel_Text", "Purple Pen is free software and may be copied and shared.")
}
/// `AboutForm_disclaimerLabel_Text`.
#[allow(non_snake_case)]
fn AVISO() -> &'static str {
    crate::t(
        "AboutForm_disclaimerLabel_Text",
        "THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.",
    )
}

/// The picture of the logo, with the width in pixels that it was drawn for.
#[derive(Default)]
struct EstadoSobre {
    logo: Option<(TextureHandle, u32)>,
}

/// The view; `Some(ok)` when the dialog closes (only OK, or Esc, closes it).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut AboutDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("AboutForm_Text", "About Purple Pen"), LARGURA);
    ui.set_max_width(LARGURA);
    trazer_de_volta(ui, est, vm);
    logo(ui, est);
    let grande = |texto: &str| RichText::new(texto).font(fonte(tipografia::GRANDE));
    egui::Frame::NONE.inner_margin(Margin { left: 88, right: 16, top: 8, bottom: 0 }).show(ui, |ui| {
        ui.set_width(LARGURA - 88.0 - 16.0);
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(grande(&vm.version_label()));
        ui.label(grande(&vm.bitness_text));
        ui.add_space(8.0);
        ui.label(grande(DIREITOS));
        ui.add_space(4.0);
        ui.add(egui::Label::new(grande(LIVRE())).wrap());
    });
    egui::Frame::NONE.inner_margin(Margin { left: 13, right: 16, top: 12, bottom: 0 }).show(ui, |ui| {
        ui.set_width(LARGURA - 13.0 - 16.0);
        ui.add(egui::Label::new(RichText::new(AVISO()).font(fonte(tipografia::LEGENDA))).wrap());
    });
    // The button row sits at the bottom of the window of C#.
    // When the dialog scrolls (small screens) the button row is fixed at its bottom instead.
    if !super::rodape_esta_fixo(ui.ctx()) {
        let livre = ALTURA - ui.min_rect().height() - 44.0;
        ui.add_space(livre.max(8.0));
    }
    let mut fim = None;
    let ocupado = est.ocupado();
    super::rodape_livre(ui, |ui| {
        ui.add_enabled_ui(!ocupado, |ui| {
            ui.horizontal(|ui| {
                if botao_ajuda(ui).clicked() {
                    crate::servicos::abrir_url("http://help.purple-pen.org/HelpAbout.htm");
                }
                ui.add_space(4.0);
                if botao(ui, crate::t("AboutForm_licenseButton_Text", "View Full License"), EstiloBotao::Normal)
                    .clicked()
                {
                    // `ShowDialogAsync(new LicenseDialogViewModel())`: a modal dialog opens from a helper thread.
                    lancar(est, srv, vm, |_, srv| {
                        srv.show_dialog(&mut LicenseDialogViewModel::default());
                    });
                }
                if botao(ui, crate::t("AboutForm_creditsButton_Text", "Credits"), EstiloBotao::Normal).clicked() {
                    crate::servicos::abrir_url("http://help.purple-pen.org/Credits.htm");
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if botao(ui, crate::t("AboutForm_okButton_Text", "OK"), EstiloBotao::Primario).clicked() {
                        fim = Some(true);
                    }
                });
            });
        })
    });
    if fim.is_none() && !ocupado && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        fim = Some(true);
    }
    fim
}

/// The logo panel: white, with the logo drawn at the pixel density of the screen.
fn logo(ui: &mut Ui, est: &mut Estado) {
    let ppp = ui.ctx().pixels_per_point();
    let w = (LARGURA * ppp).round().max(1.0) as u32;
    let local = est.local::<EstadoSobre>();
    if local.logo.as_ref().is_none_or(|(_, lw)| *lw != w) {
        let h = (ALTURA_LOGO * ppp).round().max(1.0) as u32;
        if let Some(img) = crate::ecra_inicial::desenhar_logo(&crate::servicos::servicos_mapa(), w, h, ppp) {
            local.logo = Some((ui.ctx().load_texture("pp-logo-sobre", img, TextureOptions::LINEAR), w));
        }
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(LARGURA, ALTURA_LOGO), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
    if let Some((textura, _)) = &local.logo {
        ui.painter().image(
            textura.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}
