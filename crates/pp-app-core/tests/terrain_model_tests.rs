//! `TerrainModelTests.cs` (PurplePenViewModels.Tests): the terrain model that computes the climb of legs from
//! the contour lines of the map: the level solver and the surface on small synthetic maps, the text form of the
//! symbol roles, the new fields of the event file, the Distance/Climb report with computed climb, and the whole
//! chain on the sample map that ships with Purple Pen.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp, missing_docs)] // the literals of the C# tests

mod common;

use pp_core::change_event;
use pp_core::climb_source::{IClimbSource, TerrainModelState};
use pp_core::course_view::CourseView;
use pp_core::distance_climb_report::{ClimbOrigin, DistanceClimbReport};
use pp_core::event_db::{
    ControlLabelKind, ControlPoint, ControlPointKind, CourseDesignator, CourseKind, DescriptionKind, EventDB, Leg,
    MapType,
};
use pp_core::geometry::PointF;
use pp_core::object_store::StorableObject;
use pp_core::query_event::LegInsertionLoc;
use pp_core::terrain_manager::{TerrainManager, TerrainServices};
use pp_core::undo::UndoMgr;
use pp_core::xml_input::XmlInput;
use pp_core::xml_output::XmlTextWriter;
use pp_map::map::Map;
use pp_map::ocad::io::read_file;
use pp_skia::{SkiaFileLoader, SkiaFileLoaderProvider, SkiaTextMetrics};
use pp_terrain::geom::RectF;
use pp_terrain::layers::{ExtractedLayers, TerrainLine, TerrainPoint};
use pp_terrain::levels::{self, LevelOptions, LevelSolution, LevelStatus};
use pp_terrain::map_source::MapTerrainModel;
use pp_terrain::roles::{SymbolRole, format_roles, parse_roles};
use pp_terrain::surface::TerrainSurface;
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A line of the terrain (`new TerrainLine(id, symbolId, role, points, closed)`; the length is computed as in C#).
fn line(id: i32, role: SymbolRole, points: Vec<[f32; 2]>, closed: bool) -> TerrainLine {
    let mut line = TerrainLine {
        id,
        symbol_id: "101.0".to_string(),
        role,
        closed,
        vertex_count: points.len(),
        points,
        length_mm: 0.0,
    };
    line.length_mm = line.length();
    line
}

/// A closed circle of 72 segments, as a contour line (`Circle`).
fn circle(id: i32, role: SymbolRole, center_x: f64, center_y: f64, radius: f64) -> TerrainLine {
    let mut points: Vec<[f32; 2]> = (0..=72)
        .map(|i| {
            let angle = f64::from(i) * 2.0 * PI / 72.0;
            [(center_x + radius * angle.cos()) as f32, (center_y + radius * angle.sin()) as f32]
        })
        .collect();
    points[72] = points[0];
    line(id, role, points, true)
}

/// The layers of a map with the given contours and ticks, on a sheet of 100 mm by 100 mm (`Layers`).
fn layers(contours: Vec<TerrainLine>, ticks: Vec<TerrainPoint>) -> ExtractedLayers {
    ExtractedLayers {
        map_bounds: RectF { x: 0.0, y: 0.0, width: 100.0, height: 100.0 },
        unusable: 0,
        contours,
        ticks,
        anchors: Vec::new(),
        inventory_lines: Vec::new(),
        inventory_points: Vec::new(),
        excluded: Vec::new(),
    }
}

/// A usable terrain model from layers, through the same steps as `TerrainModel.Build` (`SurfaceOf`).
fn surface_of(layers: &ExtractedLayers) -> (TerrainSurface, LevelSolution) {
    let solution = levels::solve(layers, &LevelOptions::default());
    (TerrainSurface::build(solution.clone()), solution)
}

/// `NestedContoursWithoutTicksAreAHill`.
#[test]
fn nested_contours_without_ticks_are_a_hill() {
    let layers = layers(
        vec![
            circle(1, SymbolRole::Contour, 50.0, 50.0, 30.0),
            circle(2, SymbolRole::Contour, 50.0, 50.0, 20.0),
            circle(3, SymbolRole::Contour, 50.0, 50.0, 10.0),
        ],
        Vec::new(),
    );
    let (surface, solution) = surface_of(&layers);

    assert_eq!(solution.chains.len(), 3);
    for level in &solution.chains {
        assert!(level.has_level);
        assert_eq!(level.status, LevelStatus::Resolved);
    }
    assert_eq!(solution.chains[1].level - solution.chains[0].level, 1);
    assert_eq!(solution.chains[2].level - solution.chains[1].level, 1);

    // The surface exists only inside the outermost contour. From just inside it to the middle, the ground rises by
    // the two inner contours and the top.
    assert!(surface.tin.height_at(5.0, 50.0).is_nan());
    let edge = surface.tin.height_at(21.0, 50.0);
    let middle = surface.tin.height_at(50.0, 50.0);
    assert!(middle - edge > 1.8 && middle - edge < 3.3, "{}", middle - edge);

    // Halfway between the first and the second contour, the height is halfway between their levels.
    let expected = f64::from(solution.chains[0].level) + 0.5;
    let got = surface.tin.height_at(25.0, 50.0);
    assert!((got - expected).abs() <= 0.15, "{got} vs {expected}");
}

/// `TickPointingInwardsMakesADepression`.
#[test]
fn tick_pointing_inwards_makes_a_depression() {
    let tick = TerrainPoint {
        id: 1,
        symbol_id: "104.0".to_string(),
        role: SymbolRole::SlopeTick,
        location: [70.0, 50.0],
        rotation_degrees: 0.0,
        from_line: false,
        text: None,
        direction_x: -1.0, // from the contour (at x = 70) towards the center (x = 50)
        direction_y: 0.0,
    };
    let layers = layers(vec![circle(1, SymbolRole::Contour, 50.0, 50.0, 20.0)], vec![tick]);
    let (surface, solution) = surface_of(&layers);

    assert_eq!(solution.chains[0].evidence, "ticks");
    assert!(solution.ticks[0].agrees);
    assert!(surface.tin.height_at(50.0, 50.0) < f64::from(solution.chains[0].level));
}

/// `GapsAreJoinedAndInterruptedContoursAreReported`.
#[test]
fn gaps_are_joined_and_interrupted_contours_are_reported() {
    // A circle drawn as two arcs with gaps of about 1 mm between them.
    let mut upper = Vec::new();
    let mut lower = Vec::new();
    for i in (2..=178).step_by(4) {
        let angle = f64::from(i) * PI / 180.0;
        upper.push([(50.0 + 20.0 * angle.cos()) as f32, (50.0 + 20.0 * angle.sin()) as f32]);
        lower.push([(50.0 + 20.0 * (angle + PI).cos()) as f32, (50.0 + 20.0 * (angle + PI).sin()) as f32]);
    }
    let arc1 = line(1, SymbolRole::Contour, upper, false);
    let arc2 = line(2, SymbolRole::Contour, lower, false);
    // A short contour that ends inside the circle at both ends.
    let stub = line(3, SymbolRole::Contour, vec![[45.0, 50.0], [50.0, 52.0], [55.0, 50.0]], false);

    let solution = levels::solve(&layers(vec![arc1, arc2, stub], Vec::new()), &LevelOptions::default());

    assert_eq!(solution.network.gaps.len(), 2);
    assert_eq!(solution.chains.len(), 2);
    let chain_of = |c: &pp_terrain::levels::ChainLevel| &solution.network.chains[c.chain];
    let circle = solution.chains.iter().find(|c| chain_of(c).source_ids.len() == 2).unwrap();
    let interrupted = solution.chains.iter().find(|c| chain_of(c).source_ids.len() == 1).unwrap();
    assert!(chain_of(circle).closed);
    assert!(circle.has_level);
    assert_eq!(interrupted.status, LevelStatus::Interrupted);
    assert!(!interrupted.has_level);
}

/// `RolesTextRoundTrip`.
#[test]
fn roles_text_round_trip() {
    let roles: BTreeMap<String, SymbolRole> = [
        ("102.0", SymbolRole::IndexContour),
        ("101.0", SymbolRole::Contour),
        ("104.0", SymbolRole::SlopeTick),
        ("999.0", SymbolRole::None),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let text = format_roles(&roles);
    assert_eq!(text, "101.0=Contour;102.0=IndexContour;104.0=SlopeTick");

    let parsed = parse_roles(&format!("{text};nonsense;103.0=NoSuchRole"));
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed["102.0"], SymbolRole::IndexContour);
    // TerrainRoles.Parse(null): the port takes a string; no text is the empty string.
    assert_eq!(parse_roles("").len(), 0);
}

/// Writes a leg element and reads it back.
fn write_leg(leg: &Leg) -> String {
    let mut writer = XmlTextWriter::new("utf-16");
    writer.write_start_element(leg.element_name()).unwrap();
    leg.write_attributes_and_content(&mut writer).unwrap();
    writer.write_end_element().unwrap();
    writer.close().unwrap();
    writer.into_string()
}

fn read_leg(xml: &str) -> Leg {
    let mut input = XmlInput::from_text(xml, "leg.xml").unwrap();
    input.move_to_content().unwrap();
    let mut leg = Leg::default();
    leg.read_attributes_and_content(&mut input).unwrap();
    leg
}

/// `ManualClimbMarkIsReadAndWritten`.
#[test]
fn manual_climb_mark_is_read_and_written() {
    let xml = "<leg start-control=\"1\" end-control=\"2\"><routes>\
               <route climb=\"15\"><location x=\"5\" y=\"5\" /></route>\
               <route climb=\"0\"><location x=\"6\" y=\"6\" /></route>\
               <route climb=\"0\" climb-manual=\"true\"><location x=\"7\" y=\"7\" /></route>\
               </routes></leg>";
    let leg = read_leg(xml);

    let routes = leg.routes.clone().unwrap();
    assert_eq!(routes.len(), 3);
    assert!(routes[0].climb_manual);
    assert!(!routes[1].climb_manual);
    assert!(routes[2].climb_manual);

    let reread = read_leg(&write_leg(&leg));
    assert_eq!(reread, leg);
}

/// `TerrainSettingsAreWrittenOnlyWhenSet`.
#[test]
fn terrain_settings_are_written_only_when_set() {
    let mut event_db = EventDB::new(UndoMgr::new(10));
    let path = common::temp_file("PurplePenTerrain_", ".ppen");
    let file = path.to_string_lossy().into_owned();
    let run = |event_db: &mut EventDB| {
        event_db.save(&file).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("<terrain"));
        event_db.undo_mgr_mut().begin_command(1, "Terrain").unwrap();
        change_event::change_terrain_settings(event_db, 5.0, 5, Some("101.0=Contour")).unwrap();
        event_db.undo_mgr_mut().end_command(1).unwrap();
        event_db.save(&file).unwrap();
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("<terrain contour-interval=\"5\" index-every=\"5\" roles=\"101.0=Contour\"")
        );
        event_db.undo().unwrap();
        assert_eq!(event_db.get_event().contour_interval, 0.0);
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&mut event_db)));
    let _ = std::fs::remove_file(&path);
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

