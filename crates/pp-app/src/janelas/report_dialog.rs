//! `ReportDialog`: shows a report (course summary, event audit, leg lengths, control cross-reference, control and leg
//! load; the report of the variations is shown by `TeamVariationsDialog`) in native tables, see [`super::relatorio`].
//! The window has the title of the report, the help button and Print on the left and Close on the right (Enter and Esc
//! also close it, as `IsDefault` and `IsCancel` of the C# button). Print writes the report to a temporary HTML file and
//! opens it in the browser. The view only reads the view model: it never calls the controller.

use super::relatorio::{self, Relatorio};
use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, Ui};
use pp_app_core::dialogs::ReportDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda};
use std::sync::Arc;

/// The report read from the body, with the body that it was read from (the body can change while the dialog is open).
#[derive(Default)]
pub struct Cache {
    corpo: String,
    relatorio: Relatorio,
    lido: bool,
}

/// The report of a body, read again only when the body changes.
pub fn relatorio_de<'a>(cache: &'a mut Cache, corpo: &str) -> &'a Relatorio {
    if !cache.lido || cache.corpo != corpo {
        cache.corpo = corpo.to_string();
        cache.relatorio = relatorio::ler(corpo);
        cache.lido = true;
    }
    &cache.relatorio
}

/// The height of the area of the report for a window of this height (800 x 600 in the C# window).
pub fn altura_area(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().height() - 200.0).clamp(240.0, 440.0)
}

/// The view; `Some(ok)` when the dialog closes (the Close button answers OK, as `Close(true)`).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ReportDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    let largura = (ui.ctx().content_rect().width() - 80.0).clamp(500.0, 776.0);
    cabecalho(ui, &vm.report_title, largura);
    let altura = altura_area(ui);
    let relatorio = relatorio_de(est.local::<Cache>(), &vm.report_body);
    egui::Frame::group(ui.style()).fill(ui.visuals().extreme_bg_color).show(ui, |ui| {
        ui.set_min_width(largura - 24.0);
        relatorio::desenhar(ui, "relatorio", relatorio, altura);
    });
    let mut fim = None;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if !vm.help_page.is_empty() && botao_ajuda(ui).clicked() {
            crate::servicos::abrir_url(&format!("http://help.purple-pen.org/{}", vm.help_page));
        }
        if botao(ui, crate::t("ReportForm_printButton_Text", "Print..."), EstiloBotao::Normal).clicked() {
            relatorio::imprimir("PurplePen-Report.html", &vm.report_title, &vm.report_body);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if botao(ui, crate::t("CloseButton", "Close"), EstiloBotao::Primario).clicked() {
                fim = Some(true);
            }
        });
    });
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
        fim = Some(true);
    }
    fim
}
