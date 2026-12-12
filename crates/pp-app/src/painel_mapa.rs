//! The map panel of the left column («Map», next to «Descriptions», «Ordering» and «Routes»): the crop of the map.
//! Each course (each age class, for example) can have its own crop and page size; a course without one uses the
//! crop of the event, and a part of a course can have its own as well. While the panel is shown, the map outside
//! the crop is white on the screen, on paper and in exports; it is faded only while the crop is drawn or adjusted.

use crate::paineis::AcaoPainel;
use egui::{RichText, Ui};
use pp_core::controller::PrintAreaKind;
use pp_core::controller::map_crop::MapCropSummary;
use pp_core::event_db::MapCropShape;

/// The level chosen in the panel, kept between frames.
fn nivel_guardado(ui: &Ui) -> Option<PrintAreaKind> {
    ui.data(|d| d.get_temp::<PrintAreaKind>(egui::Id::unique("painel-mapa-nivel")))
}

/// Keeps the level chosen in the panel.
fn guardar_nivel(ui: &Ui, nivel: PrintAreaKind) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique("painel-mapa-nivel"), nivel));
}

/// A label that wraps.
fn texto(ui: &mut Ui, t: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(t).wrap());
}

/// Draws the map panel; the actions chosen.
pub fn painel_mapa(ui: &mut Ui, inst: &crate::nucleo::Instantaneo) -> Vec<AcaoPainel> {
    let mut acoes = Vec::new();
    egui::ScrollArea::vertical().id_salt("painel-mapa").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            ui.add_enabled_ui(inst.livre && inst.com_evento, |ui| {
                ui.label(RichText::new(crate::t("MapPanel_panelTitle", "Page and map crop")).strong().size(15.0));
                conteudo(ui, &inst.recorte, &mut acoes);
            });
        });
    });
    acoes
}

/// The crop of a level of the summary.
fn recorte_do_nivel(resumo: &MapCropSummary, nivel: PrintAreaKind) -> Option<&pp_core::event_db::MapCrop> {
    match nivel {
        PrintAreaKind::AllCourses => resumo.event.as_ref(),
        PrintAreaKind::OneCourse => resumo.course.as_ref(),
        PrintAreaKind::OnePart => resumo.part.as_ref(),
    }
}

