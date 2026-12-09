//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CreateOcadFilesDialog.axaml
//! ViewModel Rust: CreateOcadFilesDialogViewModel
//! Ligacoes sem correspondencia (7):
//!   - L75 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//!   - L118 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
//!   - L122 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
//!   - L126 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
//!   - L133 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
//!   - L133 TextBox IsVisible=IsOtherDirectoryVisible -> is_other_directory_visible (nao encontrado)
//!   - L137 Button IsVisible=IsOtherDirectoryVisible -> is_other_directory_visible (nao encontrado)
//! Handlers de code-behind (3):
//!   - CreateButton_Click (L53)
//!   - CancelButton_Click (L59)
//!   - SelectOtherDirectoryButton_Click (L137)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::CreateOcadFilesDialogViewModel;

/// Chave do titulo no `UIText.resx`: (literal).
pub const TITULO: &str = "{Binding DialogTitle}";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 580.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 360.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CreateOcadFilesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* CreateOcadFiles_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L75): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
        // Dock=Top
        ui.group(|ui| { ui.strong("Output" /* CreateOcadFiles_outputGroupBox_Text */);
            // Grid colunas=[Auto,8,*] linhas=[Auto,4,Auto]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                ui.label("File format:" /* CreateOcadFiles_fileFormatLabel_Text */);
                ui.label(""); // coluna vazia
                egui::ComboBox::from_id_salt("fileFormatCombo").width(120.0).selected_text((vm.selected_file_format).to_string()).show_ui(ui, |ui| {
                    for item in vm.available_file_formats() { ui.selectable_value(&mut vm.selected_file_format, item, format!("{}", item)); }
                });
                ui.end_row();
                ui.label("File name prefix:" /* CreateOcadFiles_fileNamePrefixLabel_Text */);
                ui.label(""); // coluna vazia
                crate::controlos::campo_texto(ui, "filenamePrefixTextBox", &mut vm.file_prefix, 200.0, "");
                ui.end_row();
            });
        });
        ui.group(|ui| { ui.strong("Folder" /* CreateOcadFiles_folderGroupBox_Text */);
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseFileDirectory */, "Same folder as Purple Pen file" /* CreateOcadFiles_coursesDirectory_Text */).clicked() { /* TODO C#: UseFileDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseMapDirectory */, "Same folder as map file" /* CreateOcadFiles_mapDirectory_Text */).clicked() { /* TODO C#: UseMapDirectory = true */ }
                if crate::controlos::botao_opcao(ui, true /* TODO C#: UseOtherDirectory */, "Other folder" /* CreateOcadFiles_otherDirectory_Text */).clicked() { /* TODO C#: UseOtherDirectory = true */ }
                if true /* TODO C#: IsOtherDirectoryVisible */ {
                    { let mut t = (String::new() /* TODO C#: OutputDirectory */).to_string(); if crate::controlos::campo_texto(ui, "otherDirectoryTextBox", &mut t, 200.0, "").changed() { /* TODO C#: OutputDirectory = t */ } }
                }
                if true /* TODO C#: IsOtherDirectoryVisible */ {
                    if crate::controlos::botao(ui, "Select folder..." /* CreateOcadFiles_selectOtherDirectoryButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=SelectOtherDirectoryButton_Click */ }
                }
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_6").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=FileCreateOcadFiles.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Create" /* CreateOcadFiles_createButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CreateOcadFiles_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
