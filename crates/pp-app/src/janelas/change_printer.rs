//! `ChangePrinterDialog` (batch 5.6): the printers of the system, with the current one chosen and the default one
//! marked. It replaces the print dialog of Windows Forms that the C# shows for "Change Printer..." (see
//! `ChangePrinterDialogViewModel`). OK keeps the chosen printer; a double click chooses and closes.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::ChangePrinterDialogViewModel;
use pp_ui::controlos::item_lista;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ChangePrinterDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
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
    rodape(ui, "", crate::t("AboutForm_okButton_Text", "OK"), vm.can_ok())
}
