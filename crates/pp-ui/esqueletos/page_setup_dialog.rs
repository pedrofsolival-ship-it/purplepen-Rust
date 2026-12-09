//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PageSetupDialog.axaml
//! ViewModel Rust: PageSetupDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L42)
//!   - CancelButton_Click (L48)
//! Elementos sem equivalente automatico: views:PaperSizeControl

use pp_app_core::dialogs::PageSetupDialogViewModel;

/// Chave do titulo no `UIText.resx`: PageSetup_Text.
pub const TITULO: &str = "Page Setup";
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut PageSetupDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // TODO controlo <views:PaperSizeControl> (L56): ver esqueleto proprio ou controlo egui equivalente
    // Dock=Bottom
    // UniformGrid: espacamento 8
    ui.horizontal(|ui| {
        if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
    });
    resultado
}
