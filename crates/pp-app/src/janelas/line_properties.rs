//! `LinePropertiesDialog`: the color, style, width, gap and dash of a line (or the radius of the corner of a rectangle),
//! with a sample. The choice of a custom color opens the color chooser from a helper thread.

use super::amostra;
use super::color_chooser;
use super::{Estado, cabecalho, combo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{DragValue, Ui, vec2};
use pp_app_core::dialogs::LinePropertiesDialogViewModel;
use pp_ui::controlos::anotar;
use std::sync::Arc;

fn numero(ui: &mut Ui, sal: &str, valor: &mut f64, minimo: f64, maximo: f64, passo: f64) {
    let r = ui.add(DragValue::new(valor).range(minimo..=maximo).speed(passo).fixed_decimals(2).min_decimals(2));
    anotar(ui, &format!("campo:{sal}"), r.rect);
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut LinePropertiesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if est.ocupado()
        && let Some(cor) = color_chooser::resultado(ui, est)
    {
        vm.color = Some(cor);
    }
    let ocupado = est.ocupado();
    let titulo = if vm.dialog_title.is_empty() { "Line Properties".to_string() } else { vm.dialog_title.clone() };
    cabecalho(ui, &titulo, 440.0);
    ui.add(egui::Label::new(vm.usage_text.replace("\r\n", "\n")).wrap());
    ui.add_space(6.0);
    ui.add_enabled_ui(!ocupado, |ui| {
        super::grupo(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
            ui.set_min_width(430.0);
            egui::Grid::new("grelhaLinha").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label(crate::t("ChangeText_label2_Text", "Color:"));
                let roxo = vm.purple_color;
                if let Some(inicio) = pp_ui::cor::desenhar(ui, "corLinha", &mut vm.color, roxo) {
                    color_chooser::abrir(est, srv, inicio);
                }
                ui.label("");
                ui.end_row();
                if vm.line_kind_row_visible() {
                    ui.label(crate::t("LinePropertiesDialog_label2_Text", "Style:"));
                    let mut i = vm.selected_line_kind_index.clamp(0, 2) as usize;
                    if combo(
                        ui,
                        "comboBoxStyle",
                        120.0,
                        &mut i,
                        &[
                            crate::t("LinePropertiesDialog_comboBoxStyle_Items", "Single"),
                            crate::t("LinePropertiesDialog_comboBoxStyle_Items1", "Double"),
                            crate::t("LinePropertiesDialog_comboBoxStyle_Items2", "Dashed"),
                        ],
                    ) {
                        vm.set_line_kind(match i {
                            1 => pp_core::event_db::LineKind::Double,
                            2 => pp_core::event_db::LineKind::Dashed,
                            _ => pp_core::event_db::LineKind::Single,
                        });
                    }
                    ui.label("");
                    ui.end_row();
                }
                if vm.radius_row_visible() {
                    ui.label(crate::t("LinePropertiesDialog_labelCornerRadius_Text", "Corner Radius:"));
                    numero(ui, "upDownRadius", &mut vm.corner_radius, 0.0, 50.0, 0.1);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                }
                ui.label(crate::t("LinePropertiesDialog_labelWidth_Text", "Width:"));
                numero(ui, "upDownWidth", &mut vm.line_width, 0.01, 50.0, 0.01);
                ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                ui.end_row();
                if vm.gap_size_visible() {
                    ui.label(crate::t("LinePropertiesDialog_labelGapSize_Text", "Gap Size:"));
                    let passo = vm.gap_size_increment();
                    numero(ui, "upDownGapSize", &mut vm.gap_size, 0.01, 50.0, passo);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                }
                if vm.dash_size_visible() {
                    ui.label(crate::t("LinePropertiesDialog_labelDashSize_Text", "Dash Size:"));
                    numero(ui, "upDownDashSize", &mut vm.dash_size, 0.1, 50.0, 0.1);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                }
            });
        });
    });
    ui.add_space(6.0);
    let fim = rodape(ui, &vm.help_topic.clone(), crate::t("AboutForm_okButton_Text", "OK"), !ocupado);
    ui.add_space(6.0);
    super::grupo(ui, crate::t("ChangeText_groupBox2_Text", "Sample"), |ui| {
        ui.set_min_width(430.0);
        let chave = format!("{vm:?}");
        let copia = vm.clone();
        amostra::mostrar(ui, est, "linha", vec2(430.0, 60.0), &chave, |alvo| copia.draw_sample(alvo));
    });
    if ocupado { None } else { fim }
}
