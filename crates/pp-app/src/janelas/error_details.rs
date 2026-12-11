//! `ErrorDetailsDialog` ("Error Details"): the raw text of the error in a read-only fixed-pitch box, without wrapping (a
//! stack frame is easier to scan on one line), "Copy to Clipboard" and Close.

use super::{Estado, cabecalho, caixa_texto};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, Ui, vec2};
use pp_app_core::dialogs::ErrorDetailsDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes (Close, Enter or Esc).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ErrorDetailsDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("ErrorDetailsDialog_Text", "Error Details"), 676.0);
    ui.set_max_width(676.0);
    let mut texto: &str = &vm.exception_text;
    caixa_texto(ui, "exceptionTextBox", &mut texto, vec2(676.0, 380.0), false, true, "");
    ui.add_space(12.0);
    let mut fim = None;
    super::rodape_livre(ui, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if botao(ui, crate::t("ErrorDetailsDialog_closeButton_Text", "Close"), EstiloBotao::Primario).clicked() {
                fim = Some(true);
            }
            if botao(ui, crate::t("ErrorDetailsDialog_copyButton_Text", "Copy to Clipboard"), EstiloBotao::Normal)
                .clicked()
            {
                // `Clipboard.SetTextAsync`: a failure is ignored (the dialog is shown when the program is in an unknown state).
                ui.ctx().copy_text(vm.exception_text.clone());
            }
        })
    });
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) {
        fim = Some(true);
    }
    fim
}
