//! `ChangeAllCodesDialog`: the old and the new code of every control, in an editable table.

use super::{CODIGO_REPETIDO, Estado, cabecalho, erro, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::ChangeAllCodesDialogViewModel;
use pp_ui::controlos::grelha_editavel;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes. OK checks that every new code is legal (`FindIllegalCode`) and that
/// no two are equal (`FindDuplicateCode`), selects the bad row and shows the error.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ChangeAllCodesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("ChangeAllCodes_Text", "Change Control Codes"), 360.0);
    ui.label(crate::t(
        "ChangeAllCodes_changeControlCodesLabel_Text",
        "To change the code for one or more controls,click in the \"New Code\" column and enter the new code. ",
    ));
    ui.add_space(8.0);
    let mut linhas: Vec<Vec<String>> = vm
        .rows
        .iter()
        .map(|f| vec![f.old_code.clone().unwrap_or_default(), f.new_code.clone().unwrap_or_default()])
        .collect();
    let antes = linhas.clone();
    ScrollArea::vertical().id_salt("changeCodesGrid").max_height(300.0).min_scrolled_height(300.0).show(ui, |ui| {
        grelha_editavel(
            ui,
            "changeCodesGrid",
            &[
                (crate::t("ChangeAllCodes_OldCode_HeaderText", "Original Code"), 160.0, false),
                (crate::t("ChangeAllCodes_NewCode_HeaderText", "New Code"), 160.0, true),
            ],
            &mut linhas,
            &[],
            &mut est.selecao,
        );
    });
    for (fila, (nova, velha)) in vm.rows.iter_mut().zip(linhas.iter().zip(&antes)) {
        if nova[1] != velha[1] {
            fila.new_code = Some(nova[1].clone());
        }
    }
    let fim = rodape(ui, "ControlsChangeCodes.htm", crate::t("AboutForm_okButton_Text", "OK"), true);
    if fim == Some(true) {
        if let Some((i, motivo)) = vm.find_illegal_code() {
            est.selecao = Some(i);
            erro(srv, motivo.to_string());
            return None;
        }
        if let Some(i) = vm.find_duplicate_code() {
            est.selecao = Some(i);
            let codigo = vm.rows[i].new_code.clone().unwrap_or_default();
            erro(srv, CODIGO_REPETIDO().replace("{0}", &codigo));
            return None;
        }
    }
    fim
}
