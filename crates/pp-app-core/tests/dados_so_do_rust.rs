//! The data that the C# Purple Pen does not know are protected by a copy of the event, and the user is told; the
//! same for the fonts that the OCAD files need.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::dialogs::MessageBoxDialogViewModel;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::event_db::EventDB;
use pp_core::event_db::rust_only::{RustOnlyData, copy_path, set_copy_aside};
use pp_core::services::{DialogService, NonModalDialog};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Keeps the messages shown.
#[derive(Default)]
struct Mensagens(Mutex<Vec<String>>);

impl DialogService for Mensagens {
    fn show_dialog(&self, view_model: &mut dyn Any) -> bool {
        if let Some(vm) = view_model.downcast_mut::<MessageBoxDialogViewModel>() {
            self.0.lock().unwrap().push(vm.message.clone());
        }
        true
    }
    fn show_owned_dialog(&self, _: Arc<Mutex<dyn Any + Send>>, _: bool) -> Box<dyn NonModalDialog> {
        unreachable!("no owned dialog")
    }
}

impl Mensagens {
    fn tirar(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

/// The sample event in a folder of its own, without its route choices, as the C# program saves it.
fn evento() -> PathBuf {
    let pasta = common::new_temp_folder("dados_so_do_rust");
    let amostras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Samples");
    let mut texto = std::fs::read_to_string(amostras.join("Sample Event.ppen")).unwrap();
    while let Some(inicio) = texto.find("<routes>") {
        let fim = texto.find("</routes>").unwrap() + "</routes>".len();
        texto.replace_range(inicio..fim, "");
    }
    std::fs::write(pasta.join("Prova.ppen"), texto).unwrap();
    std::fs::copy(amostras.join("SampleMap.ocd"), pasta.join("SampleMap.ocd")).unwrap();
    pasta.join("Prova.ppen")
}

fn janela(ficheiro: &Path, mensagens: &Arc<Mensagens>) -> MainWindowViewModel {
    let mut services = common::services_with(Arc::default());
    services.dialog_service = Some(Arc::clone(mensagens) as Arc<dyn DialogService>);
    let mut vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    assert!(shared.lock().unwrap().load_initial_file(&ficheiro.to_string_lossy(), false));
    vm.update_state_on_idle().unwrap();
    vm
}

fn mudar(vm: &MainWindowViewModel, f: impl FnOnce(&mut EventDB)) {
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    let db = c.event_db_mut();
    db.undo_mgr_mut().begin_command(77001, "teste").unwrap();
    f(db);
    db.undo_mgr_mut().end_command(77001).unwrap();
}

/// Sets the interval between contours, which the C# program does not know.
fn por_terreno(db: &mut EventDB, intervalo: f32) {
    let mut event = (*db.get_event()).clone();
    event.contour_interval = intervalo;
    db.change_event(&event).unwrap();
}

fn gravar(vm: &mut MainWindowViewModel) {
    let shared = vm.controller().unwrap().clone();
    assert!(shared.lock().unwrap().save());
    vm.update_state_on_idle().unwrap();
}

#[test]
fn sem_dados_novos_nao_ha_copia_nem_aviso() {
    let ficheiro = evento();
    let mensagens = Arc::new(Mensagens::default());
    let mut vm = janela(&ficheiro, &mensagens);
    mensagens.tirar();
    gravar(&mut vm);
    assert_eq!(mensagens.tirar(), Vec::<String>::new());
    assert!(!copy_path(&ficheiro).unwrap().exists());
}

#[test]
fn a_copia_acompanha_o_evento_e_sobrevive_ao_programa_antigo() {
    let ficheiro = evento();
    let antigo = std::fs::read(&ficheiro).unwrap();
    let copia = copy_path(&ficheiro).unwrap();
    let mensagens = Arc::new(Mensagens::default());
    let mut vm = janela(&ficheiro, &mensagens);
    mensagens.tirar();

    mudar(&vm, |db| por_terreno(db, 5.0));
    gravar(&mut vm);
    let avisos = mensagens.tirar();
    assert_eq!(avisos.len(), 1, "{avisos:?}");
    assert!(avisos[0].contains("Prova (Rust).ppen"), "{}", avisos[0]);
    assert_eq!(std::fs::read(&ficheiro).unwrap(), std::fs::read(&copia).unwrap());

    // The next times the copy is renewed in silence.
    mudar(&vm, |db| por_terreno(db, 2.5));
    gravar(&mut vm);
    assert_eq!(mensagens.tirar(), Vec::<String>::new());
    let ultima = std::fs::read(&copia).unwrap();
    assert_eq!(std::fs::read(&ficheiro).unwrap(), ultima);

    // The other program saves the event without the data: the copy goes to a name that is not written again.
    std::fs::write(&ficheiro, &antigo).unwrap();
    let mut vm = janela(&ficheiro, &mensagens);
    let avisos = mensagens.tirar();
    let guardada = ficheiro.with_file_name("Prova (Rust 2).ppen");
    assert!(avisos.iter().any(|a| a.contains("Prova (Rust 2).ppen")), "{avisos:?}");
    assert_eq!(std::fs::read(&guardada).unwrap(), ultima);
    mudar(&vm, |db| por_terreno(db, 10.0));
    gravar(&mut vm);
    assert_eq!(std::fs::read(&guardada).unwrap(), ultima, "not replaced");
}

#[test]
fn uma_copia_aberta_nao_faz_outra() {
    assert_eq!(copy_path(Path::new("Prova (Rust).ppen")), None);
    assert_eq!(set_copy_aside(Path::new("Sem copia.ppen")), None);
    assert!(RustOnlyData::default().is_empty());
}

/// The files for OCAD use Roboto: the program knows whether the system has it.
#[test]
fn a_falta_dos_tipos_de_letra_e_conhecida() {
    for (has, falta) in [
        (None, false),
        (Some((|_| true) as fn(&str) -> bool), false),
        (Some(|_| false), true),
        (Some(|nome| nome == "Roboto"), true),
    ] {
        let mut services = common::services_with(Arc::default());
        services.system_has_font = has;
        let vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
        let shared = vm.controller().unwrap().clone();
        assert_eq!(shared.lock().unwrap().should_install_roboto_fonts(), falta);
    }
    assert!(!pp_skia::text::system_has_family("Um tipo de letra que não existe"));
}
