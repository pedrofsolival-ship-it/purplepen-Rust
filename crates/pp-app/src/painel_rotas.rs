//! The route choice panel of the left column («Routes», next to «Descriptions» and «Ordering»): the length of the
//! course measured along the leg lines, the shortest, the longest and the chosen routes, and, for each leg with
//! route choice lines, every route with its color, length and difference from the shortest one. The course setter
//! chooses the best route of a leg here, and a click on a route shows it on the map.

use crate::paineis::AcaoPainel;
use egui::{Color32, RichText, Ui, vec2};
use pp_core::controller::route_choices::RouteRef;
use pp_core::map_display::route_rgb;
use pp_core::route_choice::{LegRouteChoices, RouteColor, RouteSummary};

/// The color of a route on the screen, as on the map.
pub fn cor_rota(color: RouteColor) -> Color32 {
    let [r, g, b] = route_rgb(color);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(byte(r), byte(g), byte(b))
}

/// A length in meters, rounded to the meter: «412 m».
fn metros(m: f32) -> String {
    format!("{} m", f64::from(m).round() as i64)
}

/// A length in kilometers, as in the selection panel: «0.96 km».
fn quilometros(m: f32) -> String {
    pp_core::util::get_length_in_km(m, m, 2, true).unwrap_or_else(|_| metros(m))
}

/// The difference of a route from the shortest one: «+43 m (+10 %)», or «0 m» for the shortest.
fn diferenca(length: f32, shortest: f32) -> String {
    let d = f64::from(length - shortest).round() as i64;
    if d <= 0 {
        return "0 m".to_string();
    }
    if shortest > 0.0 {
        let percent = (f64::from(length - shortest) / f64::from(shortest) * 100.0).round() as i64;
        format!("+{d} m (+{percent} %)")
    } else {
        format!("+{d} m")
    }
}

/// The notes of a route: shortest, longest, chosen.
fn indicacao(leg: &LegRouteChoices, i: usize) -> String {
    let mut notas = Vec::new();
    if leg.routes.len() > 1 {
        if i == leg.shortest_index {
            notas.push(crate::t("RoutePanel_shortestTag", "shortest"));
        }
        if i == leg.longest_index && leg.longest_index != leg.shortest_index {
            notas.push(crate::t("RoutePanel_longestTag", "longest"));
        }
    }
    if i == leg.best_index {
        notas.push(crate::t("RoutePanel_chosenTag", "chosen"));
    }
    notas.join(", ")
}

/// A small square of a color, as a legend.
fn amostra(ui: &mut Ui, cor: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter().rect_filled(rect.shrink(1.0), 2.0, cor);
}

/// Draws the route choice panel; the action chosen, if any.
pub fn painel_rotas(ui: &mut Ui, inst: &crate::nucleo::Instantaneo) -> Option<AcaoPainel> {
    let mut acao = None;
    egui::ScrollArea::vertical().id_salt("painel-rotas").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            ui.add_enabled_ui(inst.livre, |ui| {
                let resumo = inst.rotas.as_ref().filter(|_| inst.com_evento && inst.separador > 0);
                match resumo {
                    None => {
                        ui.add(
                            egui::Label::new(crate::t(
                                "RoutePanel_noCourse",
                                "Open a course to see its route choices.",
                            ))
                            .wrap(),
                        );
                    }
                    Some(resumo) => acao = conteudo(ui, resumo, inst.rota_selecionada),
                }
            });
        });
    });
    acao
}

