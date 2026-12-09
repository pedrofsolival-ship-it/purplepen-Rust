//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventBitmapScalePage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        if vm.show_dpi_row() {
            ui.label("When using an image file as a map, you must specify the resolution of the image and the map scale. \r\n\r\nThe resolution of the image indicates how may pixels or dots are in the image for each inch on the paper map; usually termed dots per inch or \"dpi\".\r\n\r\nThe scale of the map indicates the relationship between the paper map and the real world.\r\n" /* NewEventBitmapScale_bitmapScaleLabel_Text */);
        }
        if !vm.show_dpi_row() {
            ui.label("When using an PDF file as a map, you must specify the map scale. \r\n\r\nThe scale of the map indicates the relationship between the paper map and the real world.\r\n" /* NewEventBitmapScale_pdfScaleLabel_Text */);
        }
        if vm.show_dpi_row() {
            // StackPanel: espacamento 6
            ui.horizontal(|ui| {
                ui.label("Image resolution:" /* NewEventBitmapScale_resolutionLabel_Text */);
                crate::controlos::campo_texto(ui, "caixa_1", &mut vm.dpi_text, 80.0, "");
                ui.label("dots per inch" /* NewEventBitmapScale_dpiLabel_Text */);
            });
        }
        // StackPanel: espacamento 6
        ui.horizontal(|ui| {
            ui.label("Map scale:" /* NewEventBitmapScale_mapScaleLabel_Text */);
            ui.label("1:" /* NewEventBitmapScale_oneToPrefixLabel_Text */);
            crate::controlos::campo_texto(ui, "caixa_2", &mut vm.scale_text, 100.0, "");
        });
    });
    resultado
}
