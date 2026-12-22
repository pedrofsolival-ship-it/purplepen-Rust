//! `EventFileDialog`: the map file of the event, with its scale and resolution. "Choose map file..." opens a file chooser
//! and validates the file, so it runs on a helper thread ([`super::lancar`]).

use super::{Estado, cabecalho, lancar, receber, rodape};
use crate::dialogos::{ServicoDialogos, sem_tecla};
use egui::{RichText, Ui};
use pp_app_core::dialogs::EventFileDialogViewModel;
use pp_core::core_map_util::MapFileValidator;
use pp_ui::controlos::{EstiloBotao, botao, campo_leitura, campo_texto};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes. OK is enabled by `IsOkEnabled`.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut EventFileDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if let Some((novo, ())) = receber::<EventFileDialogViewModel, ()>(ui, est) {
        *vm = novo;
    }
    let ocupado = est.ocupado();
    cabecalho(ui, crate::t("ChangeMapFile_Text", "Map File"), 600.0);
    super::grupo(ui, crate::t("ChangeMapFile_mapFileDisplay_Text", "Current Map File"), |ui| {
        let largura = 560.0_f32.min(ui.available_width());
        campo_leitura(ui, &vm.map_file, largura);
    });
    ui.add_space(8.0);
    ui.add_enabled_ui(!ocupado, |ui| {
        let escolher = sem_tecla("ChangeMapFile_buttonChooseFile_Text", "_Choose map file...");
        if botao(ui, &escolher, EstiloBotao::Normal).clicked() {
            lancar(est, srv, vm, |copia, servico| {
                copia.choose_map_file(servico, &MapFileValidator::new(crate::servicos::servicos_mapa()));
            });
        }
    });
    if vm.has_error() {
        ui.add_space(8.0);
        ui.label(RichText::new(vm.error_message_text.clone()).color(ui.visuals().error_fg_color));
    }
    if vm.show_scale_dpi_panel() {
        ui.add_space(8.0);
        egui::Grid::new("grelhaEscala").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(crate::t("ChangeMapFile_labelScale_Text", "Scale:"));
            ui.horizontal(|ui| {
                ui.label(crate::t("ChangeMapFile_labelOneTo_Text", "1 :"));
                campo_texto(ui, "textBoxScale", &mut vm.scale_text, 80.0, "");
            });
            ui.end_row();
            if vm.show_dpi_row() {
                ui.label(crate::t("ChangeMapFile_labelDpi_Text", "Resolution:"));
                ui.horizontal(|ui| {
                    campo_texto(ui, "textBoxDpi", &mut vm.dpi_text, 80.0, "");
                    ui.label(crate::t("ChangeMapFile_labelDpi2_Text", "dots per inch"));
                });
                ui.end_row();
            }
        });
    }
    let fim = rodape(ui, "EventMapFile.htm", crate::t("AboutForm_okButton_Text", "OK"), vm.is_ok_enabled() && !ocupado);
    if ocupado { None } else { fim }
}
