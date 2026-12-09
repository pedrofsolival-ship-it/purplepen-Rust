//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/MessageBoxDialog.axaml
//! ViewModel Rust: MessageBoxDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (4):
//!   - OkButton_Click (L58)
//!   - YesButton_Click (L61)
//!   - NoButton_Click (L64)
//!   - CancelButton_Click (L67)

use pp_app_core::dialogs::MessageBoxDialogViewModel;

/// Chave do titulo no `UIText.resx`: (literal).
pub const TITULO: &str = "Purple Pen";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 400.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut MessageBoxDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // Grid colunas=[Auto,*] linhas=[*,Auto]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        if false {
            // <Viewbox>
            // <Canvas>
            // <Path> grafico/ornamento (ver .axaml L40)
        }
        ui.label((vm.message).to_string());
        ui.end_row();
        // ColumnSpan=2
        // UniformGrid: espacamento 10
        ui.horizontal(|ui| {
            if false {
                if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(true); /* OK */ }
            }
            if false {
                if crate::controlos::botao(ui, "Yes" /* YesButton */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=YesButton_Click */ }
            }
            if false {
                if crate::controlos::botao(ui, "No" /* NoButton */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=NoButton_Click */ }
            }
            if false {
                if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            }
        });
        ui.end_row();
    });
    resultado
}
