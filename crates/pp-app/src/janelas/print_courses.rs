//! `PrintCoursesDialog`: the courses to print, the number of copies and the appearance. "Preview..." runs on a helper
//! thread ([`super::pre_visualizar`]); "Change Printer..." too ([`super::mudar_impressora`], batch 5.6).
//! As in the code-behind, Print and Preview need at least one course.

use super::{
    Estado, NENHUM_PERCURSO, cabecalho, combo, erro, grupo_cheio, mudar_impressora, percursos, pre_visualizar,
    rodape_extra, trazer_de_volta,
};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::PrintCoursesDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, caixa_marcar};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PrintCoursesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("PrintCourses_Text", "Print Courses"), 616.0);
    trazer_de_volta(ui, est, vm);
    let livre = !est.ocupado();
    let controlador = vm.controller.clone();
    let mut pre_visualizacao = false;
    ui.add_enabled_ui(livre, |ui| {
        if vm.is_printer_visible() {
            grupo_cheio(ui, crate::t("CreateImageFiles_outputGroupBox_Text", "Output"), |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::t("PrintCourses_printerLabel_Text", "Printer:"));
                    ui.label(vm.printer_name_display());
                    ui.add_enabled_ui(vm.can_change_printer(), |ui| {
                        if botao(
                            ui,
                            crate::t("PrintCourses_printerChange_Text", "Change Printer..."),
                            EstiloBotao::Normal,
                        )
                        .clicked()
                        {
                            mudar_impressora(
                                est,
                                srv,
                                vm,
                                pp_app_core::dialogs::PrintCoursesDialogViewModel::change_printer,
                            );
                        }
                    });
                });
            });
            ui.add_space(8.0);
        }
        super::colunas(ui, |colunas| {
            percursos(&mut colunas[0], est, srv, controlador.as_ref(), &mut vm.courses, true);
            colunas[1].vertical(|ui| {
                grupo_cheio(ui, crate::t("PrintCourses_copiesGroupBox_Text", "Copies"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(crate::t("PrintCourses_copiesLabel_Text", "Copies of each course:"));
                        ui.add(egui::DragValue::new(&mut vm.copies).range(1..=9999));
                    });
                });
                ui.add_space(8.0);
                grupo_cheio(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
                    ui.add(
                        egui::Label::new(crate::t(
                            "CreatePdfCourses_labelAppearanceInfo_Text",
                            "If the print area is too large to fit on one page:",
                        ))
                        .wrap(),
                    );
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
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(crate::t("PrintCourses_labelColorModel_Text", "Color Model:"));
                        let mut i = vm.color_model_index.clamp(0, 1) as usize;
                        if combo(
                            ui,
                            "comboBoxColorModel",
                            100.0,
                            &mut i,
                            &[
                                crate::t("CreateImageFiles_comboBoxColorModel_Items", "RGB"),
                                crate::t("CreateImageFiles_comboBoxColorModel_Items1", "CMYK"),
                            ],
                        ) {
                            vm.color_model_index = i as i32;
                        }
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
            });
        });
    });
    let mut fim =
        rodape_extra(ui, "FilePrintCourses.htm", crate::t("PrintCourses_okButton_Text", "Print"), livre, |ui| {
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
        });
    if (pre_visualizacao || fim == Some(true)) && vm.courses.selected.is_empty() {
        erro(srv, NENHUM_PERCURSO().to_string());
        return None;
    }
    if pre_visualizacao {
        pre_visualizar(est, srv, vm, PrintCoursesDialogViewModel::begin_preview);
    }
    if !livre {
        fim = None;
    }
    fim
}
