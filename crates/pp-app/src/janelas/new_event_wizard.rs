//! `NewEventWizard` and its nine pages (`Wizard/NewEvent*Page.axaml`): title, map file, bitmap or PDF scale, print scale,
//! paper size, folder of the event file, standards, numbering of the controls and the final page. The shell has the title
//! of the page, the page, and the buttons Back, Next (Finish on the last page) and Cancel. "Choose map file..." opens a
//! file chooser and validates the file, so it runs on a helper thread ([`super::lancar`]); "Choose Folder..." is a small
//! chooser of folders drawn in the place of the page (the folder picker of C# belongs to the platform).

use super::pasta::SeletorPasta;
use super::{Estado, combo_editavel, lancar, metrico, receber};
use crate::dialogos::{ServicoDialogos, sem_tecla};
use egui::{Align, Key, Layout, RichText, Ui};
use pp_app_core::dialogs::support::float_to_string;
use pp_app_core::dialogs::{NewEventWizardViewModel, WizardPage};
use pp_core::core_map_util::MapFileValidator;
use pp_ui::controlos::{EstiloBotao, botao, botao_ajuda, botao_opcao, caixa_marcar, campo_leitura, campo_texto};
use pp_ui::papel::{Papel, desenhar as papel};
use std::sync::Arc;

#[derive(Default)]
struct Local {
    pastas: Option<SeletorPasta>,
}

/// `NewEventWizardViewModel` title of each page (`labelTitle_Text`).
fn titulo(pagina: WizardPage) -> &'static str {
    match pagina {
        WizardPage::Title => crate::t("NewEventTitle_labelTitle_Text", "Event Title"),
        WizardPage::MapFile => crate::t("NewEventMapFile_labelTitle_Text", "Map File"),
        WizardPage::BitmapScale => crate::t("NewEventBitmapScale_labelTitle_Text", "Bitmap Resolution"),
        WizardPage::PrintScale => crate::t("NewEventPrintScale_labelTitle_Text", "Print Scale"),
        WizardPage::PaperSize => crate::t("NewEventPaperSize_labelTitle_Text", "Paper Size"),
        WizardPage::Directory => crate::t("NewEventDirectory_labelTitle_Text", "Event File Location"),
        WizardPage::Standards => crate::t("NewEventStandards_labelTitle_Text", "IOF Standards"),
        WizardPage::Numbering => crate::t("NewEventNumbering_labelTitle_Text", "Control Numbering"),
        WizardPage::Final => crate::t("NewEventFinal_labelTitle_Text", "Create Event"),
    }
}

fn paragrafo(ui: &mut Ui, texto: &str) {
    ui.add(egui::Label::new(texto.replace("\r\n", "\n")).wrap());
}

/// An error of a page, after its icon: it wraps (a horizontal layout does not wrap its texts by itself, and a message
/// with a long path made the wizard wider than the window).
fn mensagem_de_erro(ui: &mut Ui, mensagem: &str) {
    ui.add_space(10.0);
    ui.horizontal_top(|ui| {
        pp_ui::icones::mostrar(ui, pp_ui::icones::Icone::Erro, 24.0, true);
        let texto = RichText::new(mensagem.replace("\r\n", "\n")).color(ui.visuals().error_fg_color);
        ui.add(egui::Label::new(texto).wrap());
    });
}

