//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PunchPatternDialog.axaml
//! ViewModel Rust: PunchPatternDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L56 Button Command=ShowFormatCommand -> show_format (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L63)
//!   - CancelButton_Click (L69)
//! Elementos sem equivalente automatico: views:DotGrid

use pp_app_core::dialogs::PunchPatternDialogViewModel;

/// Chave do titulo no `UIText.resx`: PunchPatternDialog_Text.
pub const TITULO: &str = "Punch Patterns";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 468.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 430.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut PunchPatternDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("Click on a control code in the left-side list, and design the punch pattern in the right side. Red codes indicate controls that have no punch pattern defined." /* PunchPatternDialog_punchPatternsLabel_Text */);
    // Grid colunas=[140,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        for (k, fila) in vm.code_items().iter().enumerate() {
            if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(fila.code).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
        }
        ui.label(""); // coluna vazia
        // TODO controlo <views:DotGrid> (L103): ver esqueleto proprio ou controlo egui equivalente
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        // StackPanel: espacamento 12
        ui.horizontal(|ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic=ControlsPunchPatterns.htm
            if crate::controlos::botao(ui, "Punch Card Layout..." /* PunchPatternDialog_formatButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO C#: Command=ShowFormatCommand (sem metodo show_format no ViewModel Rust) */ }
        });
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
