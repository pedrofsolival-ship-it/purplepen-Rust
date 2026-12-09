//! `MoveAllControlsDialog`: the way all the controls are moved (move, scale, rotate).

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::MoveAllControlsDialogViewModel;
use pp_core::move_all_computations::MoveAllControlsAction as Acao;
use pp_ui::controlos::botao_opcao;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut MoveAllControlsDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    // `IsMove` is true when the dialog opens: the action is `Move` unless another one is chosen.
    if vm.action == Acao::None {
        vm.action = Acao::Move;
    }
    cabecalho(ui, crate::t("CommandNameText_MoveAllControls", "Move All Controls"), 420.0);
    ui.label(crate::t(
        "MoveAllControls_labelDescription_Text",
        "Which way would you like to move all controls on the map?",
    ));
    ui.add_space(8.0);
    for (acao, texto) in [
        (Acao::Move, crate::t("MoveAllControls_radioButtonMove_Text", "Move Only")),
        (Acao::MoveScale, crate::t("MoveAllControls_radioButtonMoveAndScale_Text", "Move and Scale")),
        (Acao::MoveRotate, crate::t("MoveAllControls_radioButtonMoveAndRotate_Text", "Move and Rotate")),
        (Acao::MoveRotateScale, crate::t("MoveAllControls_radioButtonMoveRotateScale_Text", "Move, Scale, and Rotate")),
    ] {
        if botao_opcao(ui, vm.action == acao, texto).clicked() {
            vm.action = acao;
        }
    }
    rodape(ui, "EventMoveAllControls.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
