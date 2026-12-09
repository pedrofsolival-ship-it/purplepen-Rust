//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/AllControlsPropertiesDialog.axaml
//! ViewModel Rust: AllControlsPropertiesDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L49)
//!   - CancelButton_Click (L55)

use pp_app_core::dialogs::AllControlsPropertiesDialogViewModel;

/// Chave do titulo no `UIText.resx`: AllControlsProperties_Text.
pub const TITULO: &str = "All Controls Properties";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 380.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut AllControlsPropertiesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("These settings control how the map and descriptions for All Controls are printed." /* AllControlsProperties_allControlsPropertiesLabel_Text */);
        ui.group(|ui| { ui.strong("Appearance" /* AllControlsProperties_appearanceGroupBox_Text */);
            // Grid colunas=[Auto,*] linhas=[Auto,Auto]
            egui::Grid::new("grelha_1").show(ui, |ui| {
                ui.label("Map printing scale:" /* AllControlsProperties_printingScaleLabel_Text */);
                // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
                // Dock=Left
                ui.label("1 : " /* AllControlsProperties_oneToPrefix_Text */);
                egui::ComboBox::from_id_salt("scaleCombo").width(120.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
                    for (k, item) in vm.available_print_scales.iter().enumerate() {
                        if ui.selectable_label(false, format!("{}", item)).clicked() { let _ = k; /* TODO selecao */ }
                    }
                });
                ui.end_row();
                ui.label("Description appearance:" /* AllControlsProperties_descriptionAppearanceLabel_Text */);
                egui::ComboBox::from_id_salt("descKindCombo").width(120.0).selected_text((vm.desc_kind).to_string()).show_ui(ui, |ui| {
                    // 3 ComboBoxItem inline
                    if ui.selectable_label(false, "Symbols" /* AllControlsProperties_descKindCombo_Items */).clicked() { vm.desc_kind = 0; }
                    if ui.selectable_label(false, "Text" /* AllControlsProperties_descKindCombo_Items1 */).clicked() { vm.desc_kind = 1; }
                    if ui.selectable_label(false, "Symbols and text" /* AllControlsProperties_descKindCombo_Items2 */).clicked() { vm.desc_kind = 2; }
                });
                ui.end_row();
            });
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_4").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=AllControlsProperties.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
