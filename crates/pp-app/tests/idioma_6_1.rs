//! Batch 6.1: the language of the interface. One test (the language is state of the whole process, as the current
//! culture is): the list of the languages, the choice saved to the settings and read back at the next start, the
//! language of the system on the first run, and the text of a menu and of a dialog in the chosen language.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use pp_app::app::PurplePenApp;
use pp_app::menus::{self, MENU_PRINCIPAL};
use pp_app::nucleo::Instantaneo;
use pp_app::servicos::{self, Configuracao, Idioma, escolher_idioma, iniciar_idioma};
use pp_app_core::dialogs::SwitchLanguageDialogViewModel;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::services::{DialogService, UiLanguage};
use pp_core::textos;
use pp_core::user_settings::UserSettings;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The text of the first item of the "Create" menu ("Descriptions...") as the menu draws it.
fn texto_do_primeiro_item_de_criar(inst: &Instantaneo) -> String {
    // The generated tables: the first submenu with an item whose key is the one of `CreateDescriptionPdfCommand`.
    fn procurar(lista: &[menus::Entrada], inst: &Instantaneo) -> Option<String> {
        for e in lista {
            match e {
                menus::Entrada::Item(i) if i.comando == "CreateDescriptionPdfCommand" => {
                    return Some(menus::texto(i.titulo, inst));
                }
                menus::Entrada::Sub { filhos, .. } => {
                    if let Some(t) = procurar(filhos, inst) {
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
        None
    }
    procurar(MENU_PRINCIPAL, inst).expect("the item of the descriptions is in the menu")
}

#[test]
fn the_language_is_chosen_saved_read_back_and_applied_to_menus_and_dialogs() {
    let pasta = std::env::temp_dir().join("pp-app-testes-6-1");
    let _ = std::fs::remove_file(pasta.join("PurplePenSettings.json"));
    std::fs::create_dir_all(&pasta).unwrap();
    let cfg = Configuracao {
        pasta_fontes: raiz().join("assets/fonts"),
        ficheiro_definicoes: pasta.join("PurplePenSettings.json"),
        pasta_programa: pasta.join("programa"),
    };
    cfg.iniciar().unwrap();

    // The dialog offers English and the languages of the tables, with their names, sorted by name.
    let lista = SwitchLanguageDialogViewModel::create_languages_of_texts();
    let codigos: Vec<&str> = lista.iter().map(|i| i.code.as_str()).collect();
    assert_eq!(lista.len(), 33, "English and 32 languages");
    for esperado in ["en", "en-GB", "pt", "pt-BR", "de", "ja", "vec", "zh-TW"] {
        assert!(codigos.contains(&esperado), "{esperado} is offered");
    }
    assert!(!codigos.contains(&""), "the neutral language is offered as English (en)");
    assert_eq!(lista.iter().find(|i| i.code == "de").unwrap().display_name, "Deutsch");

    // The program starts in English; the window of the test and its services.
    assert_eq!(textos::idioma_atual(), "en");
    let ctx = egui::Context::default();
    pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
    pp_ui::controlos::observar(&ctx, true);
    let mut app = PurplePenApp::new(&ctx, cfg, None);
    let vm = MainWindowViewModel::new(servicos::servicos(&app.dialogos, &app.tema), "en-US").unwrap();
    let inst = Instantaneo::de(&vm);
    assert_eq!(texto_do_primeiro_item_de_criar(&inst), "Descriptions...");

    // The user chooses German: the service applies it, saves it and wakes the interface.
    let servico = Idioma::global();
    servico.set_language_code("de");
    assert_eq!(servico.language_code(), "de");
    assert!(servico.tomar_mudanca(), "the interface is told that the language changed");
    assert!(!servico.tomar_mudanca(), "once");
    assert_eq!(UserSettings::current().ui_language.as_deref(), Some("de"), "the choice is in the settings");
    assert_eq!(texto_do_primeiro_item_de_criar(&inst), "Postenbeschreibungen...", "a text of the menu");

    // The dialog in German: its Cancel button.
    let r = |app: &mut PurplePenApp, eventos: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))),
            events: eventos,
            ..Default::default()
        };
        let mut saida = ctx.run_ui(input, |ui| app.frame(ui));
        saida.textures_delta.clear();
    };
    let dialogos = Arc::clone(&app.dialogos);
    let h = std::thread::spawn(move || {
        let mut vm =
            SwitchLanguageDialogViewModel::new("en", SwitchLanguageDialogViewModel::create_languages_of_texts());
        let ok = dialogos.show_dialog(&mut vm);
        (ok, vm)
    });
    let t0 = Instant::now();
    while !app.dialogos.ha_pedido() {
        assert!(t0.elapsed() < Duration::from_secs(20), "the dialog was not requested");
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..3 {
        r(&mut app, Vec::new());
    }
    assert!(pp_ui::controlos::rect_de(&ctx, "Abbrechen").is_some(), "the Cancel button of the dialog is in German");
    assert!(pp_ui::controlos::rect_de(&ctx, "Cancel").is_none());
    // Cancel it.
    let p = pp_ui::controlos::rect_de(&ctx, "Abbrechen").unwrap().center();
    r(&mut app, vec![Event::PointerMoved(p)]);
    for pressed in [true, false] {
        r(
            &mut app,
            vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }],
        );
    }
    let t0 = Instant::now();
    while !h.is_finished() {
        assert!(t0.elapsed() < Duration::from_secs(30), "the dialog did not close");
        r(&mut app, Vec::new());
        std::thread::sleep(Duration::from_millis(5));
    }
    let (ok, _) = h.join().unwrap();
    assert!(!ok);

    // The next start reads the language from the settings (`InitUILanguage`).
    textos::definir_idioma("en");
    iniciar_idioma();
    assert_eq!(textos::idioma_atual(), "de");

    // The first run (no language in the settings): the language of the system, if there are texts for it, and it is
    // not saved.
    UserSettings::with_current(|s| s.ui_language = None);
    assert_eq!(escolher_idioma("pt-PT").as_deref(), Some("pt-PT"), "pt-PT falls to pt");
    assert_eq!(escolher_idioma("de_DE.UTF-8").as_deref(), Some("de-DE"));
    assert_eq!(escolher_idioma("pt_BR").as_deref(), Some("pt-BR"));
    assert_eq!(escolher_idioma("xx-YY"), None, "no texts: English");
    assert_eq!(escolher_idioma("C"), None);
    assert_eq!(UserSettings::current().ui_language, None);

    textos::definir_idioma("en");
}

