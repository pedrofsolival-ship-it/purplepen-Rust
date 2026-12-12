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

/// The first line object of the map (a `LineSymbol`) that a hit test at its first node finds again.
fn some_line(session: &MapEditSession) -> pp_map::symbol::SymbolId {
    for s in session.map().all_symbols() {
        if let Some(line) = s.as_any().and_then(|a| a.downcast_ref::<pp_map::symbol::LineSymbol>()) {
            use pp_map::symbol::LineLikeSymbol;
            let first = line.path().points()[0];
            if line.path().points().len() >= 3 && session.hit_test(first, 0.3) == Some(s.id()) {
                return s.id();
            }
        }
    }
    panic!("no line found");
}

#[test]
fn nodes_of_a_line_are_moved_added_and_deleted() {
    let Some((mut session, folder)) = open_copy("map_nodes") else { return };
    let id = some_line(&session);
    session.select(&[id], false);
    let (_, mut path) = session.selected_path().expect("a line is selected");
    let nodes = path.nodes.len();

    let target = pp_core::geometry::PointF::new(path.nodes[0].point.x + 3.0, path.nodes[0].point.y + 2.0);
    path.move_node(0, target);
    let new_index = path.insert_node(0).unwrap();
    session.set_selected_path(&path, "Nodes").unwrap();
    let (new_id, edited) = session.selected_path().unwrap();
    assert_ne!(new_id, id, "the line was replaced, as one change");
    assert_eq!(edited.nodes.len(), nodes + 1);
    assert_eq!(edited.nodes[0].point, target);
    assert_eq!(edited.nodes[new_index].point, path.nodes[new_index].point);

    let mut fewer = edited.clone();
    assert!(fewer.delete_node(new_index));
    session.set_selected_path(&fewer, "Nodes").unwrap();
    assert_eq!(session.selected_path().unwrap().1.nodes.len(), nodes);

    session.undo().unwrap();
    session.undo().unwrap();
    assert!(session.hit_test(path.nodes[1].point, 0.3).is_some());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn points_lines_and_areas_are_drawn_with_the_symbols_of_the_map() {
    use pp_core::map_editor::session::DrawKind;
    let Some((mut session, folder)) = open_copy("map_draw") else { return };
    let symbols = session.drawable_symbols();
    let of = |k: DrawKind| symbols.iter().find(|s| s.kind == k).expect("a symbol of each kind").clone();
    let count = session.map().all_symbols().len();
    let b = session.map().bounds();
    let c = PointF::new(b.x + b.width / 2.0, b.y + b.height / 2.0);

    session.add_object(of(DrawKind::Point).id, &[c], "Draw").unwrap();
    session
        .add_object(
            of(DrawKind::Line).id,
            &[c, PointF::new(c.x + 20.0, c.y), PointF::new(c.x + 20.0, c.y + 20.0)],
            "Draw",
        )
        .unwrap();
    let area = of(DrawKind::Area);
    session
        .add_object(area.id, &[c, PointF::new(c.x - 30.0, c.y), PointF::new(c.x - 30.0, c.y - 30.0)], "Draw")
        .unwrap();
    assert_eq!(session.map().all_symbols().len(), count + 3);
    assert_eq!(session.selection_names(), vec![format!("{} {}", area.number, area.name)]);
    let (_, path) = session.selected_path().expect("the new area is selected");
    assert!(path.closed && path.nodes.len() == 3);
    assert!(session.add_object(area.id, &[c, c], "Draw").is_err(), "an area needs three points");

    // The new objects are saved with the map.
    session.save().unwrap();
    let reopened = MapEditSession::open(session.path(), &common::map_services()).unwrap();
    assert_eq!(reopened.map().all_symbols().len(), count + 3);
    session.undo().unwrap();
    assert_eq!(session.map().all_symbols().len(), count + 2);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_controller_draws_a_line_with_clicks() {
    use pp_core::controller::Pane;
    use pp_core::map_editor::session::DrawKind;
    let Some((vm, folder)) = controller_with_event("map_draw_controller") else { return };
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    c.begin_map_editing().unwrap();
    let symbol = c.map_edit_summary().symbols.into_iter().find(|s| s.kind == DrawKind::Line).unwrap();
    let count = c.map_edit_session().unwrap().map().all_symbols().len();
    c.begin_map_drawing(symbol.id).unwrap();
    assert_eq!(c.map_edit_summary().drawing.map(|d| d.1), Some(DrawKind::Line));
    for x in [0.0, 10.0, 20.0] {
        c.left_button_down(Pane::Map, PointF::new(x, 5.0), 0.1);
    }
    assert_eq!(c.map_edit_summary().drawing.map(|d| d.2), Some(3));
    // A click on the last point ends the line.
    c.left_button_down(Pane::Map, PointF::new(20.0, 5.0), 0.1);
    assert_eq!(c.map_edit_session().unwrap().map().all_symbols().len(), count + 1);
    assert_eq!(c.map_edit_summary().drawing.map(|d| d.2), Some(0));
    // Undo applies to the map while drawing.
    c.undo().unwrap();
    assert_eq!(c.map_edit_session().unwrap().map().all_symbols().len(), count);
    drop(c);
    let _ = std::fs::remove_dir_all(&folder);
}
