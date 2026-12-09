//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/OperationInProgressDialog.axaml
//! ViewModel Rust: OperationInProgressDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L61 ProgressBar Value=ProgressValue -> progress_value (nao encontrado)
//! Handlers de code-behind (1):
//!   - CancelButton_Click (L41)

use pp_app_core::dialogs::OperationInProgressDialogViewModel;

/// Chave do titulo no `UIText.resx`: OperationInProgress_Text.
pub const TITULO: &str = "Operation In Progress";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 400.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut OperationInProgressDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label((vm.information_label).to_string());
    ui.add(egui::ProgressBar::new(0.0)); // TODO Value={Binding ProgressValue}
    // Dock=Bottom
    if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
    resultado
}
