//! `CustomSymbolTextDialog` ("Customize Description Text"): the language of the textual descriptions, the list of the
//! symbols with their images and the standard or customized text of the selected one. "Change text..." opens
//! `EnterSymbolTextDialog`, so it runs on a helper thread ([`super::lancar`]).

use super::{Estado, cabecalho, lancar, receber, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{RichText, ScrollArea, Ui, vec2};
use pp_app_core::dialogs::CustomSymbolTextDialogViewModel;
use pp_ui::controlos::{EstiloBotao, botao, caixa_marcar, campo_texto};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
struct Local {
    imagens: HashMap<String, Option<egui::TextureHandle>>,
}

/// The view; `Some(ok)` when the dialog closes. OK keeps the edits that are in progress (`CommitCurrentEdits`).
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CustomSymbolTextDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if let Some((novo, ())) = receber::<CustomSymbolTextDialogViewModel, ()>(ui, est) {
        *vm = novo;
    }
    let ocupado = est.ocupado();
    cabecalho(ui, crate::t("CommandNameText_SetCustomSymbolText", "Customize Description Text"), 620.0);
    ui.add_enabled_ui(!ocupado, |ui| {
        ui.label(crate::t(
            "CustomSymbolText_labelChooseLanguage_Text",
            "Choose the language used for textual control descriptions:",
        ));
        let nomes: Vec<String> = vm.languages().iter().map(|l| l.name.clone()).collect();
        let refs: Vec<&str> = nomes.iter().map(String::as_str).collect();
        let mut i = vm.selected_language().unwrap_or(0);
        if super::combo(ui, "comboBoxLanguage", 222.0, &mut i, &refs) {
            vm.set_selected_language(Some(i));
        }
        if vm.show_customize_controls() {
            caixa_marcar(
                ui,
                &mut vm.use_as_default_language,
                crate::t(
                    "CustomSymbolText_checkBoxDefaultLanguage_Text",
                    "Make this the default language for new events",
                ),
            );
        }
        ui.label(crate::t(
            "CustomSymbolText_labelCustomizeText_Text",
            "Click on a description symbol to customize the text that is used in textual control descriptions.",
        ));
        ui.add_space(6.0);
        // Side by side; on narrow screens the text panel goes under the list (see `super::LARGURA_EMPILHAR`).
        ui.with_layout(super::disposicao_colunas(ui.ctx(), super::LARGURA_EMPILHAR), |ui| {
            // The list of the symbols, each with its image.
            ui.vertical(|ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("listBoxSymbols")
                        .max_width(260.0)
                        .max_height(250.0)
                        .min_scrolled_height(250.0)
                        .show(ui, |ui| {
                            ui.set_width(250.0);
                            let itens: Vec<(String, String, bool)> =
                                vm.symbols().iter().map(|s| (s.id.clone(), s.name.clone(), s.is_customized)).collect();
                            for (k, (id, nome, personalizado)) in itens.iter().enumerate() {
                                let escolhido = vm.selected_symbol() == Some(k);
                                let textura = {
                                    let local = est.local::<Local>();
                                    if !local.imagens.contains_key(id) {
                                        let imagem =
                                            super::amostra::imagem(ui, id, 44, |alvo| vm.draw_symbol_image(id, alvo));
                                        local.imagens.insert(id.clone(), imagem);
                                    }
                                    local.imagens.get(id).cloned().flatten()
                                };
                                let r = ui
                                    .horizontal(|ui| {
                                        if let Some(t) = &textura {
                                            ui.add(egui::Image::new((t.id(), vec2(22.0, 22.0))));
                                        } else {
                                            ui.add_space(22.0);
                                        }
                                        let texto = if *personalizado {
                                            RichText::new(nome).strong()
                                        } else {
                                            RichText::new(nome)
                                        };
                                        ui.selectable_label(escolhido, texto)
                                    })
                                    .inner;
                                pp_ui::controlos::anotar(ui, nome, r.rect);
                                if r.clicked() {
                                    vm.set_selected_symbol(Some(k));
                                }
                            }
                        });
                })
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(300.0);
                if vm.is_text_customized_for_selected {
                    ui.label(crate::t("CustomSymbolText_labelCustomizedText_Text", "Customized text:"));
                } else {
                    ui.label(crate::t("CustomSymbolText_labelStandardText_Text", "Standard text:"));
                }
                pp_ui::controlos::campo_leitura(ui, &vm.current_text, 290.0);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if vm.show_customize_controls() {
                        ui.add_enabled_ui(vm.reset_enabled, |ui| {
                            if botao(
                                ui,
                                crate::t("CustomSymbolText_buttonDefault_Text", "Reset to standard"),
                                EstiloBotao::Normal,
                            )
                            .clicked()
                            {
                                vm.reset_to_standard();
                            }
                        });
                    }
                    ui.add_enabled_ui(vm.can_change_text(), |ui| {
                        if botao(
                            ui,
                            crate::t("CustomSymbolText_buttonChangeText_Text", "Change text..."),
                            EstiloBotao::Normal,
                        )
                        .clicked()
                        {
                            lancar(est, srv, vm, |copia, servico| {
                                use pp_core::services::DialogService;
                                if let Some(mut enter) = copia.begin_change_text()
                                    && servico.show_dialog(&mut enter)
                                {
                                    copia.end_change_text(&mut enter);
                                }
                            });
                        }
                    });
                });
                if vm.show_customize_controls() {
                    ui.add_enabled_ui(vm.show_key_enabled, |ui| {
                        caixa_marcar(
                            ui,
                            &mut vm.show_key_checked,
                            crate::t(
                                "CustomSymbolText_checkBoxShowKey_Text",
                                "Show meaning below symbolic descriptions",
                            ),
                        );
                    });
                }
                if vm.show_symbol_name_editor() {
                    ui.add_space(4.0);
                    ui.label(crate::t("CustomSymbolText_labelSymbolName_Text", "Symbol name:"));
                    campo_texto(ui, "textBoxSymbolName", &mut vm.symbol_name_text, 290.0, "");
                }
            });
        });
    });
    let fim = rodape(ui, "ControlsCustomizeDescriptionText.htm", crate::t("AboutForm_okButton_Text", "OK"), !ocupado);
    if fim == Some(true) {
        vm.commit_current_edits();
    }
    if ocupado { None } else { fim }
}
