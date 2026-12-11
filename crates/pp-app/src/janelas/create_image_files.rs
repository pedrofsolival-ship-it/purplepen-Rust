//! `CreateImageFilesDialog`: the courses and the format of the image files (PNG, JPEG or GIF), the resolution, the world
//! file, the color model, what to include, the prefix of the names and the folder.

use super::pasta::{PastaAberta, grupo_pasta};
use super::{Estado, cabecalho, combo, combo_editavel, grupo_cheio, percursos, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::CreateImageFilesDialogViewModel;
use pp_ui::controlos::campo_texto;
use std::sync::Arc;

#[derive(Default)]
struct Local {
    pasta: PastaAberta,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CreateImageFilesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CreateImageFiles_Text", "Create Image Files"), 596.0);
    if est.local::<Local>().pasta.aberta() {
        est.local::<Local>().pasta.desenhar(
            ui,
            crate::t("CreateImageFiles_folderBrowserDialog_Description", "Select a folder for the OCAD files"),
            &mut vm.output.output_directory,
        );
        return None;
    }
    let mut pasta = std::mem::take(&mut est.local::<Local>().pasta);
    let controlador = vm.controller.clone();
    let formatos = CreateImageFilesDialogViewModel::available_file_formats();
    let dpis: Vec<String> = CreateImageFilesDialogViewModel::dpi_options().iter().map(|s| (*s).to_string()).collect();
    super::colunas(ui, |colunas| {
        percursos(&mut colunas[0], est, srv, controlador.as_ref(), &mut vm.courses, true);
        colunas[1].vertical(|ui| {
            grupo_cheio(ui, crate::t("CreateImageFiles_outputGroupBox_Text", "Output"), |ui| {
                egui::Grid::new("grelhaSaida").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label(crate::t("CreateImageFiles_fileFormatLabel_Text", "File format:"));
                    let nomes: Vec<&str> = formatos.iter().map(|f| f.display_name.as_str()).collect();
                    let mut i = vm
                        .selected_file_format
                        .as_ref()
                        .and_then(|s| formatos.iter().position(|f| f == s))
                        .unwrap_or(usize::MAX);
                    if combo(ui, "fileFormatCombo", 150.0, &mut i, &nomes)
                        && let Some(f) = formatos.get(i)
                    {
                        vm.selected_file_format = Some(f.clone());
                    }
                    ui.end_row();
                    ui.label(crate::t("CreateImageFiles_dpiLabel_Text", "Dpi:"));
                    combo_editavel(ui, "comboBoxDpi", &mut vm.dpi_text, &dpis, 150.0);
                    ui.end_row();
                    ui.label(crate::t("CreateImageFiles_label1_Text", "World file:"));
                    ui.add_enabled_ui(vm.world_file_enabled, |ui| {
                        let mut i = vm.world_file_index.clamp(0, 1) as usize;
                        if combo(
                            ui,
                            "comboBoxWorldFile",
                            150.0,
                            &mut i,
                            &[
                                crate::t("CreateImageFiles_comboBoxWorldFile_Items", "No"),
                                crate::t("CreateImageFiles_comboBoxWorldFile_Items1", "Yes"),
                            ],
                        ) {
                            vm.world_file_index = i as i32;
                        }
                    });
                    ui.end_row();
                    ui.label(crate::t("CreateImageFiles_labelColorModel_Text", "Color model:"));
                    let mut i = vm.color_model_index.clamp(0, 1) as usize;
                    if combo(
                        ui,
                        "comboBoxColorModel",
                        150.0,
                        &mut i,
                        &[
                            crate::t("CreateImageFiles_comboBoxColorModel_Items", "RGB"),
                            crate::t("CreateImageFiles_comboBoxColorModel_Items1", "CMYK"),
                        ],
                    ) {
                        vm.color_model_index = i as i32;
                    }
                    ui.end_row();
                    ui.label(crate::t("CreateImageFiles_labelPrintBaseMap_Text", "Include:"));
                    let mut i = vm.print_base_map_index.clamp(0, 1) as usize;
                    if combo(
                        ui,
                        "comboBoxPrintBaseMap",
                        150.0,
                        &mut i,
                        &[
                            crate::t("CreateImageFiles_comboBoxPrintBaseMap_Items", "Course and map"),
                            crate::t("CreateImageFiles_comboBoxPrintBaseMap_Items1", "Course only"),
                        ],
                    ) {
                        vm.print_base_map_index = i as i32;
                    }
                    ui.end_row();
                    ui.label(crate::t("CreateImageFiles_fileNamePrefixLabel_Text", "File name prefix:"));
                    campo_texto(ui, "filenamePrefixTextBox", &mut vm.file_prefix, 150.0, "");
                    ui.end_row();
                });
            });
            ui.add_space(8.0);
            grupo_pasta(ui, &mut vm.output, &mut pasta);
        });
    });
    est.local::<Local>().pasta = pasta;
    rodape(ui, "FileCreateImageFiles.htm", crate::t("CreateImageFiles_createButton_Text", "Create"), true)
}
