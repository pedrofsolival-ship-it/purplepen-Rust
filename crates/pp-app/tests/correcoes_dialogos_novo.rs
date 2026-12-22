//! The parts of the corrections of the dialogs that only have a public function in the corrected version: the filter of
//! a saved file, from its extension (JAN-02), and the texts without their access key (JAN-04).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app::dialogos::sem_tecla;
use pp_app::seletor_ficheiros::{filtro_do_ficheiro, ler_filtros};
use std::path::Path;

#[test]
fn o_filtro_vem_da_extensao_quando_so_um_a_tem() {
    let equipas = ler_filtros("IOF XML 3.0|*.xml|Spreadsheet (CSV)|*.csv");
    assert_eq!(filtro_do_ficheiro(&equipas, Path::new("a/Relay.csv"), 0), 1);
    assert_eq!(filtro_do_ficheiro(&equipas, Path::new("a/Relay.CSV"), 0), 1);
    assert_eq!(filtro_do_ficheiro(&equipas, Path::new("a/Relay.xml"), 1), 0);
    assert_eq!(filtro_do_ficheiro(&equipas, Path::new("a/Relay.txt"), 1), 1, "no filter has it: unchanged");
    // Two filters with the same extension, and the filter of every file, decide nothing.
    let xml = ler_filtros("IOF XML version 3.0|*.xml|IOF XML version 2.0.3|*.xml");
    assert_eq!(filtro_do_ficheiro(&xml, Path::new("a/evento.xml"), 1), 1);
    let evento = ler_filtros("Purple Pen files|*.ppen|All files|*.*");
    assert_eq!(filtro_do_ficheiro(&evento, Path::new("a/evento.ppen"), 1), 0);
    assert_eq!(filtro_do_ficheiro(&evento, Path::new("a/evento.txt"), 1), 1);
}

#[test]
fn os_textos_dos_botoes_perdem_a_marca_da_tecla() {
    assert_eq!(sem_tecla("NewEventWizard_nextButton_Text", "_Next >"), "Next >");
    assert_eq!(sem_tecla("NewEventWizard_backButton_Text", "< _Back"), "< Back");
    assert_eq!(sem_tecla("NewEventWizard_finishButton_Text", "_Finish"), "Finish");
}
