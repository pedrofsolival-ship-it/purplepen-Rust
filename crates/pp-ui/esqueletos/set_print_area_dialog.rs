//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/SetPrintAreaDialog.axaml
//! ViewModel Rust: SetPrintAreaDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - CancelButton_Click (L51)
//!   - OkButton_Click (L57)
//! Elementos sem equivalente automatico: views:PaperSizeControl

use pp_app_core::dialogs::SetPrintAreaDialogViewModel;

/// Chave do titulo no `UIText.resx`: SetPrintAreaDialog_Text.
pub const TITULO: &str = "Set Print Area";
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut SetPrintAreaDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 10
    ui.vertical(|ui| {
        ui.group(|ui| { ui.strong("Paper Size" /* SetPrintAreaDialog_groupBoxPaperSize_Text */);
            // TODO controlo <views:PaperSizeControl> (L71): ver esqueleto proprio ou controlo egui equivalente
        });
        { let mut v = vm.automatic(); if crate::controlos::caixa_marcar(ui, &mut v, "Set Print Area Automatically" /* SetPrintAreaDialog_checkBoxAutomatic_Text */).changed() { vm.set_automatic(v); } }
        { let mut v = vm.fix_size_to_paper(); if crate::controlos::caixa_marcar(ui, &mut v, "Fix Print Area Size to Paper Size" /* SetPrintAreaDialog_checkBoxFixSizeToPaper_Text */).changed() { vm.set_fix_size_to_paper(v); } }
        ui.label("Set the desired printing area by dragging with the mouse." /* SetPrintAreaDialog_setPrintAreaLabel_Text */);
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=FileSetPrintArea.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Cancel" /* SetPrintAreaDialog_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            if crate::controlos::botao(ui, "Done" /* SetPrintAreaDialog_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        });
        ui.end_row();
    });
    resultado
}
