//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventPrintScalePage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("What scale will you be using to print your courses? In most cases, you will want to use the existing scale of the map.\r\n\r\n" /* NewEventPrintScale_newEventPrintScaleLabel_Text */);
        // Grid colunas=[Auto,80,Auto] linhas=[Auto,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("Map scale:" /* NewEventPrintScale_mapScaleLabel_Text */);
            ui.label("1:" /* NewEventPrintScale_oneToPrefixLabel1_Text */);
            ui.label((vm.map_scale_display()).to_string());
            ui.end_row();
            ui.label("Default _printing scale:" /* NewEventPrintScale_defaultPrintScaleLabel_Text */);
            ui.label("1:" /* NewEventPrintScale_oneToPrefixLabel2_Text */);
            egui::ComboBox::from_id_salt("printScaleCombo").width(100.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
                for (k, item) in vm.print_scales.iter().enumerate() {
                    if ui.selectable_label(false, format!("{}", item)).clicked() { let _ = k; /* TODO selecao */ }
                }
            });
            ui.end_row();
        });
        ui.label("(You can change the printing scale later for any course by choosing Course/Properties.)" /* NewEventPrintScale_changeLaterLabel_Text */);
    });
    resultado
}
