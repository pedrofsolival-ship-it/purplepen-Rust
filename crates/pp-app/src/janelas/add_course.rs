//! `AddCourseDialog`: new course, duplicate course and course properties.

use super::all_controls_properties::{NOMES_DESCRICAO, TIPOS_DESCRICAO};
use super::{Estado, MA_ESCALA, cabecalho, combo, combo_editavel, erro, grupo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{RichText, Ui};
use pp_app_core::dialogs::AddCourseDialogViewModel;
use pp_core::event_db::{ControlLabelKind, CourseKind};
use pp_ui::controlos::{caixa_marcar, campo_texto};
use std::sync::Arc;

const TIPOS_ROTULO: [ControlLabelKind; 6] = [
    ControlLabelKind::Sequence,
    ControlLabelKind::Code,
    ControlLabelKind::SequenceAndCode,
    ControlLabelKind::SequenceAndScore,
    ControlLabelKind::CodeAndScore,
    ControlLabelKind::Score,
];
#[allow(non_snake_case)]
fn NOMES_ROTULO() -> [&'static str; 6] {
    [
        crate::t("AddCourse_labelKindCombo_Items", "Sequence number (3)"),
        crate::t("AddCourse_labelKindCombo_Items1", "Control code (145)"),
        crate::t("AddCourse_labelKindCombo_Items2", "Sequence and code (3-145)"),
        crate::t("AddCourse_labelKindCombo_Items3", "Sequence and score (3(30))"),
        crate::t("AddCourse_labelKindCombo_Items4", "Code and score (145(30))"),
        crate::t("AddCourse_labelKindCombo_Items5", "Score (30)"),
    ]
}

fn erros(ui: &mut Ui, vm: &AddCourseDialogViewModel, propriedade: &str) {
    for e in vm.get_errors(propriedade) {
        ui.add(egui::Label::new(RichText::new(e).color(ui.visuals().error_fg_color)).wrap());
    }
}

/// The errors of a field in a row of the grid below it, wrapped at the width of the name field.
fn linha_erros(ui: &mut Ui, vm: &AddCourseDialogViewModel, propriedade: &str) {
    if vm.get_errors(propriedade).is_empty() {
        return;
    }
    ui.label("");
    ui.vertical(|ui| {
        ui.set_max_width(330.0);
        erros(ui, vm, propriedade);
    });
    ui.end_row();
}

/// The view; `Some(ok)` when the dialog closes. OK is enabled by `IsOkEnabled`; the scale is validated on OK.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut AddCourseDialogViewModel,
    _est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    let titulo = vm
        .dialog_title
        .clone()
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| crate::t("AddCourse_Text", "New Course").to_string());
    cabecalho(ui, &titulo, 500.0);
    let normal = vm.is_normal_course();
    egui::Grid::new("grelhaPercurso").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label(crate::t("AddCourse_courseNameLabel_Text", "Course name:"));
        let mut nome = vm.course_name().to_string();
        if campo_texto(ui, "nameTextBox", &mut nome, 330.0, "").changed() {
            vm.set_course_name(&nome);
        }
        ui.end_row();
        ui.label(crate::t("AddCourse_courseTypeLabel_Text", "Course type:"));
        ui.add_enabled_ui(vm.can_change_course_kind, |ui| {
            let mut i = usize::from(vm.course_kind() == CourseKind::Score);
            if combo(
                ui,
                "courseKindCombo",
                140.0,
                &mut i,
                &[
                    crate::t("AddCourse_courseKindCombo_Items", "Normal Course"),
                    crate::t("AddCourse_courseKindCombo_Items1", "Score Course"),
                ],
            ) {
                vm.set_course_kind(if i == 1 { CourseKind::Score } else { CourseKind::Normal });
            }
        });
        ui.end_row();
        // The climb and the length only exist for a normal course (`NormalCourseOpacity`).
        if normal {
            ui.label(crate::t("AddCourse_climbLabel_Text", "Climb:"));
            ui.horizontal(|ui| {
                let mut t = vm.climb_text().to_string();
                if campo_texto(ui, "climbTextBox", &mut t, 120.0, "").changed() {
                    vm.set_climb_text(&t);
                }
                ui.label(crate::t("AddCourse_metersSuffix_Text", "meters"));
            });
            ui.end_row();
            linha_erros(ui, vm, "ClimbText");
            ui.label(crate::t("AddCourse_lengthLabel_Text", "Length:"));
            ui.horizontal(|ui| {
                let mut t = vm.length_text().to_string();
                if campo_texto(ui, "lengthTextBox", &mut t, 120.0, "").changed() {
                    vm.set_length_text(&t);
                }
                ui.label(crate::t("AddCourse_kmSuffix_Text", "km"));
            });
            ui.end_row();
            linha_erros(ui, vm, "LengthText");
        }
        ui.label("");
        caixa_marcar(
            ui,
            &mut vm.hide_from_reports,
            crate::t("AddCourse_hideFromReportsCheckBox_Text", "Do not include in reports"),
        );
        ui.end_row();
    });
    ui.add_space(8.0);
    grupo(ui, crate::t("AddCourse_secondaryTitleGroup_Text", "Class list / Secondary title"), |ui| {
        ui.label(crate::t(
            "AddCourse_secondaryTitleDescription_Text",
            "The following (optional) text will appear on the second line of the control description sheet:",
        ));
        let r = ui.add(egui::TextEdit::multiline(&mut vm.secondary_title).desired_rows(3).desired_width(f32::INFINITY));
        pp_ui::controlos::anotar(ui, "campo:secondaryTitleTextBox", r.rect);
        if r.has_focus() {
            pp_ui::controlos::reservar_enter(ui.ctx());
        }
    });
    ui.add_space(8.0);
    grupo(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
        egui::Grid::new("grelhaAparencia").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(crate::t("AddCourse_mapScaleLabel_Text", "Map printing scale:"));
            ui.horizontal(|ui| {
                ui.label(crate::t("AddCourse_oneToPrefixLabel_Text", "1 : "));
                let itens = vm.available_print_scales.clone();
                combo_editavel(ui, "scaleCombo", &mut vm.print_scale_text, &itens, 120.0);
            });
            ui.end_row();
            ui.label(crate::t("AddCourse_descriptionAppearanceLabel_Text", "Description appearance:"));
            let mut i = TIPOS_DESCRICAO.iter().position(|t| *t == vm.desc_kind).unwrap_or(0);
            if combo(ui, "descKindCombo", 150.0, &mut i, &NOMES_DESCRICAO()) {
                vm.desc_kind = TIPOS_DESCRICAO[i];
            }
            ui.end_row();
            ui.label(crate::t("AddCourse_labelKindLabel_Text", "Control circle labels:"));
            let n = if vm.is_score_course() { 6 } else { 3 };
            let mut i = TIPOS_ROTULO.iter().position(|t| *t == vm.control_label_kind()).unwrap_or(0);
            if combo(ui, "labelKindCombo", 200.0, &mut i, &NOMES_ROTULO()[..n]) {
                vm.set_control_label_kind(TIPOS_ROTULO[i]);
            }
            ui.end_row();
            ui.label(crate::t("AddCourse_firstControlLabel_Text", "First control number:"));
            ui.add(egui::DragValue::new(&mut vm.first_control_ordinal).range(1..=99));
            ui.end_row();
            if vm.is_score_course() {
                ui.label(crate::t("AddCourse_scoreColumnLabel_Text", "Show points in:"));
                let mut i = vm.score_column_index.clamp(0, 3) as usize;
                if combo(
                    ui,
                    "scoreColumnCombo",
                    150.0,
                    &mut i,
                    &[
                        crate::t("AddCourse_scoreColumnCombo_Items", "Column A"),
                        crate::t("AddCourse_scoreColumnCombo_Items1", "Column B"),
                        crate::t("AddCourse_scoreColumnCombo_Items2", "Column H"),
                        crate::t("AddCourse_scoreColumnCombo_Items3", "(do not display)"),
                    ],
                ) {
                    vm.score_column_index = i as i32;
                }
                ui.end_row();
            }
        });
    });
    let help = vm.help_topic.clone();
    let fim = rodape(ui, &help, crate::t("AboutForm_okButton_Text", "OK"), vm.is_ok_enabled());
    if fim == Some(true) {
        let escala = vm.print_scale();
        if !(100.0..=100000.0).contains(&escala) {
            erro(srv, MA_ESCALA().to_string());
            return None;
        }
    }
    fim
}
