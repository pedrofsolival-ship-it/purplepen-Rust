//! `CourseLoadDialog`: the number of competitors on each course, in an editable table.

use super::{Estado, MA_CARGA, cabecalho, erro, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::CourseLoadDialogViewModel;
use pp_ui::controlos::grelha_editavel;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes. OK checks the loads (`FindInvalidLoad`) and selects the bad row.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CourseLoadDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CourseLoad_Text", "Course Load"), 400.0);
    ui.label(crate::t(
        "CourseLoad_courseLoadLabel_Text",
        "Set the number of competitors on each course by clicking in the second column and typing a number.",
    ));
    ui.add_space(8.0);
    let mut linhas: Vec<Vec<String>> =
        vm.rows.iter().map(|f| vec![f.course_name().to_string(), f.load_text.clone()]).collect();
    let antes = linhas.clone();
    ScrollArea::vertical().id_salt("courseLoadGrid").max_height(300.0).min_scrolled_height(300.0).show(ui, |ui| {
        grelha_editavel(
            ui,
            "courseLoadGrid",
            &[
                (crate::t("ChangeText_courseNameMenuItem_Text", "Course Name"), 240.0, false),
                (crate::t("CourseLoad_Load_HeaderText", "Competitor Load"), 130.0, true),
            ],
            &mut linhas,
            &[],
            &mut est.selecao,
        );
    });
    for (fila, (nova, velha)) in vm.rows.iter_mut().zip(linhas.iter().zip(&antes)) {
        if nova[1] != velha[1] {
            fila.load_text = nova[1].clone();
        }
    }
    let fim = rodape(ui, "CourseCompetitorLoad.htm", crate::t("AboutForm_okButton_Text", "OK"), true);
    if fim == Some(true)
        && let Some(i) = vm.find_invalid_load()
    {
        est.selecao = Some(i);
        erro(srv, MA_CARGA().to_string());
        return None;
    }
    fim
}
