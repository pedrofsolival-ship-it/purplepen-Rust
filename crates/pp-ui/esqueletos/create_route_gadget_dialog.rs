//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CreateRouteGadgetDialog.axaml
//! ViewModel Rust: CreateRouteGadgetDialogViewModel
//! Ligacoes sem correspondencia (4):
//!   - L116 RadioButton IsChecked=UseFileDirectory -> use_file_directory (nao encontrado)
//!   - L120 RadioButton IsChecked=UseMapDirectory -> use_map_directory (nao encontrado)
//!   - L124 RadioButton IsChecked=UseOtherDirectory -> use_other_directory (nao encontrado)
//!   - L131 TextBox Text=OutputDirectory -> output_directory (nao encontrado)
//! Handlers de code-behind (4):
//!   - CreateButton_Click (L53)
//!   - CancelButton_Click (L59)
//!   - LearnMoreLink_Click (L76)
//!   - SelectOtherDirectoryButton_Click (L135)

use pp_app_core::dialogs::CreateRouteGadgetDialogViewModel;

/// Chave do titulo no `UIText.resx`: CreateRouteGadget_Text.
pub const TITULO: &str = "Create RouteGadget Files";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 540.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CreateRouteGadgetDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 8
    ui.vertical(|ui| {
        ui.label("RouteGadget requires both an image file (.gif) and IOF XML file (.xml). Choose the name and folder for both of these files." /* CreateRouteGadget_label2_Text */);
        if crate::controlos::botao(ui, "Learn more about RouteGadget" /* CreateRouteGadget_learnMoreLink_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=LearnMoreLink_Click */ }
        // Grid colunas=[*,12,*] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            // StackPanel: espacamento 8
            ui.vertical(|ui| {
                ui.group(|ui| { ui.strong("File Name" /* CreateRouteGadget_nameGroupBox_Text */);
                    // StackPanel: espacamento 4
                    ui.vertical(|ui| {
                        ui.label("Enter the name (without .xml or .gif) for both of the RouteGadget files:" /* CreateRouteGadget_label1_Text */);
                        crate::controlos::campo_texto(ui, "fileNameTextBox", &mut vm.file_base_name, 200.0, "");
                    });
                });
                ui.group(|ui| { ui.strong("IOF XML" /* CreateRouteGadget_groupBox1_Text */);
                    // StackPanel: espacamento 8
                    ui.horizontal(|ui| {
                        ui.label("IOF XML Version:" /* CreateRouteGadget_labelIofXml_Text */);
                        egui::ComboBox::from_id_salt("comboBoxIofXml").width(120.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
                            // 0 ComboBoxItem inline
                        });
                    });
                });
            });
            ui.label(""); // coluna vazia
            ui.group(|ui| { ui.strong("Folder" /* CreateRouteGadget_folderGroupBox_Text */);
                // StackPanel: espacamento 4
                ui.vertical(|ui| {
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: UseFileDirectory */, "Same folder as Purple Pen file" /* CreateRouteGadget_coursesDirectory_Text */).clicked() { /* TODO C#: UseFileDirectory = true */ }
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: UseMapDirectory */, "Same folder as map file" /* CreateRouteGadget_mapDirectory_Text */).clicked() { /* TODO C#: UseMapDirectory = true */ }
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: UseOtherDirectory */, "Other folder" /* CreateRouteGadget_otherDirectory_Text */).clicked() { /* TODO C#: UseOtherDirectory = true */ }
                    if vm.is_other_directory_visible() {
                        { let mut t = (String::new() /* TODO C#: OutputDirectory */).to_string(); if crate::controlos::campo_texto(ui, "otherDirectoryTextBox", &mut t, 200.0, "").changed() { /* TODO C#: OutputDirectory = t */ } }
                    }
                    if vm.is_other_directory_visible() {
                        if crate::controlos::botao(ui, "Select folder..." /* CreateRouteGadget_selectOtherDirectoryButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=SelectOtherDirectoryButton_Click */ }
                    }
                });
            });
            ui.end_row();
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_5").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=FileCreateRouteGadget.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Create" /* CreateRouteGadget_createButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CreateRouteGadget_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
