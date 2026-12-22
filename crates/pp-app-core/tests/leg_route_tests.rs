//! `LegRouteTests.cs` (PurplePenViewModels.Tests), adapted to the route choice lines: storing, undo, editing the
//! vertices, marking the best route, saving to XML, measuring routes between control centers, and the course length
//! along the best route choices.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp, missing_docs)] // the literals of the C# tests

mod common;

use pp_core::change_event;
use pp_core::event_db::{ControlPoint, ControlPointKind, EventDB, Leg};
use pp_core::geometry::{Matrix, PointF};
use pp_core::object_store::{Id, StorableObject};
use pp_core::query_event;
use pp_core::undo::UndoMgr;
use pp_core::xml_input::XmlInput;
use pp_core::xml_output::XmlTextWriter;

/// The event of `SetUp`: two controls, 31 at (0, 0) and 32 at (100, 0), at 1:10000.
fn set_up() -> (EventDB, Id<ControlPoint>, Id<ControlPoint>) {
    let mut event_db = EventDB::new(UndoMgr::new(10));
    event_db.undo_mgr_mut().begin_command(1, "Setup").unwrap();
    let mut e = (*event_db.get_event()).clone();
    e.title = "Test".to_string();
    e.map_scale = 10000.0;
    e.all_controls_print_scale = 10000.0;
    e.description_lang_id = "en".to_string();
    event_db.change_event(&e).unwrap();
    let c1 = event_db
        .add_control_point(&ControlPoint::new(ControlPointKind::Normal, Some("31"), PointF::new(0.0, 0.0)))
        .unwrap();
    let c2 = event_db
        .add_control_point(&ControlPoint::new(ControlPointKind::Normal, Some("32"), PointF::new(100.0, 0.0)))
        .unwrap();
    event_db.undo_mgr_mut().end_command(1).unwrap();
    (event_db, c1, c2)
}

fn begin(event_db: &mut EventDB, id: i32, name: &str) {
    event_db.undo_mgr_mut().begin_command(id, name).unwrap();
}

fn end(event_db: &mut EventDB, id: i32) {
    event_db.undo_mgr_mut().end_command(id).unwrap();
}

/// `AddChangeAndRemoveRoutesWithUndo`.
#[test]
fn add_change_and_remove_routes_with_undo() {
    let (mut db, c1, c2) = set_up();

    begin(&mut db, 2, "Add route");
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(50.0, 30.0)]).unwrap();
    end(&mut db, 2);

    begin(&mut db, 3, "Add route");
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(40.0, 5.0), PointF::new(60.0, 5.0)]).unwrap();
    end(&mut db, 3);

    let routes = query_event::get_leg_routes(&db, c1, c2).unwrap();
    assert_eq!(routes.len(), 2);
    assert_eq!(routes[0].points, vec![PointF::new(50.0, 30.0)]);
    assert_eq!(routes[1].points.len(), 2);
    db.validate().unwrap();

    // Move a vertex, insert one and remove one, then undo.
    begin(&mut db, 4, "Change route");
    change_event::change_leg_route_points(&mut db, c1, c2, 1, &[PointF::new(40.0, 8.0), PointF::new(50.0, 9.0)])
        .unwrap();
    end(&mut db, 4);
    assert_eq!(query_event::get_leg_routes(&db, c1, c2).unwrap()[1].points[1], PointF::new(50.0, 9.0));
    db.undo().unwrap();
    assert_eq!(query_event::get_leg_routes(&db, c1, c2).unwrap()[1].points[1], PointF::new(60.0, 5.0));

    // Mark the second route as the best one: only it is marked; then remove the mark.
    begin(&mut db, 6, "Best route");
    change_event::set_preferred_leg_route(&mut db, c1, c2, Some(1)).unwrap();
    end(&mut db, 6);
    let routes = query_event::get_leg_routes(&db, c1, c2).unwrap();
    assert!(!routes[0].preferred && routes[1].preferred);
    begin(&mut db, 7, "Best route");
    change_event::set_preferred_leg_route(&mut db, c1, c2, Some(0)).unwrap();
    end(&mut db, 7);
    let routes = query_event::get_leg_routes(&db, c1, c2).unwrap();
    assert!(routes[0].preferred && !routes[1].preferred);
    db.undo().unwrap();
    db.undo().unwrap();
    assert!(query_event::get_leg_routes(&db, c1, c2).unwrap().iter().all(|r| !r.preferred));

    begin(&mut db, 5, "Remove routes");
    change_event::remove_leg_route(&mut db, c1, c2, 0).unwrap();
    change_event::remove_leg_route(&mut db, c1, c2, 0).unwrap();
    end(&mut db, 5);

    assert_eq!(query_event::get_leg_routes(&db, c1, c2).unwrap().len(), 0);
    assert!(query_event::find_leg(&db, c1, c2).unwrap().is_none());

    db.undo().unwrap();
    assert_eq!(query_event::get_leg_routes(&db, c1, c2).unwrap().len(), 2);
    db.validate().unwrap();
}

