//! `MoveControlChoiceDialog`: what to do when a control shared with other courses is moved.

use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use egui::{Key, Ui};
use pp_app_core::dialogs::{MoveControlChoice, MoveControlChoiceDialogViewModel};
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda};
use std::sync::Arc;

#[allow(non_snake_case)]
fn EXPLANATION() -> &'static str {
    crate::t(
        "MoveControlChoiceDialog_labelExplanation_Text",
        "Control \"{0}\" is present in the following other courses. If you move it, those courses will be changed also.",
    )
}

/// The view; `Some(ok)` when the dialog closes (`Choose`: OK for Move and Duplicate, not OK for Do Nothing).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut MoveControlChoiceDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("MoveControlChoiceDialog_Text", "Moving Shared Control"), 440.0);
    ui.label(EXPLANATION().replace("{0}", &vm.code));
    ui.add_space(6.0);
    ui.label(&vm.course_list);
    ui.add_space(10.0);
    let mut escolha = None;
    for (opcao, texto) in [
        (
            MoveControlChoice::Move,
            crate::t("MoveControlChoiceDialog_moveButton_TitleText", "Move Control In All Courses"),
        ),
        (
            MoveControlChoice::Duplicate,
            crate::t("MoveControlChoiceDialog_duplicateButton_TitleText", "Create New Control In This Course"),
        ),
        (MoveControlChoice::Cancel, crate::t("MoveControlChoiceDialog_cancelButton_TitleText", "Do Nothing")),
    ] {
        if botao(ui, texto, EstiloBotao::Normal).clicked() {
            escolha = Some(opcao);
        }
        ui.add_space(4.0);
    }
    if botao_ajuda(ui).clicked() {
        crate::servicos::abrir_url("http://help.purple-pen.org/MovingSharedControl.htm");
    }
    if escolha.is_none() && ui.input(|i| i.key_pressed(Key::Escape)) {
        escolha = Some(MoveControlChoice::Cancel);
    }
    let escolha = escolha?;
    vm.choice = escolha;
    Some(escolha != MoveControlChoice::Cancel)
}