/// The level chooser, the state of the crop of that level and its commands.
fn conteudo(ui: &mut Ui, resumo: &MapCropSummary, acoes: &mut Vec<AcaoPainel>) {
    // The level: the one being edited, else the one chosen, else the course (each course its own crop).
    let mut nivel = match (resumo.editing, nivel_guardado(ui)) {
        (Some((kind, _)), _) => kind,
        (None, Some(kind)) => kind,
        (None, None) => PrintAreaKind::OneCourse,
    };
    if resumo.all_controls {
        nivel = PrintAreaKind::AllCourses;
    } else if nivel == PrintAreaKind::OnePart && !resumo.has_parts {
        nivel = PrintAreaKind::OneCourse;
    }

    if !resumo.all_controls {
        texto(ui, crate::t("MapPanel_levelFor", "Page and crop for:"));
        let mut opcoes = vec![(PrintAreaKind::OneCourse, crate::t("MapPanel_levelCourse", "This course"))];
        if resumo.has_parts {
            opcoes.push((PrintAreaKind::OnePart, crate::t("MapPanel_levelPart", "This part")));
        }
        opcoes.push((PrintAreaKind::AllCourses, crate::t("MapPanel_levelEvent", "Whole event")));
        ui.add_enabled_ui(resumo.editing.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (kind, rotulo) in opcoes {
                    let r = ui.radio(nivel == kind, rotulo);
                    if r.clicked() {
                        nivel = kind;
                    }
                    r.surrender_focus();
                }
            });
        });
    }
    guardar_nivel(ui, nivel);

    // The paper of the level: A4, A3, A5…, portrait or landscape (the «Set print area» window).
    ui.add_space(6.0);
    ui.label(RichText::new(crate::t("MapPanel_pageTitle", "Page")).strong());
    let pagina = ui
        .add_enabled(
            resumo.editing.is_none(),
            egui::Button::new(crate::t("MapPanel_pageSize", "Page size and orientation…")),
        )
        .on_hover_text(crate::t(
            "MapPanel_pageSizeTip",
            "Choose the paper (A4, A3, A5…), portrait or landscape, and the print area of this level.",
        ));
    pagina.surrender_focus();
    if pagina.clicked() {
        acoes.push(AcaoPainel::TamanhoPagina(nivel));
    }
    ui.add_space(6.0);
    ui.label(RichText::new(crate::t("MapPanel_title", "Map crop")).strong());

    // The state of the level.
    let proprio = recorte_do_nivel(resumo, nivel);
    let estado = match proprio {
        Some(crop) if crop.enabled => crate::t("MapPanel_stateOwn", "This level has its own crop."),
        Some(_) => crate::t("MapPanel_stateOff", "This level has its own crop, switched off: the whole map shows."),
        None => match (nivel, resumo.course.is_some(), resumo.event.is_some()) {
            (PrintAreaKind::OnePart, true, _) => crate::t("MapPanel_stateFromCourse", "Uses the crop of the course."),
            (PrintAreaKind::OnePart | PrintAreaKind::OneCourse, _, true) => {
                crate::t("MapPanel_stateFromEvent", "Uses the crop of the event.")
            }
            _ => crate::t("MapPanel_stateNone", "No crop: the whole map shows."),
        },
    };
    ui.add_space(4.0);
    texto(ui, RichText::new(estado).weak());
    ui.add_space(4.0);

    if let Some((_, forma)) = resumo.editing {
        let dica = match forma {
            MapCropShape::Rectangle => crate::t(
                "MapPanel_editingRectangle",
                "Drag the handles on the map, or drag inside the crop to move it. Then apply it.",
            ),
            MapCropShape::Polygon => crate::t(
                "MapPanel_editingPolygon",
                "Drag a corner to move it, a middle handle to add a corner, a corner onto its neighbour to remove it. Then apply it.",
            ),
        };
        texto(ui, dica);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let aplicar = ui.button(RichText::new(crate::t("MapPanel_apply", "Apply")).strong());
            aplicar.surrender_focus();
            if aplicar.clicked() {
                acoes.push(AcaoPainel::AplicarRecorte);
            }
            let cancelar = ui.button(crate::t("MapPanel_cancel", "Cancel"));
            cancelar.surrender_focus();
            if cancelar.clicked() {
                acoes.push(AcaoPainel::CancelarRecorte);
            }
        });
        return;
    }

    // Draw or adjust.
    texto(ui, crate::t("MapPanel_draw", "Draw or adjust the crop on the map:"));
    ui.horizontal_wrapped(|ui| {
        for (forma, rotulo) in [
            (MapCropShape::Rectangle, crate::t("MapPanel_rectangle", "Rectangle")),
            (MapCropShape::Polygon, crate::t("MapPanel_polygon", "Polygon")),
        ] {
            let b = ui.button(rotulo);
            b.surrender_focus();
            if b.clicked() {
                acoes.push(AcaoPainel::EditarRecorte(nivel, forma));
            }
        }
    });

    if let Some(crop) = proprio {
        ui.add_space(4.0);
        let mut ativo = crop.enabled;
        let r = ui
            .checkbox(&mut ativo, crate::t("MapPanel_enabled", "Crop on"))
            .on_hover_text(crate::t("MapPanel_enabledTip", "Off: the whole map shows, and the crop is kept."));
        r.surrender_focus();
        if r.changed() {
            acoes.push(AcaoPainel::AtivarRecorte(nivel, ativo));
        }
        let remover = ui.button(crate::t("MapPanel_remove", "Remove this crop")).on_hover_text(crate::t(
            "MapPanel_removeTip",
            "The crop of the level above (course or event) applies again.",
        ));
        remover.surrender_focus();
        if remover.clicked() {
            acoes.push(AcaoPainel::RemoverRecorte(nivel));
        }
    }

    let aplica_se = proprio.is_some()
        || (nivel != PrintAreaKind::AllCourses && (resumo.course.is_some() || resumo.event.is_some()));
    if aplica_se {
        ui.add_space(4.0);
        let ajustar = ui.button(crate::t("MapPanel_fitPage", "Fit the page to the crop")).on_hover_text(crate::t(
            "MapPanel_fitPageTip",
            "The print area of this level becomes the rectangle around its crop.",
        ));
        ajustar.surrender_focus();
        if ajustar.clicked() {
            acoes.push(AcaoPainel::AjustarPaginaRecorte(nivel));
        }
    }

    if nivel != PrintAreaKind::AllCourses && !resumo.other_courses.is_empty() {
        ui.add_space(6.0);
        texto(ui, crate::t("MapPanel_copyFrom", "Copy the crop of another course:"));
        for (id, nome) in &resumo.other_courses {
            let b = ui.button(nome);
            b.surrender_focus();
            if b.clicked() {
                acoes.push(AcaoPainel::CopiarRecorte(nivel, *id));
            }
        }
    }

    ui.add_space(8.0);
    texto(
        ui,
        RichText::new(crate::t(
            "MapPanel_note",
            "Outside the crop the map is white on screen, on paper and in exports; it is shown faded only while the crop is drawn or adjusted. The courses never move.",
        ))
        .weak()
        .size(11.0),
    );
}
