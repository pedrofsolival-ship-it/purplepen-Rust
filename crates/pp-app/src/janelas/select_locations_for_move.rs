//! `SelectLocationsForMoveDialog`: the owned window of "move all controls" that guides the user through the steps (select
//! a control, choose its new location, confirm) while the map is clicked. The state is in the view model, shared with the
//! controller callbacks. The commands that start from the window (`Start`, `Back`, `Confirm`, `HandleClosing`) need the
//! controller, so they are asked of the worker thread of the main window ([`crate::nucleo`], batch 5.7-2a, as "set print
//! area" in batch 5.5c): they run in order with the clicks on the map, and the idle update after "Confirm" runs after it.
//! Each task locks the controller and calls the `*_with` variant on a copy of the view model, which shares its state
//! with the window, so the view model of the window is never locked by the worker.

use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use crate::nucleo::Tarefa;
use egui::{Align, Layout, RichText, Ui};
use pp_app_core::dialogs::{DialogStage, SelectLocationsForMoveDialogViewModel};
use pp_app_core::lock_controller;
use pp_core::controller::Controller;
use pp_ui::controlos::{EstiloBotao, botao};
use std::sync::Arc;

fn passo(ui: &mut Ui, atual: bool, texto: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(if atual { "\u{25B6}" } else { "  " }).strong());
        if atual {
            ui.label(RichText::new(texto).strong());
        } else {
            ui.label(texto);
        }
    });
}

/// A command of the window: a task of the worker that locks the controller, when the window has a controller and the
/// worker (the host of the owned dialogs sets [`Estado::partilhado`]); otherwise it runs at once without a controller.
fn pedir(
    est: &mut Estado,
    vm: &SelectLocationsForMoveDialogViewModel,
    f: fn(&SelectLocationsForMoveDialogViewModel, Option<&mut Controller>),
) {
    match vm.controller.clone().filter(|_| est.partilhado.is_some()) {
        Some(controlador) => {
            let copia = vm.clone();
            let tarefa: Tarefa = Box::new(move |_| f(&copia, Some(&mut lock_controller(&controlador))));
            est.trabalho.push(tarefa);
        }
        None => f(vm, None),
    }
}

/// The view; `Some(ok)` when the window closes (Confirm answers OK, Cancel answers not OK).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut SelectLocationsForMoveDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if !est.iniciado {
        est.iniciado = true;
        pedir(est, vm, SelectLocationsForMoveDialogViewModel::start_with);
    }
    let v = vm.view();
    cabecalho(ui, crate::t("CommandNameText_MoveAllControls", "Move All Controls"), 400.0);
    passo(
        ui,
        v.stage == DialogStage::SelectFirstControl,
        crate::t("SelectLocationsForMove_labelFirstControl_Text", "Select first control or registration mark to move"),
    );
    passo(
        ui,
        v.stage == DialogStage::MoveFirstControl,
        crate::t("SelectLocationsForMove_labelFirstNewLocation_Text", "Choose new location for first control/mark"),
    );
    if v.show_second_control_rows {
        passo(
            ui,
            v.stage == DialogStage::SelectSecondControl,
            crate::t(
                "SelectLocationsForMove_labelSecondControl_Text",
                "Select second control or registration mark to move",
            ),
        );
        passo(
            ui,
            v.stage == DialogStage::MoveSecondControl,
            crate::t(
                "SelectLocationsForMove_labelSecondNewLocation_Text",
                "Choose new location for second control/mark",
            ),
        );
    }
    passo(
        ui,
        v.stage == DialogStage::Confirm,
        crate::t("SelectLocationsForMove_labelConfirmLocations_Text", "Confirm new locations"),
    );
    if v.show_offsets {
        ui.add_space(8.0);
        egui::Grid::new("deslocamentos").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(crate::t("SelectLocationsForMove_labelXOffset_Text", "X Offset:"));
            ui.label(&v.x_offset_text);
            ui.label(crate::t("SelectLocationsForMove_labelYOffset_Text", "Y Offset:"));
            ui.label(&v.y_offset_text);
            ui.end_row();
            if v.show_scale {
                ui.label(crate::t("ChangeMapFile_labelScale_Text", "Scale:"));
                ui.label(&v.scale_text);
            }
            if v.show_rotation {
                ui.label(crate::t("SelectLocationsForMove_labelRotation_Text", "Rotation:"));
                ui.label(&v.rotation_text);
            }
            ui.end_row();
        });
    }
    ui.add_space(12.0);
    let mut fim = None;
    let mut voltar = false;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
            fim = Some(false);
        }
        if v.show_back_button {
            let estilo = if v.back_is_default { EstiloBotao::Primario } else { EstiloBotao::Normal };
            if botao(ui, crate::t("SelectLocationsForMove_buttonBack_Text", "Back"), estilo).clicked() {
                voltar = true;
            }
        }
        if v.show_confirm_button {
            let estilo = if v.confirm_is_default { EstiloBotao::Primario } else { EstiloBotao::Normal };
            if botao(ui, crate::t("SelectLocationsForMove_buttonConfirm_Text", "Confirm"), estilo).clicked() {
                fim = Some(true);
            }
        }
    });
    match fim {
        // Confirm: the worker finishes the move, then runs the idle update (the window closes at once).
        Some(true) => pedir(est, vm, SelectLocationsForMoveDialogViewModel::confirm_with),
        // Closing without confirming: `HandleClosing` finishes the move and undoes the live preview.
        Some(false) => pedir(est, vm, SelectLocationsForMoveDialogViewModel::handle_closing_with),
        None if voltar => pedir(est, vm, SelectLocationsForMoveDialogViewModel::back_with),
        None => {}
    }
    fim
}
