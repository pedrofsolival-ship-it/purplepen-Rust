//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventNumberingPage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("Newly created controls are automatically numbered. Please choose the starting control number to use." /* NewEventNumbering_newEventNumberingLabel_Text */);
        // StackPanel: espacamento 8
        ui.horizontal(|ui| {
            ui.label("Starting code:" /* NewEventNumbering_startingCodeLabel_Text */);
            ui.add(egui::DragValue::new(&mut vm.first_code).range(31..=999));
        });
        crate::controlos::caixa_marcar(ui, &mut vm.disallow_invertible_codes, "Disallow codes that could be read upside-down (e.g., \"68\"/\"89\")" /* NewEventNumbering_disallowInvertibleCheckBox_Text */);
        ui.label("(This setting can be changed later using Event/Automatic Numbering)" /* NewEventNumbering_changeLaterLabel_Text */);
    });
    resultado
}
