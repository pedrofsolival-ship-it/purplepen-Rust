//! The print area set with the mouse: a new rectangle drawn outside the current one, or a handle dragged, gives the
//! paper its size; moving the rectangle does not.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::path::Path;
use std::sync::Arc;

use pp_app_core::dialogs::SetPrintAreaDialogViewModel;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::controller::{Controller, DragAction, Pane, PrintAreaKind};
use pp_core::geometry::{PointF, RectangleF};

const PIXEL: f32 = 0.1;

/// Runs a test in the print area mode of all courses of the demo event, with the fields of the window filled.
fn with_mode(name: &str, f: impl FnOnce(&mut Controller, &mut SetPrintAreaDialogViewModel)) {
    let demo =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    let folder = common::new_temp_folder(name);
    let event = folder.join("evento.ppen");
    std::fs::copy(demo, &event).unwrap();
    let services = common::services_with(Arc::new(common::RecordingDialogs::default()));
    let main = MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = main.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&event.to_string_lossy(), false));

    let kind = PrintAreaKind::AllCourses;
    let area = c.get_current_print_area_of_kind(kind).unwrap();
    let rect = c.get_current_print_area_rectangle_of_kind(kind).unwrap();
    c.begin_set_print_area(kind, None).unwrap();
    let mut vm = SetPrintAreaDialogViewModel::default();
    vm.print_area_kind = Some(kind);
    assert!(rect.width > 0.0);
    vm.set_print_area_with(&area, Some(&mut c));
    f(&mut c, &mut vm);
    let _ = std::fs::remove_dir_all(&folder);
}

fn drag(c: &mut Controller, from: PointF, to: PointF) {
    c.left_button_down(Pane::Map, from, PIXEL);
    c.left_button_drag(Pane::Map, to, from, PIXEL);
    c.left_button_end_drag(Pane::Map, to, from, PIXEL);
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 2.0
}

/// A point to the right of the rectangle and below it (the y axis of the map grows upwards).
fn outside(r: RectangleF) -> PointF {
    PointF::new(r.right() + 50.0, r.top() - 50.0)
}

#[test]
fn a_rectangle_drawn_outside_gives_the_paper_its_size() {
    with_mode("print_area_draw", |c, vm| {
        let start = outside(c.set_print_area_current_rectangle());
        assert_eq!(c.left_button_down(Pane::Map, start, PIXEL), DragAction::DelayedDrag);
        let end = PointF::new(start.x + 300.0, start.y - 150.0);
        c.left_button_drag(Pane::Map, end, start, PIXEL);
        c.left_button_end_drag(Pane::Map, end, start, PIXEL);
        assert!(vm.apply_mouse_resize_with(Some(&mut *c)));

        assert!(vm.landscape(), "the area is wider than tall");
        assert!(!vm.automatic());
        assert!(vm.paper_width() < vm.paper_height(), "the paper keeps its sides in portrait order");
        let r = c.set_print_area_current_rectangle();
        assert!(close(r.width, 300.0) && close(r.height, 150.0), "{r:?}");
        assert!(close(r.left(), start.x) && close(r.top(), end.y), "{r:?}");
        // Nothing left to apply.
        assert!(!vm.apply_mouse_resize_with(Some(&mut *c)));
    });
}

#[test]
fn a_handle_resizes_with_the_size_fixed_to_the_paper() {
    with_mode("print_area_handle", |c, vm| {
        vm.set_fix_size_to_paper_with(true, Some(&mut *c));
        let before = c.set_print_area_current_rectangle();
        let (width, height) = (vm.paper_width(), vm.paper_height());
        let corner = PointF::new(before.right(), before.bottom());
        drag(c, corner, PointF::new(corner.x + 100.0, corner.y + 60.0));
        assert!(vm.apply_mouse_resize_with(Some(&mut *c)));
        assert_ne!((vm.paper_width(), vm.paper_height()), (width, height));
        let r = c.set_print_area_current_rectangle();
        assert!(close(r.width, before.width + 100.0) && close(r.height, before.height + 60.0), "{r:?}");
    });
}

#[test]
fn moving_clicking_and_tiny_drags_keep_the_paper() {
    with_mode("print_area_keep", |c, vm| {
        let before = c.set_print_area_current_rectangle();
        let paper = (vm.paper_width(), vm.paper_height(), vm.landscape());

        let inside = PointF::new(before.left() + before.width / 3.0, before.top() + before.height / 3.0);
        drag(c, inside, PointF::new(inside.x + 20.0, inside.y));
        let moved = c.set_print_area_current_rectangle();
        assert!(close(moved.left(), before.left() + 20.0) && close(moved.width, before.width));

        let start = outside(moved);
        c.left_button_down(Pane::Map, start, PIXEL);
        c.left_button_click(Pane::Map, start, PIXEL);
        assert_eq!(c.set_print_area_current_rectangle(), moved);

        drag(c, start, PointF::new(start.x + 0.1, start.y));
        assert_eq!(c.set_print_area_current_rectangle(), moved);

        assert!(!vm.apply_mouse_resize_with(Some(&mut *c)));
        assert_eq!((vm.paper_width(), vm.paper_height(), vm.landscape()), paper);
    });
}

#[test]
fn done_right_after_drawing_stores_the_drawn_area() {
    with_mode("print_area_done", |c, vm| {
        let start = outside(c.set_print_area_current_rectangle());
        drag(c, start, PointF::new(start.x + 120.0, start.y - 250.0));
        vm.confirm_with(Some(&mut *c));
        let area = c.get_current_print_area_of_kind(PrintAreaKind::AllCourses).unwrap();
        assert!(!area.auto_print_area && !area.page_landscape);
        assert_eq!((area.page_width, area.page_height), (vm.paper_width(), vm.paper_height()));
        assert!(close(area.print_area_rectangle.width, 120.0), "{:?}", area.print_area_rectangle);
    });
}
