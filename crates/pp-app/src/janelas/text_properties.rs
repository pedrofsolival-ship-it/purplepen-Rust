//! `TextPropertiesDialog`: the text of a special item with its font, style, color and size, a menu that inserts the
//! macros of the text, and a sample. The macros of the sample are expanded by the controller, so the expansion runs on a
//! helper thread and the sample shows the last text that came back.

use super::amostra;
use super::color_chooser;
use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui, vec2};
use pp_app_core::dialogs::TextPropertiesDialogViewModel;
use pp_core::course_formatter::text_macros as m;
use pp_skia::SkiaTextMetrics;
use pp_ui::controlos::{anotar, caixa_marcar, item_lista};
use pp_ui::numero::campo_decimal;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// The items of the menu "Insert Special Text" and their macros.
#[allow(non_snake_case)]
fn MACROS() -> [(&'static str, &'static str); 12] {
    [
        (crate::t("ChangeText_eventTitleMenuItem_Text", "Event Title"), m::EVENT_TITLE),
        (crate::t("ChangeText_courseNameMenuItem_Text", "Course Name"), m::COURSE_NAME),
        (crate::t("ChangeText_coursePartMenuItem_Text", "Course Part"), m::COURSE_PART),
        (crate::t("ChangeText_variationMenuItem_Text", "Course Variation"), m::VARIATION),
        (crate::t("ChangeText_courseLengthMenuItem_Text", "Course Length"), m::COURSE_LENGTH),
        (crate::t("ChangeText_courseClimbMenuItem_Text", "Course Climb"), m::COURSE_CLIMB),
        (crate::t("ChangeText_classListMenuItem_Text", "Class List"), m::CLASS_LIST),
        (crate::t("ChangeText_printScaleMenuItem_Text", "Print Scale"), m::PRINT_SCALE),
        (crate::t("ChangeText_relayTeamMenuItem_Text", "Relay Team"), m::RELAY_TEAM),
        (crate::t("ChangeText_relayLegMenuItem_Text", "Relay Leg"), m::RELAY_LEG),
        (crate::t("ChangeText_fileNameMenuItem_Text", "File Name"), m::FILE_NAME),
        (crate::t("ChangeText_mapFileNameMenuItem_Text", "Map File Name"), m::MAP_FILE_NAME),
    ]
}

#[derive(Default)]
struct Local {
    fontes: Option<Vec<String>>,
    /// The text for which an expansion was asked, and the expanded one.
    pedido: Option<String>,
    expandido: String,
    expansao: Option<Receiver<(String, String)>>,
    cor_pendente: bool,
    /// The position of the cursor of the main text box, in characters.
    cursor: usize,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut TextPropertiesDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if est.local::<Local>().cor_pendente && est.ocupado() {
        if let Some(cor) = color_chooser::resultado(ui, est) {
            vm.color = Some(cor);
        }
        if !est.ocupado() {
            est.local::<Local>().cor_pendente = false;
        }
    }
    let ocupado = est.ocupado();
    // The expansion of the macros of the sample, on a helper thread.
    {
        let local = est.local::<Local>();
        if local.fontes.is_none() {
            local.fontes = Some(TextPropertiesDialogViewModel::font_names(&pp_skia::SkiaFontLoader));
            local.expandido = vm.user_text.clone();
        }
        if let Some(rx) = &local.expansao {
            match rx.try_recv() {
                Ok((texto, expandido)) => {
                    if texto == vm.user_text {
                        local.expandido = expandido;
                    }
                    local.expansao = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => local.expansao = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
                }
            }
        }
        if local.expansao.is_none() && local.pedido.as_deref() != Some(vm.user_text.as_str()) {
            local.pedido = Some(vm.user_text.clone());
            if vm.controller.is_some() {
                let (copia, texto, servico) = (vm.clone(), vm.user_text.clone(), Arc::clone(srv));
                let (envio, rececao) = channel();
                std::thread::spawn(move || {
                    let expandido = copia.expand_text(&texto);
                    let _ = envio.send((texto, expandido));
                    servico.acordar();
                });
                local.expansao = Some(rececao);
            } else {
                local.expandido = vm.user_text.clone();
            }
        }
    }

