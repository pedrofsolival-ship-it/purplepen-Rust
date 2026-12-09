//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CustomSymbolTextDialog.axaml
//! ViewModel Rust: CustomSymbolTextDialogViewModel
//! Ligacoes sem correspondencia (2):
//!   - L86 GraphicsBitmapControl Source=SymbolImage -> symbol_image (nao encontrado)
//!   - L154 Button Command=ChangeTextCommand -> change_text (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L110)
//!   - CancelButton_Click (L116)
//! Elementos sem equivalente automatico: controls:GraphicsBitmapControl

use pp_app_core::dialogs::CustomSymbolTextDialogViewModel;

/// Chave do titulo no `UIText.resx`: CustomSymbolText_Text.
pub const TITULO: &str = "Customize Description Text";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 620.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 456.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CustomSymbolTextDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // StackPanel: espacamento 6
    ui.vertical(|ui| {
        ui.label("Choose the language used for textual control descriptions:" /* CustomSymbolText_labelChooseLanguage_Text */);
        egui::ComboBox::from_id_salt("comboBoxLanguage").width(222.0).selected_text((vm.selected_language()).to_string()).show_ui(ui, |ui| {
            for (k, item) in vm.languages().iter().enumerate() {
                if ui.selectable_label(false, format!("{}", item)).clicked() { let _ = k; vm.set_selected_language(item.clone()); }
            }
        });
        if vm.show_customize_controls() {
            crate::controlos::caixa_marcar(ui, &mut vm.use_as_default_language, "Make this the default language for new events" /* CustomSymbolText_checkBoxDefaultLanguage_Text */);
        }
        ui.label("Click on a description symbol to customize the text that is used in textual control descriptions." /* CustomSymbolText_labelCustomizeText_Text */);
    });
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        for (k, fila) in vm.symbols().iter().enumerate() {
            if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(fila.name).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
        }
        ui.label(""); // coluna vazia
        // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
        // Dock=Top
        // StackPanel: espacamento 6
        ui.vertical(|ui| {
            // Grid colunas=[] linhas=[]
            egui::Grid::new("grelha_3").show(ui, |ui| {
                if !vm.is_text_customized_for_selected {
                    ui.label("Standard text:" /* CustomSymbolText_labelStandardText_Text */);
                }
                if vm.is_text_customized_for_selected {
                    ui.label("Customized text:" /* CustomSymbolText_labelCustomizedText_Text */);
                }
                ui.end_row();
            });
            crate::controlos::campo_texto(ui, "textBoxCurrent", &mut vm.current_text, 200.0, "");
            // Grid colunas=[*,8,*] linhas=[]
            egui::Grid::new("grelha_5").show(ui, |ui| {
                if vm.show_customize_controls() {
                    ui.add_enabled_ui(vm.reset_enabled, |ui| {
                        if crate::controlos::botao(ui, "Reset to standard" /* CustomSymbolText_buttonDefault_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.reset_to_standard(); }
                    });
                }
                ui.label(""); // coluna vazia
                ui.add_enabled_ui(vm.can_change_text(), |ui| {
                    if crate::controlos::botao(ui, "Change text..." /* CustomSymbolText_buttonChangeText_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO C#: Command=ChangeTextCommand (sem metodo change_text no ViewModel Rust) */ }
                });
                ui.end_row();
            });
            if vm.show_customize_controls() {
                ui.add_enabled_ui(vm.show_key_enabled, |ui| {
                    crate::controlos::caixa_marcar(ui, &mut vm.show_key_checked, "Show meaning below symbolic descriptions" /* CustomSymbolText_checkBoxShowKey_Text */);
                });
            }
            if vm.show_symbol_name_editor() {
                // StackPanel: espacamento 4
                ui.vertical(|ui| {
                    ui.label("Symbol name:" /* CustomSymbolText_labelSymbolName_Text */);
                    crate::controlos::campo_texto(ui, "textBoxSymbolName", &mut vm.symbol_name_text, 200.0, "");
                });
            }
        });
        // Dock=Bottom
        // Grid colunas=[Auto,*,Auto] linhas=[]
        egui::Grid::new("grelha_7").show(ui, |ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic=ControlsCustomizeDescriptionText.htm
            ui.label(""); // coluna vazia
            // UniformGrid: espacamento 8
            ui.horizontal(|ui| {
                if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
                if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            });
            ui.end_row();
        });
        ui.end_row();
    });
    resultado
}
