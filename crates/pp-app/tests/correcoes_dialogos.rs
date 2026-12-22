//! The corrections of the dialogs, without window: the message boxes and the errors of the new event wizard wrap and
//! keep their buttons inside the window (JAN-01, JAN-06), the window of the initial screen is larger while a dialog is
//! drawn over it, with the minimum size of each screen (JAN-05, ROB-P09), Esc closes only the folder chooser (JAN-08),
//! the type of a saved file (JAN-02), the texts in the language of the program (JAN-04) and the long paths (JAN-11).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::epaint::Shape;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2, ViewportCommand, vec2};
use pp_app::app::{self, Ecra, PurplePenApp};
use pp_app::dialogos::RespostaAutomatica;
use pp_app::servicos::{self, Configuracao};
use pp_app::{ecra_inicial, janela_principal};
use pp_app_core::dialogs::*;
use pp_app_core::lock_controller;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::controller::CommandStatus;
use pp_core::query_event;
use pp_core::services::DialogService;
use pp_core::textos;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Once};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The language is state of the whole process: each test holds this while it runs.
static SERIE: Mutex<()> = Mutex::new(());

fn idioma(codigo: &str) -> MutexGuard<'static, ()> {
    let guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    textos::definir_idioma(codigo);
    guarda
}

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn iniciar() -> Configuracao {
    static INICIO: Once = Once::new();
    let pasta = std::env::temp_dir().join(format!("pp-app-correcoes-dialogos-{}", std::process::id()));
    let cfg = Configuracao {
        pasta_fontes: raiz().join("assets/fonts"),
        ficheiro_definicoes: pasta.join("PurplePenSettings.json"),
        pasta_programa: pasta.join("programa"),
    };
    INICIO.call_once(|| {
        std::fs::create_dir_all(&pasta).unwrap();
        cfg.iniciar().unwrap();
    });
    cfg
}

