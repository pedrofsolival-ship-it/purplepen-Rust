//! `CreateKmlFilesDialog`: the courses and the files of the KML export (one file for all the courses, or one per course),
//! the prefix of the names and the folder.

use super::pasta::{PastaAberta, grupo_pasta};
use super::{Estado, cabecalho, combo, grupo_cheio, percursos, rodape};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::CreateKmlFilesDialogViewModel;
use pp_core::export_kml::KmlFileCreation;
use pp_ui::controlos::campo_texto;
use std::sync::Arc;

#[derive(Default)]
struct Local {
    pasta: PastaAberta,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CreateKmlFilesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CreateKmlFiles_Text", "Create KML File"), 576.0);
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
    super::colunas(ui, |colunas| {
        percursos(&mut colunas[0], est, srv, controlador.as_ref(), &mut vm.courses, true);
        colunas[1].vertical(|ui| {
            grupo_cheio(ui, crate::t("CreateImageFiles_outputGroupBox_Text", "Output"), |ui| {
                egui::Grid::new("grelhaSaida").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label(crate::t("CreateKmlFiles_filesLabel_Text", "Files:"));
                    let mut i = usize::from(vm.file_creation == KmlFileCreation::FilePerCourse);
                    if combo(
                        ui,
                        "filesCombo",
                        150.0,
                        &mut i,
                        &[
                            crate::t("CreateKmlFiles_filesCombo_Items", "One for all courses"),
                            crate::t("CreateKmlFiles_filesCombo_Items1", "One per course"),
                        ],
                    ) {
                        vm.file_creation =
                            if i == 1 { KmlFileCreation::FilePerCourse } else { KmlFileCreation::SingleFile };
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
    rodape(ui, "FileCreateKmlFiles.htm", crate::t("CreateImageFiles_createButton_Text", "Create"), true)
}