/// A climb source that reports a fixed climb for every path, and counts how often it was asked
/// (`FixedClimbSource`).
#[derive(Default)]
struct FixedClimbSource {
    calls: AtomicUsize,
}

impl IClimbSource for FixedClimbSource {
    fn try_measure_climb(&self, _path: &[PointF]) -> Option<(f32, f32)> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Some((20.0, 3.0))
    }
}

/// `ReportUsesManualClimbThenComputedClimb`.
#[test]
fn report_uses_manual_climb_then_computed_climb() {
    let mut db = EventDB::new(UndoMgr::new(10));
    db.undo_mgr_mut().begin_command(1, "Setup").unwrap();
    let mut e = (*db.get_event()).clone();
    e.title = "Test".to_string();
    e.map_scale = 10000.0;
    e.all_controls_print_scale = 10000.0;
    db.change_event(&e).unwrap();
    let start = db.add_control_point(&ControlPoint::new(ControlPointKind::Start, None, PointF::new(0.0, 0.0))).unwrap();
    let c1 =
        db.add_control_point(&ControlPoint::new(ControlPointKind::Normal, Some("31"), PointF::new(50.0, 0.0))).unwrap();
    let c2 = db
        .add_control_point(&ControlPoint::new(ControlPointKind::Normal, Some("32"), PointF::new(100.0, 0.0)))
        .unwrap();
    let finish =
        db.add_control_point(&ControlPoint::new(ControlPointKind::Finish, None, PointF::new(150.0, 0.0))).unwrap();
    let course_id = change_event::create_course(
        &mut db,
        CourseKind::Normal,
        "A",
        ControlLabelKind::Sequence,
        0,
        Some(""),
        10000.0,
        -1.0,
        None,
        DescriptionKind::Symbols,
        1,
        false,
        false,
    )
    .unwrap();
    let start_cc = change_event::add_start_or_map_issue_to_course(&mut db, start, course_id, false).unwrap();
    let finish_cc = change_event::add_finish_to_course(&mut db, finish, course_id, false).unwrap();
    let cc1 =
        change_event::add_course_control(&mut db, c1, course_id, start_cc, finish_cc, LegInsertionLoc::Normal).unwrap();
    change_event::add_course_control(&mut db, c2, course_id, cc1, finish_cc, LegInsertionLoc::Normal).unwrap();
    // Start to 31: a route with a climb entered by hand. 31 to 32: a route without. 32 to finish: no route.
    change_event::add_leg_route(&mut db, start, c1, &[PointF::new(25.0, 10.0)], 12.0).unwrap();
    change_event::add_leg_route(&mut db, c1, c2, &[PointF::new(75.0, 10.0)], 0.0).unwrap();
    db.undo_mgr_mut().end_command(1).unwrap();

    let view = CourseView::create_viewing_course_view(&db, &CourseDesignator::new(course_id)).unwrap();
    let source = FixedClimbSource::default();
    let report = DistanceClimbReport::create_with_climb_source(&db, &view, Some(&source)).unwrap();

    assert_eq!(report.legs.len(), 3);
    assert_eq!(report.legs[0].climb_origin, ClimbOrigin::Manual);
    assert_eq!(report.legs[0].climb, 12.0);
    assert_eq!(report.legs[1].climb_origin, ClimbOrigin::Computed);
    assert_eq!(report.legs[1].climb, 20.0);
    assert_eq!(report.legs[2].climb_origin, ClimbOrigin::Computed);
    assert_eq!(report.total_climb, 52.0);
    assert_eq!(report.legs_with_computed_climb, 2);
    assert!(
        (report.total_climb_uncertainty - 18f64.sqrt() as f32).abs() <= 0.001,
        "{}",
        report.total_climb_uncertainty
    );
    assert_eq!(source.calls.load(Ordering::SeqCst), 2);

    let without = DistanceClimbReport::create(&db, &view).unwrap();
    assert_eq!(without.total_climb, 12.0);
    assert_eq!(without.legs[1].climb_origin, ClimbOrigin::None);
    assert_eq!(without.legs_without_climb, 2);
}

