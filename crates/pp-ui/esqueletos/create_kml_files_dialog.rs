//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CreateKmlFilesDialog.axaml
//! ViewModel Rust: CreateKmlFilesDialogViewModel
//! Ligacoes sem correspondencia (5):
//!   - L75 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//!   - L116 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
//!   - L120 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
//!   - L124 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
//!   - L131 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
//! Handlers de code-behind (3):
//!   - CreateButton_Click (L53)
//!   - CancelButton_Click (L59)
//!   - SelectOtherDirectoryButton_Click (L135)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::CreateKmlFilesDialogViewModel;

/// Chave do titulo no `UIText.resx`: CreateKmlFiles_Text.
pub const TITULO: &str = "Create KML File";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 600.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 340.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CreateKmlFilesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* CreateKmlFiles_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L75): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
        // Dock=Top
        ui.group(|ui| { ui.strong("Output" /* CreateKmlFiles_outputGroupBox_Text */);
            // Grid colunas=[Auto,8,*] linhas=[Auto,4,Auto]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                ui.label("Files:" /* CreateKmlFiles_filesLabel_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("filesCombo").width(120.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
                    // 0 ComboBoxItem inline
                });
                ui.end_row();
                ui.label("File name prefix:" /* CreateKmlFiles_fileNamePrefixLabel_Text */);
                ui.label(""); // coluna vazia
                crate::controlos::campo_texto(ui, "filenamePrefixTextBox", &mut vm.file_prefix, 200.0, "");
                ui.end_row();
            });
        });
        ui.group(|ui| { ui.strong("Folder" /* CreateKmlFiles_folderGroupBox_Text */);
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseFileDirectory */, "Same folder as Purple Pen file" /* CreateKmlFiles_coursesDirectory_Text */).clicked() { /* TODO C#: UseFileDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseMapDirectory */, "Same folder as map file" /* CreateKmlFiles_mapDirectory_Text */).clicked() { /* TODO C#: UseMapDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseOtherDirectory */, "Other folder" /* CreateKmlFiles_otherDirectory_Text */).clicked() { /* TODO C#: UseOtherDirectory = true */ }
                if vm.is_other_directory_visible() {
                    { let mut t = (String::new() /* TODO C#: OutputDirectory */).to_string(); if crate::controlos::campo_texto(ui, "otherDirectoryTextBox", &mut t, 200.0, "").changed() { /* TODO C#: OutputDirectory = t */ } }
                }
                if vm.is_other_directory_visible() {
                    if crate::controlos::botao(ui, "Select folder..." /* CreateKmlFiles_selectOtherDirectoryButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=SelectOtherDirectoryButton_Click */ }
                }
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_6").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=FileCreateKmlFiles.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Create" /* CreateKmlFiles_createButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CreateKmlFiles_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
