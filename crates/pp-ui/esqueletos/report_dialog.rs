//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/ReportDialog.axaml
//! ViewModel Rust: ReportDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - PrintButton_Click (L62)
//!   - CloseButton_Click (L68)
//! Elementos sem equivalente automatico: NativeWebView, html:HtmlPanel

use pp_app_core::dialogs::ReportDialogViewModel;

/// Chave do titulo no `UIText.resx`: (literal).
pub const TITULO: &str = "{Binding ReportTitle}";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 800.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 600.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ReportDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // <Panel>
        // TODO controlo <NativeWebView> (L90): ver esqueleto proprio ou controlo egui equivalente
        // TODO controlo <html:HtmlPanel> (L91): ver esqueleto proprio ou controlo egui equivalente
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        // StackPanel: espacamento 12
        ui.horizontal(|ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic={Binding HelpPage}
            if crate::controlos::botao(ui, "Print..." /* ReportForm_printButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=PrintButton_Click */ }
        });
        ui.label(""); // coluna vazia
        if crate::controlos::botao(ui, "Close" /* ReportForm_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        ui.end_row();
    });
    resultado
}