/// `RoutesSurviveSaveAndLoad`.
#[test]
fn routes_survive_save_and_load() {
    let (mut db, c1, c2) = set_up();
    begin(&mut db, 2, "Add route");
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(30.0, 20.0), PointF::new(75.5, 21.25)]).unwrap();
    end(&mut db, 2);

    // The whole event file contains the routes.
    let path = common::temp_file("PurplePenLegRoutes_", ".ppen");
    let saved = db.save(&path.to_string_lossy());
    let text = std::fs::read_to_string(&path);
    let _ = std::fs::remove_file(&path);
    saved.unwrap();
    let text = text.unwrap();
    assert!(text.contains("<routes>"));
    assert!(!text.contains("<route climb"), "routes have no climb");

    // The leg element reads back to an equal leg. (Loading a whole event file needs the map services of the
    // application, so the leg element is read on its own.)
    let original = db.get_leg(query_event::find_leg(&db, c1, c2).unwrap()).unwrap();
    let mut writer = XmlTextWriter::new("utf-16");
    writer.write_start_element(original.element_name()).unwrap();
    original.write_attributes_and_content(&mut writer).unwrap();
    writer.write_end_element().unwrap();
    writer.close().unwrap();
    let xml = writer.into_string();

    let mut input = XmlInput::from_text(&xml, "leg.xml").unwrap();
    input.move_to_content().unwrap();
    let mut loaded = Leg::default();
    loaded.read_attributes_and_content(&mut input).unwrap();

    let routes = loaded.routes.clone().unwrap();
    assert_eq!(routes.len(), 1);
    assert!(!routes[0].preferred);
    assert_eq!(routes[0].points[1], PointF::new(75.5, 21.25));
    assert_eq!(loaded, *original);
}

/// `RouteIsMeasuredBetweenControlCenters`.
#[test]
fn route_is_measured_between_control_centers() {
    let (mut db, c1, c2) = set_up();
    // 30-40-50 triangle: 50 mm + 50 mm on the map, 1000 m on the ground at 1:10000.
    begin(&mut db, 2, "Add route");
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(50.0, 0.0)]).unwrap();
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(30.0, 40.0), PointF::new(70.0, 40.0)]).unwrap();
    end(&mut db, 2);

    let routes = query_event::get_leg_routes(&db, c1, c2).unwrap();
    let straight = query_event::get_leg_route_path(&db, c1, c2, &routes[0]).unwrap();
    assert_eq!(straight[0], PointF::new(0.0, 0.0));
    assert_eq!(straight[straight.len() - 1], PointF::new(100.0, 0.0));
    let length = query_event::compute_path_length_in_meters(&db, &straight);
    assert!((length - 1000.0).abs() <= 0.01, "{length}");

    // 50 + 40 + 50 = 140 mm on the map, 1400 m on the ground.
    let detour = query_event::get_leg_route_path(&db, c1, c2, &routes[1]).unwrap();
    let length = query_event::compute_path_length_in_meters(&db, &detour);
    assert!((length - 1400.0).abs() <= 0.01, "{length}");
}

/// `RoutesMoveWithAllObjects`.
#[test]
fn routes_move_with_all_objects() {
    let (mut db, c1, c2) = set_up();
    begin(&mut db, 2, "Add route");
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(50.0, 30.0)]).unwrap();
    end(&mut db, 2);

    begin(&mut db, 3, "Move all");
    let mut matrix = Matrix::new();
    matrix.translate(10.0, 5.0);
    change_event::change_all_object_locations(&mut db, &matrix).unwrap();
    end(&mut db, 3);

    assert_eq!(query_event::get_leg_routes(&db, c1, c2).unwrap()[0].points[0], PointF::new(60.0, 35.0));
}

