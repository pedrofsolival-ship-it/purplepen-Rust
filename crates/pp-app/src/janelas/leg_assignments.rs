//! `LegAssignmentsDialog`: the relay legs fixed to each branch, in an editable table.

use super::{Estado, cabecalho, erro_bloqueante, lancar, receber, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{Color32, ScrollArea, Ui};
use pp_app_core::dialogs::LegAssignmentsDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, grelha_editavel};
use std::sync::Arc;

/// The color of a row (`RowBackgroundColor`: `White` or `#AARRGGBB`), light enough to read the text over it.
fn fundo(cor: &str) -> Option<Color32> {
    let hex = cor.strip_prefix('#')?;
    let valor = u32::from_str_radix(hex, 16).ok()?;
    let (r, g, b) = (((valor >> 16) & 0xFF) as u8, ((valor >> 8) & 0xFF) as u8, (valor & 0xFF) as u8);
    Some(Color32::from_rgba_unmultiplied(r, g, b, 70))
}

/// The view; `Some(ok)` when the dialog closes. OK validates the assignments (`Validate`, which asks the controller,
/// so it runs on a helper thread) and shows the error if there is one.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut LegAssignmentsDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if let Some((novo, valido)) = receber::<LegAssignmentsDialogViewModel, bool>(ui, est) {
        *vm = novo;
        if valido {
            return Some(true);
        }
    }
    cabecalho(ui, crate::t("LegAssignmentsDialog_Text", "Leg Assignments"), 380.0);
    ui.label(
        crate::t("LegAssignmentsDialog_labelDescription_Text", "To assign a specific leg to a specific branch, type the leg number(s) below. Legs not assigned to a branch will be distributed among remaining branches randomly."),
    );
    if botao(ui, crate::t("LegAssignmentsDialog_linkLabel_Text", "More information..."), EstiloBotao::Normal).clicked()
    {
        crate::servicos::abrir_url("http://help.purple-pen.org/VariationFixedBranches.htm");
    }
    ui.add_space(8.0);
    let ocupado = est.ocupado();
    let mut linhas: Vec<Vec<String>> = vm.rows.iter().map(|f| vec![f.branch(), f.legs_text.clone()]).collect();
    let antes = linhas.clone();
    let fundos: Vec<Option<Color32>> = vm.rows.iter().map(|f| fundo(f.row_background_color())).collect();
    ui.add_enabled_ui(!ocupado, |ui| {
        ScrollArea::vertical().id_salt("legGrid").max_height(250.0).min_scrolled_height(250.0).show(ui, |ui| {
            grelha_editavel(
                ui,
                "legGrid",
                &[
                    (crate::t("LegAssignmentsDialog_BranchColumn_HeaderText", "Branch"), 120.0, false),
                    (crate::t("LegAssignmentsDialog_LegsColumn_HeaderText", "Legs"), 200.0, true),
                ],
                &mut linhas,
                &fundos,
                &mut est.selecao,
            );
        });
    });
    for (fila, (nova, velha)) in vm.rows.iter_mut().zip(linhas.iter().zip(&antes)) {
        if nova[1] != velha[1] {
            fila.legs_text = nova[1].clone();
        }
    }
    let fim = rodape(ui, "VariationFixedBranches.htm", crate::t("AboutForm_okButton_Text", "OK"), !ocupado);
    if fim == Some(true) {
        lancar(est, srv, vm, |copia, servico| match copia.validate() {
            Some(erro) => {
                erro_bloqueante(servico, erro);
                false
            }
            None => true,
        });
        return None;
    }
    fim
}
