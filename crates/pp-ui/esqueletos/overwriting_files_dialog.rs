//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/OverwritingFilesDialog.axaml
//! ViewModel Rust: OverwritingFilesDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L44)
//!   - CancelButton_Click (L50)

use pp_app_core::dialogs::OverwritingFilesDialogViewModel;

/// Chave do titulo no `UIText.resx`: OverwritingOcadFilesDialog_Text.
pub const TITULO: &str = "Confirm Replace Files";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 460.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 320.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut OverwritingFilesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("The following files already exist. If you continue, they will be replaced." /* OverwritingOcadFilesDialog_confirmReplaceLabel_Text */);
    for (k, fila) in vm.filenames.iter().enumerate() {
        if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &format!("{:?}", fila) /* TODO sem ItemTemplate */, 0.0).clicked() { /* TODO SelectedIndex */ }
    }
    // Dock=Bottom
    // UniformGrid: espacamento 8
    ui.horizontal(|ui| {
        if crate::controlos::botao(ui, "Replace" /* OverwritingOcadFilesDialog_buttonOK_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        if crate::controlos::botao(ui, "Cancel" /* OverwritingOcadFilesDialog_buttonCancel_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
    });
    resultado
}
