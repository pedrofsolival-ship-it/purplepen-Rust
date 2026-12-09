//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/UnusedControlsDialog.axaml
//! ViewModel Rust: UnusedControlsDialogViewModel
//! Ligacoes sem correspondencia (3):
//!   - L68 ListBox ItemsSource=ControlItems -> control_items (nao encontrado)
//!   - L76 CheckBox Content=Name -> name (nao encontrado)
//!   - L76 CheckBox IsChecked=IsChecked -> is_checked (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L45)
//!   - CancelButton_Click (L51)

use pp_app_core::dialogs::UnusedControlsDialogViewModel;

/// Chave do titulo no `UIText.resx`: UnusedControls_Text.
pub const TITULO: &str = "Unused Controls";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 270.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 370.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut UnusedControlsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("The following controls are in the All Controls collection, but not used in any course. Click Delete to remove all checked controls." /* UnusedControls_unusedControlsLabel_Text */);
    for (k, fila) in [] /* TODO ItemsSource ControlItems */.iter().enumerate() {
        if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(String::new() /* TODO C#: Name */).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
    }
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=EventRemoveUnusedControls.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Delete" /* UnusedControls_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
