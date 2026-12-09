//! `OverwritingFilesDialog`: the files that already exist and that the export is going to replace ("Confirm Replace
//! Files"). Replace continues with the export, Cancel goes back to the dialog of the settings.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::OverwritingFilesDialogViewModel;
use pp_ui::controlos::item_lista;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut OverwritingFilesDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("OverwritingOcadFilesDialog_Text", "Confirm Replace Files"), 436.0);
    ui.add(
        egui::Label::new(crate::t(
            "OverwritingOcadFilesDialog_confirmReplaceLabel_Text",
            "The following files already exist. If you continue, they will be replaced.",
        ))
        .wrap(),
    );
    ui.add_space(8.0);
    ScrollArea::vertical().id_salt("listBoxFiles").max_height(200.0).min_scrolled_height(120.0).show(ui, |ui| {
        ui.set_width(436.0);
        for (k, nome) in vm.filenames.iter().enumerate() {
            if item_lista(ui, est.selecao == Some(k), nome, 0.0).clicked() {
                est.selecao = Some(k);
            }
        }
    });
    rodape(ui, "", crate::t("OverwritingOcadFilesDialog_buttonOK_Text", "Replace"), true)
}
