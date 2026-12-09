//! `ChangeCourseOrderDialog`: the order of the courses, with Move Up and Move Down.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::ChangeCourseOrderDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, item_lista};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ChangeCourseOrderDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("ChangeCourseOrder_Text", "Course Order"), 480.0);
    ui.label(
        crate::t("ChangeCourseOrder_courseOrderLabel_Text", "Use the \"Move Up\" and \"Move Down\" buttons to change the order that courses are listed in the user interface, reports, and printing."),
    );
    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        ScrollArea::vertical().id_salt("courseOrderList").max_height(280.0).min_scrolled_height(280.0).show(ui, |ui| {
            // The scroll area inherits the horizontal layout of its parent: the items go in a column.
            ui.vertical(|ui| {
                ui.set_width(300.0);
                for k in 0..vm.rows.len() {
                    let nome = vm.rows[k].course_name().to_string();
                    if item_lista(ui, vm.selected_index == k as i32, &nome, 0.0).clicked() {
                        vm.selected_index = k as i32;
                    }
                }
            });
        });
        ui.vertical(|ui| {
            ui.add_enabled_ui(vm.can_move_up(), |ui| {
                if botao(ui, crate::t("ChangeCourseOrder_moveUpButton_Text", "Move up"), EstiloBotao::Normal).clicked()
                {
                    vm.move_up();
                }
            });
            ui.add_space(8.0);
            ui.add_enabled_ui(vm.can_move_down(), |ui| {
                if botao(ui, crate::t("ChangeCourseOrder_moveDownButton_Text", "Move down"), EstiloBotao::Normal)
                    .clicked()
                {
                    vm.move_down();
                }
            });
        });
    });
    rodape(ui, "CourseCourseOrder.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
