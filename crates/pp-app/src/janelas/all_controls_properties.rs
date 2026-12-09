//! `AllControlsPropertiesDialog`: the printing scale and the appearance of the descriptions of All Controls.

use super::{Estado, MA_ESCALA, cabecalho, combo, combo_editavel, erro, grupo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::AllControlsPropertiesDialogViewModel;
use pp_core::event_db::DescriptionKind;
use std::sync::Arc;

pub(super) const TIPOS_DESCRICAO: [DescriptionKind; 3] =
    [DescriptionKind::Symbols, DescriptionKind::Text, DescriptionKind::SymbolsAndText];
#[allow(non_snake_case)]
pub(super) fn NOMES_DESCRICAO() -> [&'static str; 3] {
    [
        crate::t("AddCourse_descKindCombo_Items", "Symbols"),
        crate::t("AddCourse_descKindCombo_Items1", "Text"),
        crate::t("AddCourse_descKindCombo_Items2", "Symbols and text"),
    ]
}

/// The view; `Some(ok)` when the dialog closes (the scale is validated when OK is pressed, as in `AddCourseDialog`).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut AllControlsPropertiesDialogViewModel,
    _est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("AllControlsProperties_Text", "All Controls Properties"), 380.0);
    ui.label(crate::t(
        "AllControlsProperties_allControlsPropertiesLabel_Text",
        "These settings control how the map and descriptions for All Controls are printed.",
    ));
    ui.add_space(8.0);
    grupo(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
        egui::Grid::new("grelhaAparencia").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(crate::t("AddCourse_mapScaleLabel_Text", "Map printing scale:"));
            ui.horizontal(|ui| {
                ui.label(crate::t("AddCourse_oneToPrefixLabel_Text", "1 : "));
                let itens = vm.available_print_scales.clone();
                combo_editavel(ui, "scaleCombo", &mut vm.print_scale_text, &itens, 120.0);
            });
            ui.end_row();
            ui.label(crate::t("AddCourse_descriptionAppearanceLabel_Text", "Description appearance:"));
            let mut i = TIPOS_DESCRICAO.iter().position(|t| *t == vm.desc_kind).unwrap_or(0);
            if combo(ui, "descKindCombo", 140.0, &mut i, &NOMES_DESCRICAO()) {
                vm.desc_kind = TIPOS_DESCRICAO[i];
            }
            ui.end_row();
        });
    });
    let fim = rodape(ui, "AllControlsProperties.htm", crate::t("AboutForm_okButton_Text", "OK"), true);
    if fim == Some(true) {
        let escala = vm.print_scale();
        if !(100.0..=100000.0).contains(&escala) {
            erro(srv, MA_ESCALA().to_string());
            return None;
        }
    }
    fim
}
