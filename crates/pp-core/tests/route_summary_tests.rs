//! The route choice summary of a course (`route_choice::course_route_summary`) on the route choice demonstration
//! event: the course «White» has route choice lines on the legs 2→3, 3→5 (the third route marked as the best one)
//! and 5→6, and is measured along the chosen routes.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::Path;

use pp_core::core_map_util::NoMapProbe;
use pp_core::course_view::CourseView;
use pp_core::event_db::{CourseDesignator, EventDB};
use pp_core::object_store::Id;
use pp_core::route_choice;
use pp_core::undo::UndoMgr;

fn load_demo() -> EventDB {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefing-escolha-rota-ecras/demo/Escolha de rota.ppen");
    let mut event_db = EventDB::new(UndoMgr::new(5));
    event_db.load(&path.to_string_lossy(), "en-US", &NoMapProbe).expect("the demonstration event must load");
    event_db
}

#[test]
fn summary_of_the_white_course() {
    let event_db = load_demo();
    let view = CourseView::create_viewing_course_view(&event_db, &CourseDesignator::new(Id::new(1))).unwrap();
    let summary = route_choice::course_route_summary(&event_db, &view).unwrap();

    assert_eq!(summary.legs.len(), 3);
    assert_eq!(summary.leg_names.len(), 3);
    assert!(summary.leg_names.iter().all(|n| n.contains('\u{2192}')), "{:?}", summary.leg_names);
    assert!(summary.measured_along_routes);

    // The totals agree with the course view, which is measured along the chosen routes.
    assert!((summary.chosen - view.part_length()).abs() < 0.5, "{} {}", summary.chosen, view.part_length());
    assert!((summary.straight - view.alt_part_length()).abs() < 0.5);
    assert!(summary.shortest <= summary.chosen + 0.01);
    assert!(summary.chosen <= summary.longest + 0.01);
    // A route is never shorter than the straight line of its leg.
    assert!(summary.straight <= summary.shortest + 0.01);

    for leg in &summary.legs {
        let lengths: Vec<f32> = leg.routes.iter().map(|r| r.length).collect();
        let min = lengths.iter().copied().fold(f32::INFINITY, f32::min);
        let max = lengths.iter().copied().fold(0.0, f32::max);
        assert_eq!(leg.shortest().length, min);
        assert_eq!(leg.longest().length, max);
    }
    // The leg 3→5 has its third route marked as the best one.
    assert_eq!(summary.legs.iter().filter(|l| l.best_is_marked()).count(), 1);
    let marked = summary.legs.iter().find(|l| l.best_is_marked()).unwrap();
    assert_eq!(marked.best_index, 2);
}
