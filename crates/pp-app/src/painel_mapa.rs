//! The map panel of the left column («Map», next to «Descriptions», «Ordering» and «Routes»): the crop of the map.
//! Each course (each age class, for example) can have its own crop and page size; a course without one uses the
//! crop of the event, and a part of a course can have its own as well. While the panel is shown, the map outside
//! the crop is faded on the screen; it prints and exports white.

use crate::paineis::AcaoPainel;
use egui::{RichText, Ui};
use pp_core::controller::PrintAreaKind;
use pp_core::controller::map_crop::MapCropSummary;
use pp_core::controller::map_edit::MapEditSummary;
use pp_core::event_db::MapCropShape;
use pp_core::map_editor::session::SymDefId;
use pp_core::map_editor::session::{DrawKind, DrawableSymbol};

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
                edicao(ui, &inst.edicao_mapa, &mut acoes);
                ui.separator();
                ui.label(RichText::new(crate::t("MapPanel_title", "Map crop")).strong().size(15.0));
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
        texto(ui, crate::t("MapPanel_level", "Crop for:"));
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
            "Outside the crop the map prints and exports white; here it is shown faded. The courses never move.",
        ))
        .weak()
        .size(11.0),
    );
}

/// A button that gives up the keyboard focus, so that the shortcuts keep working; true when clicked.
fn botao(ui: &mut Ui, texto: impl Into<egui::WidgetText>, ativo: bool) -> bool {
    let r = ui.add_enabled(ativo, egui::Button::new(texto));
    r.surrender_focus();
    r.clicked()
}

/// The editing of the objects of the map: open it, the selection, delete, undo and redo, save, end.
fn edicao(ui: &mut Ui, e: &MapEditSummary, acoes: &mut Vec<AcaoPainel>) {
    ui.label(RichText::new(crate::t("MapEdit_title", "Map objects")).strong().size(15.0));
    if !e.editing {
        if e.can_edit {
            if botao(ui, crate::t("MapEdit_begin", "Edit map objects"), true) {
                acoes.push(AcaoPainel::EditarMapa);
            }
            texto(
                ui,
                RichText::new(crate::t(
                    "MapEdit_beginNote",
                    "The changes are saved into the map file; a dated backup of the file is kept at the first save.",
                ))
                .weak()
                .size(11.0),
            );
        } else {
            texto(
                ui,
                RichText::new(crate::t("MapEdit_notAvailable", "Available with OCAD or OpenOrienteering Mapper maps."))
                    .weak(),
            );
        }
        return;
    }

    let mut estado = crate::t("MapEdit_editing", "Editing {0}").replace("{0}", &e.file_name);
    if e.dirty {
        estado.push_str(" \u{b7} ");
        estado.push_str(crate::t("MapEdit_unsaved", "changes not saved"));
    }
    texto(ui, RichText::new(estado).weak());
    if (!e.selecting || e.drawing.is_some()) && botao(ui, crate::t("MapEdit_select", "Select objects"), true) {
        acoes.push(AcaoPainel::EditarMapa);
    }
    desenho(ui, e, acoes);
    ui.add_space(2.0);
    if let Some(nos) = e.selected_nodes.filter(|_| e.drawing.is_none()) {
        texto(
            ui,
            RichText::new(crate::t(
                "MapEdit_nodesTip",
                "{0} nodes: drag a node to move it, a middle square to add a node; right-click a node to delete it.",
            ).replace("{0}", &nos.to_string()))
            .weak()
            .size(11.0),
        );
    }
    if e.selection.is_empty() {
        texto(ui, crate::t("MapEdit_noSelection", "No object selected: click an object on the map."));
    } else {
        for nome in e.selection.iter().take(5) {
            texto(ui, RichText::new(nome).strong());
        }
        if e.selection.len() > 5 {
            texto(ui, format!("\u{2026} (+{})", e.selection.len() - 5));
        }
    }
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        if botao(ui, crate::t("MapEdit_delete", "Delete"), e.selecting && !e.selection.is_empty()) {
            acoes.push(AcaoPainel::ApagarObjetosMapa);
        }
        let anular = ui
            .add_enabled(e.undo_name.is_some(), egui::Button::new(crate::t("MapEdit_undo", "Undo")))
            .on_hover_text(e.undo_name.clone().unwrap_or_default());
        anular.surrender_focus();
        if anular.clicked() {
            acoes.push(AcaoPainel::AnularMapa(false));
        }
        let repetir = ui
            .add_enabled(e.redo_name.is_some(), egui::Button::new(crate::t("MapEdit_redo", "Redo")))
            .on_hover_text(e.redo_name.clone().unwrap_or_default());
        repetir.surrender_focus();
        if repetir.clicked() {
            acoes.push(AcaoPainel::AnularMapa(true));
        }
    });
    ui.horizontal_wrapped(|ui| {
        if botao(ui, RichText::new(crate::t("MapEdit_save", "Save map")).strong(), e.dirty) {
            acoes.push(AcaoPainel::GravarMapa);
        }
        if e.dirty {
            if botao(ui, crate::t("MapEdit_saveAndEnd", "Save and end"), true) {
                acoes.push(AcaoPainel::TerminarEdicaoMapa(true));
            }
            if botao(ui, crate::t("MapEdit_endWithoutSaving", "End without saving"), true) {
                acoes.push(AcaoPainel::TerminarEdicaoMapa(false));
            }
        } else if botao(ui, crate::t("MapEdit_end", "End editing"), true) {
            acoes.push(AcaoPainel::TerminarEdicaoMapa(false));
        }
    });
}

