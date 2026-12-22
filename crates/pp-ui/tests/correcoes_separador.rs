//! The numeric fields show the decimal separator of the program (REG-01), and leaving them without typing keeps the
//! value. The separator is set once for the whole process: this file has a single test.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::epaint::Shape;
use egui::{Context, DragValue, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use pp_ui::numero::campo_decimal;

fn textos(forma: &Shape, saida: &mut Vec<(String, Rect)>) {
    match forma {
        Shape::Vec(v) => v.iter().for_each(|f| textos(f, saida)),
        Shape::Text(t) => saida.push((t.galley.text().to_string(), forma.visual_bounding_rect())),
        _ => {}
    }
}

/// Draws the field in a frame; the text shown and its center.
fn quadro(ctx: &Context, campo: DragValue<'_>, eventos: Vec<Event>) -> (String, Pos2) {
    let mut campo = Some(campo);
    let mut saida = ctx.run_ui(RawInput { events: eventos, ..Default::default() }, |ui| {
        if let Some(c) = campo.take() {
            ui.add(c);
        }
    });
    saida.textures_delta.clear();
    let mut achados = Vec::new();
    saida.shapes.iter().for_each(|s| textos(&s.shape, &mut achados));
    let (texto, rect) = achados.into_iter().next().expect("the text of the field");
    (texto, rect.center())
}

#[test]
fn os_campos_mostram_a_virgula_do_programa() {
    pp_core::util::set_display_decimal_separator(",");
    let ctx = Context::default();
    let mut valor = 5.351_f64;
    assert_eq!(quadro(&ctx, campo_decimal(&mut valor, 2), Vec::new()).0, "5,35");
    let (mut inteiro, mut curto) = (18.0_f64, 5.0_f64);
    assert_eq!(quadro(&ctx, campo_decimal(&mut inteiro, 1).min_decimals(0), Vec::new()).0, "18");
    assert_eq!(quadro(&ctx, campo_decimal(&mut curto, 2).min_decimals(1), Vec::new()).0, "5,0");

    // A click opens the field with its text, and Enter leaves it as it was.
    let ctx = Context::default();
    quadro(&ctx, campo_decimal(&mut valor, 2), Vec::new());
    let p = quadro(&ctx, campo_decimal(&mut valor, 2), Vec::new()).1;
    let botao =
        |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let enter =
        Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    for eventos in [vec![Event::PointerMoved(p)], vec![botao(true)], vec![botao(false)], vec![], vec![enter], vec![]] {
        quadro(&ctx, campo_decimal(&mut valor, 2), eventos);
    }
    assert_eq!(valor, 5.351);
    // The same with a number typed.
    let enter =
        Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let tudo =
        Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    for eventos in [
        vec![Event::PointerMoved(p)],
        vec![botao(true)],
        vec![botao(false)],
        vec![tudo],
        vec![Event::Text("0,4".to_string())],
        vec![enter],
        vec![],
    ] {
        quadro(&ctx, campo_decimal(&mut valor, 2), eventos);
    }
    assert_eq!(valor, 0.4);
}
