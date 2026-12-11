//! `CreateOcadFilesDialog`: the courses and the format of the map files that are created (OCAD or OpenOrienteering Mapper,
//! or only the formats of the kind of the map), the prefix of the names and the folder. The title is the one of the view
//! model (`DialogTitle`).

use super::pasta::{PastaAberta, grupo_pasta};
use super::{Estado, cabecalho, combo, grupo_cheio, percursos, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::CreateOcadFilesDialogViewModel;
use pp_ui::controlos::campo_texto;
use std::sync::Arc;

#[derive(Default)]
struct Local {
    pasta: PastaAberta,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CreateOcadFilesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    let titulo = if vm.dialog_title.is_empty() {
        crate::t("CreateOcadFiles_Text", "Create OCAD Files").to_string()
    } else {
        vm.dialog_title.clone()
    };
    cabecalho(ui, &titulo, 556.0);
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
    let formatos = vm.available_file_formats();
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
    rodape(ui, "FileCreateOcadFiles.htm", crate::t("CreateImageFiles_createButton_Text", "Create"), true)
}
