//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/AutoNumberingDialog.axaml
//! ViewModel Rust: AutoNumberingDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L49)
//!   - CancelButton_Click (L55)

use pp_app_core::dialogs::AutoNumberingDialogViewModel;

/// Chave do titulo no `UIText.resx`: AutoNumbering_Text.
pub const TITULO: &str = "Automatic Numbering";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 440.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut AutoNumberingDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("Newly created controls are automatically numbered according to the following settings." /* AutoNumbering_automaticNumberingLabel_Text */);
        // StackPanel: espacamento 8
        ui.horizontal(|ui| {
            ui.label("Starting code:" /* AutoNumbering_startingCodeLabel_Text */);
            ui.add(egui::DragValue::new(&mut vm.first_code).range(31..=999));
        });
        crate::controlos::caixa_marcar(ui, &mut vm.disallow_invertible_codes, "Disallow codes that could be read upside-down (e.g., \"68\"/\"89\")" /* AutoNumbering_disallowInvertibleCheckBox_Text */);
        ui.group(|ui| { ui.strong("Existing Controls" /* AutoNumbering_existingControlsGroupBox_Text */);
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                if crate::controlos::botao_opcao(ui, !vm.renumber_existing, "Apply these settings to newly created controls only" /* AutoNumbering_newControlsOnlyRadioButton_Text */).clicked() { vm.renumber_existing = false; }
                if crate::controlos::botao_opcao(ui, vm.renumber_existing, "Renumber existing controls also" /* AutoNumbering_renumberExistingRadioButton_Text */).clicked() { vm.renumber_existing = true; }
            });
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=ControlsAutomaticNumbering.htm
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
