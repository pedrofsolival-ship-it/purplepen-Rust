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
                    Some(resumo) => conteudo(ui, resumo, inst.rota_selecionada, &mut acoes),
                }
            });
        });
    });
    acoes
}

/// The length of the course as it counts (the official one: along the best routes when the option of the course says
/// so, else along the leg lines) and, apart, the other way of measuring it.
fn comprimentos(resumo: &RouteSummary) -> (f32, String) {
    if resumo.measured_along_routes {
        (
            resumo.chosen,
            crate::t("RoutePanel_alongLines", "Along the leg lines: {0}").replace("{0}", &quilometros(resumo.straight)),
        )
    } else {
        (
            resumo.straight,
            crate::t("RoutePanel_alongRoutes", "Along the best routes: {0}")
                .replace("{0}", &quilometros(resumo.chosen)),
        )
    }
}

/// What the clicks on a route line do: a click on the line only shows the route on the map (it never changes the
/// event); a click on the mark button marks the route as the best one of its leg, or, if it already is, removes the
/// mark so that the shortest route is the best again.
fn acoes_da_linha(
    leg: &LegRouteChoices,
    i: usize,
    clicou_linha: bool,
    clicou_marca: bool,
    clicou_apagar: bool,
) -> Vec<AcaoPainel> {
    let (c1, c2) = (leg.control_id1, leg.control_id2);
    let mut acoes = Vec::new();
    if clicou_apagar {
        acoes.push(AcaoPainel::ApagarRota(c1, c2, i));
    }
    if clicou_marca {
        let marcada = leg.routes.get(i).is_some_and(|r| r.preferred);
        acoes.push(AcaoPainel::EscolherRota(c1, c2, if marcada { None } else { Some(i) }));
    }
    if clicou_linha {
        acoes.push(AcaoPainel::SelecionarRota(c1, c2, i));
    }
    acoes
}

/// The mark button of a route: a circle, full when the course setter marked the route as the best one of its leg.
fn botao_marca(ui: &mut Ui, marcada: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
    let visuals = ui.style().interact(&r);
    let centro = rect.center();
    ui.painter().circle_stroke(centro, 6.0, egui::Stroke::new(1.6, visuals.fg_stroke.color));
    if marcada {
        ui.painter().circle_filled(centro, 3.5, visuals.fg_stroke.color);
    }
    r
}

/// The length of the course and, for each leg, one line per route: a click on the line shows the route on the map,
/// and the circle at its start marks it as the best route (a click on a marked circle removes the mark).
fn conteudo(
    ui: &mut Ui,
    resumo: &RouteSummary,
    selecionada: Option<pp_core::controller::route_choices::RouteRef>,
    acoes: &mut Vec<AcaoPainel>,
) {
    let (oficial, outro) = comprimentos(resumo);
    let titulo = crate::t("RoutePanel_courseLength", "Course length: {0}").replace("{0}", &quilometros(oficial));
    ui.add(egui::Label::new(RichText::new(titulo).strong().size(15.0)).wrap());
    ui.add(egui::Label::new(RichText::new(outro).weak()).wrap());
    let mut por_rotas = resumo.measured_along_routes;
    if ui.checkbox(&mut por_rotas, crate::t("RoutePanel_useRoutesLength", "Length along the best routes")).changed() {
        acoes.push(AcaoPainel::AlternarComprimentoPorRotas);
    }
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
            let esta_selecionada = selecionada == Some((leg.control_id1, leg.control_id2, i));
            let (r, marca, apagar) = ui
                .horizontal(|ui| {
                    // The delete button first, so that it stays visible in a narrow column.
                    let apagar = botao_apagar(ui).on_hover_text(crate::t("RoutePanel_deleteTip", "Delete this route"));
                    apagar.surrender_focus();
                    let marca = botao_marca(ui, route.preferred).on_hover_text(if route.preferred {
                        crate::t("RoutePanel_unmarkTip", "Remove the mark (the shortest route is the best again)")
                    } else {
                        crate::t("RoutePanel_markTip", "Mark as the best route")
                    });
                    marca.surrender_focus();
                    amostra(ui, cor_rota(route.color));
                    let mut rt = RichText::new(texto);
                    if escolhida {
                        rt = rt.strong();
                    }
                    (ui.selectable_label(esta_selecionada, rt), marca.clicked(), apagar.clicked())
                })
                .inner;
            let r = r.on_hover_text(crate::t("RoutePanel_rowTip", "Click to show this route on the map."));
            r.surrender_focus();
            acoes.extend(acoes_da_linha(leg, i, r.clicked(), marca, apagar));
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

    /// A leg with three routes: the second is marked as the best one.
    fn perna_de_exemplo(marcada: Option<usize>) -> LegRouteChoices {
        use pp_core::geometry::PointF;
        use pp_core::object_store::Id;
        use pp_core::route_choice::RouteChoice;
        let rota = |i: usize, comprimento: f32| RouteChoice {
            route_index: i,
            path: vec![PointF::new(0.0, 0.0), PointF::new(1.0, 1.0)],
            length: comprimento,
            preferred: marcada == Some(i),
            color: RouteColor::Other,
        };
        LegRouteChoices {
            control_id1: Id::new(1),
            control_id2: Id::new(2),
            routes: vec![rota(0, 300.0), rota(1, 250.0), rota(2, 400.0)],
            shortest_index: 1,
            longest_index: 2,
            best_index: marcada.unwrap_or(1),
            leg_length: 280.0,
        }
    }

    /// Looking at a route never changes the event: a click on the line only selects it.
    #[test]
    fn o_clique_na_linha_so_mostra_a_rota() {
        let leg = perna_de_exemplo(None);
        for i in 0..3 {
            let acoes = acoes_da_linha(&leg, i, true, false, false);
            assert_eq!(acoes.len(), 1);
            assert!(matches!(acoes[0], AcaoPainel::SelecionarRota(_, _, k) if k == i));
        }
        assert!(acoes_da_linha(&leg, 0, false, false, false).is_empty());
    }

    /// The mark button marks an unmarked route and unmarks the marked one.
    #[test]
    fn o_botao_de_marca_marca_e_desmarca() {
        let sem_marca = perna_de_exemplo(None);
        let acoes = acoes_da_linha(&sem_marca, 2, false, true, false);
        assert!(matches!(acoes.as_slice(), [AcaoPainel::EscolherRota(_, _, Some(2))]));
        let com_marca = perna_de_exemplo(Some(2));
        let acoes = acoes_da_linha(&com_marca, 2, false, true, false);
        assert!(matches!(acoes.as_slice(), [AcaoPainel::EscolherRota(_, _, None)]));
    }

    /// The delete button deletes the route and nothing else.
    #[test]
    fn o_botao_de_apagar_so_apaga() {
        let leg = perna_de_exemplo(None);
        let acoes = acoes_da_linha(&leg, 1, false, false, true);
        assert!(matches!(acoes.as_slice(), [AcaoPainel::ApagarRota(_, _, 1)]));
    }

    /// The length that counts is the one of the option of the course, and the other one is shown apart.
    #[test]
    fn o_comprimento_oficial_segue_a_opcao_do_percurso() {
        let mut resumo = RouteSummary { straight: 7700.0, chosen: 8000.0, ..RouteSummary::default() };
        let (oficial, outro) = comprimentos(&resumo);
        assert_eq!(oficial, 7700.0);
        assert!(outro.contains("8.00"), "{outro}");
        resumo.measured_along_routes = true;
        let (oficial, outro) = comprimentos(&resumo);
        assert_eq!(oficial, 8000.0);
        assert!(outro.contains("7.70"), "{outro}");
    }
}
