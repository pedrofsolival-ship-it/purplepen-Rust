//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/AddCourseDialog.axaml
//! ViewModel Rust: AddCourseDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L51)
//!   - CancelButton_Click (L58)

use pp_app_core::dialogs::AddCourseDialogViewModel;

/// Chave do titulo no `UIText.resx`: AddCourse_Text.
pub const TITULO: &str = "New Course";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 500.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut AddCourseDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        // Grid colunas=[] linhas=[Auto,Auto,Auto,Auto,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("Course name:" /* AddCourse_courseNameLabel_Text */);
            { let mut t = (vm.course_name()).to_string(); if crate::controlos::campo_texto(ui, "nameTextBox", &mut t, 200.0, "").changed() { vm.set_course_name(t); } }
            ui.end_row();
            ui.label("Course type:" /* AddCourse_courseTypeLabel_Text */);
            ui.add_enabled_ui(vm.can_change_course_kind, |ui| {
                egui::ComboBox::from_id_salt("courseKindCombo").width(120.0).selected_text((vm.course_kind()).to_string()).show_ui(ui, |ui| {
                    // 2 ComboBoxItem inline
                    if ui.selectable_label(false, "Normal Course" /* AddCourse_courseKindCombo_Items */).clicked() { vm.set_course_kind(0); }
                    if ui.selectable_label(false, "Score Course" /* AddCourse_courseKindCombo_Items1 */).clicked() { vm.set_course_kind(1); }
                });
            });
            ui.end_row();
            ui.label("Climb:" /* AddCourse_climbLabel_Text */);
            // StackPanel: espacamento 4
            ui.horizontal(|ui| {
                { let mut t = (vm.climb_text()).to_string(); if crate::controlos::campo_texto(ui, "climbTextBox", &mut t, 120.0, "").changed() { vm.set_climb_text(t); } }
                ui.label("meters" /* AddCourse_metersSuffix_Text */);
            });
            ui.end_row();
            ui.label("Length:" /* AddCourse_lengthLabel_Text */);
            // StackPanel: espacamento 4
            ui.horizontal(|ui| {
                { let mut t = (vm.length_text()).to_string(); if crate::controlos::campo_texto(ui, "lengthTextBox", &mut t, 120.0, "").changed() { vm.set_length_text(t); } }
                ui.label("km" /* AddCourse_kmSuffix_Text */);
            });
            ui.end_row();
            // ColumnSpan=2
            crate::controlos::caixa_marcar(ui, &mut vm.hide_from_reports, "Do not include in reports" /* AddCourse_hideFromReportsCheckBox_Text */);
            ui.end_row();
        });
        ui.group(|ui| { ui.strong("Class list / Secondary title" /* AddCourse_secondaryTitleGroup_Text */);
            // StackPanel: espacamento 8
            ui.vertical(|ui| {
                ui.label("The following (optional) text will appear on the second line of the control description sheet:" /* AddCourse_secondaryTitleDescription_Text */);
                // AcceptsReturn: caixa de varias linhas
                crate::controlos::campo_texto(ui, "secondaryTitleTextBox", &mut vm.secondary_title, 200.0, "");
            });
        });
        ui.group(|ui| { ui.strong("Appearance" /* AddCourse_groupBox1_Text */);
            // Grid colunas=[Auto,*] linhas=[Auto,Auto,Auto,Auto,Auto]
            egui::Grid::new("grelha_7").show(ui, |ui| {
                ui.label("Map printing scale:" /* AddCourse_mapScaleLabel_Text */);
                // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
                // Dock=Left
                ui.label("1 : " /* AddCourse_oneToPrefixLabel_Text */);
                egui::ComboBox::from_id_salt("scaleCombo").width(120.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
                    for (k, item) in vm.available_print_scales.iter().enumerate() {
                        if ui.selectable_label(false, format!("{}", item)).clicked() { let _ = k; /* TODO selecao */ }
                    }
                });
                ui.end_row();
                ui.label("Description appearance:" /* AddCourse_descriptionAppearanceLabel_Text */);
                egui::ComboBox::from_id_salt("descKindCombo").width(120.0).selected_text((vm.desc_kind).to_string()).show_ui(ui, |ui| {
                    // 3 ComboBoxItem inline
                    if ui.selectable_label(false, "Symbols" /* AddCourse_descKindCombo_Items */).clicked() { vm.desc_kind = 0; }
                    if ui.selectable_label(false, "Text" /* AddCourse_descKindCombo_Items1 */).clicked() { vm.desc_kind = 1; }
                    if ui.selectable_label(false, "Symbols and text" /* AddCourse_descKindCombo_Items2 */).clicked() { vm.desc_kind = 2; }
                });
                ui.end_row();
                ui.label("Control circle labels:" /* AddCourse_labelKindLabel_Text */);
                egui::ComboBox::from_id_salt("labelKindCombo").width(120.0).selected_text((vm.control_label_kind()).to_string()).show_ui(ui, |ui| {
                    // 6 ComboBoxItem inline
                    if ui.selectable_label(false, "Sequence number (3)" /* AddCourse_labelKindCombo_Items */).clicked() { vm.set_control_label_kind(0); }
                    if ui.selectable_label(false, "Control code (145)" /* AddCourse_labelKindCombo_Items1 */).clicked() { vm.set_control_label_kind(1); }
                    if ui.selectable_label(false, "Sequence and code (3-145)" /* AddCourse_labelKindCombo_Items2 */).clicked() { vm.set_control_label_kind(2); }
                    if ui.selectable_label(false, "Sequence and score (3(30))" /* AddCourse_labelKindCombo_Items3 */).clicked() { vm.set_control_label_kind(3); }
                    if ui.selectable_label(false, "Code and score (145(30))" /* AddCourse_labelKindCombo_Items4 */).clicked() { vm.set_control_label_kind(4); }
                    if ui.selectable_label(false, "Score (30)" /* AddCourse_labelKindCombo_Items5 */).clicked() { vm.set_control_label_kind(5); }
                });
                ui.end_row();
                ui.label("First control number:" /* AddCourse_firstControlLabel_Text */);
                ui.add(egui::DragValue::new(&mut vm.first_control_ordinal).range(1..=99));
                ui.end_row();
                ui.label("Show points in:" /* AddCourse_scoreColumnLabel_Text */);
                egui::ComboBox::from_id_salt("scoreColumnCombo").width(120.0).selected_text((vm.score_column_index).to_string()).show_ui(ui, |ui| {
                    // 4 ComboBoxItem inline
                    if ui.selectable_label(false, "Column A" /* AddCourse_scoreColumnCombo_Items */).clicked() { vm.score_column_index = 0; }
                    if ui.selectable_label(false, "Column B" /* AddCourse_scoreColumnCombo_Items1 */).clicked() { vm.score_column_index = 1; }
                    if ui.selectable_label(false, "Column H" /* AddCourse_scoreColumnCombo_Items2 */).clicked() { vm.score_column_index = 2; }
                    if ui.selectable_label(false, "(do not display)" /* AddCourse_scoreColumnCombo_Items3 */).clicked() { vm.score_column_index = 3; }
                });
                ui.end_row();
            });
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_12").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic={Binding HelpTopic}
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            ui.add_enabled_ui(vm.is_ok_enabled(), |ui| {
                if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            });
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
