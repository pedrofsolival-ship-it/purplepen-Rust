//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/DescriptionViewer.axaml
//! ViewModel Rust: DescriptionViewerViewModel
//! Ligacoes sem correspondencia (2):
//!   - L1 UserControl SelectLineCommand=SelectLineCommand -> select_line_command (nao encontrado)
//!   - L1 UserControl DescriptionChangeCommand=DescriptionChangeCommand -> description_change_command (nao encontrado)
//! Handlers de code-behind (0):
//! Elementos sem equivalente automatico: avutil:SkiaScrollableDrawingView

use pp_app_core::description_viewer::DescriptionViewerViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut DescriptionViewerViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        // TODO controlo <avutil:SkiaScrollableDrawingView> (L20): ver esqueleto proprio ou controlo egui equivalente
    });
    resultado
}
