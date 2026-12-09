//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/MoveControlChoiceDialog.axaml
//! ViewModel Rust: MoveControlChoiceDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (3):
//!   - MoveButton_Click (L85)
//!   - DuplicateButton_Click (L106)
//!   - CancelButton_Click (L132)

use pp_app_core::dialogs::MoveControlChoiceDialogViewModel;

/// Chave do titulo no `UIText.resx`: MoveControlChoiceDialog_Text.
pub const TITULO: &str = "Moving Shared Control";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 440.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut MoveControlChoiceDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 10
    ui.vertical(|ui| {
        ui.label((vm.code).to_string() /* StringFormat MoveControlChoiceDialog_labelExplanation_Text: "Control \"{0}\" is present in the following other courses. If you move it, those courses will be changed also." */);
        ui.label((vm.course_list).to_string());
        if crate::controlos::botao(ui, "Move Control In All Courses" /* MoveControlChoiceDialog_moveButton_TitleText */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=MoveButton_Click */ }
        if crate::controlos::botao(ui, "Create New Control In This Course" /* MoveControlChoiceDialog_duplicateButton_TitleText */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=DuplicateButton_Click */ }
        if crate::controlos::botao(ui, "Do Nothing" /* MoveControlChoiceDialog_cancelButton_TitleText */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        crate::controlos::botao_ajuda(ui); // HelpTopic=MovingSharedControl.htm
    });
    resultado
}
