//! Structural tests of the IOF XML export (`ExportXml`) on the sample event.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use pp_core::core_map_util::NoMapProbe;
use pp_core::course_view::CourseView;
use pp_core::event_db::{ControlPointKind, CourseDesignator, EventDB};
use pp_core::export_xml::{CreationTime, ExportXml, IOF_3_NAMESPACE, Version};
use pp_core::geometry::RectangleF;
use pp_core::query_event;
use pp_core::undo::UndoMgr;

/// The sample event of the repository.
fn sample_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Samples/Sample Event.ppen")
}

/// Loads the sample event.
fn load_sample() -> EventDB {
    let mut event_db = EventDB::new(UndoMgr::new(5));
    event_db.load(&sample_path().to_string_lossy(), "en-US", &NoMapProbe).expect("the sample event must load");
    event_db
}

/// A fixed creation time.
fn fixed_time() -> CreationTime {
    CreationTime {
        date_time: "2026-12-10T14:03:05.1234567+00:00".to_string(),
        date: "2026-12-10".to_string(),
        clock: "14:03".to_string(),
    }
}

/// The exporter of an event, with a fixed time and no coordinate mapper.
fn exporter(event_db: &EventDB) -> ExportXml<'_> {
    ExportXml::new(event_db, RectangleF { x: -10.0, y: -20.0, width: 300.0, height: 200.5 }, None)
        .with_creation_time(fixed_time())
}

/// The number of occurrences of a text.
fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

/// The number of controls that version 3 writes (all the kinds it knows) and the number of courses written.
fn expected_counts(event_db: &EventDB) -> (usize, usize) {
    let controls = event_db
        .all_control_point_ids()
        .into_iter()
        .filter(|&id| {
            matches!(
                event_db.get_control(id).unwrap().kind,
                ControlPointKind::Normal
                    | ControlPointKind::Start
                    | ControlPointKind::MapExchange
                    | ControlPointKind::Finish
                    | ControlPointKind::CrossingPoint
            )
        })
        .count();
    let mut courses = 0;
    for course_id in query_event::sorted_course_ids(event_db, true).unwrap() {
        if query_event::has_start_control(event_db, course_id).unwrap()
            && query_event::has_finish_control(event_db, course_id).unwrap()
        {
            courses += if query_event::has_variations(event_db, course_id).unwrap() {
                query_event::get_all_variations(event_db, course_id).unwrap().len()
            } else {
                1
            };
        }
    }
    (controls, courses)
}

#[test]
fn version_3_structure() {
    let event_db = load_sample();
    let text = exporter(&event_db).xml_text(Version::V3).unwrap();
    std::fs::write(std::env::temp_dir().join("pp_export_xml_v3.xml"), &text).unwrap();

    assert!(text.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>"), "{text}");
    assert!(text.contains("<CourseData "));
    assert!(text.contains(&format!("xmlns=\"{IOF_3_NAMESPACE}\"")));
    assert!(text.contains("iofVersion=\"3.0\""));
    assert!(text.contains("createTime=\"2026-12-10T14:03:05.1234567+00:00\""));
    assert!(text.contains("<MapPositionTopLeft x=\"-10\" y=\"180.5\" />"));
    assert!(text.contains("<MapPositionBottomRight x=\"290\" y=\"-20\" />"));

    let (controls, courses) = expected_counts(&event_db);
    assert!(controls > 0 && courses > 0);
    assert_eq!(count(&text, "<Control type="), controls);
    assert_eq!(count(&text, "<Course>"), courses);
    assert_eq!(count(&text, "<CourseControl type=\"Start\""), courses);
    assert_eq!(count(&text, "<CourseControl type=\"Finish\""), courses);
}

#[test]
fn version_3_codes_of_first_course() {
    let event_db = load_sample();
    let text = exporter(&event_db).xml_text(Version::V3).unwrap();

    // The first course written, as the text between its <Course> and </Course>.
    let first = text.split("<Course>").nth(1).unwrap().split("</Course>").next().unwrap();
    let codes: Vec<&str> = first
        .lines()
        .filter_map(|l| l.trim().strip_prefix("<Control>").and_then(|r| r.strip_suffix("</Control>")))
        .collect();

    let course_id = query_event::sorted_course_ids(&event_db, true)
        .unwrap()
        .into_iter()
        .find(|&id| {
            query_event::has_start_control(&event_db, id).unwrap()
                && query_event::has_finish_control(&event_db, id).unwrap()
        })
        .unwrap();
    let view = CourseView::create_viewing_course_view(&event_db, &CourseDesignator::new(course_id)).unwrap();
    let mut expected = Vec::new();
    let mut index: i32 = 0;
    let is_score = event_db.get_course(course_id).unwrap().kind == pp_core::event_db::CourseKind::Score;
    while index >= 0 && (index as usize) < view.control_views().len() {
        let cv = &view.control_views()[index as usize];
        let control = event_db.get_control(cv.control_id).unwrap();
        if control.kind != ControlPointKind::MapIssue {
            expected.push(control.code.clone().filter(|c| !c.is_empty()));
        }
        index = if is_score { index + 1 } else { view.get_next_control(index as usize) };
    }
    assert_eq!(codes.len(), expected.len());
    for (code, expected) in codes.iter().zip(&expected) {
        match expected {
            Some(expected) => assert_eq!(code, expected),
            None => assert!(["STA", "XCHG", "FIN", "CROSS", "CTL"].iter().any(|p| code.starts_with(p)), "{code}"),
        }
    }
    assert!(first.contains("<Name>"));
    assert!(first.contains("<Length>"));
}

#[test]
fn version_2_structure() {
    let event_db = load_sample();
    let text = exporter(&event_db).xml_text(Version::V2).unwrap();
    std::fs::write(std::env::temp_dir().join("pp_export_xml_v2.xml"), &text).unwrap();

    assert!(text.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>"));
    assert!(text.contains("<IOFVersion version=\"2.0.3\" />"), "{text}");
    assert!(text.contains("<Date>2026-12-10</Date>"));
    assert!(text.contains("<Clock>14:03</Clock>"));
    assert!(text.contains("<MapPosition x=\"-10\" y=\"180.5\" />"));
    let (_, courses) = expected_counts(&event_db);
    assert_eq!(count(&text, "<CourseVariation>"), courses);
    assert!(!text.contains("TeamCourseAssignment"));
    assert!(text.contains("<StartPointCode>"));
    assert!(text.contains("<FinishPointCode>"));
}

#[test]
fn write_xml_writes_file() {
    let event_db = load_sample();
    let path = std::env::temp_dir().join("pp_export_xml_write_test.xml");
    let exporter = exporter(&event_db);
    exporter.write_xml(&path.to_string_lossy(), Version::V3).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), exporter.xml_text(Version::V3).unwrap());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn creation_time_now_format() {
    let now = CreationTime::now();
    assert_eq!(now.date_time.len(), "2026-12-10T14:03:05.1234567+00:00".len());
    assert!(now.date_time.ends_with("+00:00"));
    assert!(now.date_time.starts_with(&now.date));
    assert_eq!(&now.date_time[11..16], now.clock);
}
