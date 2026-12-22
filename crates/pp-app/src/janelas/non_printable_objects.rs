//! `NonPrintableObjectsDialog`: the warning of the map objects that Purple Pen cannot print accurately.

use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, ScrollArea, Ui};
use pp_app_core::dialogs::NonPrintableObjectsDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda, item_lista};
use std::sync::Arc;

/// `NonPrintableObjects_labelWarning_Text`.
#[allow(non_snake_case)]
fn AVISO() -> &'static str {
    crate::t(
        "NonPrintableObjects_labelWarning_Text",
        "Map file \"{0}\" contains objects or symbols that are not fully supported by Purple Pen, and may not print correctly. The objects that may not print correctly are listed below.\r\n\r\nFor printing competition maps, it is suggested that courses be exported to OCAD files (use File/Create OCAD Files...) and to print the maps from OCAD.\r\n",
    )
}

/// The view; `Some(true)` for Continue, `Some(false)` for Cancel (only when the cancel button is shown).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut NonPrintableObjectsDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("NonPrintableObjects_Text", "Map File Cannot Be Printed Accurately"), 500.0);
    ui.horizontal_top(|ui| {
        pp_ui::icones::mostrar(ui, pp_ui::icones::Icone::Aviso, 32.0, true);
        ui.vertical(|ui| {
            ui.set_width(440.0);
            ui.add(egui::Label::new(AVISO().replace("{0}", &vm.map_name).replace("\r\n", "\n")).wrap());
        });
    });
    ui.add_space(6.0);
    ScrollArea::vertical().id_salt("listaObjetos").max_width(480.0).max_height(180.0).min_scrolled_height(120.0).show(
        ui,
        |ui| {
            ui.set_width(480.0);
            for (k, objeto) in vm.bad_objects.iter().enumerate() {
                if item_lista(ui, est.selecao == Some(k), objeto, 0.0).clicked() {
                    est.selecao = Some(k);
                }
            }
        },
    );
    ui.add_space(12.0);
    let mut fim = None;
    ui.horizontal(|ui| {
        if botao_ajuda(ui).clicked() {
            crate::servicos::abrir_url("http://help.purple-pen.org/NonPrintableObjectsDialog.htm");
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if vm.show_cancel_button && botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                fim = Some(false);
            }
            if botao(ui, crate::t("NonPrintableObjects_okButton_Text", "Continue"), EstiloBotao::Primario).clicked() {
                fim = Some(true);
            }
        });
    });
    if fim.is_none() {
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            fim = Some(true);
        } else if vm.show_cancel_button && ui.input(|i| i.key_pressed(Key::Escape)) {
            fim = Some(false);
        }
    }
    fim
}
