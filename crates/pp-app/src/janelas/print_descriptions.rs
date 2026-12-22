//! `PrintDescriptionsDialog`: the courses whose descriptions are printed (or made into a PDF), the paper and the margins,
//! the copies and the kind of description. "Preview...", "Change Margins..." (the page setup dialog) and "Change
//! Printer..." (on a helper thread, batch 5.6) are as in [`super::print_courses`]; the
//! two first run on a helper thread.

use super::{
    Estado, cabecalho, combo, grupo_cheio, lancar, mudar_impressora, percursos, pre_visualizar, rodape_extra,
    trazer_de_volta,
};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::PrintDescriptionsDialogViewModel;
use pp_core::services::DialogService;
use pp_ui::controlos::{EstiloBotao, anotar, botao};
use pp_ui::numero::campo_decimal;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PrintDescriptionsDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(
        ui,
        if vm.is_pdf_creation {
            crate::t("MiscText_CreatePdf", "Create PDF")
        } else {
            crate::t("PrintDescriptions_Text", "Print Descriptions")
        },
        636.0,
    );
    trazer_de_volta(ui, est, vm);
    let livre = !est.ocupado();
    let controlador = vm.controller.clone();
    let mut pre_visualizacao = false;
    let mut margens = false;
    ui.add_enabled_ui(livre, |ui| {
        grupo_cheio(ui, crate::t("CreateImageFiles_outputGroupBox_Text", "Output"), |ui| {
            egui::Grid::new("grelhaSaida").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                if vm.is_printer_visible() {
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
                                pp_app_core::dialogs::PrintDescriptionsDialogViewModel::change_printer,
                            );
                        }
                    });
                    ui.end_row();
                }
                ui.label(crate::t("PrintDescriptions_paperSizeLabel_Text", "Paper Size:"));
                ui.label(vm.paper_size_display());
                ui.end_row();
                ui.label(crate::t("PrintDescriptions_orientationLabel_Text", "Orientation:"));
                ui.label(vm.orientation_display());
                ui.end_row();
                ui.label(crate::t("PrintDescriptions_marginsLabel_Text", "Margins:"));
                ui.label(vm.margins_display());
                margens = botao(
                    ui,
                    crate::t("PrintDescriptions_marginChange_Text", "Change Margins..."),
                    EstiloBotao::Normal,
                )
                .clicked();
                ui.end_row();
            });
        });
        ui.add_space(8.0);
        super::colunas(ui, |colunas| {
            percursos(&mut colunas[0], est, srv, controlador.as_ref(), &mut vm.courses, true);
            colunas[1].vertical(|ui| {
                grupo_cheio(ui, crate::t("PrintCourses_copiesGroupBox_Text", "Copies"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(crate::t("PrintDescriptions_whatToPrintLabel_Text", "Print:"));
                        let mut i = vm.copies_index.clamp(0, 2) as usize;
                        if combo(
                            ui,
                            "copiesCombo",
                            190.0,
                            &mut i,
                            &[
                                crate::t("PrintDescriptions_copiesCombo_Items", "one copy of each course"),
                                crate::t("PrintDescriptions_copiesCombo_Items1", "one page of each course"),
                                crate::t("PrintDescriptions_copiesCombo_Items2", "multiple pages of each course"),
                            ],
                        ) {
                            vm.copies_index = i as i32;
                        }
                    });
                    ui.add_enabled_ui(vm.is_description_count_enabled(), |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::DragValue::new(&mut vm.description_count).range(1.0..=999.0).fixed_decimals(0),
                            );
                            ui.label(crate::t("PrintDescriptions_descriptionsLabel_Text", "descriptions per course"));
                        });
                    });
                });
                ui.add_space(8.0);
                grupo_cheio(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
                    egui::Grid::new("grelhaAspeto").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        ui.label(crate::t("PrintDescriptions_descriptionTypeLabel_Text", "Description type:"));
                        let mut i = vm.description_kind_index.clamp(0, 3) as usize;
                        if combo(
                            ui,
                            "descriptionKindCombo",
                            140.0,
                            &mut i,
                            &[
                                crate::t("PrintDescriptions_descriptionKindCombo_Items", "Course default"),
                                crate::t("AddCourse_descKindCombo_Items", "Symbols"),
                                crate::t("AddCourse_descKindCombo_Items1", "Text"),
                                crate::t("PrintDescriptions_descriptionKindCombo_Items3", "Symbols & Text"),
                            ],
                        ) {
                            vm.description_kind_index = i as i32;
                        }
                        ui.end_row();
                        ui.label(crate::t("PrintDescriptions_lineSizeLabel_Text", "Line size:"));
                        ui.horizontal(|ui| {
                            let r = ui.add(campo_decimal(&mut vm.box_size, 1).range(1.0..=50.0).speed(0.1));
                            anotar(ui, "campo:boxSizeUpDown", r.rect);
                            ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                        });
                        ui.end_row();
                    });
                });
            });
        });
    });
    let ok = if vm.is_pdf_creation {
        crate::t("MiscText_CreatePdf", "Create PDF")
    } else {
        crate::t("PrintCourses_okButton_Text", "Print")
    };
    let ajuda = vm.help_topic();
    let mut fim = rodape_extra(ui, ajuda, ok, livre, |ui| {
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
    if pre_visualizacao {
        pre_visualizar(est, srv, vm, PrintDescriptionsDialogViewModel::begin_preview);
    }
    if margens {
        // `ChangeMarginsCommand`: the page setup dialog, opened by a helper thread.
        lancar(est, srv, vm, |copia, servico| {
            if let Some(mut pagina) = copia.begin_change_margins()
                && servico.show_dialog(&mut pagina)
            {
                copia.end_change_margins(&pagina);
            }
        });
    }
    if !livre {
        fim = None;
    }
    fim
}