/// The totals of the course and the legs.
fn conteudo(ui: &mut Ui, resumo: &RouteSummary, selecionada: Option<RouteRef>) -> Option<AcaoPainel> {
    let mut acao = None;

    // The course length, measured four ways.
    ui.label(RichText::new(crate::t("RoutePanel_summary", "Course length")).strong().size(14.0));
    egui::Grid::new("rotas-totais").num_columns(2).spacing(vec2(10.0, 3.0)).show(ui, |ui| {
        let linhas = [
            (crate::t("RoutePanel_straight", "Along leg lines"), resumo.straight, false),
            (crate::t("RoutePanel_shortest", "Along shortest routes"), resumo.shortest, false),
            (crate::t("RoutePanel_longest", "Along longest routes"), resumo.longest, false),
            (crate::t("RoutePanel_chosen", "Along chosen routes (final length)"), resumo.chosen, true),
        ];
        for (texto, valor, forte) in linhas {
            let (mut t, mut v) = (RichText::new(texto), RichText::new(quilometros(valor)));
            if forte {
                t = t.strong();
                v = v.strong();
            }
            ui.add(egui::Label::new(t).wrap());
            ui.label(v);
            ui.end_row();
        }
    });
    let mut medir = resumo.measured_along_routes;
    let caixa = pp_ui::controlos::caixa_marcar(
        ui,
        &mut medir,
        crate::t("RoutePanel_measure", "Measure the course along the chosen routes"),
    );
    if caixa.changed() {
        acao = Some(AcaoPainel::MedirPelasRotas(medir));
    }
    let oficial = if resumo.measured_along_routes { resumo.chosen } else { resumo.straight };
    ui.add(
        egui::Label::new(
            crate::t("RoutePanel_courseLength", "Length on the descriptions: {0}")
                .replace("{0}", &quilometros(oficial)),
        )
        .wrap(),
    );

    ui.add_space(6.0);
    ui.separator();
    if resumo.legs.is_empty() {
        ui.add(
            egui::Label::new(crate::t(
                "RoutePanel_noRoutes",
                "This course has no route choices yet. Select a leg and use «Draw Route» (Ctrl+R).",
            ))
            .wrap(),
        );
        return acao;
    }

    for (k, leg) in resumo.legs.iter().enumerate() {
        let nome = resumo.leg_names.get(k).cloned().unwrap_or_default();
        ui.add_space(4.0);
        ui.label(RichText::new(nome).strong().size(14.0));
        ui.label(crate::t("RoutePanel_legLine", "Leg line: {0}").replace("{0}", &metros(leg.leg_length)));
        let marcada = leg.best_is_marked();
        let shortest = leg.shortest().length;
        egui::Grid::new(("rotas-pernada", k)).num_columns(5).spacing(vec2(8.0, 3.0)).striped(true).show(ui, |ui| {
            for (i, route) in leg.routes.iter().enumerate() {
                let r = ui
                    .radio(route.preferred, "")
                    .on_hover_text(crate::t("RoutePanel_chooseTip", "Choose this route as the best one (green)"));
                if r.clicked() && !route.preferred {
                    acao = Some(AcaoPainel::EscolherRota(leg.control_id1, leg.control_id2, Some(i)));
                }
                ui.horizontal(|ui| {
                    amostra(ui, cor_rota(route.color));
                    let esta = selecionada == Some((leg.control_id1, leg.control_id2, i));
                    let texto = crate::t("RoutePanel_route", "Route {0}").replace("{0}", &(i + 1).to_string());
                    let b = ui
                        .selectable_label(esta, texto)
                        .on_hover_text(crate::t("RoutePanel_selectTip", "Show this route on the map"));
                    if b.clicked() {
                        acao = Some(AcaoPainel::SelecionarRota(leg.control_id1, leg.control_id2, i));
                    }
                });
                let mut comprimento = RichText::new(metros(route.length));
                if i == leg.best_index {
                    comprimento = comprimento.strong();
                }
                ui.label(comprimento);
                ui.label(diferenca(route.length, shortest));
                ui.label(RichText::new(indicacao(leg, i)).italics());
                ui.end_row();
            }
            let r = ui.radio(!marcada, "");
            if r.clicked() && marcada {
                acao = Some(AcaoPainel::EscolherRota(leg.control_id1, leg.control_id2, None));
            }
            ui.label(crate::t("RoutePanel_automatic", "Automatic (the shortest)"));
            ui.end_row();
        });
    }
    acao
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diferencas() {
        assert_eq!(diferenca(400.0, 400.0), "0 m");
        assert_eq!(diferenca(440.0, 400.0), "+40 m (+10 %)");
        assert_eq!(metros(412.4), "412 m");
    }
}
