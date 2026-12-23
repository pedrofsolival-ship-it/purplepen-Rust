//! The corrections of the fields and texts of the dialogs, without window: the decimal comma in the text fields
//! (JAN-03) and in the numeric fields (JAN-07, JAN-OM1, ROB-P10), the dialogs in the language of the program (JAN-04)
//! and the explanations of the choices (JAN-10).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::epaint::Shape;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use pp_app::app::PurplePenApp;
use pp_app::paineis::{self, AcaoPainel};
use pp_app::servicos::Configuracao;
use pp_app_core::dialogs::*;
use pp_core::controller::item_geometry::ItemGeometry;
use pp_core::event_db::SpecialKind;
use pp_core::object_store::Id;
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
    let pasta = std::env::temp_dir().join(format!("pp-app-correcoes-campos-{}", std::process::id()));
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

/// The texts drawn, with their rectangles.
fn recolher(forma: &Shape, textos: &mut Vec<(String, Rect)>) {
    match forma {
        Shape::Vec(v) => v.iter().for_each(|f| recolher(f, textos)),
        Shape::Text(t) => textos.push((t.galley.text().to_string(), forma.visual_bounding_rect())),
        _ => {}
    }
}

fn clique(p: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

fn premir(key: Key, modifiers: Modifiers, pressed: bool) -> Event {
    Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers }
}

/// The events of a person who clicks a field, selects its text, types another and presses a key, one list for each
/// frame: each character arrives in a frame of its own.
fn escrita(p: Pos2, texto: &str, fim: Option<Key>) -> Vec<Vec<Event>> {
    let mut quadros = vec![vec![Event::PointerMoved(p)], vec![clique(p, true)], vec![clique(p, false)], Vec::new()];
    quadros.push(vec![premir(Key::A, Modifiers::COMMAND, true)]);
    quadros.push(vec![premir(Key::A, Modifiers::COMMAND, false)]);
    quadros.extend(texto.chars().map(|c| vec![Event::Text(c.to_string())]));
    if let Some(key) = fim {
        quadros.push(vec![premir(key, Modifiers::NONE, true)]);
        quadros.push(vec![premir(key, Modifiers::NONE, false)]);
    }
    quadros.push(Vec::new());
    quadros
}

/// The program, on the initial screen, in an egui context without window.
struct Corredor {
    ctx: egui::Context,
    app: PurplePenApp,
    textos: Vec<(String, Rect)>,
}

impl Corredor {
    fn novo() -> Corredor {
        let cfg = iniciar();
        let ctx = egui::Context::default();
        pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
        pp_ui::controlos::observar(&ctx, true);
        let app = PurplePenApp::new(&ctx, cfg, None);
        Corredor { ctx, app, textos: Vec::new() }
    }

    fn imagem(&mut self, eventos: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))),
            events: eventos,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut saida = self.ctx.run_ui(input, |ui| app.frame(ui));
        self.textos.clear();
        for s in &saida.shapes {
            recolher(&s.shape, &mut self.textos);
        }
        saida.textures_delta.clear();
    }

    /// Opens a dialog on another thread (as a command of the worker does) and draws until it has its size.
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
        for _ in 0..10 {
            self.imagem(Vec::new());
        }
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

    /// The control is drawn and enabled in a new frame.
    fn existe(&mut self, texto: &str) -> bool {
        pp_ui::controlos::esquecer_rect(&self.ctx, texto);
        self.imagem(Vec::new());
        pp_ui::controlos::rect_de(&self.ctx, texto).is_some()
    }

    /// The middle of a control drawn and enabled in a new frame.
    fn meio(&mut self, texto: &str) -> Pos2 {
        assert!(self.existe(texto), "no enabled control \"{texto}\"");
        pp_ui::controlos::rect_de(&self.ctx, texto).unwrap().center()
    }

    fn clicar(&mut self, texto: &str) {
        let p = self.meio(texto);
        for quadro in [vec![Event::PointerMoved(p)], vec![clique(p, true)], vec![clique(p, false)], Vec::new()] {
            self.imagem(quadro);
        }
    }

    /// Types a text in a field (`campo:<salt>`), one character in each frame, then a key.
    fn escrever(&mut self, campo: &str, texto: &str, fim: Option<Key>) {
        let p = self.meio(campo);
        for quadro in escrita(p, texto, fim) {
            self.imagem(quadro);
        }
    }

    fn tecla(&mut self, key: Key) {
        self.imagem(vec![premir(key, Modifiers::NONE, true)]);
        self.imagem(vec![premir(key, Modifiers::NONE, false)]);
        self.imagem(Vec::new());
    }

    /// The rectangle of the first text of the last frame that contains `parte`.
    fn texto(&self, parte: &str) -> Rect {
        let achado = self.textos.iter().find(|(t, _)| t.contains(parte));
        achado.unwrap_or_else(|| panic!("the text \"{parte}\" is not drawn")).1
    }

    /// Opens a dialog, checks the texts drawn in it and closes it with Esc.
    fn conferir<T: Send + 'static>(&mut self, vm: T, esperados: &[&str]) {
        let h = self.abrir(vm);
        for esperado in esperados {
            self.texto(esperado);
        }
        self.tecla(Key::Escape);
        self.terminar(h);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The decimal comma
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn as_propriedades_do_percurso_guardam_4_5_km_e_12_5_m() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    let mut vm = AddCourseDialogViewModel::default();
    vm.set_course_name("Longo");
    let h = r.abrir(vm);
    r.escrever("campo:climbTextBox", "12,5", None);
    r.escrever("campo:lengthTextBox", "4,5", None);
    r.clicar("Aceitar");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!((vm.length(), vm.climb()), (Some(4500.0), 12.5));
}

