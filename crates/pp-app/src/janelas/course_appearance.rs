//! `CourseAppearanceDialog` ("Customize Appearance"): the sizes of the items, the purple, the color of the descriptions and
//! the overprint, with a preview drawn by the view model (`DrawSample`).

use super::amostra;
use super::{Estado, cabecalho, combo, grupo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{DragValue, Ui, vec2};
use pp_app_core::dialogs::CourseAppearanceDialogViewModel;
use pp_ui::controlos::{anotar, caixa_marcar};
use std::sync::Arc;

fn numero(ui: &mut Ui, sal: &str, valor: &mut f64, minimo: f64, maximo: f64, passo: f64, ativo: bool) {
    let r = ui.add_enabled(
        ativo,
        DragValue::new(valor).range(minimo..=maximo).speed(passo).fixed_decimals(2).min_decimals(2),
    );
    anotar(ui, &format!("campo:{sal}"), r.rect);
}

fn percentagem(ui: &mut Ui, sal: &str, valor: &mut f64, ativo: bool) {
    let r = ui.add_enabled(ativo, DragValue::new(valor).range(0.0..=100.0).speed(0.5).fixed_decimals(1));
    anotar(ui, &format!("campo:{sal}"), r.rect);
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CourseAppearanceDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CourseAppearanceDialog_Text", "Customize Appearance"), 770.0);
    // Side by side; on narrow screens the right column goes under the left one.
    ui.with_layout(super::disposicao_colunas(ui.ctx(), 1060.0), |ui| {
        // Left column: the sizes of the items.
        ui.vertical(|ui| {
            ui.set_width(370.0);
            grupo(ui, crate::t("CourseAppearanceDialog_groupBoxSizes_Text", "Item Sizes"), |ui| {
                ui.set_min_width(350.0);
                let mut padrao = vm.use_iof_standard_sizes();
                if caixa_marcar(
                    ui,
                    &mut padrao,
                    crate::t("CourseAppearanceDialog_checkBoxStandardSizes_Text", "Use IOF standard sizes"),
                )
                .changed()
                {
                    vm.set_use_iof_standard_sizes(padrao);
                }
                ui.add_space(4.0);
                let ativo = vm.sizes_enabled();
                // On narrow screens the lists and the spacing give way, so that the grid fits in the window.
                let estreito = ui.ctx().content_rect().width() < super::LARGURA_EMPILHAR;
                let (largura_lista, espaco) = if estreito { (124.0_f32, 4.0) } else { (150.0, 8.0) };
                egui::Grid::new("grelhaTamanhos").num_columns(3).spacing([espaco, 6.0]).show(ui, |ui| {
                    ui.label(crate::t("CourseAppearanceDialog_labelControlCircle_Text", "Control circle diameter:"));
                    numero(ui, "upDownControlCircle", &mut vm.control_circle_diameter, 1.0, 50.0, 0.1, ativo);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                    ui.label(crate::t("CourseAppearanceDialog_labelLineWidth_Text", "Line width:"));
                    numero(ui, "upDownLineWidth", &mut vm.line_width, 0.01, 10.0, 0.01, ativo);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                    ui.label(crate::t("CourseAppearanceDialog_label7_Text", "Center dot diameter:"));
                    numero(ui, "upDownCenterDot", &mut vm.center_dot_diameter, 0.0, 3.0, 0.01, ativo);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                    ui.label(crate::t("CourseAppearanceDialog_labelControlNumber_Text", "Control number height:"));
                    numero(ui, "upDownNumberHeight", &mut vm.number_height, 1.0, 50.0, 0.1, ativo);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                    ui.label(crate::t("CourseAppearanceDialog_labelControlNumberStyle_Text", "Control number style:"));
                    let mut i = vm.control_number_style_index.clamp(0, 3) as usize;
                    if combo(
                        ui,
                        "comboBoxControlNumberStyle",
                        largura_lista.min(120.0),
                        &mut i,
                        &[
                            crate::t("CourseAppearanceDialog_comboBoxControlNumberStyle_Items", "Arial"),
                            crate::t("CourseAppearanceDialog_comboBoxControlNumberStyle_Items1", "Arial Bold"),
                            crate::t("CourseAppearanceDialog_comboBoxControlNumberStyle_Items2", "Roboto"),
                            crate::t("CourseAppearanceDialog_comboBoxControlNumberStyle_Items3", "Roboto Bold"),
                        ],
                    ) {
                        vm.control_number_style_index = i as i32;
                    }
                    ui.label("");
                    ui.end_row();
                    ui.label(crate::t(
                        "CourseAppearanceDialog_labelOutlineWidth_Text",
                        "White outline around numbers:",
                    ));
                    numero(ui, "upDownOutline", &mut vm.outline_width, 0.0, 50.0, 0.01, true);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                    ui.label(crate::t("CourseAppearanceDialog_labelAutoGapSize_Text", "Automatic leg gap size:"));
                    numero(ui, "upDownLegGap", &mut vm.leg_gap_size, 0.0, 50.0, 0.1, true);
                    ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    ui.end_row();
                    ui.label(crate::t("CourseAppearanceDialog_label11_Text", "Scale item sizes:"));
                    let mut i = vm.scale_item_sizes_index.clamp(0, 2) as usize;
                    if combo(
                        ui,
                        "comboBoxScaleItemSizes",
                        largura_lista,
                        &mut i,
                        &[
                            crate::t("CourseAppearanceDialog_comboBoxScaleItemSizes_Items", "Do not scale"),
                            crate::t("CourseAppearanceDialog_comboBoxScaleItemSizes_Items1", "Relative to map scale"),
                            crate::t("CourseAppearanceDialog_comboBoxScaleItemSizes_Items2", "Relative to 1:15000"),
                        ],
                    ) {
                        vm.scale_item_sizes_index = i as i32;
                    }
                    ui.label("");
                    ui.end_row();
                });
            });
        });
        ui.add_space(8.0);
        // Right column: the purple, the descriptions and the advanced options.
        ui.vertical(|ui| {
            ui.set_width(350.0);
            grupo(ui, crate::t("CourseAppearanceDialog_groupBoxPurple_Text", "Purple Color"), |ui| {
                ui.set_min_width(330.0);
                ui.horizontal(|ui| {
                    ui.label(crate::t(
                        "CourseAppearanceDialog_labelBlendPurple_Text",
                        "Blend purple with underlying map colors:",
                    ));
                    let layer = vm.show_layer_option();
                    let itens: &[&str] = if layer {
                        &[
                            crate::t("CourseAppearanceDialog_comboBoxBlendPurple_Items", "None"),
                            crate::t("CourseAppearanceDialog_comboBoxBlendPurple_Items1", "Blend"),
                            crate::t("CourseAppearanceDialog_comboBoxBlendPurple_Items2", "Layer"),
                        ]
                    } else {
                        &[
                            crate::t("CourseAppearanceDialog_comboBoxBlendPurple_Items", "None"),
                            crate::t("CourseAppearanceDialog_comboBoxBlendPurple_Items1", "Blend"),
                        ]
                    };
                    let mut i = (vm.blend_purple_index().max(0) as usize).min(itens.len() - 1);
                    if combo(ui, "comboBoxBlendPurple", 80.0, &mut i, itens) {
                        vm.set_blend_purple_index(i as i32);
                    }
                });
                // The row of the layer keeps its place and is only visible for the blend by layer.
                ui.add_enabled_ui(vm.is_layer_blend(), |ui| {
                    ui.set_opacity(vm.layer_option_opacity() as f32);
                    ui.horizontal(|ui| {
                        ui.label(crate::t("CourseAppearanceDialog_labelChooseLayer_Text", "Above map layer:"));
                        let nomes: Vec<String> = vm.map_layer_names().iter().map(|s| s.to_string()).collect();
                        let refs: Vec<&str> = nomes.iter().map(String::as_str).collect();
                        let mut i = vm.selected_map_layer_index.max(0) as usize;
                        if combo(ui, "comboBoxMapLayers", 180.0, &mut i, &refs) {
                            vm.selected_map_layer_index = i as i32;
                        }
                    });
                });
                let mut roxo = vm.use_default_purple();
                if caixa_marcar(
                    ui,
                    &mut roxo,
                    crate::t("CourseAppearanceDialog_checkBoxDefaultPurple_Text", "Use purple color from map"),
                )
                .changed()
                {
                    vm.set_use_default_purple(roxo);
                }
                let ativo = vm.cmyk_enabled();
                egui::Grid::new("grelhaRoxo").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label(crate::t("ColorChooserDialog_label1_Text", "Cyan:"));
                    percentagem(ui, "upDownCyan", &mut vm.cyan, ativo);
                    ui.label(crate::t("ColorChooserDialog_label3_Text", "Magenta:"));
                    percentagem(ui, "upDownMagenta", &mut vm.magenta, ativo);
                    ui.end_row();
                    ui.label(crate::t("ColorChooserDialog_label6_Text", "Yellow:"));
                    percentagem(ui, "upDownYellow", &mut vm.yellow, ativo);
                    ui.label(crate::t("ColorChooserDialog_label5_Text", "Black:"));
                    percentagem(ui, "upDownBlack", &mut vm.black, ativo);
                    ui.end_row();
                });
            });
            ui.add_space(6.0);
            grupo(ui, crate::t("CourseAppearanceDialog_groupBox1_Text", "Control Descriptions"), |ui| {
                ui.set_min_width(330.0);
                ui.horizontal(|ui| {
                    ui.label(crate::t("ChangeText_label2_Text", "Color:"));
                    let mut i = vm.description_color_index.clamp(0, 1) as usize;
                    if combo(
                        ui,
                        "comboBoxDescriptionColor",
                        120.0,
                        &mut i,
                        &[
                            crate::t("CourseAppearanceDialog_comboBoxDescriptionColor_Items", "Black"),
                            crate::t("CourseAppearanceDialog_comboBoxDescriptionColor_Items1", "Purple"),
                        ],
                    ) {
                        vm.description_color_index = i as i32;
                    }
                });
            });
            ui.add_space(6.0);
            ui.add_enabled_ui(vm.advanced_enabled(), |ui| {
                grupo(ui, crate::t("CourseAppearanceDialog_groupBoxOcadMap_Text", "Advanced"), |ui| {
                    ui.set_min_width(330.0);
                    caixa_marcar(
                        ui,
                        &mut vm.use_overprint,
                        crate::t(
                            "CourseAppearanceDialog_checkBoxOverprint_Text",
                            "Use overprint effect for colors marked \"overprint\"",
                        ),
                    );
                });
            });
        });
    });
    ui.add_space(6.0);
    let fim = rodape(ui, "EventCustomizeCourseAppearance.htm", crate::t("AboutForm_okButton_Text", "OK"), true);
    ui.add_space(6.0);
    grupo(ui, crate::t("ColorChooserDialog_groupBoxPreview_Text", "Preview"), |ui| {
        let copia = vm.clone();
        let chave = format!("{:?}", vm.settings());
        // As wide as the window allows, up to the width of C#.
        let largura = 730.0_f32.min(ui.available_width() - 4.0).max(200.0);
        amostra::mostrar(ui, est, "aparencia", vec2(largura, 110.0), &chave, |alvo| copia.draw_sample(alvo));
    });
    fim
}
