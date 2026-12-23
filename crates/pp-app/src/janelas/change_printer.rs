//! `ChangePrinterDialog` (batch 5.6): the printers of the system, with the current one chosen and the default one
//! marked. It replaces the print dialog of Windows Forms that the C# shows for "Change Printer..." (see
//! `ChangePrinterDialogViewModel`). OK keeps the chosen printer; a double click chooses and closes.
//! In Windows a button opens the window of the driver with the properties of the printer; the dialog waits for it.

use super::{Estado, cabecalho, rodape_extra};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::ChangePrinterDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, item_lista};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ChangePrinterDialogViewModel,
    _est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if vm.properties.as_ref().is_some_and(|p| p.is_open()) {
        ui.disable();
    }
    // The text of the button that opens the dialog, without its ellipsis.
    let titulo = crate::t("PrintCourses_printerChange_Text", "Change Printer...").trim_end_matches(['.', '\u{2026}']);
    cabecalho(ui, titulo, 400.0);
    ui.label(crate::t("PrintCourses_printerLabel_Text", "Printer:"));
    ui.add_space(4.0);
    let mut duplo = false;
    ScrollArea::vertical().id_salt("listBoxPrinters").max_height(220.0).min_scrolled_height(120.0).show(ui, |ui| {
        ui.set_width(400.0);
        for impressora in vm.printers.clone() {
            let resposta = item_lista(ui, vm.selected == impressora, &vm.display_name(&impressora), 0.0);
            if resposta.clicked() {
                vm.selected = impressora.clone();
            }
            if resposta.double_clicked() {
                vm.selected = impressora;
                duplo = true;
            }
        }
    });
    if duplo && vm.can_ok() {
        return Some(true);
    }
    let pode = vm.can_ok();
    rodape_extra(ui, "", crate::t("AboutForm_okButton_Text", "OK"), pode, |ui| {
        let Some(propriedades) = &vm.properties else { return };
        ui.add_enabled_ui(pode, |ui| {
            let texto = crate::t("ChangePrinter_propertiesButton_Text", "Printer Properties...");
            let dica = crate::t(
                "ChangePrinter_propertiesHint_Text",
                "Paper tray, quality, two-sided printing and other settings of the printer. They are used until the \
                 program closes.",
            );
            if botao(ui, texto, EstiloBotao::Normal).on_hover_text(dica).clicked() {
                let (srv, ctx) = (Arc::clone(srv), ui.ctx().clone());
                propriedades.open(&vm.selected, move |erro| {
                    ctx.request_repaint();
                    if let Some(erro) = erro {
                        super::erro_bloqueante(&srv, erro);
                    }
                });
            }
        });
    })
}
