//! Copying, pasting and duplicating items of the event (lot C1): the copy keeps the appearance of the item, each
//! paste is offset a little more and selected, a paste is undone in one step, descriptions are not copied.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_core::controller::Pane;
use pp_core::event_db::{LineKind, SpecialKind};
use pp_core::geometry::PointF;
use pp_core::special_color::SpecialColor;

#[test]
fn rectangles_are_copied_pasted_and_duplicated() {
    let folder = common::new_temp_folder("clipboard");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    if let Some(map) = common::find_sample_map() {
        std::fs::copy(map, folder.join("SampleMap.ocd")).unwrap();
    }
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));

    // Nothing to copy yet.
    assert!(!c.can_copy_selection().unwrap());
    assert!(!c.can_paste());

    // A purple rectangle, 2 mm wide lines, made with a click.
    c.begin_add_rectangle_special_mode(false, SpecialColor::UPPER_PURPLE, LineKind::Double, 2.0, 0.5, 0.0, 1.0);
    c.left_button_click(Pane::Map, PointF::new(10.0, 20.0), 0.1);
    let original_id = c.selection_mgr().selection().unwrap().selected_special;
    let original = (*c.event_db().get_special(original_id).unwrap()).clone();
    assert_eq!(original.kind, SpecialKind::Rectangle);

    assert!(c.can_copy_selection().unwrap());
    assert!(c.copy_selection().unwrap());
    assert!(c.can_paste());
    c.paste().unwrap();
    let first_id = c.selection_mgr().selection().unwrap().selected_special;
    assert_ne!(first_id, original_id, "the copy is selected");
    let first = (*c.event_db().get_special(first_id).unwrap()).clone();
    assert_eq!(first.kind, original.kind);
    assert_eq!(first.line_kind, original.line_kind);
    assert_eq!(first.line_width, original.line_width);
    assert_eq!(first.corner_radius, original.corner_radius);
    assert_eq!(first.color, original.color);
    assert_eq!(first.locations[0], PointF::new(original.locations[0].x + 3.0, original.locations[0].y - 3.0));

    // A second paste goes further.
    c.paste().unwrap();
    let second_id = c.selection_mgr().selection().unwrap().selected_special;
    let second = c.event_db().get_special(second_id).unwrap().locations[0];
    assert_eq!(second, PointF::new(original.locations[0].x + 6.0, original.locations[0].y - 6.0));

    // Undo removes the last paste only.
    let count = c.event_db().all_special_ids().len();
    c.undo().unwrap();
    assert_eq!(c.event_db().all_special_ids().len(), count - 1);

    // Duplicate copies the selected item and pastes it at once.
    c.selection_mgr().select_special(first_id).unwrap();
    c.duplicate_selection().unwrap();
    let dup_id = c.selection_mgr().selection().unwrap().selected_special;
    let dup = c.event_db().get_special(dup_id).unwrap().locations[0];
    assert_eq!(dup, PointF::new(first.locations[0].x + 3.0, first.locations[0].y - 3.0));
    drop(c);
    let _ = std::fs::remove_dir_all(&folder);
}
