//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PrintCoursesDialog.axaml
//! ViewModel Rust: PrintCoursesDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L116 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//! Handlers de code-behind (3):
//!   - PreviewButton_Click (L58)
//!   - OkButton_Click (L71)
//!   - CancelButton_Click (L77)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::PrintCoursesDialogViewModel;

/// Chave do titulo no `UIText.resx`: PrintCourses_Text.
pub const TITULO: &str = "Print Courses";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 640.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 480.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut PrintCoursesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    if vm.is_printer_visible() {
        ui.group(|ui| { ui.strong("Output" /* PrintCourses_printerGroup_Text */);
            // Grid colunas=[Auto,8,*,8,Auto] linhas=[]
            egui::Grid::new("grelha_1").show(ui, |ui| {
                ui.label("Printer:" /* PrintCourses_printerLabel_Text */);
                ui.label(""); // coluna vazia
                ui.label((vm.printer_name_display()).to_string());
                ui.label(""); // coluna vazia
                ui.add_enabled_ui(vm.can_change_printer(), |ui| {
                    if crate::controlos::botao(ui, "Change Printer..." /* PrintCourses_printerChange_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.change_printer(); }
                });
                ui.end_row();
            });
        });
    }
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* PrintCourses_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L116): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        // StackPanel: espacamento 8
        ui.vertical(|ui| {
            ui.group(|ui| { ui.strong("Copies" /* PrintCourses_copiesGroupBox_Text */);
                // StackPanel: espacamento 6
                ui.vertical(|ui| {
                    // StackPanel: espacamento 6
                    ui.horizontal(|ui| {
                        ui.label("Copies of each course:" /* PrintCourses_copiesLabel_Text */);
                        ui.add(egui::DragValue::new(&mut vm.copies).range(1..=9999));
                    });
                    if false {
                        crate::controlos::caixa_marcar(ui, &mut vm.pause_printing, "Pause printing after each course or part" /* PrintCourses_checkBoxPausePrinting_Text */);
                    }
                });
            });
            ui.group(|ui| { ui.strong("Appearance" /* PrintCourses_groupBoxAppearance_Text */);
                // StackPanel: espacamento 4
                ui.vertical(|ui| {
                    ui.label("If the print area is too large to fit on one page:" /* PrintCourses_labelAppearanceInfo_Text */);
                    egui::ComboBox::from_id_salt("comboBoxMultiPage").width(120.0).selected_text((vm.multi_page_index).to_string()).show_ui(ui, |ui| {
                        // 2 ComboBoxItem inline
                        if ui.selectable_label(false, "Crop to a single page" /* PrintCourses_comboBoxMultiPage_Items */).clicked() { vm.multi_page_index = 0; }
                        if ui.selectable_label(false, "Print on multiple pages" /* PrintCourses_comboBoxMultiPage_Items1 */).clicked() { vm.multi_page_index = 1; }
                    });
                    // Grid colunas=[Auto,8,*] linhas=[]
                    egui::Grid::new("grelha_4").show(ui, |ui| {
                        ui.label("Color Model:" /* PrintCourses_labelColorModel_Text */);
                        ui.label(""); // coluna vazia
                        egui::ComboBox::from_id_salt("comboBoxColorModel").width(120.0).selected_text((vm.color_model_index).to_string()).show_ui(ui, |ui| {
                            // 2 ComboBoxItem inline
                            if ui.selectable_label(false, "RGB" /* PrintCourses_comboBoxColorModel_Items1 */).clicked() { vm.color_model_index = 0; }
                            if ui.selectable_label(false, "CMYK" /* PrintCourses_comboBoxColorModel_Items2 */).clicked() { vm.color_model_index = 1; }
                        });
                        ui.end_row();
                    });
                    if vm.show_merge_parts {
                        crate::controlos::caixa_marcar(ui, &mut vm.merge_parts, "Print Map Exchanges on Same Map " /* PrintCourses_checkBoxMergeParts_Text */);
                    }
                });
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_6").show(ui, |ui| {
        // StackPanel: espacamento 12
        ui.horizontal(|ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic=FilePrintCourses.htm
            if vm.is_preview_visible() {
                if crate::controlos::botao(ui, "Preview..." /* PrintCourses_previewButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=PreviewButton_Click */ }
            }
        });
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Print" /* PrintCourses_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