/// The culture follows the language: Portuguese gives A4 and millimetres, English without a region inches.
#[test]
fn a_cultura_segue_o_idioma() {
    use pp_app::servicos::cultura_de;
    assert_eq!(cultura_de("pt", None), "pt-PT");
    assert_eq!(cultura_de("pt-PT", Some("en_US.UTF-8")), "pt-PT");
    assert_eq!(cultura_de("pt-BR", None), "pt-BR");
    assert_eq!(cultura_de("en", None), "en-US");
    assert_eq!(cultura_de("", Some("C")), "en-US");
    assert_eq!(cultura_de("en", Some("en_GB.UTF-8")), "en-GB");
    assert_eq!(cultura_de("de", Some("pt_PT.UTF-8")), "de-DE");
    assert!(pp_core::util::is_current_culture_metric(&cultura_de("pt", None)).unwrap());
    assert!(!pp_core::util::is_current_culture_metric(&cultura_de("en", None)).unwrap());
}

/// The country of the system decides between A4 and Letter, millimetres and inches, whatever the language; the decimal
/// separator stays the one of the language.
#[test]
fn o_pais_do_sistema_decide_as_medidas() {
    use pp_app::servicos::{cultura_com_regiao, regiao_de};
    let metrica = |c: &str| pp_core::util::is_current_culture_metric(c).unwrap();
    let ingles = cultura_com_regiao("en", Some("pt-PT"), Some("PT"));
    assert_eq!(ingles, "en-PT");
    assert!(metrica(&ingles));
    assert_eq!(pp_core::reports::decimal_separator(&ingles), ".");
    assert_eq!(cultura_com_regiao("en-US", Some("en-US"), Some("PT")), "en-PT", "Windows in English, in Portugal");
    assert!(!metrica(&cultura_com_regiao("en", None, Some("US"))));
    assert!(!metrica(&cultura_com_regiao("pt", None, Some("US"))));
    assert_eq!(cultura_com_regiao("pt", None, None), "pt-PT", "no country: the one of the language");

    for (nome, regiao) in [
        ("PT", Some("PT")),
        (" pt-PT\r", Some("PT")),
        ("en_PT.UTF-8", Some("PT")),
        ("en_PT@calendar=gregorian", Some("PT")),
        ("zh-Hans-CN", Some("CN")),
        ("pt", None),
        ("C.UTF-8", None),
        ("C", None),
        ("", None),
    ] {
        assert_eq!(regiao_de(nome).as_deref(), regiao, "{nome:?}");
    }
}
