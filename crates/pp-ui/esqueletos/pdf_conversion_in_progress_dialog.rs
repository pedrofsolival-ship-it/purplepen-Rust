//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PdfConversionInProgressDialog.axaml
//! ViewModel PdfConversionInProgressDialogViewModel sem correspondente Rust (ligacoes nao resolvidas)
//! Ligacoes sem correspondencia (5):
//!   - L64 ProgressBar Value=ProgressValue -> progress_value (nao encontrado)
//!   - L64 ProgressBar IsIndeterminate=IsIndeterminate -> is_indeterminate (nao encontrado)
//!   - L73 TextBlock IsVisible=HasError -> has_error (nao encontrado)
//!   - L82 TextBox Text=ErrorMessage -> error_message (nao encontrado)
//!   - L82 TextBox IsVisible=HasError -> has_error (nao encontrado)
//! Handlers de code-behind (1):
//!   - CancelButton_Click (L41)

/// Chave do titulo no `UIText.resx`: PdfConversionInProgress_Text.
pub const TITULO: &str = "Reading PDF";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 353.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 286.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Grid colunas=[] linhas=[Auto,Auto,Auto,*]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.label("PDFium PDF converter is reading your PDF..." /* PdfConversionInProgress_labelReadingPDF_Text */);
        ui.end_row();
        ui.add(egui::ProgressBar::new(0.0)); // TODO Value={Binding ProgressValue}
        ui.end_row();
        if true /* TODO C#: HasError */ {
            ui.label("PDF reading has failed. The errors are shown below." /* PdfConversionInProgress_labelFailure_Text */);
        }
        ui.end_row();
        if true /* TODO C#: HasError */ {
            // AcceptsReturn: caixa de varias linhas
            { let mut t = (String::new() /* TODO C#: ErrorMessage */).to_string(); if crate::controlos::campo_texto(ui, "textBoxErrorMessage", &mut t, 200.0, "").changed() { /* TODO C#: ErrorMessage = t */ } }
        }
        ui.end_row();
    });
    // Dock=Bottom
    if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
    resultado
}
