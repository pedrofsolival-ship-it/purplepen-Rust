//! The keys of the clipboard turned into events by the program (the functions are new, so these tests do not build with
//! the previous versions).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::{Context, Event, Key, Modifiers, RawInput, ViewportCommand};
use pp_app::menus::converter_teclas_area_transferencia;

const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

fn tecla(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

/// Without a text field in focus, Ctrl+V gives an event even when the clipboard of the system has no text.
#[test]
fn as_teclas_da_area_de_transferencia_dao_eventos() {
    let ctx = Context::default();
    let mut eventos = vec![tecla(Key::C, CTRL), tecla(Key::X, CTRL), tecla(Key::V, CTRL), tecla(Key::B, CTRL)];
    converter_teclas_area_transferencia(&ctx, &mut eventos);
    assert_eq!(eventos, vec![Event::Copy, Event::Cut, Event::Paste(String::new()), tecla(Key::B, CTRL)]);

    // With other modifiers they are other keys.
    let outras = vec![tecla(Key::C, CTRL | Modifiers::SHIFT), tecla(Key::V, Modifiers::NONE)];
    let mut eventos = outras.clone();
    converter_teclas_area_transferencia(&ctx, &mut eventos);
    assert_eq!(eventos, outras);
}

/// With a text field in focus, Ctrl+V asks the system for the text of the clipboard.
#[test]
fn colar_num_campo_de_texto_pede_o_texto_ao_sistema() {
    let ctx = Context::default();
    let mut texto = String::new();
    for _ in 0..2 {
        let mut saida = ctx.run_ui(RawInput::default(), |ui| ui.text_edit_singleline(&mut texto).request_focus());
        saida.textures_delta.clear();
    }
    assert!(ctx.text_edit_focused());
    let mut eventos = vec![tecla(Key::V, CTRL)];
    converter_teclas_area_transferencia(&ctx, &mut eventos);
    assert!(eventos.is_empty());
    let mut saida = ctx.run_ui(RawInput::default(), |ui| {
        ui.text_edit_singleline(&mut texto);
    });
    saida.textures_delta.clear();
    let mut pedidos = saida.viewport_output.values().flat_map(|v| &v.commands);
    assert!(pedidos.any(|c| matches!(c, ViewportCommand::RequestPaste)));
}
