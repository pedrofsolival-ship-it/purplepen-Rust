//! `LicenseDialog` ("Purple Pen License"): the link to the description of the BSD license, OK, and the text of the license in a
//! read-only box.

use super::{Estado, cabecalho, caixa_texto};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, RichText, Ui, vec2};
use pp_app_core::dialogs::LicenseDialogViewModel;
use pp_ui::controlos::{EstiloBotao, anotar, botao};
use std::sync::Arc;

/// `LicenseForm_bsdLicenseLinkLabel_Text`.
#[allow(non_snake_case)]
fn LIGACAO() -> &'static str {
    crate::t("LicenseForm_bsdLicenseLinkLabel_Text", "Purple Pen is provided under a \"BSD\" style license.")
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut LicenseDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("LicenseForm_Text", "Purple Pen License"), 478.0);
    ui.set_max_width(478.0);
    let mut fim = None;
    ui.horizontal(|ui| {
        let r = ui.link(RichText::new(LIGACAO()).underline());
        anotar(ui, "ligacao:bsdLicenseLinkLabel", r.rect);
        if r.clicked() {
            crate::servicos::abrir_url(&vm.bsd_license_url);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if botao(ui, crate::t("AboutForm_okButton_Text", "OK"), EstiloBotao::Primario).clicked() {
                fim = Some(true);
            }
        });
    });
    ui.add_space(8.0);
    let mut texto: &str = &vm.license_text;
    caixa_texto(ui, "licenseTextBox", &mut texto, vec2(478.0, 270.0), true, false, "");
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Enter)) {
        fim = Some(true);
    }
    fim
}