/// The best route of a leg is the shortest one, unless another route is marked; the colors follow.
#[test]
fn best_route_and_colors() {
    use pp_core::route_choice::{self, RouteColor};
    let (mut db, c1, c2) = set_up();
    begin(&mut db, 2, "Add route");
    // 1400 m, then 1000 m (straight), then 1200 m.
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(30.0, 40.0), PointF::new(70.0, 40.0)]).unwrap();
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(50.0, 0.0)]).unwrap();
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(50.0, 33.16625)]).unwrap();
    end(&mut db, 2);

    let leg = route_choice::leg_route_choices(&db, c1, c2).unwrap().unwrap();
    assert_eq!((leg.shortest_index, leg.best_index), (1, 1));
    let colors: Vec<RouteColor> = leg.routes.iter().map(|r| r.color).collect();
    assert_eq!(colors, vec![RouteColor::Other, RouteColor::Best, RouteColor::Other]);
    assert!((leg.best().length - 1000.0).abs() < 0.01);
    assert!((leg.leg_length - 1000.0).abs() < 0.01);

    begin(&mut db, 3, "Best route");
    change_event::set_preferred_leg_route(&mut db, c1, c2, Some(2)).unwrap();
    end(&mut db, 3);
    let leg = route_choice::leg_route_choices(&db, c1, c2).unwrap().unwrap();
    assert_eq!((leg.shortest_index, leg.best_index), (1, 2));
    let colors: Vec<RouteColor> = leg.routes.iter().map(|r| r.color).collect();
    assert_eq!(colors, vec![RouteColor::Other, RouteColor::Shortest, RouteColor::Best]);
    assert!((route_choice::best_route_length(&db, c1, c2).unwrap().unwrap() - 1200.0).abs() < 0.05);
}

/// Marking the best route is undone in one step, and redone.
#[test]
fn best_route_mark_is_undone() {
    let (mut db, c1, c2) = set_up();
    begin(&mut db, 2, "Add route");
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(50.0, 0.0)]).unwrap();
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(50.0, 30.0)]).unwrap();
    end(&mut db, 2);

    begin(&mut db, 3, "Best route");
    change_event::set_preferred_leg_route(&mut db, c1, c2, Some(1)).unwrap();
    end(&mut db, 3);
    let marked = |db: &EventDB| -> Vec<bool> {
        query_event::get_leg_routes(db, c1, c2).unwrap().iter().map(|r| r.preferred).collect()
    };
    assert_eq!(marked(&db), vec![false, true]);
    db.undo().unwrap();
    assert_eq!(marked(&db), vec![false, false]);
    db.redo().unwrap();
    assert_eq!(marked(&db), vec![false, true]);
}

/// `toggle_selected_route_best` marks the selected route as the best one and, called again, removes the mark; each
/// call is one undo command, and with no selected route it does nothing.
#[test]
fn toggle_selected_route_best_marks_and_unmarks_with_undo() {
    let folder = common::new_temp_folder("toggle-best-route");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));

    // A leg of the event with routes (the first one has a single route).
    let leg = c
        .event_db()
        .all_legs()
        .into_iter()
        .find(|l| query_event::get_leg_routes(c.event_db(), l.control_id1, l.control_id2).unwrap().len() == 1)
        .unwrap();
    let (c1, c2) = (leg.control_id1, leg.control_id2);
    let preferred = |c: &pp_core::controller::Controller| {
        query_event::get_leg_routes(c.event_db(), c1, c2).unwrap().iter().map(|r| r.preferred).collect::<Vec<_>>()
    };
    let before = preferred(&c);
    assert_eq!(before, vec![false]);

    // No selected route: nothing happens.
    c.toggle_selected_route_best().unwrap();
    assert_eq!(preferred(&c), before);

    c.set_selected_route(Some((c1, c2, 0)));
    assert!(!c.selected_route_is_marked_best());
    c.toggle_selected_route_best().unwrap();
    assert_eq!(preferred(&c), vec![true]);
    assert!(c.selected_route_is_marked_best());
    assert_eq!(c.get_undo_status().undo_name, Some(pp_core::command_name_text::SET_BEST_LEG_ROUTE().to_string()));

    c.toggle_selected_route_best().unwrap();
    assert_eq!(preferred(&c), before);
    assert!(!c.selected_route_is_marked_best());

    // Each toggle was one command: two undos return to the marked state and then to the start.
    c.undo().unwrap();
    assert_eq!(preferred(&c), vec![true]);
    c.undo().unwrap();
    assert_eq!(preferred(&c), before);
}

