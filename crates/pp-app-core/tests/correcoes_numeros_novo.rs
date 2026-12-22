//! JAN-03: the functions added for the measurements (they do not exist in the version before the correction).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::support::{try_parse_decimal, try_parse_decimal_f64, try_parse_float};

#[test]
fn a_virgula_unica_depende_do_campo() {
    assert_eq!(try_parse_float("4,500"), Some(4500.0));
    assert_eq!(try_parse_decimal("4,500"), Some(4.5));
    assert_eq!(try_parse_decimal("1,234,567"), Some(1_234_567.0));
    assert_eq!(try_parse_decimal("12,34,5"), None);
}

#[test]
fn a_dupla_precisao_nao_passa_pela_simples() {
    assert_eq!(try_parse_decimal_f64("0,35"), Some(0.35));
    assert_eq!(try_parse_decimal_f64("0.35"), Some(0.35));
    assert_eq!(try_parse_decimal_f64("abc"), None);
}
