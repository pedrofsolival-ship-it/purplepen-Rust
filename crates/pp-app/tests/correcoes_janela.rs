//! The window that grows from the initial screen to the main window stays inside the screen (JAN-12): the size alone
//! changes from the top left corner, and left the close button outside a screen of 1366 x 768.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::{Pos2, RawInput, Rect, Vec2, ViewportCommand, ViewportId, pos2, vec2};
use pp_app::app::PurplePenApp;
use pp_app::servicos::Configuracao;
use pp_app_core::dialogs::InitialScreenAction;
use std::path::Path;

/// What the title bar and the borders add to a window of Windows 10.
const MOLDURA: Vec2 = vec2(16.0, 39.0);

/// The window after opening an event from an initial screen at `canto`, on a monitor of size `monitor`.
fn janela_principal(canto: Pos2, monitor: Vec2) -> Rect {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pasta = std::env::temp_dir().join(format!("pp-app-correcoes-janela-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let cfg = Configuracao {
        pasta_fontes: raiz.join("assets/fonts"),
        ficheiro_definicoes: pasta.join("PurplePenSettings.json"),
        pasta_programa: pasta.join("programa"),
    };
    static INICIO: std::sync::Once = std::sync::Once::new();
    INICIO.call_once(|| cfg.iniciar().unwrap());
    let ctx = egui::Context::default();
    pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
    let mut app = PurplePenApp::new(&ctx, cfg, None);
    let interior = pp_app::ecra_inicial::TAMANHO;
    let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, interior)), ..Default::default() };
    let info = input.viewports.entry(ViewportId::ROOT).or_default();
    info.monitor_size = Some(monitor);
    info.outer_rect = Some(Rect::from_min_size(canto, interior + MOLDURA));
    info.inner_rect = Some(Rect::from_min_size(canto + vec2(8.0, 31.0), interior));
    ctx.run_ui(input.clone(), |ui| app.frame(ui)).textures_delta.clear();
    app.abrir(InitialScreenAction::OpenFile(pasta.join("does not exist.ppen").to_string_lossy().into_owned()));
    let mut saida = ctx.run_ui(input, |ui| app.frame(ui));
    saida.textures_delta.clear();
    let (mut posicao, mut tamanho) = (canto, interior);
    for comando in saida.viewport_output.values().flat_map(|v| &v.commands) {
        match comando {
            ViewportCommand::OuterPosition(p) => posicao = *p,
            ViewportCommand::InnerSize(t) => tamanho = *t,
            _ => {}
        }
    }
    Rect::from_min_size(posicao, tamanho + MOLDURA)
}

#[test]
fn a_janela_principal_cabe_no_ecra() {
    let monitor = vec2(1366.0, 768.0);
    let janela = janela_principal(pos2(516.0, 162.0), monitor);
    assert!(Rect::from_min_size(Pos2::ZERO, monitor).contains_rect(janela), "{janela:?}");
    assert_eq!(janela.size(), pp_app::janela_principal::TAMANHO + MOLDURA);
}

/// The scale of 150 % on the same screen: 911 x 512 points, less than the window needs.
#[test]
fn num_ecra_pequeno_a_janela_encolhe() {
    let monitor = vec2(911.0, 512.0);
    let janela = janela_principal(pos2(280.0, 14.0), monitor);
    assert!(Rect::from_min_size(Pos2::ZERO, monitor).contains_rect(janela), "{janela:?}");
}

/// On a second monitor, at the right of the first one, the window stays there.
#[test]
fn no_segundo_monitor_a_janela_fica_nele() {
    let janela = janela_principal(pos2(1366.0 + 516.0, 162.0), vec2(1366.0, 768.0));
    assert!(janela.left() >= 1366.0 && janela.right() <= 2732.0, "{janela:?}");
}
