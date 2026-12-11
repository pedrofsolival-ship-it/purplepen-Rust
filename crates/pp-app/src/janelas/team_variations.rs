//! `TeamVariationsDialog`: the relay teams (number of teams and legs, fixed legs per branch) and the report of the
//! variations. C# shows the report in a web view; here it is drawn in native tables ([`super::relatorio`]). The methods that
//! lock the controller or open dialogs (`Calculate`, `AssignLegs`, `Export`) run on a helper thread ([`super::lancar`]).

use super::relatorio;
use super::report_dialog::{Cache, altura_area, relatorio_de};
use super::{Estado, cabecalho, lancar, receber};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, Ui};
use pp_app_core::dialogs::TeamVariationsDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda, caixa_marcar};
use std::sync::Arc;

/// The view; `Some(ok)` when the dialog closes (the Close button answers OK, as `Close(true)`).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut TeamVariationsDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if let Some((novo, ())) = receber::<TeamVariationsDialogViewModel, ()>(ui, est) {
        *vm = novo;
    }
    let ocupado = est.ocupado();
    cabecalho(ui, crate::t("CommandNameText_RelayTeamVariations", "Relay Team Variations"), 720.0);
    let mut fim = None;
    ui.add_enabled_ui(!ocupado, |ui| {
        egui::Grid::new("grelhaEquipas").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(crate::t("TeamVariationsForm_label1_Text", "Number of teams:"));
            ui.add(egui::DragValue::new(&mut vm.number_of_teams).range(0..=9999));
            if botao(
                ui,
                crate::t("TeamVariationsForm_buttonCalculate_Text", "Assign Variations"),
                EstiloBotao::Primario,
            )
            .clicked()
            {
                lancar(est, srv, vm, |copia, _| copia.calculate());
            }
            ui.end_row();
            ui.label(crate::t("TeamVariationsForm_label2_Text", "Number of legs:"));
            ui.add(egui::DragValue::new(&mut vm.number_of_legs).range(1..=20));
            ui.label("");
            ui.end_row();
            ui.label(crate::t("TeamVariationsForm_label3_Text", "Team numbers start at: "));
            ui.add(egui::DragValue::new(&mut vm.first_team_number).range(1..=99999));
            ui.label("");
            ui.end_row();
            if botao(
                ui,
                crate::t("TeamVariationsForm_fixedLegsLink_Text", "Assign fixed legs to branches..."),
                EstiloBotao::Normal,
            )
            .clicked()
            {
                lancar(est, srv, vm, |copia, servico| copia.assign_legs(servico));
            }
            ui.end_row();
            caixa_marcar(
                ui,
                &mut vm.hide_variations_on_map,
                crate::t("TeamVariationsForm_checkBoxHideVariationsFromMap_Text", "Hide variation codes on map"),
            );
            ui.end_row();
        });
    });
    ui.add_space(8.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(690.0);
        let rel = relatorio_de(est.local::<Cache>(), &vm.report_body);
        relatorio::desenhar(ui, "relatorioEquipas", rel, 300.0_f32.min(altura_area(ui)));
    });
    ui.add_space(8.0);
    super::rodape_livre(ui, |ui| {
        ui.horizontal(|ui| {
            if botao_ajuda(ui).clicked() {
                crate::servicos::abrir_url("http://help.purple-pen.org/CourseRelayTeamVariations.htm");
            }
            ui.add_enabled_ui(!ocupado, |ui| {
                if botao(ui, crate::t("TeamVariationsForm_buttonExport_Text", "Export..."), EstiloBotao::Normal)
                    .clicked()
                {
                    lancar(est, srv, vm, |copia, servico| copia.export(servico));
                }
                if botao(ui, crate::t("ReportForm_printButton_Text", "Print..."), EstiloBotao::Normal).clicked() {
                    relatorio::imprimir(
                        "PurplePen-RelayTeamVariations.html",
                        crate::t("CommandNameText_RelayTeamVariations", "Relay Team Variations"),
                        &vm.report_body,
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!ocupado, |ui| {
                    if botao(ui, crate::t("TeamVariationsForm_buttonClose_Text", "Close"), EstiloBotao::Primario)
                        .clicked()
                    {
                        fim = Some(true);
                    }
                });
            });
        })
    });
    if fim.is_none() && !ocupado && ui.input(|i| i.key_pressed(Key::Escape)) {
        fim = Some(true);
    }
    fim
}
