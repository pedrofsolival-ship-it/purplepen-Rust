//! The route choice panel of the left column («Routes», next to «Descriptions» and «Ordering»): the length of the
//! course measured along the leg lines, the shortest, the longest and the chosen routes, and, for each leg with
//! route choice lines, every route with its color, length and difference from the shortest one. The course setter
//! chooses the best route of a leg here, and a click on a route shows it on the map.

use crate::paineis::AcaoPainel;
use egui::{Color32, RichText, Ui, vec2};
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

/// The notes of a route: shortest, longest.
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
    notas.join(", ")
}

/// A small square of a color, as a legend.
fn amostra(ui: &mut Ui, cor: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter().rect_filled(rect.shrink(1.0), 2.0, cor);
}

/// A small «×» button, drawn with two lines (the fonts of the program have no such symbol).
fn botao_apagar(ui: &mut Ui) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
    let visuals = ui.style().interact(&r);
    ui.painter().rect(rect, 3.0, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
    let c = rect.shrink(5.0);
    let stroke = egui::Stroke::new(1.6, visuals.fg_stroke.color);
    ui.painter().line_segment([c.left_top(), c.right_bottom()], stroke);
    ui.painter().line_segment([c.right_top(), c.left_bottom()], stroke);
    r
}

/// Draws the route choice panel; the action chosen, if any.
pub fn painel_rotas(ui: &mut Ui, inst: &crate::nucleo::Instantaneo) -> Vec<AcaoPainel> {
    let mut acoes = Vec::new();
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
                    Some(resumo) => conteudo(ui, resumo, &mut acoes),
                }
            });
        });
    });
    acoes
}

/// The final distance and, for each leg, one line per route: a click chooses it (green) and shows it on the map; a
/// click on the chosen route lets the shortest one be chosen again.
fn conteudo(ui: &mut Ui, resumo: &RouteSummary, acoes: &mut Vec<AcaoPainel>) {
    let final_ = crate::t("RoutePanel_final", "Final distance: {0}").replace("{0}", &quilometros(resumo.chosen));
    ui.add(egui::Label::new(RichText::new(final_).strong().size(15.0)).wrap());
    let intervalo = crate::t("RoutePanel_range", "Shortest {0} \u{b7} longest {1}")
        .replace("{0}", &quilometros(resumo.shortest))
        .replace("{1}", &quilometros(resumo.longest));
    ui.add(egui::Label::new(RichText::new(intervalo).weak()).wrap());
    ui.separator();
    if resumo.legs.is_empty() {
        ui.add(
            egui::Label::new(crate::t(
                "RoutePanel_noRoutes",
                "This course has no route choices yet. Select a leg and use «Draw Route» (Ctrl+R).",
            ))
            .wrap(),
        );
        return;
    }

    for (k, leg) in resumo.legs.iter().enumerate() {
        let nome = resumo.leg_names.get(k).cloned().unwrap_or_default();
        ui.add_space(2.0);
        ui.label(RichText::new(nome).strong());
        let shortest = leg.shortest().length;
        for (i, route) in leg.routes.iter().enumerate() {
            let escolhida = i == leg.best_index;
            let mut texto = format!(
                "{}   {}",
                crate::t("RoutePanel_route", "Route {0}").replace("{0}", &(i + 1).to_string()),
                metros(route.length)
            );
            let d = f64::from(route.length - shortest).round() as i64;
            if d > 0 {
                texto.push_str(&format!("   +{d} m"));
            }
            let nota = indicacao(leg, i);
            if !nota.is_empty() {
                texto.push_str(&format!("   ({nota})"));
            }
            let (r, apagar) = ui
                .horizontal(|ui| {
                    // The delete button first, so that it stays visible in a narrow column.
                    let apagar = botao_apagar(ui).on_hover_text(crate::t("RoutePanel_deleteTip", "Delete this route"));
                    apagar.surrender_focus();
                    amostra(ui, cor_rota(route.color));
                    let mut rt = RichText::new(texto);
                    if escolhida {
                        rt = rt.strong();
                    }
                    (ui.selectable_label(escolhida, rt), apagar.clicked())
                })
                .inner;
            let r = r.on_hover_text(crate::t(
                "RoutePanel_rowTip",
                "Click to choose this route; click the chosen route again to go back to the shortest.",
            ));
            r.surrender_focus();
            if apagar {
                acoes.push(AcaoPainel::ApagarRota(leg.control_id1, leg.control_id2, i));
            }
            if r.clicked() {
                // A click on the marked route removes the mark; on any other route, marks it.
                let nova = if route.preferred { None } else { Some(i) };
                acoes.push(AcaoPainel::EscolherRota(leg.control_id1, leg.control_id2, nova));
                acoes.push(AcaoPainel::SelecionarRota(leg.control_id1, leg.control_id2, i));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diferencas() {
        assert_eq!(metros(412.4), "412 m");
    }
}