/// "0,35" was stored as the minimum (0.01), because only the "0" was read.
#[test]
fn a_espessura_da_linha_aceita_virgula_e_ponto() {
    let _serie = idioma("en");
    let mut r = Corredor::novo();
    for texto in ["0,47", "0.47"] {
        let mut vm = CourseAppearanceDialogViewModel::default();
        vm.set_use_iof_standard_sizes(false);
        let h = r.abrir(vm);
        r.escrever("campo:upDownLineWidth", texto, None);
        r.clicar("OK");
        let (ok, vm) = r.terminar(h);
        assert!(ok);
        assert_eq!(vm.line_width, 0.47, "{texto}");
    }
}

#[test]
fn as_propriedades_da_linha_aceitam_a_virgula() {
    let _serie = idioma("en");
    let mut r = Corredor::novo();
    let h = r.abrir(LinePropertiesDialogViewModel::default());
    r.escrever("campo:upDownWidth", "1,25", None);
    r.clicar("OK");
    assert_eq!(r.terminar(h).1.line_width, 1.25);
}

/// Enter applies the text of the field before it closes the dialog.
#[test]
fn as_percentagens_da_cor_aceitam_a_virgula_e_enter_aplica() {
    let _serie = idioma("en");
    let mut r = Corredor::novo();
    let h = r.abrir(ColorChooserDialogViewModel::default());
    r.escrever("campo:upDownCyan", "12,7", Some(Key::Enter));
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.cyan, 12.7);
}

/// A field shows fewer decimals than the value may have: going through it with Tab does not round the value.
#[test]
fn passar_por_um_campo_sem_escrever_nao_muda_o_valor() {
    let _serie = idioma("en");
    let mut r = Corredor::novo();
    let h = r.abrir(ColorChooserDialogViewModel { cyan: 12.34, ..ColorChooserDialogViewModel::default() });
    r.clicar("campo:upDownCyan");
    r.tecla(Key::Tab);
    r.clicar("OK");
    assert_eq!(r.terminar(h).1.cyan, 12.34);
}

/// The size of the boxes of the punch cards has one decimal, as in the C#; the field is found by its text.
#[test]
fn o_tamanho_dos_picotes_aceita_a_virgula() {
    let _serie = idioma("en");
    let mut r = Corredor::novo();
    let h = r.abrir(PrintPunchesDialogViewModel::default());
    let campo = r.textos.iter().find(|(t, _)| t == "18").expect("the size of the boxes is drawn").1.center();
    for quadro in escrita(campo, "17,5", None) {
        r.imagem(quadro);
    }
    r.clicar("Print");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.box_size, 17.5);
}

/// 12.7 mm, or half an inch, are 50 hundredths of an inch: the margins are in the unit of the country of the system.
#[test]
fn as_margens_do_papel_aceitam_a_virgula() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    let h = r.abrir(PageSetupDialogViewModel::default());
    let metrico = pp_core::util::is_current_culture_metric(&pp_app::servicos::cultura()).unwrap();
    r.escrever("campo:pageSetup-cima", if metrico { "12,7" } else { "0,5" }, None);
    r.clicar("Aceitar");
    assert_eq!(r.terminar(h).1.paper_margin_top, 50);
}