/// The view; `Some(true)` when the event was created (Finish), `Some(false)` for Cancel.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut NewEventWizardViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    if let Some((novo, ())) = receber::<NewEventWizardViewModel, ()>(ui, est) {
        *vm = novo;
    }
    // Hook of the gallery (like `PROTO_COMANDO`): `PROTO_ASSISTENTE_PAGINA=n` opens the wizard on its page `n` (0 is the
    // title), with a title and the map of `PROTO_ASSISTENTE_MAPA` already chosen and the pages before it gone through.
    if !est.iniciado {
        est.iniciado = true;
        if let Some(n) = crate::gancho("PROTO_ASSISTENTE_PAGINA").and_then(|s| s.parse::<usize>().ok()) {
            vm.title_text = "Gallery Event".to_string();
            if let Some(mapa) = crate::gancho("PROTO_ASSISTENTE_MAPA") {
                vm.map_file_name = mapa;
                vm.validate_map_file(&MapFileValidator::new(crate::servicos::servicos_mapa()));
            }
            if let Some(pasta) = crate::gancho("PROTO_ASSISTENTE_PASTA") {
                vm.use_map_directory = false;
                vm.use_other_folder = true;
                vm.directory_name = pasta;
            }
            for _ in 0..n {
                if vm.can_proceed() {
                    vm.next();
                }
            }
        }
    }
    let ocupado = est.ocupado();
    // Narrower than in C# (560 pixels) only when the window is.
    let largura = super::largura_disponivel(ui).min(560.0);
    ui.set_min_size(egui::vec2(largura, 380.0));
    ui.set_max_width(largura);
    // The title of the page.
    ui.label(RichText::new(titulo(vm.current_page)).size(18.0).strong());
    ui.separator();
    ui.add_space(4.0);
    let pagina = vm.current_page;
    let a_escolher_pasta = est.local::<Local>().pastas.is_some();
    egui::Frame::NONE.show(ui, |ui| {
        ui.set_min_height(240.0);
        ui.add_enabled_ui(!ocupado, |ui| {
            if a_escolher_pasta {
                pasta(ui, vm, est);
                return;
            }
            match pagina {
                WizardPage::Title => titulo_do_evento(ui, vm),
                WizardPage::MapFile => ficheiro_do_mapa(ui, vm, est, srv),
                WizardPage::BitmapScale => escala_da_imagem(ui, vm),
                WizardPage::PrintScale => escala_de_impressao(ui, vm),
                WizardPage::PaperSize => tamanho_do_papel(ui, vm),
                WizardPage::Directory => diretoria(ui, vm, est),
                WizardPage::Standards => normas(ui, vm),
                WizardPage::Numbering => numeracao(ui, vm),
                WizardPage::Final => final_(ui, vm),
            }
        });
    });
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(6.0);
    let mut seguinte = false;
    let mut cancelar = false;
    super::rodape_livre(ui, |ui| {
        ui.horizontal(|ui| {
            if botao_ajuda(ui).clicked() {
                crate::servicos::abrir_url("http://help.purple-pen.org/CreatingNewEvent.htm");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!ocupado && !a_escolher_pasta, |ui| {
                    if botao(ui, crate::t("CancelButton", "Cancel"), EstiloBotao::Normal).clicked() {
                        cancelar = true;
                    }
                    ui.add_enabled_ui(vm.can_proceed(), |ui| {
                        let texto = if vm.is_last_page() {
                            sem_tecla("NewEventWizard_finishButton_Text", "_Finish")
                        } else {
                            sem_tecla("NewEventWizard_nextButton_Text", "_Next >")
                        };
                        if botao(ui, &texto, EstiloBotao::Primario).clicked() {
                            seguinte = true;
                        }
                    });
                    ui.add_enabled_ui(vm.can_go_back(), |ui| {
                        let texto = sem_tecla("NewEventWizard_backButton_Text", "< _Back");
                        if botao(ui, &texto, EstiloBotao::Normal).clicked() {
                            vm.back();
                        }
                    });
                });
            });
        });
    });
    if !ocupado && !a_escolher_pasta {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            cancelar = true;
        } else if vm.can_proceed()
            && !pp_ui::controlos::enter_reservado(ui.ctx())
            && ui.input(|i| i.key_pressed(Key::Enter))
        {
            seguinte = true;
        }
    }
    if cancelar {
        vm.cancel();
    } else if seguinte {
        vm.next();
    }
    vm.close_requested.take()
}

fn titulo_do_evento(ui: &mut Ui, vm: &mut NewEventWizardViewModel) {
    paragrafo(
        ui,
        crate::t(
            "NewEventTitle_newEventTitleLabel_Text",
            "The event title will be displayed on the first line of every control description sheet. It is also used \
             as the file name for storing your event on disk.\n\nTo fit on the description sheet, it should be less \
             than 25 characters in length. Examples of good event titles are \"US Champs Day 1\" or \"Riverview Park, \
             4/12/06\".",
        ),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(crate::t("NewEventTitle_eventTitleLabel_Text", "Event Title:"));
        let largura = ui.available_width().clamp(80.0, 320.0);
        campo_texto(ui, "titleText", &mut vm.title_text, largura, "");
    });
}

