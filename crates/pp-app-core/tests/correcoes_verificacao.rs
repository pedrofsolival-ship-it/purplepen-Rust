//! The corrections found by the independent review of the interface (VER-01 to VER-05): the numbers of the dialogs with
//! the decimal comma, and the texts in Portuguese.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::support::{try_parse_decimal, try_parse_float};
use pp_app_core::dialogs::{AddCourseDialogViewModel, CreateImageFilesDialogViewModel, EventFileDialogViewModel};
use pp_core::event_db::{EventDB, MapType};
use pp_core::undo::UndoMgr;
use pp_core::{textos, util};

/// VER-01: "100.000" was accepted as the scale 1:100, and "15.000" was refused.
#[test]
fn na_escala_o_ponto_tambem_separa_os_milhares() {
    let mut evento = EventFileDialogViewModel { map_type: MapType::PDF, ..EventFileDialogViewModel::default() };
    for (texto, escala) in [("15.000", 15_000.0), ("100.000", 100_000.0), ("7500.5", 7500.5)] {
        evento.scale_text = texto.to_string();
        assert_eq!(evento.map_scale(), escala, "{texto}");
        assert!(evento.is_ok_enabled(), "{texto}");
    }
    assert_eq!(try_parse_float("0.125"), Some(0.125));
    assert_eq!(try_parse_float("96.5"), Some(96.5));
    // A measurement keeps the point as the decimal separator.
    assert_eq!(try_parse_decimal("4.500"), Some(4.5));
}

/// VER-02: "96,5" gave 200 dots per inch, without a warning.
#[test]
fn a_resolucao_das_imagens_aceita_a_virgula() {
    let mut vm = CreateImageFilesDialogViewModel::default();
    for (texto, dpi) in [("96,5", 96.5), ("96.5", 96.5), ("300", 300.0), ("1,000", 200.0), ("abc", 200.0)] {
        vm.dpi_text = texto.to_string();
        assert_eq!(vm.settings(&EventDB::new(UndoMgr::new(5))).dpi, dpi, "{texto}");
    }
}

/// VER-03: the length of the properties was shown with a point, and that of the description with a comma.
#[test]
fn o_comprimento_mostra_o_separador_do_programa() {
    util::set_display_decimal_separator(",");
    let mut vm = AddCourseDialogViewModel::default();
    vm.set_length(Some(4500.0));
    assert_eq!(vm.length_text(), "4,5");
    assert_eq!(vm.length(), Some(4500.0));
    assert!(!vm.has_errors());
}

/// VER-04, VER-05: the Portuguese texts that were missing, had no place for their value or were of Brazil.
#[test]
fn os_textos_em_portugues() {
    let pt = |conjunto: &str, chave: &str| {
        textos::consultar_em("pt", conjunto, chave).unwrap_or_else(|| panic!("no text {chave}"))
    };
    assert!(pt("UIText", "UpdateCheck_upToDate_Text").contains("{0}"));
    assert!(pt("UIText", "UpdateCheck_failed_Text").contains("{0}"));
    for (conjunto, prefixo) in [("StatusBarText", ""), ("UIText", "StatusBarText_")] {
        assert!(pt(conjunto, &format!("{prefixo}AddingMapExchangeToControl")).contains("\"{0}\""));
    }
    for (conjunto, prefixo) in [("SelectionDescriptionText", ""), ("UIText", "SelectionDescriptionText_")] {
        assert_eq!(pt(conjunto, &format!("{prefixo}CustomizedSymbolDesc")), "Descrição de símbolo personalizado");
    }
    for (conjunto, prefixo) in [("MiscText", ""), ("UIText", "MiscText_")] {
        assert!(pt(conjunto, &format!("{prefixo}BadLength")).contains("0,1 a 99,9"));
    }
    assert!(pt("UIText", "AboutForm_freeLabel_Text").contains("partilhado"));
}
