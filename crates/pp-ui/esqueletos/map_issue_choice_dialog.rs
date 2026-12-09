//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/MapIssueChoiceDialog.axaml
//! ViewModel Rust: MapIssueChoiceDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (4):
//!   - StartButton_Click (L71)
//!   - MiddleButton_Click (L91)
//!   - StartTriangleButton_Click (L111)
//!   - CancelButton_Click (L137)

use pp_app_core::dialogs::MapIssueChoiceDialogViewModel;

/// Chave do titulo no `UIText.resx`: MapIssueChoiceDialog_Text.
pub const TITULO: &str = "Select Map Issue Point";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 440.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut MapIssueChoiceDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 10
    ui.vertical(|ui| {
        ui.label("The point at which is the map is issued should be marked on the map. Where is the map given to competitors?" /* MapIssueChoiceDialog_labelExplanation_Text */);
        if crate::controlos::botao(ui, "Map Issue at Beginning" /* MapIssueChoiceDialog_startButton_TitleText */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=StartButton_Click */ }
        if crate::controlos::botao(ui, "Map Issue along Marked Route" /* MapIssueChoiceDialog_middleButton_TitleText */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=MiddleButton_Click */ }
        if crate::controlos::botao(ui, "Map Issue at the Start Triangle" /* MapIssueChoiceDialog_startTriangleButton_TitleText */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=StartTriangleButton_Click */ }
        // Grid colunas=[Auto,*,Auto] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic=EditAddTimedStart.htm
            ui.label(""); // coluna vazia
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            ui.end_row();
        });
    });
    resultado
}
