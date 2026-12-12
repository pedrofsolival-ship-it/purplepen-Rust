//! The position, size and angle of the items of the event typed as numbers (lot C2): a rectangle is moved and
//! stretched from its top left corner, each change is one undo, points keep their size, the crossing point and the
//! rectangles turn (lot C3a).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_core::controller::Pane;
use pp_core::controller::item_geometry::{ItemGeometry, MIN_SIZE};
use pp_core::event_db::{LineKind, SpecialKind};
use pp_core::geometry::PointF;
use pp_core::special_color::SpecialColor;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn items_are_moved_stretched_and_turned_by_numbers() {
    let folder = common::new_temp_folder("item-geometry");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));

    // Nothing selected: no fields.
    assert!(c.selected_item_geometry().unwrap().is_none());

    // A rectangle made with a click.
    c.begin_add_rectangle_special_mode(false, SpecialColor::UPPER_PURPLE, LineKind::Single, 0.35, 0.0, 0.0, 0.0);
    c.left_button_click(Pane::Map, PointF::new(10.0, 20.0), 0.1);
    let g: ItemGeometry = c.selected_item_geometry().unwrap().expect("the rectangle is selected");
    assert_eq!(g.kind, SpecialKind::Rectangle);
    assert!(g.can_change_width && g.can_change_height);
    assert_eq!(g.angle, Some(0.0), "a rectangle can turn");
    assert!(!g.keep_proportions);
    let id = g.special_id;

    // Moved and stretched: the top left corner goes where it was typed, the size is the new one.
    c.set_item_geometry(id, 50.0, 80.0, g.width * 2.0, 10.0, None).unwrap();
    let n = c.selected_item_geometry().unwrap().unwrap();
    assert!(close(n.left, 50.0) && close(n.top, 80.0), "{n:?}");
    assert!(close(n.width, g.width * 2.0) && close(n.height, 10.0), "{n:?}");
    assert_eq!(c.event_db().get_special(id).unwrap().locations.len(), 2);

    // The same values change nothing (no undo step: the two undos below go back to the start).
    c.set_item_geometry(id, n.left, n.top, n.width, n.height, None).unwrap();

    // A size below the minimum is raised to it.
    c.set_item_geometry(id, 50.0, 80.0, 0.0, 10.0, None).unwrap();
    assert!(close(c.selected_item_geometry().unwrap().unwrap().width, MIN_SIZE));

    // Each change is one undo.
    c.undo().unwrap();
    let back = c.selected_item_geometry().unwrap().unwrap();
    assert!(close(back.width, g.width * 2.0));
    c.undo().unwrap();
    let back = c.selected_item_geometry().unwrap().unwrap();
    assert!(close(back.left, g.left) && close(back.top, g.top) && close(back.width, g.width), "{back:?}");

    // A rectangle turns around its center, its corners unchanged; one undo turns it back.
    c.set_item_geometry(id, back.left, back.top, back.width, back.height, Some(30.0)).unwrap();
    let turned = (*c.event_db().get_special(id).unwrap()).clone();
    assert!(close(turned.orientation, 30.0));
    assert_eq!(c.selected_item_geometry().unwrap().unwrap().angle, Some(30.0));
    c.undo().unwrap();
    assert_eq!(c.event_db().get_special(id).unwrap().orientation, 0.0);

    // The rotation handle above the rectangle turns it with the mouse, in one command (lot C3b).
    let obj = c.selection_mgr().selected_course_objects().unwrap().unwrap()[0].clone();
    let handle = obj.get_handles().expect("the rectangle has handles")[8];
    let center = obj.rotation_center;
    assert!(obj.is_rotation_handle(handle));
    let target = PointF::new(center.x - 10.0, center.y);
    c.left_button_down(Pane::Map, handle, 0.1);
    c.left_button_drag(Pane::Map, target, handle, 0.1);
    c.left_button_end_drag(Pane::Map, target, handle, 0.1);
    assert!(close(c.event_db().get_special(id).unwrap().orientation, 90.0));
    c.undo().unwrap();
    assert_eq!(c.event_db().get_special(id).unwrap().orientation, 0.0);

    // With «Keep proportions», a corner handle keeps the proportions of the rectangle.
    c.set_keep_proportions(true);
    assert!(c.selected_item_geometry().unwrap().unwrap().keep_proportions);
    let before = c.selected_item_geometry().unwrap().unwrap();
    let obj = c.selection_mgr().selected_course_objects().unwrap().unwrap()[0].clone();
    let corner = obj.get_handles().unwrap()[2];
    let target = PointF::new(corner.x + before.width, corner.y);
    c.left_button_down(Pane::Map, corner, 0.1);
    c.left_button_drag(Pane::Map, target, corner, 0.1);
    c.left_button_end_drag(Pane::Map, target, corner, 0.1);
    let after = c.selected_item_geometry().unwrap().unwrap();
    assert!(close(after.width, before.width * 2.0), "{before:?} {after:?}");
    assert!(close(after.width / after.height, before.width / before.height), "{before:?} {after:?}");
    c.set_keep_proportions(false);

    // A registration mark has no size: only its position changes.
    c.begin_add_point_special_mode(SpecialKind::RegMark).unwrap();
    c.left_button_click(Pane::Map, PointF::new(-30.0, 120.0), 0.1);
    let mark = c.selected_item_geometry().unwrap().expect("the mark is selected");
    assert!(!mark.can_change_width && !mark.can_change_height);
    c.set_item_geometry(mark.special_id, -20.0, 110.0, 99.0, 99.0, None).unwrap();
    let loc = c.event_db().get_special(mark.special_id).unwrap().locations.clone();
    assert_eq!(loc, vec![PointF::new(-20.0, 110.0)]);

    // A crossing point turns.
    c.begin_add_point_special_mode(SpecialKind::OptCrossing).unwrap();
    c.left_button_click(Pane::Map, PointF::new(0.0, 100.0), 0.1);
    if !c.is_default_mode() {
        // The crossing point is turned with a second click.
        c.left_button_click(Pane::Map, PointF::new(0.0, 110.0), 0.1);
    }
    let crossing = c.selected_item_geometry().unwrap().expect("the crossing point is selected");
    assert_eq!(crossing.kind, SpecialKind::OptCrossing);
    assert!(crossing.angle.is_some());
    c.set_item_geometry(crossing.special_id, crossing.left, crossing.top, 0.0, 0.0, Some(-30.0)).unwrap();
    assert!(close(c.event_db().get_special(crossing.special_id).unwrap().orientation, 330.0));
    drop(c);
    let _ = std::fs::remove_dir_all(&folder);
}
