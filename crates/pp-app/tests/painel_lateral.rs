//! The side panel with the sample event: a click in the description while the worker is busy (point 7 of the review of
//! the side panel) opens the popup of the clicked cell once the worker is free, instead of the click being lost; the
//! Distance/Climb view does not widen the column.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use pp_app::app::{Ecra, PurplePenApp};
use pp_app::servicos::Configuracao;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Corredor {
    ctx: egui::Context,
    app: PurplePenApp,
}

impl Corredor {
    fn imagem(&mut self, eventos: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))),
            events: eventos,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut saida = self.ctx.run_ui(input, |ui| app.frame(ui));
        saida.textures_delta.clear();
    }

    fn janela(&self) -> &pp_app::janela_principal::JanelaPrincipal {
        match &self.app.ecra {
            Ecra::Principal(j) => j,
            Ecra::Inicial(_) => panic!("the main window is not open"),
        }
    }

    /// Frames until the worker is free, then a few more for the snapshot.
    fn assentar(&mut self) {
        for _ in 0..200 {
            self.imagem(Vec::new());
            if let Ecra::Principal(j) = &self.app.ecra
                && !j.nucleo.ocupado()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        for _ in 0..3 {
            self.imagem(Vec::new());
        }
    }

    fn clicar(&mut self, p: Pos2) {
        self.clicar_com(p, PointerButton::Primary);
    }

    fn clicar_com(&mut self, p: Pos2, button: PointerButton) {
        self.imagem(vec![Event::PointerMoved(p)]);
        for pressed in [true, false] {
            self.imagem(vec![Event::PointerButton { pos: p, button, pressed, modifiers: Modifiers::NONE }]);
        }
    }
}

/// The main window of the sample event, with the description shown.
fn corredor(nome: &str) -> Corredor {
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
    let ficheiro = raiz().join("assets/Samples/Sample Event.ppen").to_string_lossy().into_owned();
    let app = PurplePenApp::new(&ctx, cfg, Some(ficheiro));
    let mut c = Corredor { ctx, app };
    c.assentar();
    c.assentar();
    c
}

/// A cell of column D of the `linha`-th line of the description.
fn celula(c: &Corredor, linha: f32) -> Pos2 {
    let painel = c.janela().rects["painel-esquerdo"];
    let celula = ((painel.width() - 0.1 - 6.0) / 8.0).max(20.0);
    painel.min + vec2(3.0 + celula * 3.5, 3.0 + celula * (linha + 0.5))
}

/// Occupies the worker until the sender is used or dropped.
fn ocupar(c: &Corredor) -> std::sync::mpsc::Sender<()> {
    let (libertar, esperar) = std::sync::mpsc::channel::<()>();
    c.janela().nucleo.enviar(Box::new(move |_| {
        let _ = esperar.recv_timeout(Duration::from_secs(20));
    }));
    libertar
}

/// A right click on a line that is not selected selects it and opens the popup, also while the worker is busy.
#[test]
fn o_clique_direito_com_o_programa_ocupado_abre_o_menu_depois() {
    let mut c = corredor("pp-app-testes-painel-cliques-2");
    let ponto = celula(&c, 5.0);
    let libertar = ocupar(&c);
    c.clicar_com(ponto, PointerButton::Secondary);
    assert!(!c.janela().descricao.popup_aberto(), "the worker is still busy");
    drop(libertar);
    c.assentar();
    assert!(c.janela().descricao.popup_aberto(), "the popup opens once the worker is free");
}

#[test]
fn o_clique_na_sinaletica_com_o_programa_ocupado_abre_o_menu_depois() {
    let mut c = corredor("pp-app-testes-painel-cliques");
    // A cell of a control line of the description: the first click selects the line, the second opens the popup.
    let ponto = celula(&c, 4.0);
    c.clicar(ponto);
    c.assentar();
    assert!(!c.janela().descricao.popup_aberto());

    // The worker is busy when the line is clicked again.
    let libertar = ocupar(&c);
    c.clicar(ponto);
    assert!(!c.janela().descricao.popup_aberto(), "the worker is still busy");
    libertar.send(()).unwrap();
    c.assentar();
    assert!(c.janela().descricao.popup_aberto(), "the popup opens once the worker is free");
}

/// The route choice commands: showing the route choice lines checks the menu item and keeps the width of the left
/// column; selecting route choice lines starts the mode, and showing them again ends it.
#[test]
fn as_escolhas_de_rota_mostram_se_sem_alargar_a_coluna() {
    let mut c = corredor("pp-app-testes-painel-largura");
    let inicial = c.janela().rects["painel-esquerdo"].width();
    // The all controls view has no course bar; a course has it, with the route choice tools.
    assert!(!c.janela().rects.contains_key("faixa-percurso"), "no course bar for all controls");
    c.janela().nucleo.enviar(Box::new(|vm| {
        let _ = vm.set_selected_tab_index(3);
        vm.execute_command("ToggleShowRouteChoicesCommand", None).unwrap();
    }));
    c.assentar();
    assert!(c.janela().rects.contains_key("faixa-percurso"), "the course bar is shown");
    assert!(c.janela().nucleo.tentar().unwrap().menu.show_route_choices_checked, "the route choices are shown");
    let mut larguras = Vec::new();
    for _ in 0..10 {
        c.imagem(Vec::new());
        larguras.push(c.janela().rects["painel-esquerdo"].width());
    }
    assert!(larguras.iter().all(|l| (l - inicial).abs() < 0.01), "{inicial}: {larguras:?}");

    c.janela().nucleo.enviar(Box::new(|vm| {
        vm.execute_command("SelectRouteChoiceCommand", None).unwrap();
    }));
    c.assentar();
    assert!(c.janela().nucleo.tentar().unwrap().menu.select_route_choice_checked, "the mode is on");
    c.janela().nucleo.enviar(Box::new(|vm| {
        vm.execute_command("ToggleShowRouteChoicesCommand", None).unwrap();
    }));
    c.assentar();
    let vm = c.janela().nucleo.tentar().unwrap();
    assert!(!vm.menu.show_route_choices_checked && !vm.menu.select_route_choice_checked, "hidden, the mode ended");
}
