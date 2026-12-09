//! `ChangeSpecialCoursesDialog`: the courses on which a special object (or a control) is shown.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use crate::seletor_percursos::SeletorPercursos;
use egui::Ui;
use pp_app_core::dialogs::ChangeSpecialCoursesDialogViewModel;
use pp_app_core::dialogs::support::CourseSelection;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes. The selector has the parts of the courses and "All controls" when
/// `show_all_controls`; OK stores the checked designators in `displayed_courses`.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ChangeSpecialCoursesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("ChangeSpecialCourses_Text", "Change Displayed Courses"), 311.0);
    ui.label(crate::t(
        "ChangeSpecialCourses_changeDisplayedCoursesLabel_Text",
        "Choose the courses that this object will be displayed on:",
    ));
    ui.add_space(8.0);
    let todos = vm.show_all_controls;
    let seletor =
        est.percursos.get_or_insert_with(|| Box::new(SeletorPercursos::configurado(todos, true, false, None)));
    let mut selecao = CourseSelection { selected: vm.displayed_courses.clone(), ..CourseSelection::default() };
    if let Some(controlador) = vm.controller.clone() {
        seletor.desenhar(ui, &controlador, &mut selecao, srv);
    }
    let carregado = seletor.carregado();
    let fim = rodape(ui, "EditChangeDisplayedCourses.htm", crate::t("AboutForm_okButton_Text", "OK"), carregado);
    if fim == Some(true) {
        vm.displayed_courses = seletor.selecionados();
    }
    fim
}
