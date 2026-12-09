//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/NonPrintableObjectsDialog.axaml
//! ViewModel Rust: NonPrintableObjectsDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L50)
//!   - CancelButton_Click (L56)

use pp_app_core::dialogs::NonPrintableObjectsDialogViewModel;

/// Chave do titulo no `UIText.resx`: NonPrintableObjects_Text.
pub const TITULO: &str = "Map File Cannot Be Printed Accurately";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 500.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 380.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NonPrintableObjectsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // Grid colunas=[Auto,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        // <Path> grafico/ornamento (ver .axaml L71)
        ui.label(""); // coluna vazia
        ui.label((vm.map_name).to_string() /* StringFormat NonPrintableObjects_labelWarning_Text: "Map file \"{0}\" contains objects or symbols that are not fully supported by Purple Pen, and may not print correctly. The objects that may not print correctly are listed below.\r\n\r\nFor printing competition maps, it is suggested that courses be exported to OCAD files (use File/Create OCAD Files...) and to print the maps from OCAD.\r\n" */);
        ui.end_row();
    });
    for (k, fila) in vm.bad_objects.iter().enumerate() {
        if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &format!("{:?}", fila) /* TODO sem ItemTemplate */, 0.0).clicked() { /* TODO SelectedIndex */ }
    }
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=NonPrintableObjectsDialog.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Continue" /* NonPrintableObjects_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if vm.show_cancel_button {
                if crate::controlos::botao(ui, "Cancel" /* NonPrintableObjects_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            }
        });
        ui.end_row();
    });
    resultado
}
