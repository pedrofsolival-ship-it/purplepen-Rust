//! `ViewAdditionalCoursesDialog`: the other courses that are shown together with the current one.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use crate::seletor_percursos::SeletorPercursos;
use egui::Ui;
use pp_app_core::dialogs::ViewAdditionalCoursesDialogViewModel;
use pp_app_core::dialogs::support::CourseSelection;
use pp_core::event_db::CourseDesignator;
use std::sync::Arc;

#[allow(non_snake_case)]
fn INSTRUCTIONS() -> &'static str {
    crate::t("ViewAdditionalCourses_labelInstructions_Text", "Choose additional courses to view with course \"{0}\".")
}

/// The view; `Some(ok)` when the dialog closes. The selector hides the current course (`CourseFilter`) and has
/// neither "All controls" nor parts; OK stores the checked courses in `displayed_courses`.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ViewAdditionalCoursesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("ViewAdditionalCourses_Text", "View Additional Courses"), 290.0);
    ui.label(INSTRUCTIONS().replace("{0}", &vm.course_name));
    ui.add_space(8.0);
    let atual = vm.current_course;
    let seletor =
        est.percursos.get_or_insert_with(|| Box::new(SeletorPercursos::configurado(false, false, false, Some(atual))));
    let mut selecao = CourseSelection {
        selected: vm.displayed_courses.iter().flatten().map(|id| CourseDesignator::new(*id)).collect(),
        ..CourseSelection::default()
    };
    if let Some(controlador) = vm.controller.clone() {
        seletor.desenhar(ui, &controlador, &mut selecao, srv);
    }
    let carregado = seletor.carregado();
    let fim = rodape(ui, "ViewAdditionalCourses.htm", crate::t("AboutForm_okButton_Text", "OK"), carregado);
    if fim == Some(true) {
        vm.displayed_courses = Some(seletor.selecionados().iter().map(CourseDesignator::course_id).collect());
    }
    fim
}
