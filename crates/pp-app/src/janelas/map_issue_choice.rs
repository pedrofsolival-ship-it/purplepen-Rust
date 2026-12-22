//! `MapIssueChoiceDialog`: where the map is issued to the competitors.

use super::{Estado, cabecalho, explicacao};
use crate::dialogos::ServicoDialogos;
use egui::{Key, Ui};
use pp_app_core::dialogs::MapIssueChoiceDialogViewModel;
use pp_core::event_db::MapIssueKind;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut MapIssueChoiceDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("MapIssueChoiceDialog_Text", "Select Map Issue Point"), 440.0);
    ui.label(crate::t(
        "MapIssueChoiceDialog_labelExplanation_Text",
        "The point at which is the map is issued should be marked on the map. Where is the map given to competitors?",
    ));
    ui.add_space(10.0);
    let mut fim = None;
    for (tipo, texto, detalhe) in [
        (
            MapIssueKind::Beginning,
            crate::t("MapIssueChoiceDialog_startButton_TitleText", "Map Issue at Beginning"),
            crate::t(
                "MapIssueChoiceDialog_startButton_DetailText",
                "The map is given out at the beginning of the marked route to the start. Navigation begins at the start triangle.",
            ),
        ),
        (
            MapIssueKind::Middle,
            crate::t("MapIssueChoiceDialog_middleButton_TitleText", "Map Issue along Marked Route"),
            crate::t(
                "MapIssueChoiceDialog_middleButton_DetailText",
                "The map is given out partially along the marked route to the start. Navigation begins at the start triangle.",
            ),
        ),
        (
            MapIssueKind::End,
            crate::t("MapIssueChoiceDialog_startTriangleButton_TitleText", "Map Issue at the Start Triangle"),
            crate::t(
                "MapIssueChoiceDialog_startTriangleButton_DetailText",
                "The map is issued at the start triangle (where navigation begins).",
            ),
        ),
    ] {
        if botao(ui, texto, EstiloBotao::Normal).clicked() {
            vm.map_issue_kind = tipo;
            fim = Some(true);
        }
        explicacao(ui, detalhe);
        ui.add_space(8.0);
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if botao_ajuda(ui).clicked() {
            crate::servicos::abrir_url("http://help.purple-pen.org/EditAddTimedStart.htm");
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                fim = Some(false);
            }
        });
    });
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Escape)) {
        fim = Some(false);
    }
    fim
}
