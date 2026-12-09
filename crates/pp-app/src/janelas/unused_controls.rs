//! `UnusedControlsDialog`: the controls that no course uses, with a check box each; Delete removes the checked ones.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::UnusedControlsDialogViewModel;
use pp_ui::controlos::caixa_marcar;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes. `controls_to_delete` lists the checked controls (all of them are
/// checked when the dialog opens, as in the `ControlItems` of C#).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut UnusedControlsDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if !est.iniciado {
        est.iniciado = true;
        vm.controls_to_delete = vm.unused_controls.iter().map(|(id, _)| *id).collect();
    }
    cabecalho(ui, crate::t("ReportText_EventAudit_UnusedControls", "Unused Controls"), 270.0);
    ui.label(
        crate::t("UnusedControls_unusedControlsLabel_Text", "The following controls are in the All Controls collection, but not used in any course. Click Delete to remove all checked controls."),
    );
    ui.add_space(8.0);
    ScrollArea::vertical().id_salt("unusedList").max_height(220.0).min_scrolled_height(220.0).show(ui, |ui| {
        for (id, nome) in &vm.unused_controls {
            let mut marcado = vm.controls_to_delete.contains(id);
            if caixa_marcar(ui, &mut marcado, nome).changed() {
                if marcado {
                    vm.controls_to_delete.push(*id);
                } else {
                    vm.controls_to_delete.retain(|c| c != id);
                }
            }
        }
    });
    rodape(ui, "EventRemoveUnusedControls.htm", crate::t("UnusedControls_okButton_Text", "Delete"), true)
}
