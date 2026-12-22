//! `PrintPunchesDialog`: the courses whose punch cards are printed (or made into a PDF), the paper and the margins, the
//! number of copies, the size of the boxes and the layout of the cards ("Punch Card Layout...", a dialog). "Preview...",
//! "Change Margins..." and "Punch Card Layout..." run on a helper thread; "Change Printer..." too (batch 5.6).

use super::{
    Estado, cabecalho, grupo_cheio, lancar, mudar_impressora, percursos, pre_visualizar, rodape_extra, trazer_de_volta,
};
use crate::dialogos::ServicoDialogos;
use egui::Ui;
use pp_app_core::dialogs::PrintPunchesDialogViewModel;
use pp_core::services::DialogService;
use pp_ui::controlos::{EstiloBotao, anotar, botao};
use pp_ui::numero::campo_decimal;
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PrintPunchesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(
        ui,
        if vm.is_pdf_creation {
            crate::t("MiscText_CreatePdf", "Create PDF")
        } else {
            crate::t("PrintPunches_Text", "Print Punch Cards")
        },
        636.0,
    );
    trazer_de_volta(ui, est, vm);
    let livre = !est.ocupado();
    let controlador = vm.controller.clone();
    let mut pre_visualizacao = false;
    let mut margens = false;
    let mut disposicao = false;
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
                                pp_app_core::dialogs::PrintPunchesDialogViewModel::change_printer,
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
                        ui.label(crate::t("PrintPunches_descriptionsLabel_Text", "Copies:"));
                        ui.add(egui::DragValue::new(&mut vm.count).range(1.0..=999.0).fixed_decimals(0));
                    });
                });
                ui.add_space(8.0);
                grupo_cheio(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(crate::t("PrintPunches_punchBoxSizeLabel_Text", "Punch box size:"));
                        // `FormatString="0.#"` and `Increment="0.5"` of the C#.
                        let campo = campo_decimal(&mut vm.box_size, 1)
                            .custom_formatter(|v, _| {
                                pp_core::util::display_number(format!("{v:.1}").trim_end_matches(".0"))
                            })
                            .range(1.0..=100.0)
                            .speed(0.5);
                        let r = ui.add(campo);
                        anotar(ui, "campo:boxSizeUpDown", r.rect);
                        ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    });
                    ui.add_space(6.0);
                    disposicao = botao(
                        ui,
                        crate::t("PrintPunches_punchCardLayoutButton_Text", "Punch Card Layout..."),
                        EstiloBotao::Normal,
                    )
                    .clicked();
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
        pre_visualizar(est, srv, vm, PrintPunchesDialogViewModel::begin_preview);
    }
    if margens {
        lancar(est, srv, vm, |copia, servico| {
            if let Some(mut pagina) = copia.begin_change_margins()
                && servico.show_dialog(&mut pagina)
            {
                copia.end_change_margins(&pagina);
            }
        });
    }
    if disposicao {
        lancar(est, srv, vm, |copia, servico| {
            let mut layout = copia.begin_show_punch_card_layout();
            if servico.show_dialog(&mut layout) {
                copia.end_show_punch_card_layout(&layout);
            }
        });
    }
    if !livre {
        fim = None;
    }
    fim
}