/// The box with the position of the selected item: one change, with the whole number.
#[test]
fn a_posicao_de_um_objeto_aceita_a_virgula() {
    let _serie = idioma("pt");
    iniciar();
    let ctx = egui::Context::default();
    pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
    let g = ItemGeometry {
        special_id: Id::new(1),
        kind: SpecialKind::Rectangle,
        left: 11.25,
        top: 22.5,
        width: 30.0,
        height: 40.0,
        can_change_width: true,
        can_change_height: true,
        angle: None,
        keep_proportions: false,
    };
    let mapa = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0));
    let mut textos = Vec::new();
    let mut mudancas = Vec::new();
    let mut quadro = |eventos: Vec<Event>, textos: &mut Vec<(String, Rect)>| {
        let input = RawInput { screen_rect: Some(mapa), events: eventos, ..Default::default() };
        let mut saida = ctx.run_ui(input, |ui| {
            if let Some(AcaoPainel::GeometriaItem(nova)) = paineis::caixa_geometria(ui, mapa, &g, true) {
                mudancas.push(nova.left);
            }
        });
        textos.clear();
        for s in &saida.shapes {
            recolher(&s.shape, textos);
        }
        saida.textures_delta.clear();
    };
    for _ in 0..5 {
        quadro(Vec::new(), &mut textos);
    }
    let campo = textos.iter().find(|(t, _)| t.contains("11.25")).expect("the field of X is drawn").1.center();
    for eventos in escrita(campo, "12,75", Some(Key::Enter)) {
        quadro(eventos, &mut textos);
    }
    assert_eq!(mudancas.first(), Some(&12.75), "{mudancas:?}");
}

// ---------------------------------------------------------------------------------------------------------------------
// The language of the dialogs
// ---------------------------------------------------------------------------------------------------------------------

/// The tables of texts are read by binary search, so each one must be in order. The texts of the modes of the route
/// choices were out of order in English and in Portuguese: "Select Route" was not found and stayed in English.
#[test]
fn todos_os_textos_das_tabelas_sao_encontrados() {
    for i in textos::idiomas() {
        for (conjunto, chave, valor) in i.textos {
            let lido = textos::consultar_em(i.codigo, conjunto, chave);
            assert_eq!(lido, Some(*valor), "{}: {conjunto} {chave}", i.codigo);
        }
    }
}

#[test]
fn os_avisos_do_mapa_falam_portugues() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    r.conferir(
        MissingFontsDialogViewModel {
            map_name: "Serra.ocd".to_string(),
            missing_font_list: vec!["Futura".to_string()],
            ..MissingFontsDialogViewModel::default()
        },
        &["O ficheiro de mapa \"Serra.ocd\" usa"],
    );
    r.conferir(
        NonPrintableObjectsDialogViewModel {
            map_name: "Serra.ocd".to_string(),
            bad_objects: vec!["Symbol 101".to_string()],
            show_cancel_button: true,
        },
        &["O ficheiro de mapa \"Serra.ocd\" contém"],
    );
}

#[test]
fn a_linha_de_texto_diz_o_nome_do_objeto_em_portugues() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    let vm = AddTextLineDialogViewModel {
        object_name: "Partida".to_string(),
        courses_index: 1,
        ..AddTextLineDialogViewModel::default()
    };
    r.conferir(vm.clone(), &["Acima de Partida", "Todos os percursos com Partida"]);
    r.conferir(AddTextLineDialogViewModel { position_index: 1, ..vm }, &["Abaixo de Partida"]);
}

/// The Danish table writes the place of the name as "(0)".
#[test]
fn a_linha_de_texto_diz_o_nome_do_objeto_em_dinamarques() {
    let _serie = idioma("da");
    let mut r = Corredor::novo();
    let vm = AddTextLineDialogViewModel { object_name: "Start".to_string(), ..AddTextLineDialogViewModel::default() };
    r.conferir(vm, &["Over Start"]);
}

#[test]
fn os_relatorios_e_a_pre_visualizacao_fecham_em_portugues() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    let h = r.abrir(ReportDialogViewModel {
        report_title: "Resumo".to_string(),
        report_body: "<p>Texto</p>".to_string(),
        ..ReportDialogViewModel::default()
    });
    r.clicar("Fechar");
    assert!(r.terminar(h).0);
    let h = r.abrir(PrintPreviewDialogViewModel::default());
    r.texto("Página 0 de 0");
    r.clicar("Fechar");
    assert!(r.terminar(h).0);
}