fn ficheiro_do_mapa(ui: &mut Ui, vm: &mut NewEventWizardViewModel, est: &mut Estado, srv: &Arc<ServicoDialogos>) {
    paragrafo(
        ui,
        crate::t(
            "NewEventMapFile_newEventMapFileLabel_Text",
            "In order to design your courses, you must select the map file you will be using. Typically this is an \
             OCAD or OpenOrienteering Mapper file (although PDFs and image files like JPEGs can be used instead). \
             Click the \"Choose...\" button to select a map file.",
        ),
    );
    ui.add_space(8.0);
    let escolher = sem_tecla("NewEventMapFile_chooseMapFileButton_Text", "_Choose map file...");
    if botao(ui, &escolher, EstiloBotao::Normal).clicked() {
        lancar(est, srv, vm, |copia, servico| {
            copia.choose_map_file(servico, &MapFileValidator::new(crate::servicos::servicos_mapa()));
        });
    }
    if vm.show_map_info() {
        ui.add_space(10.0);
        super::grupo(ui, crate::t("NewEventMapFile_mapFileDisplay_Text", "Selected Map File"), |ui| {
            let largura = ui.available_width().min(500.0);
            campo_leitura(ui, &vm.map_file_name, largura);
        });
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            pp_ui::icones::mostrar(ui, pp_ui::icones::Icone::Informacao, 24.0, true);
            ui.add(
                egui::Label::new(crate::t(
                    "NewEventMapFile_infoMessage_Text",
                    "The map file was successfully loaded. If you send your Purple Pen file to someone else, they must \
                     have the map file also.",
                ))
                .wrap(),
            );
        });
    }
    if vm.has_map_error() {
        mensagem_de_erro(ui, &vm.map_error_message);
    }
}

fn escala_da_imagem(ui: &mut Ui, vm: &mut NewEventWizardViewModel) {
    if vm.show_dpi_row() {
        paragrafo(
            ui,
            crate::t(
                "NewEventBitmapScale_bitmapScaleLabel_Text",
                "When using an image file as a map, you must specify the resolution of the image and the map scale. \
                 \n\nThe resolution of the image indicates how may pixels or dots are in the image for each inch on \
                 the paper map; usually termed dots per inch or \"dpi\".\n\nThe scale of the map indicates the \
                 relationship between the paper map and the real world.\n",
            ),
        );
    } else {
        paragrafo(
            ui,
            crate::t(
                "NewEventBitmapScale_pdfScaleLabel_Text",
                "When using an PDF file as a map, you must specify the map scale. \n\nThe scale of the map indicates \
                 the relationship between the paper map and the real world.\n",
            ),
        );
    }
    ui.add_space(6.0);
    if vm.show_dpi_row() {
        ui.horizontal(|ui| {
            ui.label(crate::t("NewEventBitmapScale_resolutionLabel_Text", "Image resolution:"));
            campo_texto(ui, "dpiText", &mut vm.dpi_text, 80.0, "");
            ui.label(crate::t("ChangeMapFile_labelDpi2_Text", "dots per inch"));
        });
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(crate::t("NewEventBitmapScale_mapScaleLabel_Text", "Map scale:"));
        ui.label(crate::t("NewEventBitmapScale_oneToPrefixLabel_Text", "1:"));
        campo_texto(ui, "scaleText", &mut vm.scale_text, 100.0, "");
    });
}