#[test]
fn a_press_on_a_route_in_the_normal_mode_edits_it_but_the_leg_wins_a_tie() {
    use pp_core::controller::Pane;
    let folder = common::new_temp_folder("route-in-normal-mode");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));

    // A course with a leg, made the active one.
    let mut found = None;
    for id in c.event_db().all_course_ids() {
        c.selection_mgr().select_course_view(pp_core::event_db::CourseDesignator::new(id)).unwrap();
        if let Some(leg) = c.active_route_choices().unwrap().into_iter().next() {
            found = Some((leg.control_id1, leg.control_id2));
            break;
        }
    }
    let (c1, c2) = found.unwrap();
    let a = c.event_db().get_control(c1).unwrap().location;
    let b = c.event_db().get_control(c2).unwrap().location;
    // A route that leaves the leg line by 40 mm to the side.
    let far = PointF::new((a.x + b.x) / 2.0 + 40.0, (a.y + b.y) / 2.0 + 40.0);
    c.add_leg_route(c1, c2, &[far]).unwrap();
    let index = query_event::get_leg_routes(c.event_db(), c1, c2).unwrap().len() - 1;
    c.set_selected_route(None);
    c.default_command_mode();

    // On the route, away from the leg and the controls: the press starts the tool with that route selected.
    let on_route = PointF::new((a.x + far.x) / 2.0, (a.y + far.y) / 2.0);
    let action = c.left_button_down(Pane::Map, on_route, 0.1);
    assert_eq!(action, pp_core::controller::DragAction::DelayedDrag);
    assert!(c.is_selecting_route_choice());
    assert_eq!(c.selected_route(), Some((c1, c2, index)));

    // A click on the empty map leaves the tool; a press on the leg line (a tie with a straight route) keeps the
    // normal mode and selects the leg.
    c.left_button_down(Pane::Map, PointF::new(a.x - 500.0, a.y - 500.0), 0.1);
    assert!(!c.is_selecting_route_choice());
    let on_leg = PointF::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    c.left_button_down(Pane::Map, on_leg, 0.1);
    assert!(!c.is_selecting_route_choice());
}

#[test]
fn a_drag_of_an_existing_vertex_moves_it_from_the_normal_mode_and_in_the_tool() {
    use pp_core::controller::Pane;
    let folder = common::new_temp_folder("route-vertex-press");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    std::fs::copy(&demo, folder.join("evento.ppen")).unwrap();
    let services = common::services_with(std::sync::Arc::new(common::RecordingDialogs::default()));
    let vm = pp_app_core::main_window::MainWindowViewModel::new(services, common::CULTURE).unwrap();
    let shared = vm.controller().unwrap().clone();
    let mut c = shared.lock().unwrap();
    assert!(c.load_initial_file(&folder.join("evento.ppen").to_string_lossy(), false));

    let mut found = None;
    for id in c.event_db().all_course_ids() {
        c.selection_mgr().select_course_view(pp_core::event_db::CourseDesignator::new(id)).unwrap();
        if let Some(leg) = c.active_route_choices().unwrap().into_iter().next() {
            found = Some((leg.control_id1, leg.control_id2));
            break;
        }
    }
    let (c1, c2) = found.unwrap();
    let a = c.event_db().get_control(c1).unwrap().location;
    let b = c.event_db().get_control(c2).unwrap().location;
    let vertex = PointF::new((a.x + b.x) / 2.0 + 40.0, (a.y + b.y) / 2.0 + 40.0);
    let target = PointF::new(vertex.x + 10.0, vertex.y + 5.0);
    c.add_leg_route(c1, c2, &[vertex]).unwrap();
    let index = query_event::get_leg_routes(c.event_db(), c1, c2).unwrap().len() - 1;

    // The route is not selected yet in either case: the press selects it and takes hold of the vertex.
    for in_the_tool in [false, true] {
        c.default_command_mode();
        if in_the_tool {
            c.begin_select_route_choice().unwrap();
        }
        assert_eq!(c.selected_route(), None);
        c.left_button_down(Pane::Map, vertex, 0.1);
        assert_eq!(c.selected_route(), Some((c1, c2, index)));
        c.left_button_drag(Pane::Map, target, vertex, 0.1);
        c.left_button_end_drag(Pane::Map, target, vertex, 0.1);
        let points = query_event::get_leg_routes(c.event_db(), c1, c2).unwrap()[index].points.clone();
        assert_eq!(points, vec![target], "the vertex moves and none is added (in the tool: {in_the_tool})");
        c.undo().unwrap();
    }
}
