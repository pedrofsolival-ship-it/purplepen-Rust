//! `CreateGpxDialog`: the courses of the GPX file and the prefix of the names of the waypoints. As in the code-behind, the
//! selector gets the courses and "all courses" of the view model when the dialog opens, and the view model gets them back
//! from the selector (here, as they change).

use super::{Estado, cabecalho, grupo_cheio, percursos, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::CreateGpxDialogViewModel;
use pp_app_core::dialogs::support::CourseSelection;
use pp_core::event_db::{Course, CourseDesignator};
use pp_core::object_store::Id;
use pp_ui::controlos::campo_texto;
use std::sync::Arc;

#[derive(Default)]
struct Local {
    selecao: CourseSelection,
    iniciado: bool,
    ajustado: bool,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CreateGpxDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CreateGpx_Text", "Create GPX File"), 506.0);
    ui.add(
        egui::Label::new(
            crate::t("CreateGpx_headerLabel_Text", "A GPX File contains GPS coordinates for controls, and can be loaded onto a GPS or smartphone to verify the correct location of controls."),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    let mut selecao = std::mem::take(&mut est.local::<Local>().selecao);
    if !est.local::<Local>().iniciado {
        // `courseSelector.SelectedCourses = vm.SelectedCourses` (in `Opened`).
        selecao.selected = vm.selected_courses.iter().map(|id| CourseDesignator::new(*id)).collect();
        est.local::<Local>().iniciado = true;
    }
    super::colunas(ui, |colunas| {
        percursos(&mut colunas[0], est, srv, vm.controller.as_ref(), &mut selecao, false);
        grupo_cheio(&mut colunas[1], crate::t("CreateGpx_waypointGroupBox_Text", "Waypoints"), |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::t("CreateGpx_namePrefixLabel_Text", "Name prefix:"));
                campo_texto(ui, "namePrefixTextBox", &mut vm.code_prefix, 160.0, "");
            });
        });
    });
    est.local::<Local>().selecao = selecao;
    sincronizar(vm, est);
    rodape(ui, "GpsCreateGpxFile.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}

/// `AllCoursesSelected = true` of the opening when the view model asks for it, once the list is loaded; and the
/// `SelectedCourses` and `AllCoursesSelected` of the selector written to the view model.
fn sincronizar(vm: &mut CreateGpxDialogViewModel, est: &mut Estado) {
    let ajustado = est.local::<Local>().ajustado;
    let Some(seletor) = est.percursos.as_mut().filter(|s| s.carregado()) else { return };
    let nenhum = Id::<Course>::none();
    if !ajustado {
        if vm.all_courses_selected {
            let mut escolhidos = seletor.selecionados();
            for no in &seletor.nos {
                if no.tag.course_id() != nenhum && !escolhidos.contains(&no.tag) {
                    escolhidos.push(no.tag.clone());
                }
            }
            seletor.definir_selecionados(&escolhidos);
        }
        est.local::<Local>().ajustado = true;
    }
    let Some(seletor) = est.percursos.as_ref() else { return };
    let ids: Vec<Id<Course>> = seletor.selecionados().iter().map(CourseDesignator::course_id).collect();
    let cursos = seletor.nos.iter().filter(|n| n.tag.course_id() != nenhum).count();
    vm.all_courses_selected = ids.iter().filter(|id| **id != nenhum).count() == cursos;
    vm.selected_courses = ids;
}
