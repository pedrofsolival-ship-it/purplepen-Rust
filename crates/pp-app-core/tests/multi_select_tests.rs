//! Several items of the event selected together (lot C4a): Shift and a click adds an item or takes it out, Shift
//! and a drag over an empty part of the map selects the items inside a rectangle, a drag on one of them moves them
//! all in one command, Delete deletes them all in one command, a click without Shift ends the selection; aligned
//! and distributed (lot C4b).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_core::controller::{Controller, Pane};
use pp_core::event_db::{LineKind, Special};
use pp_core::geometry::PointF;
use pp_core::object_store::Id;
use pp_core::special_color::SpecialColor;

const PX: f32 = 0.1;

/// Adds a rectangle with a click (a 60 mm square from the point) and returns it.
fn rectangle(c: &mut Controller, at: PointF) -> Id<Special> {
    c.begin_add_rectangle_special_mode(false, SpecialColor::UPPER_PURPLE, LineKind::Single, 0.35, 0.0, 0.0, 0.0);
    c.left_button_click(Pane::Map, at, PX);
    c.selection_mgr().selection().unwrap().selected_special
}

/// A point on the left edge of a rectangle, where a click hits it.
fn edge(c: &mut Controller, id: Id<Special>) -> PointF {
    let l = c.event_db().get_special(id).unwrap().locations.clone();
    PointF::new(l[0].x.min(l[1].x), (l[0].y + l[1].y) / 2.0)
}

fn shift_click(c: &mut Controller, at: PointF) {
    c.set_shift_held(true);
    c.left_button_click(Pane::Map, at, PX);
    c.set_shift_held(false);
}

