//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventPaperSizePage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):
//! Elementos sem equivalente automatico: views:PaperSizeControl

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("Enter the size and orientation of the paper that you will use to print your map." /* NewEventPaperSize_newEventPaperSizeLabel_Text */);
        // TODO controlo <views:PaperSizeControl> (L26): ver esqueleto proprio ou controlo egui equivalente
        ui.label("You can change this later with File/Set Print Area." /* NewEventPaperSize_changeLaterLabel_Text */);
    });
    resultado
}
