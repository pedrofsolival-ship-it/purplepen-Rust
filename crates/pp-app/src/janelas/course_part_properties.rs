//! `CoursePartPropertiesDialog`: the options of one part of a multi-part course.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::CoursePartPropertiesDialogViewModel;
use pp_core::event_db::PartOptions;
use pp_ui::controlos::caixa_marcar;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CoursePartPropertiesDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CoursePartProperties_Text", "Course Part Properties"), 380.0);
    ui.label(crate::t(
        "CoursePartProperties_label1_Text",
        "These settings control the appearance of this part of a multi-part course.",
    ));
    ui.add_space(8.0);
    let mut opcoes = vm.part_options.unwrap_or(PartOptions::DEFAULT);
    ui.add_enabled_ui(vm.show_finish_circle_enabled, |ui| {
        if caixa_marcar(
            ui,
            &mut opcoes.show_finish,
            crate::t("CoursePartProperties_checkBoxDisplayFinish_Text", "Display finish circle on this course part"),
        )
        .changed()
        {
            vm.part_options = Some(opcoes);
        }
    });
    rodape(ui, "CoursePartProperties.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
