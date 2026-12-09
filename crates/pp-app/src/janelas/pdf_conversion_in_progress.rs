//! `PdfConversionInProgressDialog` ("Reading PDF"): the owned dialog shown while the PDF converter reads a PDF map. It shows
//! a marquee bar; when the conversion fails the caller calls `ShowErrorMessage` on the shared view model and the dialog
//! shows the failure label, the error text and a full bar. Cancel is the only way for the user to close it.

use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use egui::{RichText, ScrollArea, Ui};
use pp_app_core::dialogs::PdfConversionInProgressDialogViewModel;
use pp_ui::controlos::EstiloBotao;
use std::sync::Arc;

/// The view; `Some(false)` when the user presses Cancel (the caller closes the dialog for a success).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PdfConversionInProgressDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("PdfConversionInProgress_Text", "Reading PDF"), 330.0);
    ui.add(
        egui::Label::new(crate::t(
            "PdfConversionInProgress_labelReadingPDF_Text",
            "PDFium PDF converter is reading your PDF...",
        ))
        .wrap(),
    );
    ui.add_space(12.0);
    let barra = if vm.is_indeterminate() {
        egui::ProgressBar::new(0.0).animate(true)
    } else {
        egui::ProgressBar::new(vm.progress_value() as f32)
    };
    ui.add(barra);
    if vm.has_error() {
        ui.add_space(12.0);
        ui.add(
            egui::Label::new(
                RichText::new(crate::t(
                    "PdfConversionInProgress_labelFailure_Text",
                    "PDF reading has failed. The errors are shown below.",
                ))
                .color(ui.visuals().error_fg_color),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        ScrollArea::both().id_salt("textBoxErrorMessage").max_height(120.0).show(ui, |ui| {
            let mut texto = vm.error_message().to_string();
            ui.add(egui::TextEdit::multiline(&mut texto).desired_width(f32::INFINITY).interactive(false));
        });
    } else {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    ui.add_space(12.0);
    super::botao_a_direita(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).then_some(false)
}
