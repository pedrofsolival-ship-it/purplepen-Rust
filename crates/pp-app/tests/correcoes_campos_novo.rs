//! JAN-07: the reading of the numeric field (it does not exist in the version before the correction).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_ui::numero::ler_decimal;

#[test]
fn o_campo_numerico_le_virgula_e_ponto() {
    assert_eq!(ler_decimal("0,35"), Some(0.35));
    assert_eq!(ler_decimal("0.35"), Some(0.35));
    assert_eq!(ler_decimal(" 1 250,5 "), Some(1250.5));
    assert_eq!(ler_decimal("\u{2212}2,5"), Some(-2.5));
    assert_eq!(ler_decimal("1.234,5"), Some(1234.5));
}

#[test]
fn o_campo_numerico_recusa_o_que_nao_e_um_numero() {
    for texto in ["", ",", "abc", "NaN", "Infinity", "1,2,3"] {
        assert_eq!(ler_decimal(texto), None, "{texto}");
    }
}
