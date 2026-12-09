//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventTitlePage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("The event title will be displayed on the first line of every control description sheet. It is also used as the file name for storing your event on disk.\r\n\r\nTo fit on the description sheet, it should be less than 25 characters in length. Examples of good event titles are \"US Champs Day 1\" or \"Riverview Park, 4/12/06\"." /* NewEventTitle_newEventTitleLabel_Text */);
        // StackPanel: espacamento 8
        ui.horizontal(|ui| {
            ui.label("Event Title:" /* NewEventTitle_eventTitleLabel_Text */);
            crate::controlos::campo_texto(ui, "titleText", &mut vm.title_text, 320.0, "");
        });
    });
    resultado
}
