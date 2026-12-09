//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CreateImageFilesDialog.axaml
//! ViewModel Rust: CreateImageFilesDialogViewModel
//! Ligacoes sem correspondencia (5):
//!   - L73 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//!   - L165 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
//!   - L169 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
//!   - L173 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
//!   - L180 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
//! Handlers de code-behind (3):
//!   - CreateButton_Click (L51)
//!   - CancelButton_Click (L57)
//!   - SelectOtherDirectoryButton_Click (L184)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::CreateImageFilesDialogViewModel;

/// Chave do titulo no `UIText.resx`: CreateImageFiles_Text.
pub const TITULO: &str = "Create Image Files";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 620.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 420.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CreateImageFilesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* CreateImageFiles_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L73): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
        // Dock=Top
        ui.group(|ui| { ui.strong("Output" /* CreateImageFiles_outputGroupBox_Text */);
            // Grid colunas=[Auto,8,*] linhas=[Auto,4,Auto,4,Auto,4,Auto,4,Auto,4,Auto]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                ui.label("File format:" /* CreateImageFiles_fileFormatLabel_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("fileFormatCombo").width(120.0).selected_text((vm.selected_file_format).to_string()).show_ui(ui, |ui| {
                    for item in CreateImageFilesDialogViewModel::available_file_formats() { ui.selectable_value(&mut vm.selected_file_format, item, format!("{}", item)); }
                });
                ui.end_row();
                ui.label("Dpi:" /* CreateImageFiles_dpiLabel_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("comboBoxDpi").width(120.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
                    for (k, item) in CreateImageFilesDialogViewModel::dpi_options().iter().enumerate() {
                        if ui.selectable_label(false, format!("{}", item)).clicked() { let _ = k; /* TODO selecao */ }
                    }
                });
                ui.end_row();
                ui.label("World file:" /* CreateImageFiles_label1_Text */);
                ui.label(""); // coluna vazia
                ui.add_enabled_ui(vm.world_file_enabled, |ui| {
                    egui::ComboBox::from_id_salt("comboBoxWorldFile").width(120.0).selected_text((vm.world_file_index).to_string()).show_ui(ui, |ui| {
                        // 2 ComboBoxItem inline
                        if ui.selectable_label(false, "No" /* CreateImageFiles_comboBoxWorldFile_Items */).clicked() { vm.world_file_index = 0; }
                        if ui.selectable_label(false, "Yes" /* CreateImageFiles_comboBoxWorldFile_Items1 */).clicked() { vm.world_file_index = 1; }
                    });
                });
                ui.end_row();
                ui.label("Color model:" /* CreateImageFiles_labelColorModel_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("comboBoxColorModel").width(120.0).selected_text((vm.color_model_index).to_string()).show_ui(ui, |ui| {
                    // 2 ComboBoxItem inline
                    if ui.selectable_label(false, "RGB" /* CreateImageFiles_comboBoxColorModel_Items */).clicked() { vm.color_model_index = 0; }
                    if ui.selectable_label(false, "CMYK" /* CreateImageFiles_comboBoxColorModel_Items1 */).clicked() { vm.color_model_index = 1; }
                });
                ui.end_row();
                ui.label("Include:" /* CreateImageFiles_labelPrintBaseMap_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("comboBoxPrintBaseMap").width(120.0).selected_text((vm.print_base_map_index).to_string()).show_ui(ui, |ui| {
                    // 2 ComboBoxItem inline
                    if ui.selectable_label(false, "Course and map" /* CreateImageFiles_comboBoxPrintBaseMap_Items */).clicked() { vm.print_base_map_index = 0; }
                    if ui.selectable_label(false, "Course only" /* CreateImageFiles_comboBoxPrintBaseMap_Items1 */).clicked() { vm.print_base_map_index = 1; }
                });
                ui.end_row();
                ui.label("File name prefix:" /* CreateImageFiles_fileNamePrefixLabel_Text */);
                ui.label(""); // coluna vazia
                crate::controlos::campo_texto(ui, "filenamePrefixTextBox", &mut vm.file_prefix, 200.0, "");
                ui.end_row();
            });
        });
        ui.group(|ui| { ui.strong("Folder" /* CreateImageFiles_folderGroupBox_Text */);
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseFileDirectory */, "Same folder as Purple Pen file" /* CreateImageFiles_coursesDirectory_Text */).clicked() { /* TODO C#: UseFileDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseMapDirectory */, "Same folder as map file" /* CreateImageFiles_mapDirectory_Text */).clicked() { /* TODO C#: UseMapDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseOtherDirectory */, "Other folder" /* CreateImageFiles_otherDirectory_Text */).clicked() { /* TODO C#: UseOtherDirectory = true */ }
                if vm.is_other_directory_visible() {
                    { let mut t = (String::new() /* TODO C#: OutputDirectory */).to_string(); if crate::controlos::campo_texto(ui, "otherDirectoryTextBox", &mut t, 200.0, "").changed() { /* TODO C#: OutputDirectory = t */ } }
                }
                if vm.is_other_directory_visible() {
                    if crate::controlos::botao(ui, "Select folder..." /* CreateImageFiles_selectOtherDirectoryButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=SelectOtherDirectoryButton_Click */ }
                }
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_10").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=FileCreateImageFiles.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Create" /* CreateImageFiles_createButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CreateImageFiles_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
