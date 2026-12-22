//! JAN-03: the numbers typed in the dialogs with a decimal comma. Before, the comma was dropped: "4,5" km was stored as
//! 45 km and "12,5" m of climb as 125 m.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::support::{try_parse_float, try_parse_float_strict};
use pp_app_core::dialogs::{
    AddCourseDialogViewModel, AllControlsPropertiesDialogViewModel, EventFileDialogViewModel, NewEventWizardViewModel,
};
use pp_core::event_db::MapType;

/// The length in meters of a text in kilometers, when the dialog accepts it.
fn comprimento(texto: &str) -> Option<f32> {
    if AddCourseDialogViewModel::validate_length(texto).is_some() {
        return None;
    }
    let mut vm = AddCourseDialogViewModel::default();
    vm.set_length_text(texto);
    vm.length()
}

/// The climb in meters of a text, when the dialog accepts it.
fn desnivel(texto: &str) -> Option<f32> {
    if AddCourseDialogViewModel::validate_climb(texto).is_some() {
        return None;
    }
    let mut vm = AddCourseDialogViewModel::default();
    vm.set_climb_text(texto);
    Some(vm.climb())
}

#[test]
fn o_comprimento_aceita_a_virgula_decimal() {
    assert_eq!(comprimento("4,5"), Some(4500.0));
    assert_eq!(comprimento("4.5"), Some(4500.0));
    assert_eq!(comprimento(" 12,25 "), Some(12250.0));
    assert_eq!(comprimento("0,5"), Some(500.0));
}

#[test]
fn no_comprimento_uma_virgula_com_tres_algarismos_tambem_e_decimal() {
    assert_eq!(comprimento("4,500"), Some(4500.0));
    assert_eq!(comprimento("99,999"), Some(99999.0));
}

#[test]
fn o_desnivel_aceita_a_virgula_decimal() {
    assert_eq!(desnivel("12,5"), Some(12.5));
    assert_eq!(desnivel("12.5"), Some(12.5));
    assert_eq!(desnivel("1,250"), Some(1.25));
    // With both separators the last one is the decimal separator.
    assert_eq!(desnivel("1.250,5"), Some(1250.5));
    assert_eq!(desnivel("1,250.5"), Some(1250.5));
}

#[test]
fn a_validacao_usa_o_mesmo_valor_que_e_gravado() {
    // Before, "0,05" was 5 and "100,5" was 1005.
    assert_eq!(comprimento("0,05"), Some(50.0));
    assert_eq!(comprimento("100,5"), None);
    assert_eq!(desnivel("9998,5"), Some(9998.5));
    assert_eq!(desnivel("9999,5"), None);
}

#[test]
fn separadores_sem_sentido_nao_sao_numeros() {
    assert_eq!(comprimento("4,5,5"), None);
    assert_eq!(comprimento("1,2.3,4"), None);
    assert_eq!(desnivel("12,34,567"), None);
    assert_eq!(desnivel(","), None);
}

/// The scales accept the thousands ("15,000") and the decimal comma ("7500,5").
#[test]
fn as_escalas_aceitam_milhares_e_virgula_decimal() {
    let mut evento = EventFileDialogViewModel { map_type: MapType::PDF, ..EventFileDialogViewModel::default() };
    let mut todos = AllControlsPropertiesDialogViewModel::default();
    let mut assistente = NewEventWizardViewModel::default();
    let mut percurso = AddCourseDialogViewModel::default();
    for (texto, escala) in [
        ("15,000", 15000.0),
        ("15000", 15000.0),
        ("7500,5", 7500.5),
        ("12500,00", 12500.0),
        ("1,000,000", 1_000_000.0),
        ("1.000.000", 1_000_000.0),
        ("15.000,0", 15000.0),
    ] {
        evento.scale_text = texto.to_string();
        todos.print_scale_text = texto.to_string();
        assistente.scale_text = texto.to_string();
        assistente.print_scale_text = texto.to_string();
        percurso.print_scale_text = texto.to_string();
        assert_eq!(evento.map_scale(), escala, "{texto}");
        assert!(evento.is_ok_enabled(), "{texto}");
        assert_eq!(todos.print_scale(), escala, "{texto}");
        assert_eq!(assistente.map_scale(), escala, "{texto}");
        assert_eq!(assistente.default_print_scale(), escala, "{texto}");
        assert_eq!(percurso.print_scale(), escala, "{texto}");
    }
}

#[test]
fn a_resolucao_aceita_milhares_e_virgula_decimal() {
    let mut evento = EventFileDialogViewModel {
        map_type: MapType::Bitmap,
        scale_text: "10000".to_string(),
        ..EventFileDialogViewModel::default()
    };
    for (texto, dpi) in [("1,200", 1200.0), ("300,5", 300.5), ("299,72", 299.72)] {
        evento.dpi_text = texto.to_string();
        assert_eq!(evento.dpi(), dpi, "{texto}");
        assert!(evento.is_ok_enabled(), "{texto}");
    }
}

#[test]
fn o_sinal_o_expoente_e_as_palavras_continuam() {
    assert_eq!(try_parse_float("-2,5"), Some(-2.5));
    assert_eq!(try_parse_float("+1,234.5"), Some(1234.5));
    assert_eq!(try_parse_float("1,5e3"), Some(1500.0));
    assert_eq!(try_parse_float("0,125"), Some(0.125));
    assert_eq!(try_parse_float(""), None);
    assert!(try_parse_float("NaN").unwrap().is_nan());
    // The strict variant (the resolution of the images, `NumberStyles.Float`) still has no separator of thousands.
    assert_eq!(try_parse_float_strict("1,000"), None);
    assert_eq!(try_parse_float_strict("1.000.000"), None);
    assert_eq!(try_parse_float_strict("150.5"), Some(150.5));
}
