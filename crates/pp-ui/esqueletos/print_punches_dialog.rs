//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PrintPunchesDialog.axaml
//! ViewModel Rust: PrintPunchesDialogViewModel
//! Ligacoes sem correspondencia (3):
//!   - L154 Button Command=ChangeMarginsCommand -> change_margins (nao encontrado)
//!   - L170 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//!   - L218 Button Command=ShowPunchCardLayoutCommand -> show_punch_card_layout (nao encontrado)
//! Handlers de code-behind (4):
//!   - PreviewButton_Click (L62)
//!   - PrintButton_Click (L76)
//!   - PrintButton_Click (L86)
//!   - CancelButton_Click (L94)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::PrintPunchesDialogViewModel;

/// Chave do titulo no `UIText.resx`: PrintPunches_Text.
pub const TITULO: &str = "Print Punch Cards";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 660.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 500.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut PrintPunchesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.group(|ui| { ui.strong("Output" /* PrintPunches_printerGroup_Text */);
        // Grid colunas=[Auto,8,*,8,Auto] linhas=[Auto,4,Auto,4,Auto,4,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            if vm.is_printer_visible() {
                ui.label("Printer:" /* PrintPunches_printerLabel_Text */);
            }
            ui.label(""); // coluna vazia
            if vm.is_printer_visible() {
                ui.label((vm.printer_name_display()).to_string());
            }
            ui.label(""); // coluna vazia
            if vm.is_printer_visible() {
                ui.add_enabled_ui(vm.can_change_printer(), |ui| {
                    if crate::controlos::botao(ui, "Change Printer..." /* PrintPunches_printerChange_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.change_printer(); }
                });
            }
            ui.end_row();
            ui.label("Paper Size:" /* PrintPunches_paperSizeLabel_Text */);
            ui.label(""); // coluna vazia
            ui.label((vm.paper_size_display()).to_string());
            ui.end_row();
            ui.label("Orientation:" /* PrintPunches_orientationLabel_Text */);
            ui.label(""); // coluna vazia
            ui.label((vm.orientation_display()).to_string());
            ui.end_row();
            ui.label("Margins:" /* PrintPunches_marginsLabel_Text */);
            ui.label(""); // coluna vazia
            ui.label((vm.margins_display()).to_string());
            ui.label(""); // coluna vazia
            if crate::controlos::botao(ui, "Change Margins..." /* PrintPunches_marginChange_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO C#: Command=ChangeMarginsCommand (sem metodo change_margins no ViewModel Rust) */ }
            ui.end_row();
        });
    });
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* PrintPunches_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L170): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        // StackPanel: espacamento 8
        ui.vertical(|ui| {
            ui.group(|ui| { ui.strong("Copies" /* PrintPunches_copiesGroupBox_Text */);
                // StackPanel: espacamento 6
                ui.horizontal(|ui| {
                    ui.label("Copies:" /* PrintPunches_descriptionsLabel_Text */);
                    ui.add(egui::DragValue::new(&mut vm.count).range(1..=999));
                });
            });
            ui.group(|ui| { ui.strong("Appearance" /* PrintPunches_layoutGroup_Text */);
                // StackPanel: espacamento 8
                ui.vertical(|ui| {
                    // StackPanel: espacamento 6
                    ui.horizontal(|ui| {
                        ui.label("Punch box size:" /* PrintPunches_punchBoxSizeLabel_Text */);
                        ui.add(egui::DragValue::new(&mut vm.box_size).range(1..=100));
                        ui.label("mm" /* PrintPunches_mmSuffixLabel_Text */);
                    });
                    if crate::controlos::botao(ui, "Punch Card Layout..." /* PrintPunches_punchCardLayoutButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO C#: Command=ShowPunchCardLayoutCommand (sem metodo show_punch_card_layout no ViewModel Rust) */ }
                });
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_3").show(ui, |ui| {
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
                if crate::controlos::botao(ui, "Print" /* PrintPunches_printButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            }
            if vm.is_pdf_creation {
                if crate::controlos::botao(ui, "Create PDF" /* MiscText_CreatePdf */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            }
            if crate::controlos::botao(ui, "Cancel" /* PrintPunches_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
