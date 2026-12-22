//! `AddTextLineDialog`: a line of text before or after a control, for this course or for all courses.

use super::{Estado, cabecalho, combo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::AddTextLineDialogViewModel;
use std::sync::Arc;

/// A text with the name of the object in place of `{0}` (written "(0)" in some translations); after the text in the
/// languages whose text has no `{0}`.
fn com_objeto(texto: &str, objeto: &str) -> String {
    let texto = texto.replace("(0)", "{0}");
    if texto.contains("{0}") { texto.replace("{0}", objeto) } else { format!("{texto} {objeto}") }
}

/// The view; `Some(ok)` when the dialog closes. Enter adds a line to the text, so only OK closes it.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut AddTextLineDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("AddTextLine_Text", "Add Text Line"), 438.0);
    ui.label(crate::t(
        "AddTextLine_textLineLabel_Text",
        "Enter text to place on separate line of control descriptions:",
    ));
    let r = ui.add(egui::TextEdit::multiline(&mut vm.text).desired_rows(4).desired_width(410.0));
    pp_ui::controlos::anotar(ui, "campo:textBoxText", r.rect);
    if r.has_focus() {
        pp_ui::controlos::reservar_enter(ui.ctx());
    }
    ui.add_space(8.0);
    egui::Grid::new("grelhaPosicao").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label(crate::t("AddTextLine_positionLabel_Text", "Position:"));
        let acima = com_objeto(crate::t("AddTextLine_comboBoxPosition_Items", "Above {0}"), &vm.object_name);
        let abaixo = com_objeto(crate::t("AddTextLine_comboBoxPosition_Items1", "Below {0}"), &vm.object_name);
        let mut i = vm.position_index.clamp(0, 1) as usize;
        if combo(ui, "comboBoxPosition", 200.0, &mut i, &[&acima, &abaixo]) {
            vm.position_index = i as i32;
        }
        ui.end_row();
        ui.label(crate::t("AddTextLine_coursesLabel_Text", "Courses:"));
        ui.add_enabled_ui(vm.is_courses_enabled(), |ui| {
            let todos =
                com_objeto(crate::t("AddTextLine_comboBoxCourses_Items1", "All courses with {0}"), &vm.object_name);
            let mut i = vm.courses_index.clamp(0, 1) as usize;
            if combo(
                ui,
                "comboBoxCourses",
                200.0,
                &mut i,
                &[crate::t("AddTextLine_comboBoxCourses_Items", "This course only"), &todos],
            ) {
                vm.courses_index = i as i32;
            }
        });
        ui.end_row();
    });
    rodape(ui, "ItemAddTextLine.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