#[test]
fn several_items_are_selected_moved_and_deleted_together() {
    let folder = common::new_temp_folder("multi-select");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));

    // Three rectangles (60 mm squares from the click) one above the other, apart.
    let a = rectangle(&mut c, PointF::new(-60.0, 150.0));
    let b = rectangle(&mut c, PointF::new(-60.0, 50.0));
    let d = rectangle(&mut c, PointF::new(-60.0, -50.0));
    let (ea, eb, ed) = (edge(&mut c, a), edge(&mut c, b), edge(&mut c, d));

    // One item selected: no multiple selection.
    c.left_button_click(Pane::Map, ea, PX);
    assert!(c.selected_specials().is_empty());

    // Shift and a click adds the second one; a third, then the second again takes it out.
    shift_click(&mut c, eb);
    assert_eq!(c.selected_specials(), vec![a, b]);
    shift_click(&mut c, ed);
    assert_eq!(c.selected_specials(), vec![a, b, d]);
    shift_click(&mut c, eb);
    assert_eq!(c.selected_specials(), vec![a, d]);
    // Their highlights have no handles.
    let highlights = c.get_highlights(Pane::Map).unwrap();
    assert_eq!(highlights.len(), 2);
    assert!(highlights.iter().all(|h| h.get_border_pixels(1.0) == 0));

    // A drag on one of them moves both, in one command.
    let (a0, d0, b0) = (
        c.event_db().get_special(a).unwrap().locations.clone(),
        c.event_db().get_special(d).unwrap().locations.clone(),
        c.event_db().get_special(b).unwrap().locations.clone(),
    );
    let to = PointF::new(ed.x + 5.0, ed.y + 2.0);
    c.left_button_down(Pane::Map, ed, PX);
    c.left_button_drag(Pane::Map, to, ed, PX);
    c.left_button_end_drag(Pane::Map, to, ed, PX);
    let moved = |c: &mut Controller, id, before: &[PointF]| {
        let now = c.event_db().get_special(id).unwrap().locations.clone();
        (now[0].x - before[0].x, now[0].y - before[0].y)
    };
    let (dx, dy) = moved(&mut c, a, &a0);
    assert!((dx - 5.0).abs() < 1e-3 && (dy - 2.0).abs() < 1e-3, "{dx} {dy}");
    let (dx, dy) = moved(&mut c, d, &d0);
    assert!((dx - 5.0).abs() < 1e-3 && (dy - 2.0).abs() < 1e-3, "{dx} {dy}");
    assert_eq!(c.event_db().get_special(b).unwrap().locations, b0, "the item taken out stays");
    assert_eq!(c.selected_specials(), vec![a, d], "they stay selected together");
    c.undo().unwrap();
    assert_eq!(c.event_db().get_special(a).unwrap().locations, a0);
    assert_eq!(c.event_db().get_special(d).unwrap().locations, d0);

    // A click without Shift ends the multiple selection.
    c.left_button_click(Pane::Map, eb, PX);
    assert!(c.selected_specials().is_empty());

    // Shift and a drag over an empty part of the map selects the items inside the rectangle.
    let (from, to) = (PointF::new(-90.0, 220.0), PointF::new(10.0, 40.0));
    c.left_button_click(Pane::Map, PointF::new(-120.0, 300.0), PX);
    c.set_shift_held(true);
    c.left_button_down(Pane::Map, from, PX);
    c.left_button_drag(Pane::Map, to, from, PX);
    c.left_button_end_drag(Pane::Map, to, from, PX);
    c.set_shift_held(false);
    let selected = c.selected_specials();
    assert_eq!(selected.len(), 2, "{selected:?}");
    assert!(selected.contains(&a) && selected.contains(&b) && !selected.contains(&d));

    // Delete deletes them all, in one command.
    assert!(c.delete_selection().unwrap());
    assert!(!c.event_db().is_special_present(a) && !c.event_db().is_special_present(b));
    assert!(c.event_db().is_special_present(d));
    c.undo().unwrap();
    assert!(c.event_db().is_special_present(a) && c.event_db().is_special_present(b));

    // «Select all items» selects the three rectangles, not the descriptions.
    assert!(c.can_select_all_items().unwrap());
    c.select_all_items().unwrap();
    let all = c.selected_specials();
    assert!(all.contains(&a) && all.contains(&b) && all.contains(&d), "{all:?}");
    for id in all {
        assert_ne!(c.event_db().get_special(id).unwrap().kind, pp_core::event_db::SpecialKind::Descriptions);
    }

    // Aligned left: the three boxes start at the same x (lot C4b); one undo puts them back.
    c.move_specials_delta(&[b], 7.0, 0.0).unwrap();
    c.select_specials(&[a, b, d]).unwrap();
    let before = c.event_db().get_special(b).unwrap().locations.clone();
    c.align_items(pp_core::controller::align::AlignKind::Left).unwrap();
    let lefts: Vec<f32> =
        c.course_objects_of_specials(&[a, b, d]).unwrap().iter().map(|o| o.item_bounds().left()).collect();
    assert_eq!(lefts.len(), 3);
    assert!(lefts.iter().all(|l| (l - lefts[0]).abs() < 1e-3), "{lefts:?}");
    assert_eq!(c.selected_specials().len(), 3, "they stay selected");
    c.undo().unwrap();
    assert_eq!(c.event_db().get_special(b).unwrap().locations, before);

    // Distributed vertically: equal gaps between the boxes, the first and the last in place.
    c.select_specials(&[a, b, d]).unwrap();
    c.move_specials_delta(&[b], 0.0, 20.0).unwrap();
    c.select_specials(&[a, b, d]).unwrap();
    c.distribute_items(false).unwrap();
    let mut boxes: Vec<_> = c.course_objects_of_specials(&[a, b, d]).unwrap().iter().map(|o| o.item_bounds()).collect();
    boxes.sort_by(|x, y| x.top().total_cmp(&y.top()));
    let gap1 = boxes[1].top() - boxes[0].bottom();
    let gap2 = boxes[2].top() - boxes[1].bottom();
    assert!((gap1 - gap2).abs() < 1e-3, "{gap1} {gap2}");
    drop(c);
    let _ = std::fs::remove_dir_all(&folder);
}
