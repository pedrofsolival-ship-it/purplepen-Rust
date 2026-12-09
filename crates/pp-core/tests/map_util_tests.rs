//! Port of the tests of `PurplePen_Tests/PurplePen/MapUtilTests.cs` and `FindPurpleTests.cs` that read no map
//! file (phase 3, batch 13): `GetDefaultPageSizeMetric`, `GetDefaultPageSizeEnglish`, `IsPurple`, `IsSolidGreen`,
//! `FindPurpleByValue` and `NoPurple`. The tests that read map files (`ValidateMapFile*`, `FindPurpleTests.SampleMap`
//! and the four blank maps) need the text metrics and bitmaps of a back end and are in
//! `pp-skia/tests/map_display_tests.rs`.
//!
//! The C# sets the thread culture; here the culture name is a parameter of `get_default_page_size`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_core::core_map_util::{DefaultPageSize, get_default_page_size};
use pp_core::geometry::RectangleF;
use pp_core::map_util::find_purple;
use pp_core::util;
use pp_graphics::graphics_target::{GraphicsError, GraphicsResult, TextEffects, TextFaceMetrics, TextMetrics};
use pp_map::map::Map;
use std::sync::Arc;

/// Text metrics for maps without text (`new Skia_TextMetrics()` of the C# tests, never asked).
struct NoMetrics;

impl TextMetrics for NoMetrics {
    /// Not used.
    fn get_text_face_metrics(&self, _: &str, _: f32, _: TextEffects) -> GraphicsResult<Box<dyn TextFaceMetrics>> {
        Err(GraphicsError::InvalidOperation("no metrics".to_string()))
    }

    /// Every font is installed.
    fn text_face_is_installed(&self, _: &str) -> bool {
        true
    }
}

/// `CoreMapUtil.GetDefaultPageSize` as the four `out` values of the C# test.
fn page(rect: RectangleF, ratio: f32, culture: &str) -> (i32, i32, i32, bool) {
    let DefaultPageSize { page_width, page_height, page_margin, landscape } =
        get_default_page_size(rect, ratio, culture).unwrap();
    (page_width, page_height, page_margin, landscape)
}

// C#: MapUtilTests.GetDefaultPageSizeMetric
#[test]
fn get_default_page_size_metric() {
    let culture = "de-DE";
    assert!(util::is_current_culture_metric(culture).unwrap());

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 350.0, 210.0), 1.0, culture);
    assert_eq!(w, 1169);
    assert_eq!(h, 1654);
    assert_eq!(m, 28);
    assert!(l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 290.0, 210.0), 1.0, culture);
    assert_eq!(w, 827);
    assert_eq!(h, 1169);
    assert_eq!(m, 0);
    assert!(l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 190.0, 270.0), 1.0, culture);
    assert_eq!(w, 827);
    assert_eq!(h, 1169);
    assert_eq!(m, 28);
    assert!(!l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 1350.0, 2210.0), 1.0, culture);
    assert_eq!(w, 827);
    assert_eq!(h, 1169);
    assert_eq!(m, 0);
    assert!(!l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 210.0, 296.0), 0.5, culture);
    assert_eq!(w, 1654);
    assert_eq!(h, 2339);
    assert_eq!(m, 0);
    assert!(!l);
}

// C#: MapUtilTests.GetDefaultPageSizeEnglish
#[test]
fn get_default_page_size_english() {
    let culture = "en-US";
    assert!(!util::is_current_culture_metric(culture).unwrap());

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 350.0, 210.0), 1.0, culture);
    assert_eq!(w, 850);
    assert_eq!(h, 1400);
    assert_eq!(m, 0);
    assert!(l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 260.0, 190.0), 1.0, culture);
    assert_eq!(w, 850);
    assert_eq!(h, 1100);
    assert_eq!(m, 25);
    assert!(l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 200.0, 270.0), 1.0, culture);
    assert_eq!(w, 850);
    assert_eq!(h, 1100);
    assert_eq!(m, 0);
    assert!(!l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 1350.0, 2210.0), 1.0, culture);
    assert_eq!(w, 850);
    assert_eq!(h, 1100);
    assert_eq!(m, 0);
    assert!(!l);

    let (w, h, m, l) = page(RectangleF::new(30.0, 50.0, 125.0, 200.0), 0.5, culture);
    assert_eq!(w, 1100);
    assert_eq!(h, 1700);
    assert_eq!(m, 25);
    assert!(!l);
}

// C#: FindPurpleTests.IsPurple
#[test]
fn is_purple() {
    assert!(find_purple::is_purple(0.0, 1.0, 0.0, 0.0));
    assert!(find_purple::is_purple(0.43, 0.78, 0.22, 0.0));
    assert!(!find_purple::is_purple(0.95, 0.30, 0.0, 0.0));
    assert!(!find_purple::is_purple(0.0, 1.0, 0.0, 0.9));
    assert!(!find_purple::is_purple(0.0, 0.0, 0.0, 0.0));
    assert!(find_purple::is_purple(0.35, 0.85, 0.0, 0.0));
    assert!(!find_purple::is_purple(0.18, 0.43, 0.0, 0.0));
}

// C#: FindPurpleTests.IsSolidGreen
#[test]
fn is_solid_green() {
    assert!(find_purple::is_solid_green(0.76, 0.0, 0.91, 0.0));
    assert!(find_purple::is_solid_green(0.91, 0.0, 0.83, 0.0));
    assert!(!find_purple::is_solid_green(0.46, 0.0, 0.55, 0.0));
}

// C#: FindPurpleTests.FindPurpleByValue
#[test]
fn find_purple_by_value() {
    let mut map = Map::new(Arc::new(NoMetrics));
    {
        let mut w = map.write();
        w.add_color(Some("Purple 50%".into()), 14, 0.0, 0.5, 0.0, 0.0, false).unwrap();
        w.add_color(Some("Purplicious".into()), 11, 0.2, 1.0, 0.1, 0.08, false).unwrap();
        w.add_color(Some("Blue".into()), 12, 0.95, 0.35, 0.0, 0.0, false).unwrap();
        w.add_color(Some("Black".into()), 88, 0.0, 0.0, 0.0, 1.0, false).unwrap();
    }
    let color_list = map.all_colors();

    let (ocad_id, c, m, y, k) = find_purple::find_purple_color(&color_list).unwrap();
    assert_eq!(ocad_id, 11);
    assert_eq!(c, 0.2);
    assert_eq!(m, 1.0);
    assert_eq!(y, 0.1);
    assert_eq!(k, 0.08);
}

// C#: FindPurpleTests.NoPurple
#[test]
fn no_purple() {
    let mut map = Map::new(Arc::new(NoMetrics));
    {
        let mut w = map.write();
        w.add_color(Some("Yellow".into()), 11, 0.0, 0.25, 0.79, 0.08, false).unwrap();
        w.add_color(Some("Blue".into()), 12, 0.95, 0.35, 0.0, 0.0, false).unwrap();
        w.add_color(Some("Black".into()), 88, 0.0, 0.0, 0.0, 1.0, false).unwrap();
    }
    let color_list = map.all_colors();

    assert!(find_purple::find_purple_color(&color_list).is_none());
}

/// `GetPurpleColor` without a map display or course appearance gives the program default, overprinted.
#[test]
fn get_purple_color_default() {
    let purple = find_purple::get_purple_color(None, None);
    assert_eq!((purple.ocad_id, purple.cyan, purple.magenta, purple.yellow, purple.black), (11, 0.35, 0.85, 0.0, 0.0));
    assert!(purple.overprint);
}
