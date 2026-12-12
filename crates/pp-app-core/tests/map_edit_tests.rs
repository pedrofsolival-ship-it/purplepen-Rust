//! Editing the objects of a map (batch B1): select, move, delete, undo and redo, snapshots for drawing, and saving
//! into the map file with a dated backup.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_core::geometry::PointF;
use pp_core::map_editor::session::MapEditSession;

/// A session on a copy of the sample map, in its own folder.
fn open_copy(prefix: &str) -> Option<(MapEditSession, std::path::PathBuf)> {
    let map_file = common::find_sample_map()?;
    let folder = common::new_temp_folder(prefix);
    let copy = folder.join("Mapa.ocd");
    std::fs::copy(&map_file, &copy).unwrap();
    Some((MapEditSession::open(&copy, &common::map_services()).unwrap(), folder))
}

/// The first object that a hit test at the centre of its bounding box finds again.
fn some_object(session: &MapEditSession) -> (pp_map::symbol::SymbolId, PointF) {
    for s in session.map().all_symbols() {
        let b = s.bounding_box();
        let c = PointF::new(b.x + b.width / 2.0, b.y + b.height / 2.0);
        if b.width < 20.0 && session.hit_test(c, 0.5) == Some(s.id()) {
            return (s.id(), c);
        }
    }
    panic!("no object found");
}

#[test]
fn move_delete_undo_redo() {
    let Some((mut session, folder)) = open_copy("map_edit") else { return };
    let count = session.map().all_symbols().len();
    let (id, centre) = some_object(&session);
    session.select(&[id], false);
    let before = session.selection_bounds().unwrap();
    assert_eq!(session.selection_outlines().len(), 1);
    assert_eq!(session.selection_names().len(), 1);

    session.move_selection(10.0, -5.0, "Move").unwrap();
    let after = session.selection_bounds().unwrap();
    assert!((after.x - before.x - 10.0).abs() < 0.01 && (after.y - before.y + 5.0).abs() < 0.01);
    assert_eq!(session.map().all_symbols().len(), count);
    assert!(session.is_dirty());
    assert!(session.hit_test(PointF::new(centre.x + 10.0, centre.y - 5.0), 0.5).is_some());

    session.undo().unwrap();
    assert!(session.selection().is_empty(), "the moved object is gone after the undo");
    assert_eq!(session.hit_test(centre, 0.5), Some(id), "the same object is back");
    session.redo().unwrap();
    assert_eq!(session.map().all_symbols().len(), count);

    let (id2, _) = some_object(&session);
    session.select(&[id2], false);
    session.delete_selection("Delete").unwrap();
    assert_eq!(session.map().all_symbols().len(), count - 1);
    assert_eq!(session.undo_name().as_deref(), Some("Delete"));
    session.undo().unwrap();
    assert_eq!(session.map().all_symbols().len(), count);
    assert!(session.can_redo());

    // The snapshot draws the same objects.
    assert_eq!(session.snapshot().unwrap().all_symbols().len(), count);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn save_keeps_a_backup_and_the_changes() {
    let Some((mut session, folder)) = open_copy("map_edit_save") else { return };
    let original = std::fs::read(session.path()).unwrap();
    let count = session.map().all_symbols().len();
    let (id, _) = some_object(&session);
    session.select(&[id], false);
    session.delete_selection("Delete").unwrap();
    let backup = session.save().unwrap().expect("a backup at the first save");
    assert!(!session.is_dirty());
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert!(backup.file_name().unwrap().to_string_lossy().ends_with(".ocd.bak"));

    let reopened = MapEditSession::open(session.path(), &common::map_services()).unwrap();
    assert_eq!(reopened.map().all_symbols().len(), count - 1);
    // No second backup in the same session.
    assert_eq!(session.save().unwrap(), None);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The controller with the route choice demonstration event, copied with the sample map into a folder.
fn controller_with_event(prefix: &str) -> Option<(pp_app_core::main_window::MainWindowViewModel, std::path::PathBuf)> {
    let map_file = common::find_sample_map()?;
    let folder = common::new_temp_folder(prefix);
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    std::fs::copy(&map_file, folder.join("SampleMap.ocd")).unwrap();
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    assert!(shared.lock().unwrap().load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));
    Some((vm, folder))
}

#[test]
fn the_controller_edits_moves_undoes_and_saves_the_map() {
    use pp_core::controller::{DragAction, Pane};
    let Some((vm, folder)) = controller_with_event("map_edit_controller") else { return };
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.can_edit_map_objects());
    c.begin_map_editing().unwrap();
    assert!(c.is_map_edit_mode());

    // A click on an object selects it, a drag moves it.
    let (id, centre) = some_object(c.map_edit_session().unwrap());
    assert_eq!(c.left_button_down(Pane::Map, centre, 0.1), DragAction::DelayedDrag);
    assert_eq!(c.map_edit_session().unwrap().selection(), &[id]);
    let target = PointF::new(centre.x + 5.0, centre.y);
    c.left_button_drag(Pane::Map, target, centre, 0.1);
    c.left_button_end_drag(Pane::Map, target, centre, 0.1);
    let summary = c.map_edit_summary();
    assert!(summary.editing && summary.selecting && summary.dirty);
    assert_eq!(summary.selection.len(), 1);
    assert!(c.is_dirty(), "the event is dirty while the map has changes not saved");
    let status = c.get_undo_status();
    assert!(status.can_undo);

    // Undo applies to the map, and Delete deletes the selected object of the map.
    c.undo().unwrap();
    assert_eq!(c.map_edit_session().unwrap().hit_test(centre, 0.5), Some(id));
    let count = c.map_edit_session().unwrap().map().all_symbols().len();
    c.left_button_down(Pane::Map, centre, 0.1);
    assert!(c.can_delete_selection().unwrap());
    assert!(c.delete_selection().unwrap());
    assert_eq!(c.map_edit_session().unwrap().map().all_symbols().len(), count - 1);
    // The map display draws the edited map.
    assert_eq!(c.map_display().map().unwrap().all_symbols().len(), count - 1);

    // Saving the event saves the map, with a backup, and selecting goes on.
    assert!(c.save());
    assert!(!c.is_dirty());
    assert!(c.is_map_edit_mode());
    let names = common::file_names(&folder);
    assert!(names.iter().any(|n| n.starts_with("SampleMap.") && n.ends_with(".ocd.bak")), "{names:?}");

    // Ending the session reads the map file again: the saved change is there.
    c.end_map_editing();
    assert!(!c.is_editing_map());
    assert_eq!(c.map_display().map().unwrap().all_symbols().len(), count - 1);
    drop(c);
    let _ = std::fs::remove_dir_all(&folder);
}