/// A fresh folder of a test with a copy of the sample event and its map; the event.
fn evento(nome: &str) -> (PathBuf, String) {
    let p = std::env::temp_dir().join(format!("pp-app-correcoes-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    for f in ["Sample Event.ppen", "SampleMap.ocd"] {
        std::fs::copy(raiz().join("assets/Samples").join(f), p.join(f)).unwrap();
    }
    let ficheiro = p.join("Sample Event.ppen").to_string_lossy().into_owned();
    (p, ficheiro)
}

/// A text drawn in the last frame: the text, its rectangle and the rectangle outside which it is cut.
struct Texto {
    texto: String,
    rect: Rect,
    corte: Rect,
}

fn recolher(forma: &Shape, corte: Rect, textos: &mut Vec<Texto>) {
    match forma {
        Shape::Vec(v) => v.iter().for_each(|f| recolher(f, corte, textos)),
        Shape::Text(t) => {
            textos.push(Texto { texto: t.galley.text().to_string(), rect: forma.visual_bounding_rect(), corte })
        }
        _ => {}
    }
}

/// The program, on the initial screen, in an egui context without window of a given size.
struct Corredor {
    ctx: egui::Context,
    app: PurplePenApp,
    tamanho: Vec2,
    textos: Vec<Texto>,
    comandos: Vec<ViewportCommand>,
}

impl Corredor {
    fn novo(tamanho: Vec2) -> Corredor {
        let cfg = iniciar();
        let ctx = egui::Context::default();
        pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
        pp_ui::controlos::observar(&ctx, true);
        let app = PurplePenApp::new(&ctx, cfg, None);
        Corredor { ctx, app, tamanho, textos: Vec::new(), comandos: Vec::new() }
    }

    fn ecra(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, self.tamanho)
    }

    fn imagem(&mut self, eventos: Vec<Event>) {
        let input = RawInput { screen_rect: Some(self.ecra()), events: eventos, ..Default::default() };
        let app = &mut self.app;
        let mut saida = self.ctx.run_ui(input, |ui| app.frame(ui));
        self.textos.clear();
        for s in &saida.shapes {
            recolher(&s.shape, s.clip_rect, &mut self.textos);
        }
        for v in saida.viewport_output.values() {
            self.comandos.extend(v.commands.iter().cloned());
        }
        saida.textures_delta.clear();
    }

    /// Draws enough frames for a dialog to find its size and for its footer to go to its place.
    fn assentar(&mut self) {
        for _ in 0..10 {
            self.imagem(Vec::new());
        }
    }

    /// Opens a dialog on another thread (as a command of the worker does) and draws until the program shows it.
    fn abrir<T: Send + 'static>(&mut self, vm: T) -> JoinHandle<(bool, T)> {
        let servico = Arc::clone(&self.app.dialogos);
        let h = std::thread::spawn(move || {
            let mut vm = vm;
            let ok = servico.show_dialog(&mut vm);
            (ok, vm)
        });
        let t0 = Instant::now();
        while !self.app.dialogos.ha_pedido() {
            assert!(t0.elapsed() < Duration::from_secs(20), "the dialog was not requested");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.assentar();
        h
    }

    fn terminar<T>(&mut self, h: JoinHandle<(bool, T)>) -> (bool, T) {
        let t0 = Instant::now();
        while !h.is_finished() {
            assert!(t0.elapsed() < Duration::from_secs(60), "the dialog did not close");
            self.imagem(Vec::new());
            std::thread::sleep(Duration::from_millis(5));
        }
        h.join().unwrap()
    }

    /// The rectangle of a control drawn and enabled in a new frame.
    fn rect(&mut self, texto: &str) -> Option<Rect> {
        pp_ui::controlos::esquecer_rect(&self.ctx, texto);
        self.imagem(Vec::new());
        pp_ui::controlos::rect_de(&self.ctx, texto)
    }

    /// The control is drawn whole inside the window.
    fn inteiro(&mut self, texto: &str) -> Rect {
        let rect = self.rect(texto).unwrap_or_else(|| panic!("no enabled control \"{texto}\""));
        assert!(self.ecra().contains_rect(rect), "\"{texto}\" at {rect:?} is outside the window {:?}", self.tamanho);
        rect
    }

    /// The first text of the last frame that contains `parte`.
    fn texto(&self, parte: &str) -> &Texto {
        let achado = self.textos.iter().find(|t| t.texto.contains(parte));
        achado.unwrap_or_else(|| panic!("the text \"{parte}\" is not drawn"))
    }

    fn clicar(&mut self, p: Pos2) {
        self.imagem(vec![Event::PointerMoved(p)]);
        for pressed in [true, false] {
            self.imagem(vec![Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.imagem(Vec::new());
    }

    fn tecla(&mut self, key: Key) {
        for pressed in [true, false] {
            self.imagem(vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.imagem(Vec::new());
    }
}

fn mensagem(texto: String, botoes: MessageBoxButtons) -> MessageBoxDialogViewModel {
    MessageBoxDialogViewModel {
        message: texto,
        buttons: botoes,
        icon: MessageBoxIcon::Error,
        ..MessageBoxDialogViewModel::default()
    }
}

/// JAN-01: the message of the missing map, in Portuguese, with a file name of 200 characters without spaces.
#[test]
fn a_mensagem_do_mapa_em_falta_cabe_na_janela_com_o_botao_visivel() {
    let _idioma = idioma("pt");
    let nome = format!("{}.ocd", "m".repeat(196));
    let texto = pp_core::misc_text::MISSING_MAP_FILE().replace("{0}", &nome);
    assert!(texto.contains("Muito provavelmente"), "the Portuguese text: {texto}");
    for tamanho in [vec2(335.0, 445.0), vec2(600.0, 450.0), vec2(958.0, 600.0)] {
        let mut r = Corredor::novo(tamanho);
        let h = r.abrir(mensagem(texto.clone(), MessageBoxButtons::Ok));
        // "Aceitar" is `OKButton` in Portuguese (the initial screen, under the message, has one too, but the message is
        // drawn after it); a message box with the button in English has the only "OK".
        let ok = if r.rect("OK").is_some() { "OK" } else { "Aceitar" };
        let rect = r.inteiro(ok);
        let linhas = r.texto("Muito provavelmente").rect;
        assert!(
            linhas.left() >= 0.0 && linhas.right() <= tamanho.x,
            "the message wraps inside the window {tamanho:?}: {linhas:?}"
        );
        // It is the button of the message: a click on it closes the box.
        r.clicar(rect.center());
        let (ok, vm) = r.terminar(h);
        assert!(ok);
        assert_eq!(vm.chosen_button, MessageBoxButton::Ok);
    }
}

/// JAN-01: a short message still shows its buttons, with the texts of the tests in English.
#[test]
fn uma_pergunta_curta_mostra_os_tres_botoes_no_idioma_do_programa() {
    for (codigo, nomes) in [("en", ["Yes", "No", "Cancel"]), ("pt", ["Sim", "Não", "Cancelar"])] {
        let _idioma = idioma(codigo);
        let mut r = Corredor::novo(vec2(600.0, 450.0));
        let h = r.abrir(mensagem("?".to_string(), MessageBoxButtons::YesNoCancel));
        for nome in nomes {
            r.inteiro(nome);
        }
        let p = r.inteiro(nomes[1]).center();
        r.clicar(p);
        assert_eq!(r.terminar(h).1.chosen_button, MessageBoxButton::No);
    }
}

fn assistente(pagina: WizardPage) -> NewEventWizardViewModel {
    let mut vm = NewEventWizardViewModel::default();
    vm.title_text = "Evento".to_string();
    vm.current_page = pagina;
    vm
}

/// JAN-06: the errors of the wizard, with a long path, wrap instead of making the dialog wider than the window.
#[test]
fn os_erros_do_assistente_quebram_linha() {
    let _idioma = idioma("en");
    let caminho = format!("C:/{}/map.ocd", "folder ".repeat(40));
    for pagina in [WizardPage::MapFile, WizardPage::Final] {
        let mut vm = assistente(pagina);
        let erro = format!("Cannot use '{caminho}' for a reason.");
        if pagina == WizardPage::MapFile {
            vm.map_file_name = "C:/map.ocd".to_string();
            vm.map_error_message = erro;
        } else {
            vm.has_final_error = true;
            vm.final_error_message = erro;
        }
        let mut r = Corredor::novo(vec2(640.0, 520.0));
        let h = r.abrir(vm);
        r.inteiro("Cancel");
        let rect = r.texto("Cannot use").rect;
        assert!(rect.right() <= 640.0, "{pagina:?}: the error wraps: {rect:?}");
        r.tecla(Key::Escape);
        assert!(!r.terminar(h).0);
    }
}

/// JAN-05: the buttons of the wizard are visible even in the window of the initial screen (before it grows).
#[test]
fn os_botoes_do_assistente_ficam_visiveis_na_janela_pequena() {
    let _idioma = idioma("en");
    let mut r = Corredor::novo(ecra_inicial::TAMANHO);
    let h = r.abrir(assistente(WizardPage::Title));
    r.inteiro("Next >");
    let p = r.inteiro("Cancel").center();
    r.clicar(p);
    assert!(!r.terminar(h).0);
}

/// JAN-05: the window of the initial screen is larger, and can be resized, while a dialog is drawn over it.
#[test]
fn a_janela_inicial_cresce_com_um_dialogo_e_volta_ao_tamanho_dela() {
    let _idioma = idioma("en");
    let mut r = Corredor::novo(ecra_inicial::TAMANHO);
    r.assentar();
    r.comandos.clear();
    let h = r.abrir(assistente(WizardPage::Title));
    assert!(r.comandos.contains(&ViewportCommand::Resizable(true)), "{:?}", r.comandos);
    let maior = |c: &ViewportCommand| matches!(c, ViewportCommand::InnerSize(s) if s.x >= 600.0 && s.y >= 450.0);
    assert_eq!(r.comandos.iter().filter(|c| maior(c)).count(), 1, "asked once: {:?}", r.comandos);
    r.comandos.clear();
    r.tecla(Key::Escape);
    assert!(!r.terminar(h).0);
    r.assentar();
    assert!(r.comandos.contains(&ViewportCommand::InnerSize(ecra_inicial::TAMANHO)), "{:?}", r.comandos);
    assert!(r.comandos.contains(&ViewportCommand::Resizable(false)), "{:?}", r.comandos);
}

/// ROB-P09: each screen asks for its own minimum size.
#[test]
fn cada_ecra_pede_o_seu_tamanho_minimo() {
    let _idioma = idioma("en");
    let (pasta, ficheiro) = evento("minimo");
    let mut r = Corredor::novo(janela_principal::TAMANHO);
    r.assentar();
    r.comandos.clear();
    r.app.abrir(InitialScreenAction::OpenFile(ficheiro));
    r.imagem(Vec::new());
    let minimo = ViewportCommand::MinInnerSize(janela_principal::TAMANHO_MINIMO);
    assert!(r.comandos.contains(&minimo), "{:?}", r.comandos);
    assert!(r.app.janela().unwrap().nucleo.esperar(Duration::from_secs(60)), "the event is loaded");
    r.comandos.clear();
    r.app.mostrar_ecra_inicial();
    r.imagem(Vec::new());
    let minimo = ViewportCommand::MinInnerSize(ecra_inicial::TAMANHO);
    assert!(r.comandos.contains(&minimo), "{:?}", r.comandos);
    assert!(r.comandos.contains(&ViewportCommand::Maximized(false)), "{:?}", r.comandos);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// JAN-08: Esc closes the folder chooser; the wizard stays, with its data, and a second Esc cancels it.
#[test]
fn esc_no_seletor_de_pastas_nao_fecha_o_assistente() {
    let _idioma = idioma("en");
    let mut vm = assistente(WizardPage::Directory);
    vm.use_map_directory = false;
    vm.use_other_folder = true;
    vm.directory_name = std::env::temp_dir().to_string_lossy().into_owned();
    let pasta = vm.directory_name.clone();
    let mut r = Corredor::novo(vec2(1000.0, 700.0));
    let h = r.abrir(vm);
    let p = r.inteiro("Choose Folder...").center();
    r.clicar(p);
    r.inteiro("Select this folder");
    r.tecla(Key::Escape);
    r.assentar();
    assert_eq!(r.app.dialogos.nomes_pendentes(), vec!["NewEventWizardViewModel"], "the wizard is still open");
    assert!(r.rect("Select this folder").is_none(), "the chooser is closed");
    r.inteiro("Choose Folder...");
    r.tecla(Key::Escape);
    let (ok, vm) = r.terminar(h);
    assert!(!ok);
    assert_eq!(vm.directory_name, pasta);
}

/// JAN-04: the buttons and the texts of the wizard, of the map file dialog and of the initial screen in Portuguese.
#[test]
fn os_dialogos_principais_mostram_os_textos_em_portugues() {
    let _idioma = idioma("pt");
    let mut r = Corredor::novo(vec2(1000.0, 700.0));
    r.assentar();
    r.texto("suportado apenas por donativos");
    // The name of the last event, when another test of this file has loaded one.
    let ultimo = match &r.app.ecra {
        Ecra::Inicial(e) if e.vm.is_last_event_available => "Abrir \"Sample Event\"",
        _ => "Abrir o último evento visualizado",
    };
    r.texto(ultimo);
    for (pagina, titulo, botao) in
        [(WizardPage::Title, "Nome do Evento", "Seguinte >"), (WizardPage::Final, "Criar evento", "Concluir")]
    {
        let h = r.abrir(assistente(pagina));
        r.inteiro("Cancelar");
        r.inteiro(botao);
        r.texto(titulo);
        r.tecla(Key::Escape);
        assert!(!r.terminar(h).0);
    }
    let h = r.abrir(EventFileDialogViewModel::default());
    r.inteiro("Escolher ficheiro do mapa...");
    r.tecla(Key::Escape);
    assert!(!r.terminar(h).0);
}

/// JAN-04: in English the texts are the same as before.
#[test]
fn em_ingles_os_botoes_do_assistente_nao_mudam() {
    let _idioma = idioma("en");
    let mut r = Corredor::novo(vec2(1000.0, 700.0));
    for (pagina, titulo, botoes) in [
        (WizardPage::MapFile, "Map File", ["Choose map file...", "< Back"]),
        (WizardPage::Final, "Create Event", ["Finish", "< Back"]),
    ] {
        let h = r.abrir(assistente(pagina));
        for b in botoes {
            r.inteiro(b);
        }
        r.texto(titulo);
        r.tecla(Key::Escape);
        assert!(!r.terminar(h).0);
    }
}

/// JAN-11: a path longer than its field shows the name of the file, at its end, instead of being cut there.
#[test]
fn um_caminho_longo_mostra_o_nome_do_ficheiro() {
    let _idioma = idioma("en");
    let caminho = format!("C:/{}Campeonato.ppen", "pasta muito funda/".repeat(12));
    let mut vm = assistente(WizardPage::Final);
    vm.final_event_path = caminho.clone();
    let mut r = Corredor::novo(vec2(1000.0, 700.0));
    let h = r.abrir(vm);
    let t = r.texto("Campeonato.ppen");
    assert!(
        t.rect.right() <= t.corte.right() + 1.0,
        "the end of \"{}\" is cut: {:?} in {:?}",
        t.texto,
        t.rect,
        t.corte
    );
    r.tecla(Key::Escape);
    assert_eq!(r.terminar(h).1.final_event_path, caminho, "only the drawing is shortened");
}

/// The main window view model, with the event loaded, and the application that owns its dialog service.
fn programa(ficheiro: &str) -> (PurplePenApp, MainWindowViewModel) {
    let app = PurplePenApp::new(&egui::Context::default(), iniciar(), None);
    let mut vm = MainWindowViewModel::new(servicos::servicos(&app.dialogos, &app.tema), "en-US").unwrap();
    app::carregar(&mut vm, InitialScreenAction::OpenFile(ficheiro.to_string()));
    vm.update_state_on_idle().unwrap();
    (app, vm)
}

/// The next file dialog gives this file and, as the one of the system, does not change the index of the filter.
fn gravar_em(app: &PurplePenApp, ficheiro: &Path) {
    let ficheiro = ficheiro.to_string_lossy().into_owned();
    app.dialogos.responder_automaticamente(RespostaAutomatica {
        nome: "FileSaveViewModel",
        ok: true,
        editar: Box::new(move |vm| vm.downcast_mut::<FileSaveViewModel>().unwrap().selected_file = Some(ficheiro)),
    });
}

/// JAN-02: the relay variations are written as the extension of the chosen file says.
#[test]
fn as_variacoes_gravadas_em_csv_saem_em_csv() {
    let _idioma = idioma("en");
    let (pasta, ficheiro) = evento("csv");
    let (app, vm) = programa(&ficheiro);
    let shared = vm.controller().cloned().unwrap();
    {
        let mut c = lock_controller(&shared);
        c.select_tab(1).unwrap();
        let percurso = c.selection_mgr().selection().unwrap().active_course_designator;
        for id in query_event::enum_course_control_ids(c.event_db(), &percurso).unwrap() {
            c.selection_mgr().select_course_control(id).unwrap();
            if c.can_add_variation().unwrap().0 == CommandStatus::Enabled {
                c.add_variation(false, 2).unwrap();
                break;
            }
        }
        assert!(c.has_variations().unwrap(), "the course has a fork");
    }
    let mut equipas = TeamVariationsDialogViewModel {
        controller: Some(shared),
        number_of_teams: 2,
        default_export_file_name: pasta.join("Relay.xml").to_string_lossy().into_owned(),
        ..TeamVariationsDialogViewModel::default()
    };
    let csv = pasta.join("Relay.csv");
    gravar_em(&app, &csv);
    equipas.export(app.dialogos.as_ref());
    let texto = std::fs::read_to_string(&csv).unwrap();
    assert!(texto.starts_with("Team,Leg 1\r\n1,"), "not a CSV file: {}", texto.chars().take(80).collect::<String>());
    let xml = pasta.join("Relay.xml");
    gravar_em(&app, &xml);
    equipas.export(app.dialogos.as_ref());
    assert!(std::fs::read_to_string(&xml).unwrap().contains("iofVersion=\"3.0\""));
    let _ = std::fs::remove_dir_all(&pasta);
}

/// JAN-02: the version of the interchange file is asked (No: 2.0.3; Yes, the default button: 3.0).
#[test]
fn o_ficheiro_xml_sai_na_versao_escolhida() {
    let _idioma = idioma("en");
    let (pasta, ficheiro) = evento("xml");
    let (app, mut vm) = programa(&ficheiro);
    for (botao, marca) in
        [(MessageBoxButton::No, "<IOFVersion version=\"2.0.3\""), (MessageBoxButton::Yes, "iofVersion=\"3.0\"")]
    {
        app.dialogos.responder_automaticamente(RespostaAutomatica {
            nome: "MessageBoxDialogViewModel",
            ok: botao == MessageBoxButton::Yes,
            editar: Box::new(move |vm| {
                let m = vm.downcast_mut::<MessageBoxDialogViewModel>().unwrap();
                assert!(m.message.contains("2.0.3") && m.message.contains("3.0"), "{}", m.message);
                assert_eq!(m.default_button, MessageBoxButton::Yes, "3.0 is the default");
                m.chosen_button = botao;
            }),
        });
        let destino = pasta.join(format!("{botao:?}.xml"));
        gravar_em(&app, &destino);
        assert!(vm.execute_command("CreateXmlCommand", None).unwrap());
        let texto = std::fs::read_to_string(&destino).unwrap();
        assert!(texto.contains(marca), "{botao:?}: {}", texto.chars().take(400).collect::<String>());
        assert_eq!(app.dialogos.respostas_por_usar(), 0, "the version was asked");
    }
    let _ = std::fs::remove_dir_all(&pasta);
}
