//! The keyboard, the focus, the mouse and the errors of the main window, without a real window: the shortcuts of the
//! clipboard, the exact modifiers, a menu that keeps its keys, the map changed by another program, the errors that are
//! shown, and the presses made while the program is busy.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::{Event, Key, LayerId, Modifiers, Order, PointerButton, Pos2, RawInput, Rect, vec2};
use pp_app::app::{Ecra, PurplePenApp};
use pp_app::janela_principal::JanelaPrincipal;
use pp_app::servicos::Configuracao;
use pp_app_core::lock_controller;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::change_event;
use pp_core::controller::{CommandMode, Controller, DragAction, Pane};
use pp_core::event_db::{EmbeddedImage, LineKind, SpecialKind};
use pp_core::geometry::{PointF, RectangleF};
use pp_core::selection_info::SelectionKind;
use pp_core::special_color::SpecialColor;
use pp_ui::map_viewer::geom::PointD;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Ctrl, as egui gives it on Windows and Linux.
const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Corredor {
    ctx: egui::Context,
    app: PurplePenApp,
    foco: bool,
}

impl Corredor {
    fn imagem(&mut self, eventos: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))),
            events: eventos,
            focused: self.foco,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut saida = self.ctx.run_ui(input, |ui| app.frame(ui));
        saida.textures_delta.clear();
    }

    fn janela(&self) -> &JanelaPrincipal {
        match &self.app.ecra {
            Ecra::Principal(j) => j,
            Ecra::Inicial(_) => panic!("the main window is not open"),
        }
    }

    /// Frames until the worker is free, then a few more for the snapshot.
    fn assentar(&mut self) {
        for _ in 0..3 {
            for _ in 0..300 {
                self.imagem(Vec::new());
                if let Ecra::Principal(j) = &self.app.ecra
                    && !j.nucleo.ocupado()
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// Frames until a dialog waits for an answer, or the time ends.
    fn espera_dialogo(&mut self, limite: Duration) -> bool {
        let inicio = std::time::Instant::now();
        while inicio.elapsed() < limite {
            self.imagem(Vec::new());
            if self.app.dialogos.ha_pedido() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// A key pressed and released.
    fn tecla(&mut self, key: Key, modifiers: Modifiers) {
        self.imagem(vec![Event::ModifiersChanged(modifiers)]);
        for pressed in [true, false] {
            self.imagem(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        self.imagem(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.assentar();
    }

    fn botao(&mut self, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        let button = PointerButton::Primary;
        self.imagem(vec![Event::ModifiersChanged(modifiers), Event::PointerButton { pos, button, pressed, modifiers }]);
    }

    /// Moves the pointer and waits until the program is free, so that the next press is not made while it is busy.
    fn mover(&mut self, p: Pos2) {
        self.imagem(vec![Event::PointerMoved(p)]);
        self.assentar();
    }

    fn clicar(&mut self, p: Pos2, modifiers: Modifiers) {
        self.mover(p);
        self.botao(p, true, modifiers);
        self.botao(p, false, modifiers);
        self.imagem(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.assentar();
    }

    /// Runs a function with the controller, on the worker.
    fn no_trabalho(&mut self, f: impl FnOnce(&mut Controller) + Send + 'static) {
        self.janela().nucleo.enviar(Box::new(move |vm: &mut MainWindowViewModel| {
            let shared = vm.controller().unwrap().clone();
            f(&mut lock_controller(&shared));
        }));
        self.assentar();
    }

    /// Reads something of the controller, with the program free.
    fn ler<R>(&self, f: impl FnOnce(&mut Controller) -> R) -> R {
        let vm = self.janela().nucleo.tentar().expect("the program is busy");
        let shared = vm.controller().unwrap().clone();
        let mut c = lock_controller(&shared);
        f(&mut c)
    }

    fn itens(&self) -> usize {
        self.ler(|c| c.event_db().all_special_ids().len())
    }

    fn selecao(&self) -> SelectionKind {
        self.ler(|c| c.selection_mgr().selection().unwrap().selection_kind)
    }

    /// Adds a rectangle with a click, as the user does; it stays selected.
    fn novo_retangulo(&mut self) {
        let antes = self.itens();
        self.no_trabalho(|c| {
            c.begin_add_rectangle_special_mode(false, SpecialColor::UPPER_PURPLE, LineKind::Double, 2.0, 0.5, 0.0, 1.0);
            c.left_button_click(Pane::Map, PointF::new(10.0, 20.0), 0.1);
        });
        assert_eq!(self.itens(), antes + 1);
        assert_eq!(self.selecao(), SelectionKind::Special);
    }

    /// Adds an image; it stays selected.
    fn nova_imagem(&mut self, bytes: Vec<u8>) {
        let imagem = Arc::new(EmbeddedImage::from_bytes(bytes).unwrap());
        self.no_trabalho(move |c| {
            let db = c.event_db_mut();
            db.undo_mgr_mut().begin_command(77001, "image").unwrap();
            let caixa = RectangleF::new(10.0, 20.0, 30.0, 30.0);
            let id = change_event::add_image_special(db, caixa, imagem, "image.png").unwrap();
            db.undo_mgr_mut().end_command(77001).unwrap();
            c.selection_mgr().select_special(id).unwrap();
        });
    }

    /// The screen position of a point of the map.
    fn no_ecra(&self, x: f64, y: f64) -> Pos2 {
        let j = self.janela();
        let p = j.mapa.pan_zoom.world_to_log().transform(PointD::new(x, y));
        let mapa = j.rects["mapa"];
        let pos = mapa.min + vec2(p.x as f32, p.y as f32);
        assert!(mapa.contains(pos), "{pos:?} is not in {mapa:?}");
        pos
    }

    /// The screen position of the control 31 of the sample event.
    fn controlo_31(&self) -> Pos2 {
        self.no_ecra(16.973825, 66.82275)
    }

    /// The map moved: the screen position of a fixed point of it.
    fn origem(&self) -> (f64, f64) {
        let c = self.janela().mapa.pan_zoom.center();
        (c.x, c.y)
    }

    /// Occupies the worker until the sender is used or dropped.
    fn ocupar(&self) -> std::sync::mpsc::Sender<()> {
        let (libertar, esperar) = std::sync::mpsc::channel::<()>();
        self.janela().nucleo.enviar(Box::new(move |_| {
            let _ = esperar.recv_timeout(Duration::from_secs(20));
        }));
        libertar
    }
}

/// The main window with an event.
fn abrir(nome: &str, ficheiro: &Path) -> Corredor {
    let pasta = std::env::temp_dir().join(nome);
    std::fs::create_dir_all(&pasta).unwrap();
    let cfg = Configuracao {
        pasta_fontes: raiz().join("assets/fonts"),
        ficheiro_definicoes: pasta.join("PurplePenSettings.json"),
        pasta_programa: pasta.join("programa"),
    };
    cfg.iniciar().unwrap();
    let ctx = egui::Context::default();
    pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
    let app = PurplePenApp::new(&ctx, cfg, Some(ficheiro.to_string_lossy().into_owned()));
    let mut c = Corredor { ctx, app, foco: true };
    c.assentar();
    c.assentar();
    c
}

/// The main window with the sample event.
fn corredor(nome: &str) -> Corredor {
    abrir(nome, &raiz().join("assets/Samples/Sample Event.ppen"))
}

/// Ctrl+C and Ctrl+V arrive as events of the clipboard, not as keys.
#[test]
fn copiar_e_colar_com_os_eventos_da_area_de_transferencia() {
    let mut c = corredor("pp-app-testes-interacao-copiar");
    c.novo_retangulo();
    let antes = c.itens();
    c.imagem(vec![Event::Copy]);
    c.assentar();
    assert!(c.ler(|k| k.can_paste()), "the rectangle was copied");
    c.imagem(vec![Event::Paste("text of another program".to_string())]);
    c.assentar();
    assert_eq!(c.itens(), antes + 1, "the copy was pasted");
}

/// A shortcut needs exactly its modifiers.
#[test]
fn um_atalho_com_modificadores_a_mais_nao_corre() {
    let mut c = corredor("pp-app-testes-interacao-exatos");
    c.novo_retangulo();
    let antes = c.itens();
    c.tecla(Key::Z, CTRL | Modifiers::SHIFT);
    assert_eq!(c.itens(), antes, "Ctrl+Shift+Z is not Undo");
    c.tecla(Key::Delete, Modifiers::SHIFT);
    assert_eq!(c.itens(), antes, "Shift+Delete is not Delete");
    c.tecla(Key::Z, CTRL);
    assert_eq!(c.itens(), antes - 1, "Ctrl+Z is Undo");
}

/// After Tab a button has the focus: the shortcuts and the arrow keys of the map still work.
#[test]
fn os_atalhos_e_as_setas_funcionam_depois_de_tab() {
    let mut c = corredor("pp-app-testes-interacao-tab");
    c.novo_retangulo();
    let antes = c.itens();
    c.tecla(Key::Tab, Modifiers::NONE);
    let foco = c.ctx.memory(|m| m.focused());
    assert!(foco.is_some() && !c.ctx.text_edit_focused(), "a button has the focus");
    let origem = c.origem();
    c.tecla(Key::ArrowDown, Modifiers::NONE);
    assert_ne!(c.origem(), origem, "the arrow key scrolls the map");
    assert_eq!(c.ctx.memory(|m| m.focused()), foco, "and does not move the focus");
    c.tecla(Key::Z, CTRL);
    assert_eq!(c.itens(), antes - 1, "Ctrl+Z is Undo");
}

/// Esc closes an open menu without clearing the selection, and the arrow keys do not scroll the map under it.
#[test]
fn um_menu_aberto_fica_com_esc_e_com_as_setas() {
    let mut c = corredor("pp-app-testes-interacao-menu");
    c.novo_retangulo();
    c.clicar(Pos2::new(16.0, 12.0), Modifiers::NONE);
    assert!(egui::Popup::is_any_open(&c.ctx), "the File menu is open");
    let origem = c.origem();
    c.tecla(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(c.origem(), origem, "the map stays");
    assert!(egui::Popup::is_any_open(&c.ctx));
    c.tecla(Key::Escape, Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&c.ctx), "Esc closes the menu");
    assert_eq!(c.selecao(), SelectionKind::Special, "and keeps the selection");
    c.tecla(Key::Escape, Modifiers::NONE);
    assert_eq!(c.selecao(), SelectionKind::None, "the next Esc clears the selection");
}

/// Ctrl+Plus does not change the scale of the interface.
#[test]
fn ctrl_mais_nao_amplia_a_interface() {
    let mut c = corredor("pp-app-testes-interacao-escala");
    c.tecla(Key::Plus, CTRL);
    assert_eq!(c.ctx.zoom_factor(), 1.0);
}

/// The map changed by another program is noticed when the window becomes active again, not before.
#[test]
fn o_mapa_alterado_e_verificado_quando_a_janela_volta_a_ficar_ativa() {
    let pasta = std::env::temp_dir().join(format!("pp-app-testes-interacao-mapa-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let evento = pasta.join("evento.ppen");
    let mapa = pasta.join("SampleMap.ocd");
    std::fs::copy(raiz().join("assets/Samples/Sample Event.ppen"), &evento).unwrap();
    std::fs::copy(raiz().join("assets/Samples/SampleMap.ocd"), &mapa).unwrap();
    let mut c = abrir("pp-app-testes-interacao-foco", &evento);
    assert!(!c.app.dialogos.ha_pedido());

    // Another program takes the focus and saves the map.
    c.foco = false;
    c.imagem(vec![Event::WindowFocused(false)]);
    let ficheiro = std::fs::File::options().write(true).open(&mapa).unwrap();
    ficheiro.set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
    drop(ficheiro);
    assert!(!c.espera_dialogo(Duration::from_millis(500)), "nothing is asked while the window is not active");

    c.foco = true;
    c.imagem(vec![Event::WindowFocused(true)]);
    assert!(c.espera_dialogo(Duration::from_secs(5)), "the user is told that the map changed");
    assert_eq!(c.app.dialogos.nomes_pendentes(), ["MessageBoxDialogViewModel"]);
    c.app.dialogos.responder(true);
    c.assentar();
    assert!(!c.app.dialogos.ha_pedido(), "told once");
    drop(c);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// The Shift key of a click does not stay for the next press.
#[test]
fn a_tecla_shift_vai_com_cada_pressao_do_rato() {
    let mut c = corredor("pp-app-testes-interacao-shift");
    let ponto = c.janela().rects["mapa"].min + vec2(60.0, 60.0);
    c.mover(ponto);
    c.botao(ponto, true, Modifiers::SHIFT);
    c.assentar();
    assert!(c.ler(|k| k.shift_held()), "the press is made with Shift");
    c.botao(ponto, false, Modifiers::SHIFT);
    c.imagem(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    c.assentar();

    c.botao(ponto, true, Modifiers::NONE);
    c.assentar();
    assert!(!c.ler(|k| k.shift_held()), "the next press is made without Shift");
    c.botao(ponto, false, Modifiers::NONE);
    c.assentar();
}

/// An error of the update of the window is shown to the user, once, and the program does not wait for the answer.
#[test]
fn um_erro_da_atualizacao_aparece_uma_vez() {
    let mut c = corredor("pp-app-testes-interacao-erro");
    c.no_trabalho(|k| {
        let db = k.event_db_mut();
        db.undo_mgr_mut().begin_command(77001, "item").unwrap();
        // A first aid post without a location cannot be drawn.
        change_event::add_line_area_special(db, SpecialKind::FirstAid, &[]).unwrap();
        db.undo_mgr_mut().end_command(77001).unwrap();
    });
    assert!(c.espera_dialogo(Duration::from_secs(5)), "the error is shown");
    assert_eq!(c.app.dialogos.nomes_pendentes(), ["MessageBoxDialogViewModel"]);
    assert!(!c.janela().nucleo.ocupado(), "the worker does not wait for the answer");
    c.app.dialogos.responder(true);
    c.assentar();
    // The same error comes back with every input.
    c.janela().nucleo.enviar(Box::new(|_| {}));
    assert!(!c.espera_dialogo(Duration::from_millis(500)), "the same error is not shown again");
}

/// A mode whose click panics.
struct ModoQueFalha;

impl CommandMode for ModoQueFalha {
    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        panic!("a failure of the test");
    }
}

/// A panic inside a mode loses it: the default mode takes its place, and the map can be used again.
#[test]
fn depois_de_uma_falha_num_modo_o_mapa_volta_a_responder() {
    let mut c = corredor("pp-app-testes-interacao-modo");
    let ponto = PointF::new(16.973825, 66.82275);
    {
        let vm = c.janela().nucleo.tentar().unwrap();
        let shared = vm.controller().unwrap().clone();
        let falhou = std::thread::spawn(move || {
            let mut k = lock_controller(&shared);
            k.set_command_mode(Some(Box::new(ModoQueFalha)));
            k.left_button_down(Pane::Map, ponto, 0.1);
        })
        .join();
        assert!(falhou.is_err());
        pp_app::falhas::libertar(&vm);
    }
    c.assentar();
    assert!(c.ler(|k| k.is_default_mode()), "the default mode is back");
    let p = c.controlo_31();
    c.clicar(p, Modifiers::NONE);
    assert_eq!(c.selecao(), SelectionKind::Control, "a click selects the control");
}

/// A panic in a frame (the drawing or the mouse) opens the crash dialog and the window goes on; only a window that
/// fails frame after frame is given up.
#[test]
fn uma_falha_num_quadro_nao_fecha_o_programa() {
    let mut c = corredor("pp-app-testes-interacao-quadro");
    assert!(!c.app.proteger(|_| panic!("a failure of the test")), "the program goes on");
    assert!(c.espera_dialogo(Duration::from_secs(10)), "the failure is told");
    assert_eq!(c.app.dialogos.nomes_pendentes(), vec!["CrashDialogViewModel"]);
    assert!(!c.app.proteger(|_| panic!("a failure of the test")));
    assert!(!c.app.proteger(|_| ()), "a good frame between two failures");
    assert!(!c.app.proteger(|_| panic!("a failure of the test")));
    assert!(!c.app.proteger(|_| panic!("a failure of the test")));
    assert!(c.app.proteger(|_| panic!("a failure of the test")), "the third one in a row");
}

/// With the window of the crop of an image open, Delete does not delete the image.
#[test]
fn o_recorte_de_uma_imagem_fica_com_as_teclas() {
    let mut c = corredor("pp-app-testes-interacao-recorte");
    c.nova_imagem(std::fs::read(raiz().join("assets/AppIcon/PurplePen.128x128.png")).unwrap());
    let antes = c.itens();
    let id = c.ler(|k| k.selection_mgr().selection().unwrap().selected_special);
    let imagem = c.ler(|k| k.event_db().get_special(id).unwrap().image_bitmap.clone()).unwrap();
    pp_app::recorte_imagem::abrir(&c.ctx, id, &imagem);
    c.assentar();
    c.tecla(Key::Delete, Modifiers::NONE);
    assert_eq!(c.itens(), antes, "the image is still there");
    // Esc closes the window and keeps the selection; the keys are then those of the main window again.
    c.tecla(Key::Escape, Modifiers::NONE);
    assert_eq!(c.selecao(), SelectionKind::Special);
    c.tecla(Key::Delete, Modifiers::NONE);
    assert_eq!(c.itens(), antes - 1);
}

/// The tooltip of the map disappears when the wheel changes the map under it.
#[test]
fn a_roda_do_rato_esconde_a_dica() {
    let mut c = corredor("pp-app-testes-interacao-dica");
    let camada = LayerId::new(Order::Tooltip, egui::Id::unique("map-viewer-tooltip"));
    let p = c.controlo_31();
    c.mover(p);
    let mut visivel = false;
    for _ in 0..250 {
        c.imagem(Vec::new());
        visivel = c.ctx.memory(|m| m.areas().is_visible(&camada));
        if visivel {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(visivel, "the tooltip of the control is shown");
    c.imagem(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    }]);
    // The time of the fade.
    for _ in 0..75 {
        c.imagem(Vec::new());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!c.ctx.memory(|m| m.areas().is_visible(&camada)), "the wheel hides the tooltip");
}

/// A press on the selected control while the program is busy starts the drag once it is free.
#[test]
fn uma_pressao_com_o_programa_ocupado_nao_se_perde() {
    let mut c = corredor("pp-app-testes-interacao-ocupado");
    let p = c.controlo_31();
    c.clicar(p, Modifiers::NONE);
    assert_eq!(c.selecao(), SelectionKind::Control);
    let onde = |c: &Corredor| {
        c.ler(|k| {
            let id = k.selection_mgr().selection().unwrap().selected_control;
            k.event_db().get_control(id).unwrap().location
        })
    };
    let antes = onde(&c);

    let libertar = c.ocupar();
    c.botao(p, true, Modifiers::NONE);
    drop(libertar);
    c.assentar();
    for passo in 1..=5 {
        c.mover(p + vec2(8.0 * passo as f32, 0.0));
    }
    c.botao(p + vec2(40.0, 0.0), false, Modifiers::NONE);
    c.assentar();
    assert_ne!(onde(&c), antes, "the control was dragged");
}

/// Alt and the letter of a menu open it; the letter of an entry runs it and closes the menu.
#[cfg(not(target_os = "macos"))]
#[test]
fn alt_e_a_letra_abrem_o_menu_e_a_letra_escolhe_a_entrada() {
    let mut c = corredor("pp-app-testes-interacao-alt");
    c.novo_retangulo();
    let antes = c.itens();
    c.tecla(Key::E, Modifiers::ALT);
    assert!(egui::Popup::is_any_open(&c.ctx), "Alt+E opens the Edit menu");
    assert_eq!(c.itens(), antes);
    c.tecla(Key::U, Modifiers::NONE);
    assert_eq!(c.itens(), antes - 1, "U is Undo");
    assert!(!egui::Popup::is_any_open(&c.ctx), "the menu closed");
    c.tecla(Key::R, Modifiers::NONE);
    assert_eq!(c.itens(), antes - 1, "without a menu the letter does nothing");
}

/// The letter of a submenu opens it, and the next letter is looked for in it.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_letra_de_um_submenu_abre_o() {
    let mut c = corredor("pp-app-testes-interacao-submenu");
    // Two of them, since the choice is kept in the settings from the last run.
    for (letra, nome) in [(Key::H, "High"), (Key::L, "Low")] {
        c.tecla(Key::V, Modifiers::ALT);
        c.tecla(Key::Q, Modifiers::NONE);
        assert!(egui::Popup::is_any_open(&c.ctx), "the submenu keeps the menu open");
        c.tecla(letra, Modifiers::NONE);
        let menu = &c.janela().inst.menu;
        assert_eq!((menu.quality_high_checked, menu.quality_low_checked), (nome == "High", nome == "Low"));
        assert!(!egui::Popup::is_any_open(&c.ctx));
    }
}

/// Alt pressed and released gives the keyboard to the menu bar; Esc or Alt again takes it back. Alt used for something
/// else (a drag without guides, a shortcut) does not.
#[cfg(not(target_os = "macos"))]
#[test]
fn alt_sozinho_vai_para_a_barra_dos_menus() {
    use pp_app::teclas_menu::na_barra;
    let mut c = corredor("pp-app-testes-interacao-alt-so");
    let alt = |c: &mut Corredor, meio: Vec<Event>| {
        c.imagem(vec![Event::ModifiersChanged(Modifiers::ALT)]);
        c.imagem(meio);
        c.imagem(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        c.assentar();
    };
    alt(&mut c, Vec::new());
    assert!(na_barra(&c.ctx));
    let origem = c.origem();
    c.tecla(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(c.origem(), origem, "the arrow keys go through the menus");
    c.tecla(Key::Escape, Modifiers::NONE);
    assert!(!na_barra(&c.ctx), "Esc leaves the bar");
    alt(&mut c, Vec::new());
    alt(&mut c, Vec::new());
    assert!(!na_barra(&c.ctx), "Alt again leaves the bar");
    alt(&mut c, Vec::new());
    c.tecla(Key::F, Modifiers::NONE);
    assert!(egui::Popup::is_any_open(&c.ctx), "in the bar the letter needs no Alt");
    c.tecla(Key::Escape, Modifiers::NONE);

    let p = c.janela().rects["mapa"].center();
    c.mover(p);
    c.imagem(vec![Event::ModifiersChanged(Modifiers::ALT)]);
    c.botao(p, true, Modifiers::ALT);
    c.botao(p, false, Modifiers::ALT);
    c.imagem(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    c.assentar();
    assert!(!na_barra(&c.ctx), "a click with Alt is not for the menus");
}
