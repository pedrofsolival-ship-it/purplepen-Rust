//! Port of `PurplePen_Tests/PurplePen/ExportXmlTests.cs`: the IOF XML files of the test events compared with the
//! baselines of the C# (`TestFiles/exportxml`).
//!
//! The test files of the original Purple Pen are not in this repository (`docs/TESTES-EXCLUIDOS.md`): the tests run
//! when the variable `PP_PURPLEPEN_TESTFILES` names the folder `src/TestFiles` of a checkout of the original, and pass
//! without checking anything otherwise. As in `TestFileExceptionMap`, the creation time is not compared, nor is the
//! version of the program in `creator`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_core::core_map_util::NoMapProbe;
use pp_core::event_db::EventDB;
use pp_core::export_xml::{CreationTime, ExportXml, Version};
use pp_core::geometry::RectangleF;
use pp_core::gpx_file::CoordinateMapper;
use pp_core::undo::UndoMgr;
use pp_graphics::graphics_target::{GraphicsError, GraphicsResult, TextEffects, TextFaceMetrics, TextMetrics};
use pp_map::map::Map;
use std::path::PathBuf;
use std::sync::Arc;

/// Text metrics for reading the maps (never asked).
struct NoMetrics;

impl TextMetrics for NoMetrics {
    fn get_text_face_metrics(&self, _: &str, _: f32, _: TextEffects) -> GraphicsResult<Box<dyn TextFaceMetrics>> {
        Err(GraphicsError::InvalidOperation("no metrics".to_string()))
    }

    fn text_face_is_installed(&self, _: &str) -> bool {
        true
    }
}

/// The folder `exportxml` of the test files, if given.
fn test_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("PP_PURPLEPEN_TESTFILES")?).join("exportxml");
    dir.is_dir().then_some(dir)
}

/// `RectangleF.FromLTRB`.
fn ltrb(left: f32, top: f32, right: f32, bottom: f32) -> RectangleF {
    RectangleF { x: left, y: top, width: right - left, height: bottom - top }
}

/// The lines of a file without the parts that `TestFileExceptionMap` ignores.
fn normalized(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            let mut line = line.trim_end_matches('\r').to_string();
            for attribute in ["createTime=\"", "modifyTime=\"", "creator=\""] {
                if let Some(start) = line.find(attribute) {
                    let value = start + attribute.len();
                    if let Some(end) = line[value..].find('"') {
                        line.replace_range(value..value + end, "*");
                    }
                }
            }
            let trimmed = line.trim_start();
            if trimmed.starts_with("<Date>") || trimmed.starts_with("<Clock>") {
                line = trimmed.split('>').next().unwrap_or_default().to_string();
            }
            line
        })
        .collect()
}

/// The numbers in the quoted attribute values of a line.
fn numbers(line: &str) -> Vec<f64> {
    line.split('"').skip(1).step_by(2).filter_map(|value| value.parse().ok()).collect()
}

/// Exports an event and compares it with its baseline; `map` is the map file giving the coordinates, if any.
fn check(event: &str, map: Option<&str>, bounds: RectangleF, version: Version, expected: &str) {
    let Some(dir) = test_dir() else {
        eprintln!("PP_PURPLEPEN_TESTFILES not set: {expected} not compared");
        return;
    };
    let mut event_db = EventDB::new(UndoMgr::new(5));
    event_db.load(&dir.join(event).to_string_lossy(), "en-US", &NoMapProbe).unwrap();
    let map = map.map(|map| {
        let mut loaded = Map::new(Arc::new(NoMetrics));
        pp_map::ocad::io::read_file(&dir.join(map).to_string_lossy(), &mut loaded).unwrap();
        loaded
    });
    let mapper = map.as_ref().map(|map| CoordinateMapper::new(Some(map)).unwrap());
    let time = CreationTime::now();
    let actual = ExportXml::new(&event_db, bounds, mapper.as_ref()).with_creation_time(time).xml_text(version).unwrap();
    let baseline = std::fs::read_to_string(dir.join(expected)).unwrap();
    let (actual, baseline) = (normalized(&actual), normalized(&baseline));
    for (index, (a, b)) in actual.iter().zip(&baseline).enumerate() {
        if a.trim_start().starts_with("<Position ") && b.trim_start().starts_with("<Position ") {
            // The projection library is not DotSpatial: the degrees agree to 1e-9 (well under a millimetre).
            let (a_numbers, b_numbers) = (numbers(a), numbers(b));
            assert_eq!(a_numbers.len(), b_numbers.len(), "{expected}, line {}", index + 1);
            for (x, y) in a_numbers.iter().zip(&b_numbers) {
                assert!((x - y).abs() < 1e-9, "{expected}, line {}: {a} != {b}", index + 1);
            }
            continue;
        }
        assert_eq!(a, b, "{expected}, line {}", index + 1);
    }
    assert_eq!(actual.len(), baseline.len(), "{expected}: number of lines");
}

