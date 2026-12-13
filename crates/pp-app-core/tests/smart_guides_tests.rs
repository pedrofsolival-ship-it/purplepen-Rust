//! Dragging items as in a drawing program (lot C5): while an item is dragged, it is drawn as it will be and hidden
//! at its old place; its edges and centres are drawn to the edges and centres of the other items within a few
//! pixels, with dashed guides, unless Alt is held; resizing shows the size next to the pointer.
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

/// The extent of a rectangle: (left, bottom, right, top).
fn extent(c: &mut Controller, id: Id<Special>) -> (f32, f32, f32, f32) {
    let l = c.event_db().get_special(id).unwrap().locations.clone();
    (l[0].x.min(l[1].x), l[0].y.min(l[1].y), l[0].x.max(l[1].x), l[0].y.max(l[1].y))
}

/// A point on the left edge of a rectangle, where a click hits it, away from its handles.
fn edge(c: &mut Controller, id: Id<Special>) -> PointF {
    let (l, b, _, t) = extent(c, id);
    PointF::new(l, b + (t - b) / 4.0)
}

fn with_event<R>(name: &str, f: impl FnOnce(&mut Controller) -> R) -> R {
    let folder = common::new_temp_folder(name);
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));
    f(&mut c)
}

fn shows(c: &mut Controller, id: Id<Special>) -> bool {
    c.get_display_course_layout().unwrap().iter().any(|o| o.special_id == id)
}

#[test]
fn a_dragged_item_is_previewed_and_drawn_to_the_edges_of_another() {
    with_event("guides-move", |c| {
        let a = rectangle(c, PointF::new(-60.0, 150.0));
        let b = rectangle(c, PointF::new(40.0, 140.0));
        let (_, a_bottom, _, a_top) = extent(c, a);
        let eb = edge(c, b);
        c.left_button_click(Pane::Map, eb, PX);

        // Dragged 10 mm left and 10.3 mm up: 0.3 mm from the edges of the other one, within the 6 pixels (0.6 mm).
        let to = PointF::new(eb.x - 10.0, eb.y + 10.3);
        c.left_button_down(Pane::Map, eb, PX);
        c.left_button_drag(Pane::Map, to, eb, PX);
        assert!(shows(c, a));
        assert!(!shows(c, b), "the dragged item is hidden at its old place");
        // The item drawn as it will be, its outline and the guides.
        assert_eq!(c.get_highlights(Pane::Map).unwrap().len(), 3);
        c.left_button_end_drag(Pane::Map, to, eb, PX);
        assert!(shows(c, b), "shown again once dropped");

        let (_, bottom, _, top) = extent(c, b);
        assert!((bottom - a_bottom).abs() < 1e-3 && (top - a_top).abs() < 1e-3, "{bottom} {top} {a_bottom} {a_top}");
        // One command, undone at once.
        c.undo().unwrap();
        let (_, bottom, _, _) = extent(c, b);
        assert!((bottom - (a_bottom - 10.0)).abs() < 1e-3);
    });
}

#[test]
fn with_alt_the_item_goes_where_the_pointer_goes() {
    with_event("guides-alt", |c| {
        let a = rectangle(c, PointF::new(-60.0, 150.0));
        let b = rectangle(c, PointF::new(40.0, 140.0));
        let (_, a_bottom, _, _) = extent(c, a);
        let (_, b_bottom, _, _) = extent(c, b);
        let eb = edge(c, b);
        c.left_button_click(Pane::Map, eb, PX);
        c.set_alt_held(true);
        let to = PointF::new(eb.x - 10.0, eb.y + 10.3);
        c.left_button_down(Pane::Map, eb, PX);
        c.left_button_drag(Pane::Map, to, eb, PX);
        assert_eq!(c.get_highlights(Pane::Map).unwrap().len(), 2, "no guides");
        c.left_button_end_drag(Pane::Map, to, eb, PX);
        c.set_alt_held(false);
        let (_, bottom, _, _) = extent(c, b);
        assert!((bottom - (b_bottom + 10.3)).abs() < 1e-3, "{bottom} {b_bottom}");
        assert!((bottom - a_bottom).abs() > 0.2);
    });
}

#[test]
fn resizing_shows_the_size_and_snaps_the_corner() {
    with_event("guides-resize", |c| {
        let a = rectangle(c, PointF::new(-60.0, 150.0));
        let b = rectangle(c, PointF::new(40.0, 150.0));
        let (_, _, _, a_top) = extent(c, a);
        let eb = edge(c, b);
        c.left_button_click(Pane::Map, eb, PX);
        let (l, _, r, t) = extent(c, b);
        // The top right corner, dragged 5 mm right and to 0.4 mm below the top of the other one.
        let corner = PointF::new(r, t);
        let to = PointF::new(r + 5.0, a_top - 0.4);
        c.left_button_down(Pane::Map, corner, PX);
        c.left_button_drag(Pane::Map, to, corner, PX);
        assert!(!shows(c, b));
        let badge = c.drag_badge().expect("the size next to the pointer");
        assert!(badge.starts_with("L: ") && badge.contains("mm"), "{badge}");
        c.left_button_end_drag(Pane::Map, to, corner, PX);
        assert!(c.drag_badge().is_none());
        let (l2, _, r2, t2) = extent(c, b);
        assert!((t2 - a_top).abs() < 1e-3, "{t2} {a_top}");
        assert!((l2 - l).abs() < 1e-3 && (r2 - (r + 5.0)).abs() < 1e-3);
    });
}