/// The label of a symbol in the list: its kind, number and name.
fn rotulo_simbolo(s: &DrawableSymbol) -> String {
    let tipo = match s.kind {
        DrawKind::Point => crate::t("MapEdit_kindPoint", "Point"),
        DrawKind::Line => crate::t("MapEdit_kindLine", "Line"),
        DrawKind::Area => crate::t("MapEdit_kindArea", "Area"),
    };
    format!("{} {} ({tipo})", s.number, s.name)
}

/// Drawing new objects: the symbol, «Draw», and, while drawing, the object in progress and «Finish».
fn desenho(ui: &mut Ui, e: &MapEditSummary, acoes: &mut Vec<AcaoPainel>) {
    if e.symbols.is_empty() {
        return;
    }
    let id = egui::Id::unique("painel-mapa-simbolo");
    let guardado: Option<SymDefId> = ui.data(|d| d.get_temp(id));
    let mut escolhido = e
        .drawing
        .map(|(s, _, _)| s)
        .or(guardado)
        .filter(|s| e.symbols.iter().any(|x| x.id == *s))
        .unwrap_or(e.symbols[0].id);
    ui.add_space(4.0);
    texto(ui, crate::t("MapEdit_drawWith", "Draw with the symbol:"));
    let atual = e.symbols.iter().find(|s| s.id == escolhido).map(rotulo_simbolo).unwrap_or_default();
    egui::ComboBox::from_id_salt("painel-mapa-simbolos")
        .selected_text(atual)
        .width(ui.available_width().min(230.0))
        .height(320.0)
        .show_ui(ui, |ui| {
            for s in &e.symbols {
                ui.selectable_value(&mut escolhido, s.id, rotulo_simbolo(s));
            }
        });
    ui.data_mut(|d| d.insert_temp(id, escolhido));
    match e.drawing {
        Some((simbolo, kind, pontos)) => {
            if simbolo != escolhido {
                acoes.push(AcaoPainel::DesenharSimbolo(escolhido));
            }
            let pronto = match kind {
                DrawKind::Point => false,
                DrawKind::Line => pontos >= 2,
                DrawKind::Area => pontos >= 3,
            };
            ui.horizontal_wrapped(|ui| {
                if kind != DrawKind::Point
                    && botao(ui, RichText::new(crate::t("MapEdit_finish", "Finish")).strong(), pronto)
                {
                    acoes.push(AcaoPainel::ConcluirDesenho);
                }
                texto(
                    ui,
                    RichText::new(crate::t("MapEdit_points", "{0} points").replace("{0}", &pontos.to_string())).weak(),
                );
            });
        }
        None => {
            if botao(ui, crate::t("MapEdit_draw", "Draw"), true) {
                acoes.push(AcaoPainel::DesenharSimbolo(escolhido));
            }
        }
    }
}