fn escala_de_impressao(ui: &mut Ui, vm: &mut NewEventWizardViewModel) {
    paragrafo(
        ui,
        crate::t(
            "NewEventPrintScale_newEventPrintScaleLabel_Text",
            "What scale will you be using to print your courses? In most cases, you will want to use the existing \
             scale of the map.\n\n",
        ),
    );
    egui::Grid::new("grelhaEscalaImpressao").num_columns(3).spacing([8.0, 8.0]).show(ui, |ui| {
        ui.label(crate::t("NewEventPrintScale_mapScaleLabel_Text", "Map scale:"));
        ui.label(crate::t("NewEventBitmapScale_oneToPrefixLabel_Text", "1:"));
        ui.label(vm.map_scale_display());
        ui.end_row();
        ui.label(sem_tecla("NewEventPrintScale_defaultPrintScaleLabel_Text", "Default _printing scale:"));
        ui.label(crate::t("NewEventBitmapScale_oneToPrefixLabel_Text", "1:"));
        let itens: Vec<String> = vm.print_scales.iter().map(|e| float_to_string(*e)).collect();
        combo_editavel(ui, "printScaleCombo", &mut vm.print_scale_text, &itens, 120.0);
        ui.end_row();
    });
    ui.add_space(8.0);
    paragrafo(
        ui,
        crate::t(
            "NewEventPrintScale_changeLaterLabel_Text",
            "(You can change the printing scale later for any course by choosing Course/Properties.)",
        ),
    );
}

fn tamanho_do_papel(ui: &mut Ui, vm: &mut NewEventWizardViewModel) {
    paragrafo(
        ui,
        crate::t(
            "NewEventPaperSize_newEventPaperSizeLabel_Text",
            "Enter the size and orientation of the paper that you will use to print your map.",
        ),
    );
    ui.add_space(8.0);
    papel(
        ui,
        "paperSize",
        metrico(),
        &mut Papel {
            largura: &mut vm.paper_width,
            altura: &mut vm.paper_height,
            margem: &mut vm.paper_margin,
            paisagem: &mut vm.paper_landscape,
            margens: None,
        },
    );
    ui.add_space(8.0);
    paragrafo(
        ui,
        crate::t("NewEventPaperSize_changeLaterLabel_Text", "You can change this later with File/Set Print Area."),
    );
}

fn diretoria(ui: &mut Ui, vm: &mut NewEventWizardViewModel, est: &mut Estado) {
    paragrafo(
        ui,
        crate::t(
            "NewEventDirectory_newEventDirectoryLabel_Text",
            "What folder (directory) do you want to save your course event file in?",
        ),
    );
    ui.add_space(8.0);
    if botao_opcao(
        ui,
        vm.use_map_directory,
        crate::t("NewEventDirectory_useMapDirectory_Text", "In the same folder as the map file."),
    )
    .clicked()
    {
        vm.use_map_directory = true;
        vm.use_other_folder = false;
    }
    if botao_opcao(
        ui,
        vm.use_other_folder,
        crate::t("NewEventDirectory_useOtherFolder_Text", "In another folder I choose."),
    )
    .clicked()
    {
        vm.use_map_directory = false;
        vm.use_other_folder = true;
    }
    ui.add_space(6.0);
    ui.add_enabled_ui(vm.use_other_folder, |ui| {
        if botao(ui, crate::t("NewEventDirectory_chooseFolder_Text", "Choose Folder..."), EstiloBotao::Normal).clicked()
        {
            est.local::<Local>().pastas = Some(SeletorPasta::novo(&vm.directory_name));
        }
    });
    if vm.show_directory_name() {
        ui.add_space(8.0);
        super::grupo(ui, crate::t("NewEventDirectory_directoryDisplay_Text", "Selected Folder"), |ui| {
            let largura = ui.available_width().min(500.0);
            campo_leitura(ui, &vm.directory_name, largura);
        });
    }
}

/// The folder chooser, drawn in the place of the page.
fn pasta(ui: &mut Ui, vm: &mut NewEventWizardViewModel, est: &mut Estado) {
    let mut fim = None;
    if let Some(s) = est.local::<Local>().pastas.as_mut() {
        let pedido =
            crate::t("NewEventDirectory_folderBrowserDialog_Description", "Select the folder for your event file");
        fim = s.desenhar(ui, pedido);
    }
    if let Some(r) = fim {
        if let Some(p) = r {
            vm.directory_name = p;
        }
        est.local::<Local>().pastas = None;
    }
}

