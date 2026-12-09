//! `AutoNumberingDialog`: the settings of the automatic numbering of the controls.

use super::{Estado, cabecalho, grupo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::AutoNumberingDialogViewModel;
use pp_ui::controlos::{botao_opcao, caixa_marcar};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut AutoNumberingDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("AutoNumbering_Text", "Automatic Numbering"), 440.0);
    ui.label(crate::t(
        "AutoNumbering_automaticNumberingLabel_Text",
        "Newly created controls are automatically numbered according to the following settings.",
    ));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(crate::t("AutoNumbering_startingCodeLabel_Text", "Starting code:"));
        ui.add(egui::DragValue::new(&mut vm.first_code).range(31..=999));
    });
    ui.add_space(6.0);
    caixa_marcar(
        ui,
        &mut vm.disallow_invertible_codes,
        crate::t(
            "AutoNumbering_disallowInvertibleCheckBox_Text",
            "Disallow codes that could be read upside-down (e.g., \"68\"/\"89\")",
        ),
    );
    ui.add_space(8.0);
    grupo(ui, crate::t("AutoNumbering_existingControlsGroupBox_Text", "Existing Controls"), |ui| {
        if botao_opcao(
            ui,
            !vm.renumber_existing,
            crate::t(
                "AutoNumbering_newControlsOnlyRadioButton_Text",
                "Apply these settings to newly created controls only",
            ),
        )
        .clicked()
        {
            vm.renumber_existing = false;
        }
        if botao_opcao(
            ui,
            vm.renumber_existing,
            crate::t("AutoNumbering_renumberExistingRadioButton_Text", "Renumber existing controls also"),
        )
        .clicked()
        {
            vm.renumber_existing = true;
        }
    });
    rodape(ui, "ControlsAutomaticNumbering.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
