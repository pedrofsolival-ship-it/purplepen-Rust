//! `TerrainSettingsDialog` ("Terrain Model"): the contour interval, the index contours, the role of each symbol of the
//! map in the terrain model and the analysis of the model. The analysis builds the model of the map on another thread
//! (`AnalyzeTerrainAsync`), so "Analyze" runs on a helper thread ([`super::lancar`]) that asks the controller for it.

use super::{Estado, cabecalho, combo, lancar, receber, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{DragValue, RichText, ScrollArea, Ui};
use pp_app_core::dialogs::{
    MessageBoxButton, MessageBoxButtons, MessageBoxDialogViewModel, MessageBoxIcon, TerrainSettingsDialogViewModel,
    TerrainViewDialogViewModel,
};
use pp_app_core::lock_controller;
use pp_core::services::DialogService;
use pp_ui::controlos::{EstiloBotao, anotar, botao};
use std::sync::Arc;

/// The names of the roles, in the order of `TerrainSymbolRow.RoleOrder`.
#[allow(non_snake_case)]
fn PAPEIS() -> [&'static str; 8] {
    [
        crate::t("TerrainSettings_RoleNone", "Not used"),
        crate::t("TerrainSettings_RoleContour", "Contour"),
        crate::t("TerrainSettings_RoleIndexContour", "Index contour"),
        crate::t("TerrainSettings_RoleFormLine", "Form line (half interval)"),
        crate::t("TerrainSettings_RoleSlopeTick", "Slope tick"),
        crate::t("TerrainSettings_RoleAnchor", "Height value"),
        crate::t("TerrainSettings_RoleInventoryOnly", "Listed, not modelled"),
        crate::t("TerrainSettings_RoleExcluded", "Contour left out"),
    ]
}

/// Which helper thread of the dialog runs: the viewer (not the analysis) when `a_ver`.
#[derive(Default)]
struct Tarefa {
    a_ver: bool,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut TerrainSettingsDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if let Some((novo, ())) = receber::<TerrainSettingsDialogViewModel, ()>(ui, est) {
        *vm = novo;
    }
    cabecalho(ui, crate::t("TerrainSettings_Text", "Terrain Model"), 640.0);
    ui.add(
        egui::Label::new(
            "The climb of legs can be computed from the contour lines of the OCAD map. The map does not say how high each \
             contour is, so the levels are worked out from the way the contours lie and from the slope ticks. Set the \
             contour interval and check which map symbols are contours.",
        )
        .wrap(),
    );
    ui.add_space(8.0);
    egui::Grid::new("grelhaIntervalo").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label(crate::t("TerrainSettings_ContourIntervalLabel", "Contour interval (m):"));
        let mut intervalo = vm.contour_interval.unwrap_or(0.0);
        let r = ui.add(DragValue::new(&mut intervalo).range(0.0..=100.0).speed(0.1).max_decimals(2));
        anotar(ui, "campo:contourIntervalUpDown", r.rect);
        if r.changed() {
            vm.contour_interval = Some(intervalo);
        }
        ui.label(crate::t("TerrainSettings_ContourIntervalHint", "0 turns the computed climb off"));
        ui.end_row();
        ui.label(crate::t("TerrainSettings_IndexEveryLabel", "Index contour every:"));
        let mut cada = vm.index_every.unwrap_or(5.0);
        let r = ui.add(DragValue::new(&mut cada).range(1.0..=20.0).speed(0.1).fixed_decimals(0));
        anotar(ui, "campo:indexEveryUpDown", r.rect);
        if r.changed() {
            vm.index_every = Some(cada.round());
        }
        ui.label(crate::t("TerrainSettings_IndexEveryHint", "contours (usually 5)"));
        ui.end_row();
        ui.label(crate::t("TerrainSettings_MapScaleLabel", "Map scale:"));
        ui.label(&vm.map_scale_text);
        ui.end_row();
    });
    ui.add_space(8.0);
    ui.label(RichText::new(crate::t("TerrainSettings_SymbolsHeader", "Map symbols")).strong());
    ui.label(crate::t(
        "TerrainSettings_SymbolsHint",
        "The roles are proposed from the names of the symbols in this map. Change them if they are wrong.",
    ));
    ui.add_space(4.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ScrollArea::vertical().id_salt("listaSimbolos").max_height(230.0).min_scrolled_height(230.0).show(ui, |ui| {
            egui::Grid::new("grelhaSimbolos").num_columns(5).spacing([10.0, 4.0]).striped(true).show(ui, |ui| {
                ui.label(RichText::new(crate::t("TerrainSettings_SymbolColumn", "Symbol")).strong());
                ui.label("");
                ui.label(RichText::new(crate::t("TerrainSettings_NameColumn", "Name")).strong());
                ui.label(RichText::new(crate::t("TerrainSettings_ObjectsColumn", "Objects")).strong());
                ui.label(RichText::new(crate::t("TerrainSettings_RoleColumn", "Role in the terrain model")).strong());
                ui.end_row();
                for (k, linha) in vm.symbols.iter_mut().enumerate() {
                    ui.label(&linha.symbol_id);
                    ui.label(linha.geometry_glyph());
                    ui.horizontal(|ui| {
                        ui.set_min_width(220.0);
                        ui.label(&linha.name);
                        if linha.hidden {
                            ui.label(RichText::new(crate::t("TerrainSettings_HiddenMark", "(hidden)")).weak());
                        }
                    });
                    ui.label(linha.object_count.to_string());
                    let mut i = linha.role_index.clamp(0, 7) as usize;
                    if combo(ui, &format!("papel{k}"), 190.0, &mut i, &PAPEIS()) {
                        linha.role_index = i as i32;
                    }
                    ui.end_row();
                }
            });
        });
    });
    ui.add_space(8.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(610.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(vm.can_run_analysis() && !est.ocupado(), |ui| {
                if botao(ui, crate::t("TerrainSettings_AnalyzeButton", "Analyze"), EstiloBotao::Normal).clicked() {
                    est.local::<Tarefa>().a_ver = false;
                    lancar(est, srv, vm, |copia, _| {
                        if let (Some((papeis, cada)), Some(c)) = (copia.begin_run_analysis(), copia.controller.clone())
                        {
                            let tarefa = lock_controller(&c).analyze_terrain(Some(&papeis), cada);
                            let modelo = tarefa.join().ok().flatten().map(Arc::new);
                            copia.end_run_analysis(modelo.as_deref().map(|m| &m.model));
                            if !copia.analysis_failed {
                                copia.analysis_model = modelo;
                            }
                        }
                    });
                }
            });
            ui.add_enabled_ui(!est.ocupado(), |ui| {
                if botao(ui, crate::t("TerrainSettings_ViewButton", "View Terrain..."), EstiloBotao::Normal).clicked() {
                    est.local::<Tarefa>().a_ver = true;
                    lancar(est, srv, vm, |copia, servico| {
                        let modelo = copia.analysis_model.clone().or_else(|| {
                            let c = copia.controller.clone()?;
                            lock_controller(&c).terrain_model()
                        });
                        let Some(modelo) = modelo else {
                            let mut mb = MessageBoxDialogViewModel {
                                message: crate::t(
                                    "TerrainSettings_NoModelToView",
                                    "The terrain model is not ready. Click Analyze first, or check the contour \
                                     interval and the symbols.",
                                )
                                .to_string(),
                                buttons: MessageBoxButtons::Ok,
                                default_button: MessageBoxButton::Ok,
                                icon: MessageBoxIcon::Warning,
                                ..MessageBoxDialogViewModel::default()
                            };
                            servico.show_dialog(&mut mb);
                            return;
                        };
                        let cursos = copia
                            .controller
                            .clone()
                            .map(|c| lock_controller(&c).get_terrain_viewer_courses().unwrap_or_default())
                            .unwrap_or_default();
                        let mut visor = TerrainViewDialogViewModel {
                            model: Some(modelo),
                            contour_interval_m: copia.contour_interval.unwrap_or(0.0),
                            courses: cursos,
                            ..TerrainViewDialogViewModel::default()
                        };
                        servico.show_dialog(&mut visor);
                    });
                }
            });
            if est.ocupado() && !est.local::<Tarefa>().a_ver {
                ui.label(crate::t("TerrainSettings_Analyzing", "Analyzing the map..."));
            }
            if vm.analysis_failed {
                ui.label(crate::t(
                    "TerrainSettings_AnalysisFailed",
                    "No contour could be given a level with these settings.",
                ));
            }
        });
        if vm.has_analysis {
            egui::Grid::new("grelhaAnalise").num_columns(5).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(crate::t("TerrainSettings_LevelledLabel", "Contours with a level:"));
                ui.label(vm.levelled_contours.to_string());
                ui.label("     ");
                ui.label(crate::t("TerrainSettings_TicksLabel", "Slope ticks that agree:"));
                ui.label(&vm.ticks_text);
                ui.end_row();
                ui.label(crate::t("TerrainSettings_AmbiguousLabel", "of which guessed:"));
                ui.label(vm.ambiguous_contours.to_string());
                ui.label("     ");
                ui.label(crate::t("TerrainSettings_IndexLabel", "Index contours that fit:"));
                ui.label(&vm.index_text);
                ui.end_row();
                ui.label(crate::t("TerrainSettings_UnlevelledLabel", "Contours without a level:"));
                ui.label(vm.unlevelled_contours.to_string());
                ui.label("     ");
                ui.label(crate::t("TerrainSettings_RangeLabel", "Range of levels (intervals):"));
                ui.label(&vm.level_range_text);
                ui.end_row();
            });
        }
    });
    let fim = rodape(ui, "", crate::t("AboutForm_okButton_Text", "OK"), !est.ocupado());
    if est.ocupado() { None } else { fim }
}
