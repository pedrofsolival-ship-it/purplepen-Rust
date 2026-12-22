//! The commands of the menus that were hidden or did nothing, and the update of the window when one part of it fails.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::main_window::MainWindowViewModel;
use pp_app_core::main_window_commands::command_info;
use pp_core::change_event;
use pp_core::event_db::SpecialKind;
use std::path::Path;
use std::sync::Arc;

/// The main window with the sample event.
fn janela() -> MainWindowViewModel {
    let services = common::services_with(Arc::new(common::RecordingDialogs::default()));
    let vm = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let evento = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Samples/Sample Event.ppen");
    let shared = vm.controller().unwrap().clone();
    assert!(shared.lock().unwrap().load_initial_file(&evento.to_string_lossy(), false));
    vm
}

fn visivel(vm: &MainWindowViewModel, nome: &str) -> bool {
    command_info(nome).unwrap().visible.is_none_or(|f| f(vm))
}

/// The out-of-bounds area can be added with every map standard: the menus have an item for each icon, with the same
/// command, and only one of them is shown.
#[test]
fn a_area_proibida_existe_em_todas_as_normas() {
    let mut vm = janela();
    let shared = vm.controller().unwrap().clone();
    for norma in ["2000", "2017", "Spr2019"] {
        shared.lock().unwrap().change_map_standard(norma).unwrap();
        vm.update_state_on_idle().unwrap();
        assert!(visivel(&vm, "AddOutOfBoundsCommand"), "map standard {norma}");
        assert!(vm.execute_command("AddOutOfBoundsCommand", None).unwrap());
        let mut c = shared.lock().unwrap();
        assert!(!c.is_default_mode(), "the area is being drawn");
        c.cancel_mode();
    }
}

/// The commands that are not in this version are not offered.
#[test]
fn os_comandos_que_nada_fazem_nao_aparecem() {
    let mut vm = janela();
    vm.update_state_on_idle().unwrap();
    assert!(!visivel(&vm, "AddDescriptionLanguageCommand"));
    assert!(!visivel(&vm, "MergeSymbolsCommand"));
}

/// An item that cannot be drawn gives an error, but the parts of the window that do not need the course are updated.
/// (An image that cannot be decoded is drawn as a placeholder, without an error; the tabs come from the same state as
/// the course, so they fail with it.)
#[test]
fn um_erro_nao_impede_o_resto_da_atualizacao() {
    let mut vm = janela();
    let shared = vm.controller().unwrap().clone();
    {
        let mut c = shared.lock().unwrap();
        let db = c.event_db_mut();
        db.undo_mgr_mut().begin_command(77001, "item").unwrap();
        // A first aid post without a location.
        change_event::add_line_area_special(db, SpecialKind::FirstAid, &[]).unwrap();
        db.undo_mgr_mut().end_command(77001).unwrap();
    }
    assert!(!vm.window_title.contains("Sample Event"), "{}", vm.window_title);
    assert!(vm.update_state_on_idle().is_err(), "the error is returned");
    assert!(vm.window_title.contains("Sample Event"), "{}", vm.window_title);
}