/// `TerrainManagerBuildsTheModelInTheBackground`.
#[test]
fn terrain_manager_builds_the_model_in_the_background() {
    let Some(map_file) = common::find_sample_map() else {
        eprintln!("SampleMap.ocd was not found above the test folder.");
        return; // Assert.Ignore.
    };
    common::map_services(); // The fonts of the map services.

    let mut db = EventDB::new(UndoMgr::new(10));
    db.undo_mgr_mut().begin_command(1, "Setup").unwrap();
    let mut e = (*db.get_event()).clone();
    e.map_type = MapType::OCAD;
    e.map_file_name = Some(map_file.to_string_lossy().into_owned());
    e.map_scale = 15000.0;
    e.all_controls_print_scale = 15000.0;
    db.change_event(&e).unwrap();
    db.undo_mgr_mut().end_command(1).unwrap();

    let notifications = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&notifications);
    let services = TerrainServices {
        text_metrics: Arc::new(SkiaTextMetrics),
        file_loader_provider: Arc::new(SkiaFileLoaderProvider),
    };
    let manager = TerrainManager::new(
        services,
        Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })),
    );
    let path = [PointF::new(20.0, 60.0), PointF::new(80.0, 105.0)];

    manager.update(&db);
    assert_eq!(manager.state(), TerrainModelState::NotConfigured);
    assert_eq!(manager.try_measure_climb(&path), None);

    db.undo_mgr_mut().begin_command(2, "Terrain").unwrap();
    change_event::change_terrain_settings(&mut db, 5.0, 5, None).unwrap();
    db.undo_mgr_mut().end_command(2).unwrap();
    manager.update(&db);
    assert!(matches!(manager.state(), TerrainModelState::Building | TerrainModelState::Ready));

    let limit = Instant::now() + Duration::from_secs(240);
    while manager.state() == TerrainModelState::Building && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(manager.state(), TerrainModelState::Ready);
    assert_eq!(notifications.load(Ordering::SeqCst), 1);
    let (climb, uncertainty) = manager.try_measure_climb(&path).expect("a climb");
    assert!(climb > 0.0);
    assert!(uncertainty >= 3.5); // two ends, half an interval of 5 m each

    // Asking again with nothing changed does not rebuild.
    manager.update(&db);
    assert_eq!(manager.state(), TerrainModelState::Ready);
    assert_eq!(notifications.load(Ordering::SeqCst), 1);
}

