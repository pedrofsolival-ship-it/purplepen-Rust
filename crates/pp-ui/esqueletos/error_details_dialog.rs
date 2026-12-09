//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/ErrorDetailsDialog.axaml
//! ViewModel ErrorDetailsDialogViewModel sem correspondente Rust (ligacoes nao resolvidas)
//! Ligacoes sem correspondencia (1):
//!   - L63 TextBox Text=ExceptionText -> exception_text (nao encontrado)
//! Handlers de code-behind (2):
//!   - CopyButton_Click (L46)
//!   - CloseButton_Click (L52)

/// Chave do titulo no `UIText.resx`: ErrorDetailsDialog_Text.
pub const TITULO: &str = "Error Details";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 700.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 500.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // AcceptsReturn: caixa de varias linhas
    { let mut t = (String::new() /* TODO C#: ExceptionText */).to_string(); if crate::controlos::campo_texto(ui, "exceptionTextBox", &mut t, 200.0, "").changed() { /* TODO C#: ExceptionText = t */ } }
    // Dock=Bottom
    // StackPanel: espacamento 8
    ui.horizontal(|ui| {
        if crate::controlos::botao(ui, "Copy to Clipboard" /* ErrorDetailsDialog_copyButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=CopyButton_Click */ }
        if crate::controlos::botao(ui, "Close" /* ErrorDetailsDialog_closeButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
    });
    resultado
}
