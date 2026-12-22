//! The numeric field of the decimal numbers, for all the views: the `DragValue` of egui only reads a decimal point and
//! applies what is typed at each key, so "0,35" left the value at 0 (or at the minimum). This one reads a comma or a
//! point, and applies the text only when the field is left (Enter, Tab or a click elsewhere); Esc keeps the old value.

use egui::DragValue;
use egui::emath::Numeric;
use pp_app_core::dialogs::support::try_parse_decimal_f64;

/// The number typed in a field, with a comma or a point as the decimal separator (see [`try_parse_decimal_f64`]).
/// Spaces are ignored and the minus sign of Unicode is accepted, as in the fields of egui; `None` when it is not a
/// number.
pub fn ler_decimal(texto: &str) -> Option<f64> {
    let limpo: String =
        texto.chars().filter(|c| !c.is_whitespace()).map(|c| if c == '\u{2212}' { '-' } else { c }).collect();
    try_parse_decimal_f64(&limpo).filter(|v| v.is_finite())
}

/// A `DragValue` for a decimal number, shown with `decimais` decimals. The caller adds the range, the speed and the
/// suffix. Leaving the field without changing its text keeps the value, even when it has more decimals than shown.
pub fn campo_decimal<N: Numeric>(valor: &mut N, decimais: usize) -> DragValue<'_> {
    let atual = valor.to_f64();
    let mostrado = format!("{atual:.decimais$}").parse::<f64>().ok();
    DragValue::new(valor)
        .fixed_decimals(decimais)
        .custom_formatter(|v, decimais| {
            let (minimo, maximo) = (*decimais.start(), *decimais.end());
            let mut texto = format!("{v:.maximo$}");
            for _ in minimo..maximo {
                if !texto.ends_with('0') {
                    break;
                }
                texto.pop();
            }
            texto.trim_end_matches('.').replace('.', pp_core::util::display_decimal_separator())
        })
        .custom_parser(move |texto| ler_decimal(texto).map(|v| if Some(v) == mostrado { atual } else { v }))
        .update_while_editing(false)
}