const MARYMOOR: (f32, f32, f32, f32) = (-29.5, -113.1, 232.9, 86.7);
const TEANAWAY: (f32, f32, f32, f32) = (-22.0, -270.0, 257.0, -54.0);

fn bounds((l, t, r, b): (f32, f32, f32, f32)) -> RectangleF {
    ltrb(l, t, r, b)
}

#[test]
fn export_xml_v2() {
    check("marymoor.ppen", None, bounds(MARYMOOR), Version::V2, "marymoor_expected.xml");
}

#[test]
fn export_xml_v3() {
    check("marymoor.ppen", None, bounds(MARYMOOR), Version::V3, "marymoor_expected_v3.xml");
}

#[test]
fn export_xml_map_exchange_v2() {
    check("mapexchange1.ppen", None, bounds(MARYMOOR), Version::V2, "mapexchange1_expected.xml");
}

#[test]
fn export_xml_map_exchange_v3() {
    check("mapexchange1.ppen", None, bounds(MARYMOOR), Version::V3, "mapexchange1_expected_v3.xml");
}

#[test]
fn export_georeferenced_xml_v2() {
    check("TeanawayXML.ppen", Some("TeanawayClipped.ocd"), bounds(TEANAWAY), Version::V2, "teanaway_expected.xml");
}

#[test]
fn export_georeferenced_xml_v3() {
    let expected = "teanaway_expected_v3-netcore.xml";
    check("TeanawayXML.ppen", Some("TeanawayClipped.ocd"), bounds(TEANAWAY), Version::V3, expected);
}

#[test]
fn export_relay_v2() {
    check("relay.ppen", None, bounds(TEANAWAY), Version::V2, "relay_expected.xml");
}

#[test]
fn export_relay_v3() {
    check("relay.ppen", None, bounds(TEANAWAY), Version::V3, "relay_expected_v3.xml");
}

/// `RelayVariationsTests.ExportXml` and `ExportXml2`: the relay variations of course 4 of `relay/relay.ppen` as a
/// full IOF XML 3.0 file (`ExportRelayVariations3.WriteFullXml`).
fn check_relay_variations(settings: pp_core::event_db::RelaySettings, expected: &str) {
    let Some(dir) = test_dir().and_then(|dir| dir.parent().map(|parent| parent.join("relay"))) else {
        eprintln!("PP_PURPLEPEN_TESTFILES not set: {expected} not compared");
        return;
    };
    let mut event_db = EventDB::new(UndoMgr::new(5));
    event_db.load(&dir.join("relay.ppen").to_string_lossy(), "en-US", &NoMapProbe).unwrap();
    let course_id = pp_core::object_store::Id::new(4);
    let relay_variations = pp_core::relay_variations::RelayVariations::new(&event_db, course_id, &settings).unwrap();
    let actual =
        pp_core::export_xml::relay_variations_xml_text(&relay_variations, &event_db, course_id, &CreationTime::now())
            .unwrap();
    let baseline = std::fs::read_to_string(dir.join(expected)).unwrap();
    assert_eq!(normalized(&actual), normalized(&baseline), "{expected}");
}

#[test]
fn relay_variations_export_xml() {
    check_relay_variations(pp_core::event_db::RelaySettings::with_teams_and_legs(143, 6), "doublebranch_baseline.xml");
}

#[test]
fn relay_variations_export_xml_2() {
    let settings = pp_core::event_db::RelaySettings::with_first_team(101, 143, 6);
    check_relay_variations(settings, "doublebranch_baseline2.xml");
}
