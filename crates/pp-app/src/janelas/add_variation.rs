//! `AddVariationDialog` (`AddVariationDialog.axaml`): a fork or a loop, and its number of branches or loops.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::AddVariationDialogViewModel;
use pp_ui::controlos::botao_opcao;
use std::sync::Arc;

#[allow(non_snake_case)]
fn FORK_SUMMARY() -> &'static str {
    crate::t("MiscText_ForkSummary", "Suitable for use in relays with {0} participants per team.")
}
#[allow(non_snake_case)]
fn LOOP_SUMMARY() -> &'static str {
    crate::t(
        "MiscText_LoopSummary",
        "The central control in the loop will be visited {0} times. There are {1} possible paths through the loops.",
    )
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut AddVariationDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("AddForkDialog_Text", "Add Variation"), 420.0);
    ui.label(crate::t("AddForkDialog_labelWhichType_Text", "What type of variation would you like to add?"));
    ui.add_space(4.0);
    if botao_opcao(ui, !vm.is_loop, crate::t("AddForkDialog_radioButtonFork_Text", "Fork")).clicked() {
        vm.is_loop = false;
    }
    if botao_opcao(ui, vm.is_loop, crate::t("AddForkDialog_radioButtonLoop_Text", "Loop")).clicked() {
        vm.is_loop = true;
    }
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.label(if vm.is_loop {
            crate::t("AddForkDialog_labelNumberLoops_Text", "Number of loops:")
        } else {
            crate::t("AddForkDialog_labelNumberBranches_Text", "Number of branches:")
        });
        egui::ComboBox::from_id_salt("comboBoxNumberBranches")
            .width(79.0)
            .selected_text(vm.number_of_branches.to_string())
            .show_ui(ui, |ui| {
                for item in AddVariationDialogViewModel::branch_counts() {
                    ui.selectable_value(&mut vm.number_of_branches, item, item.to_string());
                }
            });
    });
    ui.add_space(12.0);
    let resumo = if vm.is_loop {
        LOOP_SUMMARY().replace("{0}", &vm.loop_visits().to_string()).replace("{1}", &vm.loop_paths().to_string())
    } else {
        FORK_SUMMARY().replace("{0}", &vm.relay_participants())
    };
    ui.label(resumo);
    rodape(ui, "ItemAddVariation.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