fn normas(ui: &mut Ui, vm: &mut NewEventWizardViewModel) {
    paragrafo(
        ui,
        crate::t(
            "NewEventStandards_labelStandardsIntro_Text",
            "Which versions of IOF standards would you like Purple Pen to follow?",
        ),
    );
    ui.add_space(8.0);
    ui.columns(2, |colunas| {
        super::grupo(
            &mut colunas[0],
            crate::t("NewEventStandards_groupBoxMapStandard_Text", "IOF Map Standard"),
            |ui| {
                if botao_opcao(
                    ui,
                    vm.is_map_2000,
                    crate::t("NewEventStandards_radioButtonMap2000_Text", "ISOM 2000 / ISSOM 2007"),
                )
                .clicked()
                {
                    (vm.is_map_2000, vm.is_map_2017, vm.is_map_spr_2019) = (true, false, false);
                }
                if botao_opcao(ui, vm.is_map_2017, crate::t("NewEventStandards_radioButtonMap2017_Text", "ISOM 2017"))
                    .clicked()
                {
                    (vm.is_map_2000, vm.is_map_2017, vm.is_map_spr_2019) = (false, true, false);
                }
                if botao_opcao(
                    ui,
                    vm.is_map_spr_2019,
                    crate::t("NewEventStandards_radioButtonMapSpr2019_Text", "ISSprOM 2019"),
                )
                .clicked()
                {
                    (vm.is_map_2000, vm.is_map_2017, vm.is_map_spr_2019) = (false, false, true);
                }
            },
        );
        super::grupo(
            &mut colunas[1],
            crate::t("NewEventStandards_groupBoxDescriptionStandard_Text", "IOF Description Standard"),
            |ui| {
                if botao_opcao(
                    ui,
                    vm.is_descriptions_2004,
                    crate::t("NewEventStandards_radioButtonDescriptions2004_Text", "Descriptions 2004"),
                )
                .clicked()
                {
                    (vm.is_descriptions_2004, vm.is_descriptions_2018) = (true, false);
                }
                if botao_opcao(
                    ui,
                    vm.is_descriptions_2018,
                    crate::t("NewEventStandards_radioButtonDescriptions2018_Text", "Descriptions 2018 or 2024"),
                )
                .clicked()
                {
                    (vm.is_descriptions_2004, vm.is_descriptions_2018) = (false, true);
                }
            },
        );
    });
    ui.add_space(8.0);
    paragrafo(
        ui,
        crate::t(
            "NewEventStandards_changeLaterLabel_Text",
            "(These settings can be changed later using Event/IOF Standards)",
        ),
    );
}

fn numeracao(ui: &mut Ui, vm: &mut NewEventWizardViewModel) {
    paragrafo(
        ui,
        crate::t(
            "NewEventNumbering_newEventNumberingLabel_Text",
            "Newly created controls are automatically numbered. Please choose the starting control number to use.",
        ),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(crate::t("AutoNumbering_startingCodeLabel_Text", "Starting code:"));
        let r = ui.add(egui::DragValue::new(&mut vm.first_code).range(31..=999));
        pp_ui::controlos::anotar(ui, "campo:firstCode", r.rect);
    });
    ui.add_space(6.0);
    caixa_marcar(
        ui,
        &mut vm.disallow_invertible_codes,
        crate::t(
            "AutoNumbering_disallowInvertibleCheckBox_Text",
            "Disallow codes that could be read upside-down (e.g., \"68\"/\"89\")",
        ),
    );
    ui.add_space(8.0);
    paragrafo(
        ui,
        crate::t(
            "NewEventNumbering_changeLaterLabel_Text",
            "(This setting can be changed later using Event/Automatic Numbering)",
        ),
    );
}

fn final_(ui: &mut Ui, vm: &mut NewEventWizardViewModel) {
    paragrafo(
        ui,
        crate::t(
            "NewEventFinal_newEventFinalLabel_Text",
            "Click \"Finish\" to create your new event. Your event file will be saved as:",
        ),
    );
    ui.add_space(6.0);
    let largura = ui.available_width().min(520.0);
    campo_leitura(ui, &vm.final_event_path, largura);
    ui.add_space(8.0);
    paragrafo(
        ui,
        crate::t(
            "NewEventFinal_afterEventCreatedLabel_Text",
            "After your event is created, select \"New Course...\" from the Course menu to create one or more courses.",
        ),
    );
    if vm.has_final_error {
        mensagem_de_erro(ui, &vm.final_error_message);
    }
}
