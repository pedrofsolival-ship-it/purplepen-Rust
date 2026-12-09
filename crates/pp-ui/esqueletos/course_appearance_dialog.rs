//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CourseAppearanceDialog.axaml
//! ViewModel Rust: CourseAppearanceDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L57)
//!   - CancelButton_Click (L63)
//! Elementos sem equivalente automatico: avutil:SkiaDrawingView

use pp_app_core::dialogs::CourseAppearanceDialogViewModel;

/// Chave do titulo no `UIText.resx`: CourseAppearanceDialog_Text.
pub const TITULO: &str = "Customize Appearance";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 770.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CourseAppearanceDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Item Sizes" /* CourseAppearanceDialog_groupBoxSizes_Text */);
            // Grid colunas=[4*,*,8,90,6,26] linhas=[Auto,Auto,Auto,Auto,Auto,Auto,Auto,Auto,Auto]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                // ColumnSpan=6
                { let mut v = vm.use_iof_standard_sizes(); if crate::controlos::caixa_marcar(ui, &mut v, "Use IOF standard sizes" /* CourseAppearanceDialog_checkBoxStandardSizes_Text */).changed() { vm.set_use_iof_standard_sizes(v); } }
                ui.end_row();
                // ColumnSpan=2
                ui.label("Control circle diameter:" /* CourseAppearanceDialog_labelControlCircle_Text */);
                ui.label(""); // coluna vazia
                ui.label(""); // coluna vazia
                ui.add_enabled_ui(vm.sizes_enabled(), |ui| {
                    ui.add(egui::DragValue::new(&mut vm.control_circle_diameter).range(1..=50));
                });
                ui.label(""); // coluna vazia
                ui.label("mm" /* CourseAppearanceDialog_labelMM1_Text */);
                ui.end_row();
                // ColumnSpan=2
                ui.label("Line width:" /* CourseAppearanceDialog_labelLineWidth_Text */);
                ui.label(""); // coluna vazia
                ui.label(""); // coluna vazia
                ui.add_enabled_ui(vm.sizes_enabled(), |ui| {
                    ui.add(egui::DragValue::new(&mut vm.line_width).range(0.01..=10));
                });
                ui.label(""); // coluna vazia
                ui.label("mm" /* CourseAppearanceDialog_label2_Text */);
                ui.end_row();
                // ColumnSpan=2
                ui.label("Center dot diameter:" /* CourseAppearanceDialog_label7_Text */);
                ui.label(""); // coluna vazia
                ui.label(""); // coluna vazia
                ui.add_enabled_ui(vm.sizes_enabled(), |ui| {
                    ui.add(egui::DragValue::new(&mut vm.center_dot_diameter).range(0..=3));
                });
                ui.label(""); // coluna vazia
                ui.label("mm" /* CourseAppearanceDialog_label8_Text */);
                ui.end_row();
                // ColumnSpan=2
                ui.label("Control number height:" /* CourseAppearanceDialog_labelControlNumber_Text */);
                ui.label(""); // coluna vazia
                ui.label(""); // coluna vazia
                ui.add_enabled_ui(vm.sizes_enabled(), |ui| {
                    ui.add(egui::DragValue::new(&mut vm.number_height).range(1..=50));
                });
                ui.label(""); // coluna vazia
                ui.label("mm" /* CourseAppearanceDialog_label4_Text */);
                ui.end_row();
                ui.label("Control number style:" /* CourseAppearanceDialog_labelControlNumberStyle_Text */);
                // ColumnSpan=5
                egui::ComboBox::from_id_salt("comboBoxControlNumberStyle").width(120.0).selected_text((vm.control_number_style_index).to_string()).show_ui(ui, |ui| {
                    // 4 ComboBoxItem inline
                    if ui.selectable_label(false, "Arial" /* CourseAppearanceDialog_comboBoxControlNumberStyle_Items */).clicked() { vm.control_number_style_index = 0; }
                    if ui.selectable_label(false, "Arial Bold" /* CourseAppearanceDialog_comboBoxControlNumberStyle_Items1 */).clicked() { vm.control_number_style_index = 1; }
                    if ui.selectable_label(false, "Roboto" /* CourseAppearanceDialog_comboBoxControlNumberStyle_Items2 */).clicked() { vm.control_number_style_index = 2; }
                    if ui.selectable_label(false, "Roboto Bold" /* CourseAppearanceDialog_comboBoxControlNumberStyle_Items3 */).clicked() { vm.control_number_style_index = 3; }
                });
                ui.end_row();
                // ColumnSpan=2
                ui.label("White outline around numbers:" /* CourseAppearanceDialog_labelOutlineWidth_Text */);
                ui.label(""); // coluna vazia
                ui.label(""); // coluna vazia
                ui.add(egui::DragValue::new(&mut vm.outline_width).range(0..=50));
                ui.label(""); // coluna vazia
                ui.label("mm" /* CourseAppearanceDialog_label10_Text */);
                ui.end_row();
                // ColumnSpan=2
                ui.label("Automatic leg gap size:" /* CourseAppearanceDialog_labelAutoGapSize_Text */);
                ui.label(""); // coluna vazia
                ui.label(""); // coluna vazia
                ui.add(egui::DragValue::new(&mut vm.leg_gap_size).range(0..=50));
                ui.label(""); // coluna vazia
                ui.label("mm" /* CourseAppearanceDialog_label12_Text */);
                ui.end_row();
                ui.label("Scale item sizes:" /* CourseAppearanceDialog_label11_Text */);
                // ColumnSpan=5
                egui::ComboBox::from_id_salt("comboBoxScaleItemSizes").width(120.0).selected_text((vm.scale_item_sizes_index).to_string()).show_ui(ui, |ui| {
                    // 3 ComboBoxItem inline
                    if ui.selectable_label(false, "Do not scale" /* CourseAppearanceDialog_comboBoxScaleItemSizes_Items */).clicked() { vm.scale_item_sizes_index = 0; }
                    if ui.selectable_label(false, "Relative to map scale" /* CourseAppearanceDialog_comboBoxScaleItemSizes_Items1 */).clicked() { vm.scale_item_sizes_index = 1; }
                    if ui.selectable_label(false, "Relative to 1:15000" /* CourseAppearanceDialog_comboBoxScaleItemSizes_Items2 */).clicked() { vm.scale_item_sizes_index = 2; }
                });
                ui.end_row();
            });
        });
        ui.label(""); // coluna vazia
        // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
        // Dock=Top
        ui.group(|ui| { ui.strong("Purple Color" /* CourseAppearanceDialog_groupBoxPurple_Text */);
            // StackPanel: espacamento 6
            ui.vertical(|ui| {
                // Grid colunas=[*,Auto] linhas=[]
                egui::Grid::new("grelha_5").show(ui, |ui| {
                    ui.label("Blend purple with underlying map colors:" /* CourseAppearanceDialog_labelBlendPurple_Text */);
                    egui::ComboBox::from_id_salt("comboBoxBlendPurple").width(120.0).selected_text((vm.blend_purple_index()).to_string()).show_ui(ui, |ui| {
                        // 3 ComboBoxItem inline
                        if ui.selectable_label(false, "None" /* CourseAppearanceDialog_comboBoxBlendPurple_Items */).clicked() { vm.set_blend_purple_index(0); }
                        if ui.selectable_label(false, "Blend" /* CourseAppearanceDialog_comboBoxBlendPurple_Items1 */).clicked() { vm.set_blend_purple_index(1); }
                        if ui.selectable_label(false, "Layer" /* CourseAppearanceDialog_comboBoxBlendPurple_Items2 */).clicked() { vm.set_blend_purple_index(2); }
                    });
                    ui.end_row();
                });
                // Grid colunas=[Auto,8,*] linhas=[]
                egui::Grid::new("grelha_7").show(ui, |ui| {
                    ui.label("Above map layer:" /* CourseAppearanceDialog_labelChooseLayer_Text */);
                    ui.label(""); // coluna vazia
                    egui::ComboBox::from_id_salt("comboBoxMapLayers").width(120.0).selected_text((vm.selected_map_layer_index).to_string()).show_ui(ui, |ui| {
                        for (k, item) in vm.map_layer_names().iter().enumerate() {
                            if ui.selectable_label(false, format!("{}", item)).clicked() { let _ = k; vm.selected_map_layer_index = item.clone(); }
                        }
                    });
                    ui.end_row();
                });
                { let mut v = vm.use_default_purple(); if crate::controlos::caixa_marcar(ui, &mut v, "Use purple color from map" /* CourseAppearanceDialog_checkBoxDefaultPurple_Text */).changed() { vm.set_use_default_purple(v); } }
                // Grid colunas=[Auto,8,78,30,Auto,8,78] linhas=[Auto,Auto]
                egui::Grid::new("grelha_9").show(ui, |ui| {
                    ui.label("Cyan:" /* CourseAppearanceDialog_label1_Text */);
                    ui.label(""); // coluna vazia
                    ui.add_enabled_ui(vm.cmyk_enabled(), |ui| {
                        ui.add(egui::DragValue::new(&mut vm.cyan).range(0..=100));
                    });
                    ui.label(""); // coluna vazia
                    ui.label("Magenta:" /* CourseAppearanceDialog_label3_Text */);
                    ui.label(""); // coluna vazia
                    ui.add_enabled_ui(vm.cmyk_enabled(), |ui| {
                        ui.add(egui::DragValue::new(&mut vm.magenta).range(0..=100));
                    });
                    ui.end_row();
                    ui.label("Yellow:" /* CourseAppearanceDialog_label6_Text */);
                    ui.label(""); // coluna vazia
                    ui.add_enabled_ui(vm.cmyk_enabled(), |ui| {
                        ui.add(egui::DragValue::new(&mut vm.yellow).range(0..=100));
                    });
                    ui.label(""); // coluna vazia
                    ui.label("Black:" /* CourseAppearanceDialog_label5_Text */);
                    ui.label(""); // coluna vazia
                    ui.add_enabled_ui(vm.cmyk_enabled(), |ui| {
                        ui.add(egui::DragValue::new(&mut vm.black).range(0..=100));
                    });
                    ui.end_row();
                });
            });
        });
        // Dock=Top
        ui.group(|ui| { ui.strong("Control Descriptions" /* CourseAppearanceDialog_groupBox1_Text */);
            // Grid colunas=[Auto,8,*] linhas=[]
            egui::Grid::new("grelha_10").show(ui, |ui| {
                ui.label("Color:" /* CourseAppearanceDialog_label9_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("comboBoxDescriptionColor").width(120.0).selected_text((vm.description_color_index).to_string()).show_ui(ui, |ui| {
                    // 2 ComboBoxItem inline
                    if ui.selectable_label(false, "Black" /* CourseAppearanceDialog_comboBoxDescriptionColor_Items */).clicked() { vm.description_color_index = 0; }
                    if ui.selectable_label(false, "Purple" /* CourseAppearanceDialog_comboBoxDescriptionColor_Items1 */).clicked() { vm.description_color_index = 1; }
                });
                ui.end_row();
            });
        });
        // Dock=Top
        ui.add_enabled_ui(vm.advanced_enabled(), |ui| {
            ui.group(|ui| { ui.strong("Advanced" /* CourseAppearanceDialog_groupBoxOcadMap_Text */);
                crate::controlos::caixa_marcar(ui, &mut vm.use_overprint, "Use overprint effect for colors marked \"overprint\"" /* CourseAppearanceDialog_checkBoxOverprint_Text */);
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_12").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=EventCustomizeCourseAppearance.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    // Dock=Bottom
    ui.group(|ui| { ui.strong("Preview" /* CourseAppearanceDialog_groupBoxPreview_Text */);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            // TODO controlo <avutil:SkiaDrawingView> (L81): ver esqueleto proprio ou controlo egui equivalente
        });
    });
    resultado
}
