//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PrintDescriptionsDialog.axaml
//! ViewModel Rust: PrintDescriptionsDialogViewModel
//! Ligacoes sem correspondencia (2):
//!   - L153 Button Command=ChangeMarginsCommand -> change_margins (nao encontrado)
//!   - L169 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//! Handlers de code-behind (4):
//!   - PreviewButton_Click (L61)
//!   - PrintButton_Click (L75)
//!   - PrintButton_Click (L85)
//!   - CancelButton_Click (L93)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::PrintDescriptionsDialogViewModel;

/// Chave do titulo no `UIText.resx`: PrintDescriptions_Text.
pub const TITULO: &str = "Print Descriptions";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 660.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 500.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut PrintDescriptionsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.group(|ui| { ui.strong("Output" /* PrintDescriptions_printerGroup_Text */);
        // Grid colunas=[Auto,8,*,8,Auto] linhas=[Auto,4,Auto,4,Auto,4,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            if vm.is_printer_visible() {
                ui.label("Printer:" /* PrintDescriptions_printerLabel_Text */);
            }
            ui.label(""); // coluna vazia
            if vm.is_printer_visible() {
                ui.label((vm.printer_name_display()).to_string());
            }
            ui.label(""); // coluna vazia
            if vm.is_printer_visible() {
                ui.add_enabled_ui(vm.can_change_printer(), |ui| {
                    if crate::controlos::botao(ui, "Change Printer..." /* PrintDescriptions_printerChange_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.change_printer(); }
                });
            }
            ui.end_row();
            ui.label("Paper Size:" /* PrintDescriptions_paperSizeLabel_Text */);
            ui.label(""); // coluna vazia
            ui.label((vm.paper_size_display()).to_string());
            ui.end_row();
            ui.label("Orientation:" /* PrintDescriptions_orientationLabel_Text */);
            ui.label(""); // coluna vazia
            ui.label((vm.orientation_display()).to_string());
            ui.end_row();
            ui.label("Margins:" /* PrintDescriptions_marginsLabel_Text */);
            ui.label(""); // coluna vazia
            ui.label((vm.margins_display()).to_string());
            ui.label(""); // coluna vazia
            if crate::controlos::botao(ui, "Change Margins..." /* PrintDescriptions_marginChange_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO C#: Command=ChangeMarginsCommand (sem metodo change_margins no ViewModel Rust) */ }
            ui.end_row();
        });
    });
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* PrintDescriptions_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L169): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        // StackPanel: espacamento 8
        ui.vertical(|ui| {
            ui.group(|ui| { ui.strong("Copies" /* PrintDescriptions_copiesGroupBox_Text */);
                // Grid colunas=[Auto,8,*] linhas=[Auto,4,Auto]
                egui::Grid::new("grelha_3").show(ui, |ui| {
                    ui.label("Print:" /* PrintDescriptions_whatToPrintLabel_Text */);
                    ui.label(""); // coluna vazia
                    egui::ComboBox::from_id_salt("copiesCombo").width(120.0).selected_text((vm.copies_index).to_string()).show_ui(ui, |ui| {
                        // 3 ComboBoxItem inline
                        if ui.selectable_label(false, "one copy of each course" /* PrintDescriptions_copiesCombo_Items */).clicked() { vm.copies_index = 0; }
                        if ui.selectable_label(false, "one page of each course" /* PrintDescriptions_copiesCombo_Items1 */).clicked() { vm.copies_index = 1; }
                        if ui.selectable_label(false, "multiple pages of each course" /* PrintDescriptions_copiesCombo_Items2 */).clicked() { vm.copies_index = 2; }
                    });
                    ui.end_row();
                    ui.label(""); // coluna vazia
                    ui.label(""); // coluna vazia
                    // ColumnSpan=1
                    // StackPanel: espacamento 6
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(vm.is_description_count_enabled(), |ui| {
                            ui.add(egui::DragValue::new(&mut vm.description_count).range(1..=999));
                        });
                        ui.add_enabled_ui(vm.is_description_count_enabled(), |ui| {
                            ui.label("descriptions per course" /* PrintDescriptions_descriptionsLabel_Text */);
                        });
                    });
                    ui.end_row();
                });
            });
            ui.group(|ui| { ui.strong("Appearance" /* PrintDescriptions_layoutGroup_Text */);
                // Grid colunas=[Auto,8,*] linhas=[Auto,4,Auto]
                egui::Grid::new("grelha_5").show(ui, |ui| {
                    ui.label("Description type:" /* PrintDescriptions_descriptionTypeLabel_Text */);
                    ui.label(""); // coluna vazia
                    egui::ComboBox::from_id_salt("descriptionKindCombo").width(120.0).selected_text((vm.description_kind_index).to_string()).show_ui(ui, |ui| {
                        // 4 ComboBoxItem inline
                        if ui.selectable_label(false, "Course default" /* PrintDescriptions_descriptionKindCombo_Items */).clicked() { vm.description_kind_index = 0; }
                        if ui.selectable_label(false, "Symbols" /* PrintDescriptions_descriptionKindCombo_Items1 */).clicked() { vm.description_kind_index = 1; }
                        if ui.selectable_label(false, "Text" /* PrintDescriptions_descriptionKindCombo_Items2 */).clicked() { vm.description_kind_index = 2; }
                        if ui.selectable_label(false, "Symbols & Text" /* PrintDescriptions_descriptionKindCombo_Items3 */).clicked() { vm.description_kind_index = 3; }
                    });
                    ui.end_row();
                    ui.label("Line size:" /* PrintDescriptions_lineSizeLabel_Text */);
                    ui.label(""); // coluna vazia
                    // StackPanel: espacamento 4
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut vm.box_size).range(1..=50));
                        ui.label("mm" /* PrintDescriptions_mmSuffixLabel_Text */);
                    });
                    ui.end_row();
                });
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_7").show(ui, |ui| {
        // StackPanel: espacamento 12
        ui.horizontal(|ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic={Binding HelpTopic}
            if vm.is_preview_visible() {
                if crate::controlos::botao(ui, "Preview..." /* PrintCourses_previewButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=PreviewButton_Click */ }
            }
        });
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if !vm.is_pdf_creation {
                if crate::controlos::botao(ui, "Print" /* PrintDescriptions_printButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            }
            if vm.is_pdf_creation {
                if crate::controlos::botao(ui, "Create PDF" /* MiscText_CreatePdf */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            }
            if crate::controlos::botao(ui, "Cancel" /* PrintDescriptions_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