#[test]
fn os_dialogos_de_objetos_falam_portugues() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    r.conferir(LinePropertiesDialogViewModel::default(), &["Preto", "Alterar cor..."]);
    r.conferir(TextPropertiesDialogViewModel::default(), &["Tamanho:", "Inserir Texto Especial  v"]);
    r.conferir(ChangePrinterDialogViewModel::default(), &["Alterar Impressora"]);
    // The properties of the printer, where the system has them: the dialog waits for the window of the driver.
    let (abriu, aberta) = std::sync::mpsc::channel();
    let (fechar, fechada) = std::sync::mpsc::channel::<()>();
    let fechada = std::sync::Mutex::new(fechada);
    let mut vm = ChangePrinterDialogViewModel::new(vec!["Office".to_string()], None, "Office");
    vm.properties = Some(pp_app_core::dialogs::PrinterPropertiesEditor::new(move |impressora| {
        abriu.send(impressora.to_string()).unwrap();
        fechada.lock().unwrap().recv().map_err(|e| e.to_string())
    }));
    let editor = vm.properties.clone().unwrap();
    let h = r.abrir(vm);
    r.clicar("Propriedades da impressora...");
    assert_eq!(aberta.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), "Office");
    assert!(editor.is_open());
    assert!(!r.existe("Cancelar"), "the dialog waits");
    fechar.send(()).unwrap();
    while editor.is_open() {
        std::thread::yield_now();
    }
    r.clicar("Aceitar");
    assert!(r.terminar(h).0);
    // The steps of "move all controls", a window that only its buttons close.
    let h = r.abrir(SelectLocationsForMoveDialogViewModel::default());
    for passo in ["Selecione o primeiro ponto de controlo", "Escolha a nova posição do primeiro", "Confirme as novas"]
    {
        r.texto(passo);
    }
    r.clicar("Cancelar");
    assert!(!r.terminar(h).0);
}

// ---------------------------------------------------------------------------------------------------------------------
// The explanations of the choices
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn cada_escolha_tem_a_sua_explicacao() {
    let _serie = idioma("en");
    let mut r = Corredor::novo();
    let mover = MoveControlChoiceDialogViewModel {
        code: "31".to_string(),
        course_list: "Long, Short".to_string(),
        ..MoveControlChoiceDialogViewModel::default()
    };
    let h = r.abrir(mover);
    for parte in [
        "This course and the above listed courses will all change.",
        "control \"31\" will be replaced with a new control",
        "Do not move this control.",
    ] {
        let rect = r.texto(parte);
        assert!(rect.width() <= 441.0, "\"{parte}\" is {} wide: it does not wrap", rect.width());
    }
    r.clicar("Create New Control In This Course");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.choice, MoveControlChoice::Duplicate);

    let h = r.abrir(MapIssueChoiceDialogViewModel::default());
    for parte in
        ["at the beginning of the marked route", "partially along the marked route", "issued at the start triangle"]
    {
        let rect = r.texto(parte);
        assert!(rect.width() <= 441.0, "\"{parte}\" is {} wide: it does not wrap", rect.width());
    }
    r.tecla(Key::Escape);
    assert!(!r.terminar(h).0);
}

/// VER-06: the title of the window of "move all controls", which works on the map, was the name of its view model.
#[test]
fn a_janela_de_mover_todos_tem_titulo() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    let vm = Arc::new(Mutex::new(SelectLocationsForMoveDialogViewModel::default()));
    let mut aberta = r.app.dialogos.show_owned_dialog(vm, false);
    for _ in 0..5 {
        r.imagem(Vec::new());
    }
    r.texto("Confirme as novas");
    let titulos: Vec<_> = r.textos.iter().filter(|(t, _)| t.contains("ViewModel")).map(|(t, _)| t.as_str()).collect();
    assert!(titulos.is_empty(), "{titulos:?}");
    aberta.close();
}

/// VER-07: the error of the length was one line, wider than the dialog.
#[test]
fn o_erro_do_comprimento_quebra_a_linha() {
    let _serie = idioma("pt");
    let mut r = Corredor::novo();
    let h = r.abrir(AddCourseDialogViewModel::default());
    r.escrever("campo:lengthTextBox", "abc", None);
    let rect = r.texto("O comprimento de um percurso deve ser");
    assert!(rect.width() <= 341.0, "the error is {} wide: it does not wrap", rect.width());
    r.tecla(Key::Escape);
    r.terminar(h);
}
