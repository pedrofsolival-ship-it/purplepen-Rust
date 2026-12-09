//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/MoveAllControlsDialog.axaml
//! ViewModel Rust: MoveAllControlsDialogViewModel
//! Ligacoes sem correspondencia (4):
//!   - L72 RadioButton IsChecked=IsMove -> is_move (nao encontrado)
//!   - L77 RadioButton IsChecked=IsMoveScale -> is_move_scale (nao encontrado)
//!   - L81 RadioButton IsChecked=IsMoveRotate -> is_move_rotate (nao encontrado)
//!   - L85 RadioButton IsChecked=IsMoveRotateScale -> is_move_rotate_scale (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L50)
//!   - CancelButton_Click (L56)

use pp_app_core::dialogs::MoveAllControlsDialogViewModel;

/// Chave do titulo no `UIText.resx`: MoveAllControls_Text.
pub const TITULO: &str = "Move All Controls";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 420.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut MoveAllControlsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("Which way would you like to move all controls on the map?" /* MoveAllControls_labelDescription_Text */);
        // StackPanel: espacamento 6
        ui.vertical(|ui| {
            if crate::controlos::botao_opcao(ui, true /* TODO C#: IsMove */, "Move Only" /* MoveAllControls_radioButtonMove_Text */).clicked() { /* TODO C#: IsMove = true */ }
            if crate::controlos::botao_opcao(ui, true /* TODO C#: IsMoveScale */, "Move and Scale" /* MoveAllControls_radioButtonMoveAndScale_Text */).clicked() { /* TODO C#: IsMoveScale = true */ }
            if crate::controlos::botao_opcao(ui, true /* TODO C#: IsMoveRotate */, "Move and Rotate" /* MoveAllControls_radioButtonMoveAndRotate_Text */).clicked() { /* TODO C#: IsMoveRotate = true */ }
            if crate::controlos::botao_opcao(ui, true /* TODO C#: IsMoveRotateScale */, "Move, Scale, and Rotate" /* MoveAllControls_radioButtonMoveRotateScale_Text */).clicked() { /* TODO C#: IsMoveRotateScale = true */ }
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=EventMoveAllControls.htm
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
