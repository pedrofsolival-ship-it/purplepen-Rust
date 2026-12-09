//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventFinalPage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("Click \"Finish\" to create your new event. Your event file will be saved as:" /* NewEventFinal_newEventFinalLabel_Text */);
        crate::controlos::campo_texto(ui, "caixa_1", &mut vm.final_event_path, 200.0, "");
        ui.label("After your event is created, select \"New Course...\" from the Course menu to create one or more courses." /* NewEventFinal_afterEventCreatedLabel_Text */);
        if vm.has_final_error {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label((vm.final_error_message).to_string());
            });
        }
    });
    resultado
}
