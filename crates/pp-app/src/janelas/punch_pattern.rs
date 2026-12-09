//! `PunchPatternDialog`: the punch pattern of each control code (a list of codes and the `DotGrid` editor).

use super::{Estado, cabecalho, lancar, receber, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{Color32, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use pp_app_core::dialogs::PunchPatternDialogViewModel;
use pp_core::event_db::PunchPattern;
use pp_ui::controlos::{EstiloBotao, botao, item_lista_erro};
use std::sync::Arc;

/// The fraction of a cell taken by a dot (`DotDiameterFraction`).
const FRACCAO_PONTO: f32 = 0.7;
/// The side of the editor.
const LADO: f32 = 260.0;

/// The grid of dots (`DotGrid`): white, with light gray lines and black dots; a click toggles a dot. Returns the cell
/// that was clicked.
pub fn grelha_pontos(ui: &mut Ui, pontos: &PunchPattern) -> Option<(usize, usize)> {
    let n = pontos.size.max(1);
    let (rect, resposta) = ui.allocate_exact_size(vec2(LADO, LADO), Sense::click());
    let celula = (LADO / n as f32).max(3.0);
    let lado = celula * n as f32;
    let area = Rect::from_min_size(rect.min, vec2(lado, lado));
    let p = ui.painter();
    p.rect_filled(area, 0.0, Color32::WHITE);
    let linha = Stroke::new(1.0, Color32::LIGHT_GRAY);
    for k in 0..=n {
        let d = k as f32 * celula;
        p.line_segment([pos2(area.min.x, area.min.y + d), pos2(area.max.x, area.min.y + d)], linha);
        p.line_segment([pos2(area.min.x + d, area.min.y), pos2(area.min.x + d, area.max.y)], linha);
    }
    pp_ui::controlos::anotar(ui, "pontos", area);
    let raio = celula * FRACCAO_PONTO / 2.0;
    for i in 0..n {
        for j in 0..n {
            if pontos.get(i, j) {
                let centro = pos2(area.min.x + (j as f32 + 0.5) * celula, area.min.y + (i as f32 + 0.5) * celula);
                p.circle_filled(centro, raio, Color32::BLACK);
            }
        }
    }
    p.rect_stroke(area, 0.0, Stroke::new(1.0, Color32::GRAY), StrokeKind::Outside);
    if resposta.clicked() {
        let pos = resposta.interact_pointer_pos()?;
        let j = ((pos.x - area.min.x) / celula).floor();
        let i = ((pos.y - area.min.y) / celula).floor();
        if i >= 0.0 && j >= 0.0 && (i as usize) < n && (j as usize) < n {
            return Some((i as usize, j as usize));
        }
    }
    None
}

/// The view; `Some(ok)` when the dialog closes. "Punch Card Layout..." shows the layout dialog from a helper thread
/// (`BeginShowFormat` and `EndShowFormat` around it).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut PunchPatternDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if let Some((novo, ())) = receber::<PunchPatternDialogViewModel, ()>(ui, est) {
        *vm = novo;
    }
    let ocupado = est.ocupado();
    cabecalho(ui, crate::t("PunchPatternDialog_Text", "Punch Patterns"), 468.0);
    ui.label(
        crate::t("PunchPatternDialog_punchPatternsLabel_Text", "Click on a control code in the left-side list, and design the punch pattern in the right side. Red codes indicate controls that have no punch pattern defined."),
    );
    ui.add_space(8.0);
    let mut escolhido: Option<usize> = None;
    let mut clicado: Option<(usize, usize)> = None;
    ui.add_enabled_ui(!ocupado, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(110.0);
                ScrollArea::vertical().id_salt("punchCodeList").max_height(LADO).min_scrolled_height(LADO).show(
                    ui,
                    |ui| {
                        ui.set_width(110.0);
                        let atual = vm.selected_code_item();
                        for (k, item) in vm.code_items().iter().enumerate() {
                            if item_lista_erro(ui, atual == Some(k), &item.code, 0.0, !item.has_pattern).clicked() {
                                escolhido = Some(k);
                            }
                        }
                    },
                );
            });
            ui.add_space(12.0);
            if let Some(pontos) = vm.dots() {
                clicado = grelha_pontos(ui, pontos);
            }
        });
        ui.add_space(8.0);
        if botao(ui, crate::t("PrintPunches_punchCardLayoutButton_Text", "Punch Card Layout..."), EstiloBotao::Normal)
            .clicked()
        {
            lancar(est, srv, vm, |copia, servico| {
                use pp_core::services::DialogService;
                let mut disposicao = copia.begin_show_format();
                if servico.show_dialog(&mut disposicao) {
                    copia.end_show_format(&disposicao);
                }
            });
        }
    });
    if let Some(k) = escolhido {
        vm.set_selected_code_item(Some(k));
    }
    if let Some((i, j)) = clicado {
        let atual = vm.dots().is_some_and(|d| d.get(i, j));
        vm.set_dot(i, j, !atual);
    }
    rodape(ui, "ControlsPunchPatterns.htm", crate::t("AboutForm_okButton_Text", "OK"), !ocupado)
}