    let titulo = if vm.dialog_title.is_empty() { "Text Properties".to_string() } else { vm.dialog_title.clone() };
    cabecalho(ui, &titulo, 410.0);
    ui.add(egui::Label::new(vm.usage_text.replace("\r\n", "\n")).wrap());
    ui.add_space(6.0);
    ui.add_enabled_ui(!ocupado, |ui| {
        super::grupo(ui, crate::t("AddCourse_descKindCombo_Items1", "Text"), |ui| {
            ui.set_min_width(450.0);
            let id = ui.make_persistent_id("textBoxMain");
            let r = ui.add(egui::TextEdit::singleline(&mut vm.user_text).id(id).desired_width(440.0));
            pp_ui::controlos::anotar(ui, "campo:textBoxMain", r.rect);
            if let Some(estado) = egui::text_edit::TextEditState::load(ui.ctx(), id)
                && let Some(c) = estado.cursor.char_range()
            {
                est.local::<Local>().cursor = c.primary.index.into();
            }
            if vm.allow_special_text_insert {
                let inserir = crate::t("ChangeText_insertSpecialButton_Text", "Insert Special Text");
                let menu = ui.menu_button(format!("{inserir}  v"), |ui| {
                    for (nome, macro_) in MACROS() {
                        let item = ui.button(nome);
                        pp_ui::controlos::anotar(ui, nome, item.rect);
                        if item.clicked() {
                            let pos = est.local::<Local>().cursor.min(vm.user_text.chars().count());
                            let byte = vm.user_text.char_indices().nth(pos).map_or(vm.user_text.len(), |(b, _)| b);
                            vm.user_text.insert_str(byte, macro_);
                            est.local::<Local>().cursor = pos + macro_.chars().count();
                            let mut e = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                            e.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(
                                pos + macro_.chars().count(),
                            ))));
                            e.store(ui.ctx(), id);
                            ui.memory_mut(|mem| mem.request_focus(id));
                            ui.close();
                        }
                    }
                });
                pp_ui::controlos::anotar(ui, inserir, menu.response.rect);
            }
        });
        ui.add_space(6.0);
        super::grupo(ui, crate::t("AddCourse_groupBox1_Text", "Appearance"), |ui| {
            ui.set_min_width(450.0);
            ui.horizontal_top(|ui| {
                ui.label(crate::t("ChangeText_label1_Text", "Font:"));
                let fontes = est.local::<Local>().fontes.clone().unwrap_or_default();
                ui.vertical(|ui| {
                    ScrollArea::vertical()
                        .id_salt("listBoxFonts")
                        .max_width(200.0)
                        .max_height(110.0)
                        .min_scrolled_height(110.0)
                        .show(ui, |ui| {
                            ui.set_width(180.0);
                            for f in &fontes {
                                let escolhida = vm.font_name == *f;
                                let r = item_lista(ui, escolhida, f, 0.0);
                                if r.clicked() {
                                    vm.font_name = f.clone();
                                }
                                if escolhida && !est.iniciado {
                                    r.scroll_to_me(None);
                                }
                            }
                        })
                });
                ui.vertical(|ui| {
                    caixa_marcar(ui, &mut vm.font_bold, crate::t("ChangeText_checkBoxBold_Text", "Bold"));
                    caixa_marcar(ui, &mut vm.font_italic, crate::t("ChangeText_checkBoxItalic_Text", "Italic"));
                });
            });
            est.iniciado = true;
            ui.add_space(4.0);
            egui::Grid::new("grelhaAspeto").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label(crate::t("ChangeText_label2_Text", "Color:"));
                let roxo = vm.purple_color;
                if let Some(inicio) = pp_ui::cor::desenhar(ui, "corTexto", &mut vm.color, roxo) {
                    est.local::<Local>().cor_pendente = true;
                    color_chooser::abrir(est, srv, inicio);
                }
                ui.end_row();
                ui.label(crate::t("ChangeText_label3_Text", "Size:"));
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(vm.is_font_size_enabled(), |ui| {
                        let campo = campo_decimal(&mut vm.font_size, 2).min_decimals(1).range(0.1..=1000.0).speed(0.1);
                        let r = ui.add(campo);
                        anotar(ui, "campo:upDownFontSize", r.rect);
                        ui.label(crate::t("ChangeText_labelFontSizeMm_Text", "mm"));
                    });
                });
                caixa_marcar(
                    ui,
                    &mut vm.font_size_automatic,
                    crate::t("ChangeText_checkBoxAutoFontSize_Text", "Automatic"),
                );
                ui.end_row();
            });
        });
    });
    ui.add_space(6.0);
    let fim =
        rodape(ui, &vm.help_topic.clone(), crate::t("AboutForm_okButton_Text", "OK"), vm.is_ok_enabled() && !ocupado);
    ui.add_space(6.0);
    super::grupo(ui, crate::t("ChangeText_groupBox2_Text", "Sample"), |ui| {
        ui.set_min_width(450.0);
        let mut desenho = vm.clone();
        desenho.controller = None;
        desenho.user_text = est.local::<Local>().expandido.clone();
        let chave = format!(
            "{}|{}|{}|{}|{:?}|{}|{}",
            desenho.user_text,
            desenho.font_name,
            desenho.font_bold,
            desenho.font_italic,
            desenho.color,
            desenho.font_size,
            desenho.font_size_automatic
        );
        amostra::mostrar(ui, est, "texto", vec2(440.0, 60.0), &chave, |alvo| {
            // `DrawSample(target, regionWidth, regionHeight)`: the region is 10 mm tall.
            let largura = 10.0 * 440.0 / 60.0;
            desenho.draw_sample(alvo, &SkiaTextMetrics, largura, 10.0)
        });
    });
    if ocupado { None } else { fim }
}
