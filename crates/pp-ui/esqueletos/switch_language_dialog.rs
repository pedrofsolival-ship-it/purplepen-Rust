//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/SwitchLanguageDialog.axaml
//! ViewModel Rust: SwitchLanguageDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L49)
//!   - CancelButton_Click (L55)

use pp_app_core::dialogs::SwitchLanguageDialogViewModel;

/// Chave do titulo no `UIText.resx`: SwitchLanguageDialog_Title.
pub const TITULO: &str = "Switch Language";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 350.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 450.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut SwitchLanguageDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("Select a language:" /* SwitchLanguageDialog_Prompt */);
    for (k, fila) in vm.available_languages.iter().enumerate() {
        if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(fila.display_name).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
    }
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=FileSetProgramLanguage.htm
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
