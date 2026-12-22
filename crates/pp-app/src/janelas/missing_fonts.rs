//! `MissingFontsDialog`: the warning of the fonts of the map that are not installed.

use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, ScrollArea, Ui};
use pp_app_core::dialogs::MissingFontsDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda, caixa_marcar, item_lista};
use std::sync::Arc;

/// `MissingFonts_labelWarning_Text`.
#[allow(non_snake_case)]
fn AVISO() -> &'static str {
    crate::t(
        "MissingFonts_labelWarning_Text",
        "Map file \"{0}\" uses fonts that are not installed on your computer. Text using these fonts will be drawn and printed with a default font, which may cause text to appear differently than the map designer intended. \r\n\r\nTo fix this problem, find and install the fonts listed below with the Windows control panel, then start Purple Pen again.\r\n",
    )
}

/// The view; the only button is OK.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut MissingFontsDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("MissingFonts_Text", "Missing Fonts"), 480.0);
    ui.horizontal_top(|ui| {
        pp_ui::icones::mostrar(ui, pp_ui::icones::Icone::Aviso, 32.0, true);
        ui.vertical(|ui| {
            ui.set_width(420.0);
            ui.add(egui::Label::new(AVISO().replace("{0}", &vm.map_name).replace("\r\n", "\n")).wrap());
        });
    });
    ui.add_space(6.0);
    ScrollArea::vertical().id_salt("listaTipos").max_width(460.0).max_height(160.0).min_scrolled_height(100.0).show(
        ui,
        |ui| {
            ui.set_width(460.0);
            for (k, tipo) in vm.missing_font_list.iter().enumerate() {
                if item_lista(ui, est.selecao == Some(k), tipo, 0.0).clicked() {
                    est.selecao = Some(k);
                }
            }
        },
    );
    ui.add_space(12.0);
    let mut fim = None;
    ui.horizontal(|ui| {
        if botao_ajuda(ui).clicked() {
            crate::servicos::abrir_url("http://help.purple-pen.org/MissingFontsDialog.htm");
        }
        caixa_marcar(
            ui,
            &mut vm.ignore_missing_fonts,
            crate::t("MissingFonts_checkBoxDontWarnAgain_Text", "Don't warn about missing fonts for this event again"),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if botao(ui, crate::t("AboutForm_okButton_Text", "OK"), EstiloBotao::Primario).clicked() {
                fim = Some(true);
            }
        });
    });
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) {
        fim = Some(true);
    }
    fim
}
