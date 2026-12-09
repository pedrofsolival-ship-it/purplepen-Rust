//! `UpdateAvailableDialog` ("Update Available"): the message of the new version, its release notes in a scrolling box, and the
//! buttons of the phase of the view model: "Remind Me Later" and "Download and Install" (asking), OK (release notes only)
//! or the progress bar with Cancel (downloading). The automatic update of C# (`UpdateManager`, `CoreUpdater`) is not
//! ported: nobody makes this view model with a file to download, so the view only shows the information. "Download and
//! Install" raises `DownloadRequested` (`UpdateAvailableDialogViewModel::download`) and closes the dialog with OK; whoever
//! shows it reads `take_download_requested`.

use super::{Estado, cabecalho, caixa_texto};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Color32, Key, Layout, Ui, vec2};
use pp_app_core::dialogs::UpdateAvailableDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, tamanho_botao};
use pp_ui::tema::{fonte, tipografia};
use std::sync::Arc;

/// The width of the content (`Width` 480 and `Margin` 16).
const LARGURA: f32 = 448.0;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut UpdateAvailableDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("UpdateAvailable_Text", "Update Available"), LARGURA);
    ui.set_max_width(LARGURA);
    ui.add(egui::Label::new(&vm.message).wrap());
    ui.add_space(12.0);
    // The release notes: as tall as their text, between 80 and 220 (`MinHeight`, `MaxHeight`).
    let altura = ui
        .painter()
        .layout(vm.release_message.clone(), fonte(tipografia::COMPACTO), Color32::WHITE, LARGURA - 28.0)
        .size()
        .y
        + 20.0;
    let mut notas: &str = &vm.release_message;
    caixa_texto(ui, "releaseMessageLabel", &mut notas, vec2(LARGURA, altura.clamp(80.0, 220.0)), true, false, "");
    let mut fim = None;
    if vm.is_downloading {
        ui.add_space(12.0);
        ui.add(egui::Label::new(&vm.status_text).wrap());
    }
    ui.add_space(16.0);
    if vm.is_asking_to_download() {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(vm.can_download(), |ui| {
                if botao(
                    ui,
                    crate::t("UpdateAvailable_downloadButton_Text", "Download and Install"),
                    EstiloBotao::Primario,
                )
                .clicked()
                {
                    vm.download();
                    fim = Some(true);
                }
            });
            if botao(ui, crate::t("UpdateAvailable_remindLaterButton_Text", "Remind Me Later"), EstiloBotao::Normal)
                .clicked()
            {
                fim = Some(false);
            }
        });
    } else if vm.is_message_only() {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if botao(ui, crate::t("AboutForm_okButton_Text", "OK"), EstiloBotao::Primario).clicked() {
                fim = Some(false);
            }
        });
    } else {
        ui.horizontal(|ui| {
            let cancelar = tamanho_botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).x;
            let largura = (ui.available_width() - cancelar - 12.0 - ui.spacing().item_spacing.x * 2.0).max(40.0);
            let barra = if vm.is_indeterminate() {
                egui::ProgressBar::new(0.0).animate(true)
            } else {
                egui::ProgressBar::new(vm.progress_value() as f32)
            };
            ui.add(barra.desired_width(largura).desired_height(16.0));
            ui.add_space(12.0);
            if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                fim = Some(false);
            }
        });
        if vm.is_indeterminate() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
    // Enter chooses the default button (Download, or OK) and Esc the cancel button of the phase.
    if fim.is_none() {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            fim = Some(false);
        } else if ui.input(|i| i.key_pressed(Key::Enter)) {
            if vm.is_asking_to_download() {
                vm.download();
                fim = Some(true);
            } else if vm.is_message_only() {
                fim = Some(false);
            }
        }
    }
    fim
}