/// `SampleMapIsLevelled`.
#[test]
fn sample_map_is_levelled() {
    let Some(map_file) = common::find_sample_map() else {
        eprintln!("SampleMap.ocd was not found above the test folder.");
        return; // Assert.Ignore.
    };
    common::map_services(); // The fonts of the map services.
    let directory = map_file.parent().unwrap().to_string_lossy().into_owned();
    let loader = Arc::new(SkiaFileLoader::new(Some(&directory)));
    let mut map = Map::with_file_loader(Arc::new(SkiaTextMetrics), Some(loader));
    read_file(&map_file.to_string_lossy(), &mut map).unwrap();

    let model = MapTerrainModel::build(&map, None, 5);

    assert_eq!(model.roles["101.0"], SymbolRole::Contour);
    assert_eq!(model.roles["102.0"], SymbolRole::IndexContour);
    assert_eq!(model.roles["103.0"], SymbolRole::FormLine);
    assert_eq!(model.roles["104.0"], SymbolRole::SlopeTick);
    assert_eq!(model.roles["101.1"], SymbolRole::Excluded);
    assert_eq!(model.model.layers().contours.len(), 196);
    assert_eq!(model.model.layers().ticks.len(), 227);
    assert!(model.model.is_usable());
    assert!(model.model.levelled_contours() >= 135);
    assert!(model.model.unlevelled_contours() <= 3);
    let solution = model.model.solution();
    for tick in &solution.ticks {
        if tick.chain_index >= 0 && solution.chains[tick.chain_index as usize].has_level {
            assert!(tick.agrees, "tick {}", tick.tick.id);
        }
    }

    let measure = model.model.measure(&[[20.0, 60.0], [80.0, 105.0]]).expect("a measure");
    assert!((measure.coverage - 1.0).abs() <= 0.01, "{}", measure.coverage);
    assert!(measure.climb > 0.0);
    assert!((measure.climb - measure.descent - measure.height_difference).abs() <= 0.45);
}
