//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CreatePdfCoursesDialog.axaml
//! ViewModel Rust: CreatePdfCoursesDialogViewModel
//! Ligacoes sem correspondencia (5):
//!   - L86 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//!   - L188 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
//!   - L192 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
//!   - L196 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
//!   - L203 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
//! Handlers de code-behind (4):
//!   - PreviewButton_Click (L53)
//!   - OkButton_Click (L64)
//!   - CancelButton_Click (L70)
//!   - SelectOtherDirectoryButton_Click (L207)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::CreatePdfCoursesDialogViewModel;

/// Chave do titulo no `UIText.resx`: CreatePdfCourses_Text.
pub const TITULO: &str = "Create PDF Files";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 640.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 460.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CreatePdfCoursesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* CreatePdfCourses_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L86): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
        // Dock=Top
        ui.group(|ui| { ui.strong("Appearance" /* CreatePdfCourses_groupBoxAppearance_Text */);
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                ui.label("If the print area is too large to fit on one page:" /* CreatePdfCourses_labelAppearanceInfo_Text */);
                ui.add_enabled_ui(vm.enable_change_cropping, |ui| {
                    egui::ComboBox::from_id_salt("comboBoxMultiPage").width(120.0).selected_text((vm.multi_page_index).to_string()).show_ui(ui, |ui| {
                        // 2 ComboBoxItem inline
                        if ui.selectable_label(false, "Crop to a single page" /* CreatePdfCourses_comboBoxMultiPage_Items */).clicked() { vm.multi_page_index = 0; }
                        if ui.selectable_label(false, "Print on multiple pages" /* CreatePdfCourses_comboBoxMultiPage_Items1 */).clicked() { vm.multi_page_index = 1; }
                    });
                });
                // Grid colunas=[Auto,8,*] linhas=[Auto,4,Auto]
                egui::Grid::new("grelha_3").show(ui, |ui| {
                    ui.label("Include:" /* CreatePdfCourses_labelPrintBaseMap_Text */);
                    ui.label(""); // coluna vazia
                    egui::ComboBox::from_id_salt("comboBoxPrintBaseMap").width(120.0).selected_text((vm.print_base_map_index).to_string()).show_ui(ui, |ui| {
                        // 2 ComboBoxItem inline
                        if ui.selectable_label(false, "Course and map" /* CreatePdfCourses_comboBoxPrintBaseMap_Items */).clicked() { vm.print_base_map_index = 0; }
                        if ui.selectable_label(false, "Course only" /* CreatePdfCourses_comboBoxPrintBaseMap_Items1 */).clicked() { vm.print_base_map_index = 1; }
                    });
                    ui.end_row();
                    ui.label("Color Model:" /* CreatePdfCourses_labelColorModel_Text */);
                    ui.label(""); // coluna vazia
                    egui::ComboBox::from_id_salt("comboBoxColorModel").width(120.0).selected_text((vm.color_model_index).to_string()).show_ui(ui, |ui| {
                        // 2 ComboBoxItem inline
                        if ui.selectable_label(false, "RGB" /* CreatePdfCourses_comboBoxColorModel_Items */).clicked() { vm.color_model_index = 0; }
                        if ui.selectable_label(false, "CMYK" /* CreatePdfCourses_comboBoxColorModel_Items1 */).clicked() { vm.color_model_index = 1; }
                    });
                    ui.end_row();
                });
                if vm.show_merge_parts {
                    crate::controlos::caixa_marcar(ui, &mut vm.merge_parts, "Print Map Exchanges on Same Map " /* CreatePdfCourses_checkBoxMergeParts_Text */);
                }
            });
        });
        // Dock=Top
        ui.group(|ui| { ui.strong("Files" /* CreatePdfCourses_outputGroupBox_Text */);
            // Grid colunas=[Auto,8,*] linhas=[Auto,4,Auto]
            egui::Grid::new("grelha_6").show(ui, |ui| {
                ui.label("Files:" /* CreatePdfCourses_filesLabel_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("comboBoxFileFormat").width(120.0).selected_text((vm.file_format_index).to_string()).show_ui(ui, |ui| {
                    // 3 ComboBoxItem inline
                    if ui.selectable_label(false, "One for all courses" /* CreatePdfCourses_comboBoxFileFormat_Items */).clicked() { vm.file_format_index = 0; }
                    if ui.selectable_label(false, "One per course" /* CreatePdfCourses_comboBoxFileFormat_Items1 */).clicked() { vm.file_format_index = 1; }
                    if ui.selectable_label(false, "One per course part/variation" /* CreatePdfCourses_comboBoxFileFormat_Items2 */).clicked() { vm.file_format_index = 2; }
                });
                ui.end_row();
                ui.label("Name prefix:" /* CreatePdfCourses_fileNamePrefixLabel_Text */);
                ui.label(""); // coluna vazia
                crate::controlos::campo_texto(ui, "filenamePrefixTextBox", &mut vm.file_prefix, 200.0, "");
                ui.end_row();
            });
        });
        ui.group(|ui| { ui.strong("Folder" /* CreatePdfCourses_folderGroupBox_Text */);
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseFileDirectory */, "Same folder as Purple Pen file" /* CreatePdfCourses_coursesDirectory_Text */).clicked() { /* TODO C#: UseFileDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseMapDirectory */, "Same folder as map file" /* CreatePdfCourses_mapDirectory_Text */).clicked() { /* TODO C#: UseMapDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseOtherDirectory */, "Other folder" /* CreatePdfCourses_otherDirectory_Text */).clicked() { /* TODO C#: UseOtherDirectory = true */ }
                if vm.is_other_directory_visible() {
                    { let mut t = (String::new() /* TODO C#: OutputDirectory */).to_string(); if crate::controlos::campo_texto(ui, "otherDirectoryTextBox", &mut t, 200.0, "").changed() { /* TODO C#: OutputDirectory = t */ } }
                }
                if vm.is_other_directory_visible() {
                    if crate::controlos::botao(ui, "Select folder..." /* CreatePdfCourses_selectOtherDirectoryButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=SelectOtherDirectoryButton_Click */ }
                }
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_10").show(ui, |ui| {
        // StackPanel: espacamento 12
        ui.horizontal(|ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic=FileCreatePdfCourses.htm
            if vm.is_preview_visible() {
                if crate::controlos::botao(ui, "Preview..." /* PrintCourses_previewButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=PreviewButton_Click */ }
            }
        });
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Create" /* CreatePdfCourses_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
