//! `CreatePdfCoursesDialog`: the courses of the PDF files, the appearance, the files (one for all the courses, one per
//! course, or one per part or variation), the prefix and the folder. "Preview..." runs on a helper thread
//! ([`super::pre_visualizar`]).

use super::pasta::{PastaAberta, grupo_pasta};
use super::{Estado, cabecalho, combo, grupo_cheio, percursos, pre_visualizar, rodape_extra, trazer_de_volta};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::CreatePdfCoursesDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, caixa_marcar, campo_texto};
use std::sync::Arc;

#[derive(Default)]
struct Local {
    pasta: PastaAberta,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CreatePdfCoursesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CreatePdfCourses_Text", "Create PDF Files"), 616.0);
    trazer_de_volta(ui, est, vm);
    if est.local::<Local>().pasta.aberta() {
        est.local::<Local>().pasta.desenhar(
            ui,
            crate::t("CreatePdfCourses_folderBrowserDialog_Description", "Select a folder for the PDF files"),
            &mut vm.output.output_directory,
        );
        return None;
    }
    let livre = !est.ocupado();
    let mut pasta = std::mem::take(&mut est.local::<Local>().pasta);
    let controlador = vm.controller.clone();
    ui.add_enabled_ui(livre, |ui| {
        super::colunas(ui, |colunas| {
            percursos(&mut colunas[0], est, srv, controlador.as_ref(), &mut vm.courses, true);
            colunas[1].vertical(|ui| {
                grupo_cheio(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
                    ui.add(
                        egui::Label::new(crate::t(
                            "CreatePdfCourses_labelAppearanceInfo_Text",
                            "If the print area is too large to fit on one page:",
                        ))
                        .wrap(),
                    );
                    ui.add_enabled_ui(vm.enable_change_cropping, |ui| {
                        let mut i = vm.multi_page_index.clamp(0, 1) as usize;
                        if combo(
                            ui,
                            "comboBoxMultiPage",
                            200.0,
                            &mut i,
                            &[
                                crate::t("CreatePdfCourses_comboBoxMultiPage_Items", "Crop to a single page"),
                                crate::t("CreatePdfCourses_comboBoxMultiPage_Items1", "Print on multiple pages"),
                            ],
                        ) {
                            vm.multi_page_index = i as i32;
                        }
                    });
                    ui.add_space(4.0);
                    egui::Grid::new("grelhaAspeto").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label(crate::t("CreateImageFiles_labelPrintBaseMap_Text", "Include:"));
                        let mut i = vm.print_base_map_index.clamp(0, 1) as usize;
                        if combo(
                            ui,
                            "comboBoxPrintBaseMap",
                            130.0,
                            &mut i,
                            &[
                                crate::t("CreateImageFiles_comboBoxPrintBaseMap_Items", "Course and map"),
                                crate::t("CreateImageFiles_comboBoxPrintBaseMap_Items1", "Course only"),
                            ],
                        ) {
                            vm.print_base_map_index = i as i32;
                        }
                        ui.end_row();
                        ui.label(crate::t("CreatePdfCourses_labelColorModel_Text", "Color Model:"));
                        let mut i = vm.color_model_index.clamp(0, 1) as usize;
                        if combo(
                            ui,
                            "comboBoxColorModel",
                            130.0,
                            &mut i,
                            &[
                                crate::t("CreateImageFiles_comboBoxColorModel_Items", "RGB"),
                                crate::t("CreateImageFiles_comboBoxColorModel_Items1", "CMYK"),
                            ],
                        ) {
                            vm.color_model_index = i as i32;
                        }
                        ui.end_row();
                    });
                    if vm.show_merge_parts {
                        ui.add_space(4.0);
                        caixa_marcar(
                            ui,
                            &mut vm.merge_parts,
                            crate::t("CreatePdfCourses_checkBoxMergeParts_Text", "Print Map Exchanges on Same Map "),
                        );
                    }
                });
                ui.add_space(8.0);
                grupo_cheio(ui, crate::t("CreatePdfCourses_outputGroupBox_Text", "Files"), |ui| {
                    egui::Grid::new("grelhaFicheiros").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label(crate::t("CreateKmlFiles_filesLabel_Text", "Files:"));
                        let mut i = vm.file_format_index.clamp(0, 2) as usize;
                        if combo(
                            ui,
                            "comboBoxFileFormat",
                            170.0,
                            &mut i,
                            &[
                                crate::t("CreateKmlFiles_filesCombo_Items", "One for all courses"),
                                crate::t("CreateKmlFiles_filesCombo_Items1", "One per course"),
                                crate::t("CreatePdfCourses_comboBoxFileFormat_Items2", "One per course part/variation"),
                            ],
                        ) {
                            vm.file_format_index = i as i32;
                        }
                        ui.end_row();
                        ui.label(crate::t("CreateGpx_namePrefixLabel_Text", "Name prefix:"));
                        campo_texto(ui, "filenamePrefixTextBox", &mut vm.file_prefix, 170.0, "");
                        ui.end_row();
                    });
                });
                ui.add_space(8.0);
                grupo_pasta(ui, &mut vm.output, &mut pasta);
            });
        });
    });
    est.local::<Local>().pasta = pasta;
    let mut pre_visualizacao = false;
    let mut fim = rodape_extra(
        ui,
        "FileCreatePdfCourses.htm",
        crate::t("CreateImageFiles_createButton_Text", "Create"),
        livre,
        |ui| {
            if vm.is_preview_visible()
                && ui
                    .add_enabled_ui(livre, |ui| {
                        botao(ui, crate::t("PrintCourses_previewButton_Text", "Preview..."), EstiloBotao::Normal)
                    })
                    .inner
                    .clicked()
            {
                pre_visualizacao = true;
            }
        },
    );
    if pre_visualizacao {
        pre_visualizar(est, srv, vm, CreatePdfCoursesDialogViewModel::begin_preview);
    }
    if !livre {
        fim = None;
    }
    fim
}
