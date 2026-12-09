//! Tests of the symbol definitions: each kind is drawn into a [`LoggingGraphicsTarget`] and the calls are
//! compared with the values worked out by hand from the C# code (the Skia comparisons of the C# tests come
//! with batch 10).

use super::dashes::{
    DashParams, DecreaseRanges, LocationKind, add_secondary_gaps, compute_dash_centers, compute_dash_distances,
    compute_decrease_factor, remove_zero_gaps,
};
use super::*;
use crate::render_options::HighlightStyle;
use crate::sym_path::{PointKind, euclid_distance};
use crate::symbol::MapContext;
use pp_graphics::geometry::{PointF, SizeF};
use pp_graphics::graphics_target::GraphicsKey;
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::logging_graphics_target::LoggingGraphicsTarget;
use pp_graphics::sym_color::{MapId, SymLayer};
use std::sync::atomic::{AtomicU64, Ordering};

/// The next map number of the tests.
static NEXT_MAP: AtomicU64 = AtomicU64::new(1000);

/// A map with colors, the Euclidean metric and fixed highlight brushes.
#[derive(Debug)]
struct TestMap {
    /// The identity.
    id: MapId,
    /// The colors, in drawing order.
    colors: Vec<Arc<SymColor>>,
    /// The highlight brush.
    highlight_brush: GraphicsKey,
    /// The dim highlight brush.
    dim_brush: GraphicsKey,
}

impl TestMap {
    /// A map with a new identity and no colors yet.
    fn new() -> TestMap {
        TestMap {
            id: MapId(NEXT_MAP.fetch_add(1, Ordering::Relaxed)),
            colors: Vec::new(),
            highlight_brush: GraphicsKey::new(),
            dim_brush: GraphicsKey::new(),
        }
    }

    /// Adds a normal color with a CMYK value to the map.
    fn color(&mut self, c: f32, m: f32, y: f32, k: f32) -> Arc<SymColor> {
        let mut color = SymColor::new(SymLayer::Normal);
        color.set_cmyk(c, m, y, k);
        color.set_map(Some(self.id)).unwrap();
        let color = Arc::new(color);
        self.colors.push(Arc::clone(&color));
        color
    }

    /// The map as a shared context.
    fn into_ref(self) -> MapRef {
        Arc::new(self)
    }
}

impl MapContext for TestMap {
    /// No transformation.
    fn transform_color(&self, color: CmykColor) -> CmykColor {
        color
    }

    /// A pen of the highlight color, created each time.
    fn get_highlight_pen(
        &self,
        g: &mut dyn GraphicsTarget,
        width: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> GraphicsResult<GraphicsKey> {
        let pen = GraphicsKey::new();
        g.create_pen(pen, self.highlight_color(), width, line_cap, line_join, 5.0)?;
        Ok(pen)
    }

    /// A pen of the hole highlight color, created each time.
    fn get_hole_highlight_pen(&self, g: &mut dyn GraphicsTarget, width: f32) -> GraphicsResult<GraphicsKey> {
        let pen = GraphicsKey::new();
        g.create_pen(pen, self.highlight_color(), width, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
        Ok(pen)
    }

    /// The dim brush, created once.
    fn get_dim_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        if !g.has_brush(self.dim_brush)? {
            g.create_solid_brush(self.dim_brush, CmykColor::from_rgba(1.0, 0.0, 0.0, 0.25))?;
        }
        Ok(self.dim_brush)
    }

    /// The dim brush.
    fn get_dim_hole_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        self.get_dim_highlight_brush(g)
    }

    /// The identity.
    fn map_id(&self) -> MapId {
        self.id
    }

    /// The highlight brush, created once.
    fn get_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        if !g.has_brush(self.highlight_brush)? {
            g.create_solid_brush(self.highlight_brush, self.highlight_color())?;
        }
        Ok(self.highlight_brush)
    }

    /// The Euclidean metric, so that the expected distances are plain lengths.
    fn use_euclidean_metric(&self) -> bool {
        true
    }

    /// The colors.
    fn colors(&self) -> Vec<Arc<SymColor>> {
        self.colors.clone()
    }
}

/// A point.
fn p(x: f32, y: f32) -> PointF {
    PointF::new(x, y)
}

/// A straight open path.
fn line(points: &[PointF]) -> SymPath {
    SymPath::new(points).unwrap()
}

/// A filled circle glyph of a diameter at the origin.
fn dot(color: &Arc<SymColor>, diameter: f32) -> Glyph {
    let mut glyph = Glyph::new();
    glyph.add_filled_circle(Arc::clone(color), p(0.0, 0.0), diameter);
    glyph.construction_complete().unwrap();
    glyph
}

/// The points `(x,y)` of a log line.
fn points_of(line: &str) -> Vec<(f32, f32)> {
    line.split('(')
        .skip(1)
        .filter_map(|s| s.split(')').next())
        .filter_map(|s| {
            let mut it = s.split(',');
            let x = it.next()?.parse().ok()?;
            let y = it.next()?.parse().ok()?;
            if it.next().is_some() { None } else { Some((x, y)) }
        })
        .collect()
}

/// Whether two values are within 1e-4.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

/// The dash helpers: secondary gaps, zero gaps (only removed when a gap before the last is zero), dash centers
/// and the decrease factors.
#[test]
fn dash_helpers() {
    let third = (10.0f32 - 2.0) / 3.0;
    assert_eq!(add_secondary_gaps(10.0, 2, 1.0), vec![third, 1.0, third, 1.0, third]);
    assert_eq!(add_secondary_gaps(2.0, 2, 1.0), vec![2.0]);

    assert_eq!(remove_zero_gaps(vec![1.0, 0.0, 2.0, 0.0, 3.0, 1.0, 4.0]), vec![6.0, 1.0, 4.0]);
    // Only the last gap is zero: kept.
    assert_eq!(remove_zero_gaps(vec![1.0, 1.0, 2.0, 0.0, 3.0]), vec![1.0, 1.0, 2.0, 0.0, 3.0]);

    assert_eq!(compute_dash_centers(&[4.0, 1.0, 4.0, 1.0, 4.0], false), vec![2.0, 5.0, 5.0]);
    // Closed: the first and last dashes (3 and 1) are one dash of 4 centered 1 after the start; the last dash
    // has no center of its own.
    assert_eq!(compute_dash_centers(&[3.0, 1.0, 4.0, 1.0, 1.0], true), vec![1.0, 5.0]);
    assert_eq!(compute_dash_centers(&[6.0], false), vec![3.0]);

    let ranges = DecreaseRanges { start_large_to_small: 0, count_large_to_small: 5, ..DecreaseRanges::default() };
    assert_eq!(compute_decrease_factor(0, &ranges, 0.5), 1.0);
    assert_eq!(compute_decrease_factor(4, &ranges, 0.5), 0.5);
    assert_eq!(compute_decrease_factor(2, &ranges, 0.5), 0.75);
    let both = DecreaseRanges { start_both: 0, count_both: 5, ..DecreaseRanges::default() };
    assert_eq!(compute_decrease_factor(2, &both, 0.5), 1.0);
    assert_eq!(compute_decrease_factor(0, &both, 0.5), 0.5);
}

/// The dash distances of a 20 long line with dashes of 4 and gaps of 1: 3 gaps (16 / 5 rounded), dashes of
/// (20 - 3) / 4; and the gap centers of a line with a corner, joined across the corner.
#[test]
fn dash_distances() {
    let path = line(&[p(0.0, 0.0), p(20.0, 0.0)]);
    let params = DashParams::new(LocationKind::DashAndGapLengths, SpacingMethod::Ocad, 4.0, 4.0, 4.0, 1.0, false, 0);
    assert_eq!(
        compute_dash_distances(&path, &params, None, euclid_distance),
        vec![4.25, 1.0, 4.25, 1.0, 4.25, 1.0, 4.25]
    );

    let centers = DashParams { kind: LocationKind::DashCenters, ..params };
    assert_eq!(compute_dash_distances(&path, &centers, None, euclid_distance), vec![2.125, 5.25, 5.25, 5.25]);

    let corner = SymPath::with_kinds(
        &[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)],
        &[PointKind::Normal, PointKind::Corner, PointKind::Normal],
    )
    .unwrap();
    let spaced = DashParams::new(LocationKind::GapCenters, SpacingMethod::Ocad, 5.0, 2.5, 2.5, 0.0, false, 0);
    // Each segment: 2 gaps, centers at 2.5 and 5; the second segment starts 2.5 after the last center.
    assert_eq!(compute_dash_distances(&corner, &spaced, None, euclid_distance), vec![2.5, 5.0, 5.0, 5.0]);

    // Decreasing towards the end on one segment: the ranges cover the whole segment.
    let mut ranges = DecreaseRanges::default();
    let mut decrease =
        DashParams::new(LocationKind::GapCentersDecrease, SpacingMethod::Ocad, 5.0, 2.5, 2.5, 0.0, false, 0);
    decrease.decrease_limit = 0.5;
    let d = compute_dash_distances(&path, &decrease, Some(&mut ranges), euclid_distance);
    assert_eq!((ranges.start_large_to_small, ranges.count_large_to_small), (0, d.len() as i32));
    // Average dash (5 + 2.5) / 2: round((20 + 3.75 - 5) / 3.75) = 5 gaps.
    assert_eq!(d.len(), 5);
}

/// A dashed line: the pen of the main line, then one polyline for each dash.
#[test]
fn dashed_line() {
    let mut map = TestMap::new();
    let black = map.color(0.0, 0.0, 0.0, 1.0);
    let map = map.into_ref();
    let mut def =
        LineSymDef::new("dashed", "505.0", Some(Arc::clone(&black)), 1.0, LineJoinMode::Miter, LineCapMode::Flat);
    def.set_dash_info(DashInfo {
        dash_length: 4.0,
        first_dash_length: 4.0,
        last_dash_length: 4.0,
        gap_length: 1.0,
        ..DashInfo::default()
    })
    .unwrap();
    assert!(def.is_dashed() && def.has_dashes());
    def.set_map(Some(Arc::clone(&map))).unwrap();
    // Changes are refused in a map.
    assert!(def.set_shortening(ShortenInfo::default()).is_err());
    assert_eq!(def.max_thickness(), 1.0);
    assert_eq!(def.highlight_thickness(), 1.0);

    let path = line(&[p(0.0, 0.0), p(20.0, 0.0)]);
    assert_eq!(def.calc_bounds(&path), RectangleF::new(-0.5, -0.5, 21.0, 1.0));

    let mut g = LoggingGraphicsTarget::new();
    def.draw(&mut g, &path, &black, &RenderOptions::default()).unwrap();
    assert_eq!(
        g.log(),
        [
            "CreatePen pen1 cmyka(0,0,0,1,1) 1 Flat Miter 5",
            "DrawPolyline pen1 (0,0) (4.25,0)",
            "DrawPolyline pen1 (5.25,0) (9.5,0)",
            "DrawPolyline pen1 (10.5,0) (14.75,0)",
            "DrawPolyline pen1 (15.75,0) (20,0)",
        ]
    );

    // Gaps smaller than the resolution: drawn solid with the same pen.
    let mut g = LoggingGraphicsTarget::new();
    let coarse = RenderOptions { min_resolution: 2.0, ..RenderOptions::default() };
    def.draw(&mut g, &path, &black, &coarse).unwrap();
    assert_eq!(g.log(), ["CreatePen pen1 cmyka(0,0,0,1,1) 1 Flat Miter 5", "DrawPolyline pen1 (0,0) (20,0)"]);
}

/// A double line with a fill: all three pens are created on the first draw; the fill is drawn on the path and
/// the left and right lines are offset by (2 + 0.5) / 2 to each side.
#[test]
fn double_line_with_fill() {
    let mut map = TestMap::new();
    let yellow = map.color(0.0, 0.0, 1.0, 0.0);
    let black = map.color(0.0, 0.0, 0.0, 1.0);
    let map = map.into_ref();
    let mut def = LineSymDef::new("road", "502.0", None, 0.0, LineJoinMode::Miter, LineCapMode::Flat);
    def.set_double_lines(DoubleLineInfo {
        double_fill_color: Some(Arc::clone(&yellow)),
        double_left_color: Some(Arc::clone(&black)),
        double_right_color: Some(Arc::clone(&black)),
        double_thick: 2.0,
        double_left_width: 0.5,
        double_right_width: 0.5,
        ..DoubleLineInfo::default()
    })
    .unwrap();
    def.set_map(Some(map)).unwrap();
    // 2 * 0.5 + 2.
    assert_eq!(def.max_thickness(), 3.0);
    assert!(def.has_color(&yellow) && def.has_color(&black) && !def.has_dashes());

    let path = line(&[p(0.0, 0.0), p(10.0, 0.0)]);
    let mut g = LoggingGraphicsTarget::new();
    def.draw(&mut g, &path, &yellow, &RenderOptions::default()).unwrap();
    def.draw(&mut g, &path, &black, &RenderOptions::default()).unwrap();
    let log = g.log();
    assert_eq!(log.len(), 6, "{log:?}");
    assert_eq!(log[0], "CreatePen pen1 cmyka(0,0,1,0,1) 2 Flat Miter 5");
    assert_eq!(log[1], "CreatePen pen2 cmyka(0,0,0,1,1) 0.5 Flat Round 5");
    assert_eq!(log[2], "CreatePen pen3 cmyka(0,0,0,1,1) 0.5 Flat Round 5");
    assert_eq!(log[3], "DrawPolyline pen1 (0,0) (10,0)");
    // Left line: offset right by -1.25, that is to +y; right line to -y.
    assert!(log[4].starts_with("DrawPolyline pen2 "), "{log:?}");
    let left = points_of(&log[4]);
    assert!(
        left.len() == 2
            && near(left[0].0, 0.0)
            && near(left[0].1, 1.25)
            && near(left[1].0, 10.0)
            && near(left[1].1, 1.25)
    );
    assert!(log[5].starts_with("DrawPolyline pen3 "), "{log:?}");
    let right = points_of(&log[5]);
    assert!(right.len() == 2 && near(right[0].1, -1.25) && near(right[1].1, -1.25));
}

/// A line with a glyph at the corner and glyphs spaced along it: the corner glyph is stretched by the miter
/// factor of the right angle (1 / sin 45) in a transform; the spaced glyphs are at 2.5, 7.5, 12.5 and 17.5
/// along the path, drawn directly (simple glyphs).
#[test]
fn line_with_glyphs() {
    let mut map = TestMap::new();
    let black = map.color(0.0, 0.0, 0.0, 1.0);
    let red = map.color(0.0, 1.0, 1.0, 0.0);
    let map = map.into_ref();
    let mut def =
        LineSymDef::new("fence", "516.0", Some(Arc::clone(&black)), 0.5, LineJoinMode::Round, LineCapMode::Round);
    def.set_glyphs(Some(vec![
        GlyphInfo { glyph: dot(&red, 1.0), location: GlyphLocation::Corners, number: 1, ..GlyphInfo::default() },
        GlyphInfo {
            glyph: dot(&red, 1.0),
            location: GlyphLocation::Spaced,
            distance: 5.0,
            first_distance: 2.5,
            last_distance: 2.5,
            number: 1,
            ..GlyphInfo::default()
        },
    ]))
    .unwrap();
    def.set_map(Some(map)).unwrap();
    // The glyphs (radius 0.5) make the max thickness 1; the highlight thickness is the line.
    assert_eq!(def.max_thickness(), 1.0);
    assert_eq!(def.highlight_thickness(), 0.5);
    assert!(def.has_color(&red));

    let path = SymPath::with_kinds(
        &[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)],
        &[PointKind::Normal, PointKind::Corner, PointKind::Normal],
    )
    .unwrap();
    let mut g = LoggingGraphicsTarget::new();
    def.draw(&mut g, &path, &red, &RenderOptions::default()).unwrap();
    let log = g.log();
    assert_eq!(log.len(), 9, "{log:?}");
    // The main pen is created even when drawing another color.
    assert_eq!(log[0], "CreatePen pen1 cmyka(0,0,0,1,1) 0.5 Round Round 5");
    // Corner glyph: translate to the corner and rotate by the perpendicular angle + 90.
    assert!(log[1].starts_with("PushTransform ["), "{log:?}");
    let elements: Vec<f32> =
        log[1]["PushTransform [".len()..log[1].len() - 1].split(',').map(|s| s.parse().unwrap()).collect();
    assert_eq!((elements[4], elements[5]), (10.0, 0.0));
    assert_eq!(log[2], "CreateSolidBrush brush2 cmyka(0,1,1,0,1)");
    // The stretched diameter: the x of the transformed point (1, 0) under scale(1, 1.414...), that is 1.
    assert_eq!(log[3], "FillEllipse brush2 (0,0) 0.5 0.5");
    assert_eq!(log[4], "PopTransform");
    assert_eq!(log[5], "FillEllipse brush2 (2.5,0) 0.5 0.5");
    assert_eq!(log[6], "FillEllipse brush2 (7.5,0) 0.5 0.5");
    assert_eq!(log[7], "FillEllipse brush2 (10,2.5) 0.5 0.5");
    assert_eq!(log[8], "FillEllipse brush2 (10,7.5) 0.5 0.5");
}

/// Shortening with pointy ends: the main line is drawn on the shortened path with round caps, and each end is
/// a five point tip from the end to the base of the shortening.
#[test]
fn shortened_line_with_pointy_ends() {
    let mut map = TestMap::new();
    let black = map.color(0.0, 0.0, 0.0, 1.0);
    let map = map.into_ref();
    let mut def =
        LineSymDef::new("arrow", "799.0", Some(Arc::clone(&black)), 1.0, LineJoinMode::Miter, LineCapMode::Flat);
    def.set_shortening(ShortenInfo { shorten_beginning: 2.0, shorten_end: 2.0, pointy_ends: true }).unwrap();
    def.set_map(Some(map)).unwrap();
    assert!(def.is_shortened());

    let path = line(&[p(0.0, 0.0), p(10.0, 0.0)]);
    let mut g = LoggingGraphicsTarget::new();
    def.draw(&mut g, &path, &black, &RenderOptions::default()).unwrap();
    let log = g.log();
    assert_eq!(log.len(), 5, "{log:?}");
    assert_eq!(log[0], "CreatePen pen1 cmyka(0,0,0,1,1) 1 Round Miter 5");
    assert_eq!(log[1], "CreateSolidBrush brush2 cmyka(0,0,0,1,1)");
    assert_eq!(log[2], "DrawPolyline pen1 (2,0) (8,0)");
    // Start tip: tip (0,0), mid points at 1 with half width 0.333, base at 2 with half width 0.5.
    let start = points_of(&log[3]);
    assert!(log[3].starts_with("FillPolygon brush2 ") && log[3].ends_with("Winding"));
    let expected = [(0.0, 0.0), (1.0, -0.333), (2.0, -0.5), (2.0, 0.5), (1.0, 0.333)];
    assert!(start.iter().zip(expected).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)), "{start:?}");
    let end = points_of(&log[4]);
    let expected = [(10.0, 0.0), (9.0, -0.333), (8.0, -0.5), (8.0, 0.5), (9.0, 0.333)];
    assert!(end.iter().zip(expected).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)), "{end:?}");
}

/// A square of side 10 hatched at 45 degrees with a spacing of 2: the hatch pen is made from the color brush,
/// the area is clipped, the transform is the rotation, and the lines cover the rotated bounds (y from -8 to 8).
#[test]
fn area_with_hatching() {
    let mut map = TestMap::new();
    let green = map.color(1.0, 0.0, 1.0, 0.0);
    let map = map.into_ref();
    let mut def = AreaSymDef::new("hatched", "415.0", None, None);
    def.add_hatching(HatchInfo {
        hatch_color: Arc::clone(&green),
        hatch_width: 0.2,
        hatch_spacing: 2.0,
        hatch_offset: 0.0,
        hatch_angle: 45.0,
        hatch_rotate_mode: RotateMode::Always,
    })
    .unwrap();
    def.set_map(Some(map)).unwrap();
    assert!(def.has_color(&green) && def.has_hatching());

    let path = SymPathWithHoles::new(SymPath::create_rectangle_path(RectangleF::new(0.0, 0.0, 10.0, 10.0)), None);
    let mut g = LoggingGraphicsTarget::new();
    def.draw(&mut g, &path, &green, 0.0, p(0.0, 0.0), &RenderOptions::default()).unwrap();
    let log = g.log();
    assert_eq!(log[0], "CreateSolidBrush brush1 cmyka(1,0,1,0,1)");
    assert_eq!(log[1], "CreatePenBrush pen2 brush1 0.2 Flat Miter 5");
    assert!(log[2].starts_with("CreatePath path3 "), "{log:?}");
    assert_eq!(log[3], "PushClipPath path3");
    let elements: Vec<f32> =
        log[4]["PushTransform [".len()..log[4].len() - 1].split(',').map(|s| s.parse().unwrap()).collect();
    let (c, s) = (45f64.to_radians().cos() as f32, 45f64.to_radians().sin() as f32);
    assert!(near(elements[0], c) && near(elements[1], s) && near(elements[2], -s) && near(elements[3], c));
    let lines: Vec<&String> = log.iter().filter(|l| l.starts_with("DrawLine pen2 ")).collect();
    assert_eq!(lines.len(), 9, "{log:?}");
    let first = points_of(lines[0]);
    let last = points_of(lines[8]);
    assert!(near(first[0].0, 0.0) && near(first[0].1, -8.0) && near(first[1].0, 14.142136));
    assert!(near(last[0].1, 8.0));
    assert_eq!(log[log.len() - 2], "PopTransform");
    assert_eq!(log[log.len() - 1], "PopClip");
    assert_eq!(log.len(), 5 + 9 + 2);
}

/// A square of side 8 with a pattern of dots every 4, clipped: the rows are at 0, 4 and 8 (the last line is
/// rounded and half a pattern added) and so are the columns; each dot is drawn directly.
#[test]
fn area_with_pattern() {
    let mut map = TestMap::new();
    let red = map.color(0.0, 1.0, 1.0, 0.0);
    let map = map.into_ref();
    let mut def = AreaSymDef::new("dots", "408.0", None, None);
    def.add_pattern(PatternInfo {
        pattern_width: 4.0,
        pattern_height: 4.0,
        pattern_glyph: dot(&red, 1.0),
        ..PatternInfo::default()
    })
    .unwrap();
    def.set_map(Some(map)).unwrap();
    assert!(def.has_color(&red) && def.has_pattern());

    let path = SymPathWithHoles::new(SymPath::create_rectangle_path(RectangleF::new(0.0, 0.0, 8.0, 8.0)), None);
    let mut g = LoggingGraphicsTarget::new();
    def.draw(&mut g, &path, &red, 0.0, p(0.0, 0.0), &RenderOptions::default()).unwrap();
    let log = g.log();
    assert!(log[0].starts_with("CreatePath path1 "), "{log:?}");
    assert_eq!(log[1], "PushClipPath path1");
    assert_eq!(log[2], "PushTransform [1,0,0,1,0,0]");
    assert_eq!(log[3], "CreateSolidBrush brush2 cmyka(0,1,1,0,1)");
    let dots: Vec<&str> = log[4..13].iter().map(String::as_str).collect();
    assert_eq!(
        dots,
        [
            "FillEllipse brush2 (0,0) 0.5 0.5",
            "FillEllipse brush2 (4,0) 0.5 0.5",
            "FillEllipse brush2 (8,0) 0.5 0.5",
            "FillEllipse brush2 (0,4) 0.5 0.5",
            "FillEllipse brush2 (4,4) 0.5 0.5",
            "FillEllipse brush2 (8,4) 0.5 0.5",
            "FillEllipse brush2 (0,8) 0.5 0.5",
            "FillEllipse brush2 (4,8) 0.5 0.5",
            "FillEllipse brush2 (8,8) 0.5 0.5",
        ]
    );
    assert_eq!(log[13..], ["PopTransform", "PopClip"]);

    // With pattern bitmaps: one pattern brush of 40 by 40 pixels (pixel size 0.1) with one dot, then a fill.
    let mut g = LoggingGraphicsTarget::new();
    let opts = RenderOptions { use_pattern_bitmaps: true, min_resolution: 0.1, ..RenderOptions::default() };
    def.draw(&mut g, &path, &red, 0.0, p(0.0, 0.0), &opts).unwrap();
    // The pattern box (-2,-2,4,4) holds the whole dot, so the dot is drawn once, at the center of the brush.
    assert_eq!(
        g.log(),
        [
            "CreatePatternBrush (4,4) 0 40x40",
            "  PushTransform [1,0,0,1,0,0]",
            "  CreateSolidBrush brush1 cmyka(0,1,1,0,1)",
            "  FillEllipse brush1 (0,0) 0.5 0.5",
            "  PopTransform",
            "  FinishBrush brush2",
            "FillPolygon brush2 (0,0) (8,0) (8,8) (0,8) (0,0) Alternate",
        ]
    );
}

/// A combination of lines draws each component in order; only the component of the color draws, but every
/// component creates its pens.
#[test]
fn combo_line() {
    let mut map = TestMap::new();
    let black = map.color(0.0, 0.0, 0.0, 1.0);
    let red = map.color(0.0, 1.0, 1.0, 0.0);
    let green = map.color(1.0, 0.0, 1.0, 0.0);
    let map = map.into_ref();
    let wide =
        Arc::new(LineSymDef::new("wide", "1", Some(Arc::clone(&black)), 1.0, LineJoinMode::Miter, LineCapMode::Flat));
    let thin =
        Arc::new(LineSymDef::new("thin", "2", Some(Arc::clone(&red)), 0.3, LineJoinMode::Round, LineCapMode::Round));
    wide.set_map(Some(Arc::clone(&map))).unwrap();
    thin.set_map(Some(Arc::clone(&map))).unwrap();
    let combo = LineComboSymDef::new("combo", "3", vec![Arc::clone(&wide), Arc::clone(&thin)]);
    combo.set_map(Some(map)).unwrap();
    assert_eq!((combo.max_thickness(), combo.highlight_thickness()), (1.0, 1.0));
    assert!(combo.has_color(&red) && !combo.has_color(&green) && !combo.has_dashes());
    assert!(combo.copy_to_map(&NoMap).is_err());

    let path = line(&[p(0.0, 0.0), p(10.0, 0.0)]);
    assert_eq!(combo.calc_bounds(&path), RectangleF::new(-0.5, -0.5, 11.0, 1.0));
    let mut g = LoggingGraphicsTarget::new();
    combo.draw(&mut g, &path, &red, &RenderOptions::default()).unwrap();
    assert_eq!(
        g.log(),
        [
            "CreatePen pen1 cmyka(0,0,0,1,1) 1 Flat Miter 5",
            "CreatePen pen2 cmyka(0,1,1,0,1) 0.3 Round Round 5",
            "DrawPolyline pen2 (0,0) (10,0)",
        ]
    );
}

/// A combination of an area and a line: the area fills the shape with its hole, the line draws along the
/// outside and the hole.
#[test]
fn combo_area() {
    let mut map = TestMap::new();
    let yellow = map.color(0.0, 0.0, 1.0, 0.0);
    let black = map.color(0.0, 0.0, 0.0, 1.0);
    let map = map.into_ref();
    let fill = Arc::new(AreaSymDef::new("fill", "1", Some(Arc::clone(&yellow)), None));
    let border =
        Arc::new(LineSymDef::new("border", "2", Some(Arc::clone(&black)), 0.5, LineJoinMode::Miter, LineCapMode::Flat));
    fill.set_map(Some(Arc::clone(&map))).unwrap();
    border.set_map(Some(Arc::clone(&map))).unwrap();
    let combo = AreaComboSymDef::new(
        "combo",
        "3",
        vec![
            AreaComboComponent::Area(Arc::clone(&fill) as Arc<dyn AreaLikeSymDef>),
            AreaComboComponent::Line(Arc::clone(&border) as Arc<dyn LineLikeSymDef>),
        ],
    );
    combo.set_map(Some(map)).unwrap();
    assert_eq!(combo.border_highlight_thickness(), 0.5);
    assert!(combo.has_color(&yellow) && combo.has_color(&black));

    let outside = SymPath::create_rectangle_path(RectangleF::new(0.0, 0.0, 10.0, 10.0));
    let hole = SymPath::create_rectangle_path(RectangleF::new(4.0, 4.0, 2.0, 2.0));
    let path = SymPathWithHoles::new(outside, Some(vec![hole]));
    // The border is mitered: at the right-angle corners the thickness is 0.5 / sin 45, half of it outside.
    let bounds = combo.calc_bounds(&path);
    let half = 0.5 / (2.0f32.sqrt() / 2.0) / 2.0;
    assert!(near(bounds.x, -half) && near(bounds.y, -half) && near(bounds.width, 10.0 + 2.0 * half), "{bounds:?}");

    let mut g = LoggingGraphicsTarget::new();
    combo.draw(&mut g, &path, &yellow, 0.0, p(0.0, 0.0), &RenderOptions::default()).unwrap();
    combo.draw(&mut g, &path, &black, 0.0, p(0.0, 0.0), &RenderOptions::default()).unwrap();
    let log = g.log();
    assert_eq!(log.len(), 5, "{log:?}");
    assert_eq!(log[0], "CreateSolidBrush brush1 cmyka(0,0,1,0,1)");
    assert!(log[1].starts_with("FillPathParts brush1 ") && log[1].contains("(4,4)"), "{log:?}");
    assert_eq!(log[2], "CreatePen pen2 cmyka(0,0,0,1,1) 0.5 Flat Miter 5");
    assert_eq!(log[3], "DrawPolygon pen2 (0,0) (10,0) (10,10) (0,10) (0,0)");
    assert_eq!(log[4], "DrawPolygon pen2 (4,4) (6,4) (6,6) (4,6) (4,4)");
}

/// A rectangle with rounded corners and a numbered grid: the outside pen is round, the grid has one inner line
/// (two cells of 5) and the numbers 1 and 2 are drawn flipped at 0.28 and 0.17 of the text size from the
/// bottom left of each cell.
#[test]
fn rectangle_with_rounded_corners() {
    let mut map = TestMap::new();
    let black = map.color(0.0, 0.0, 0.0, 1.0);
    let map = map.into_ref();
    let def = RectangleSymDef::new("box", "6", Some(Arc::clone(&black)), 0.5, 1.0, 3, 5.0, 5.0, 1.0, 0, None);
    def.set_map(Some(map)).unwrap();
    let (location, size) = (p(0.0, 0.0), SizeF::new(10.0, 5.0));
    assert_eq!(def.calc_bounds(location, size, 0.0), RectangleF::new(-0.25, -0.25, 10.5, 5.5));

    let mut g = LoggingGraphicsTarget::new();
    def.draw(&mut g, location, size, 0.0, &black, &RenderOptions::default()).unwrap();
    let log = g.log();
    assert_eq!(log[0], "CreatePen pen1 cmyka(0,0,0,1,1) 0.5 Round Round 5");
    assert_eq!(log[1], "CreatePen pen2 cmyka(0,0,0,1,1) 0.15 Flat Bevel 5");
    assert_eq!(log[2], "CreateFont font3 Arial 1 1");
    assert_eq!(log[3], "CreateSolidBrush brush4 cmyka(0,0,0,1,1)");
    // The outside: a path with Bezier corners.
    assert!(log[4].starts_with("DrawPathParts pen1 ") && log[4].contains("Bezier"), "{log:?}");
    assert_eq!(log[5], "PushTransform [1,0,0,1,0,0]");
    assert_eq!(log[6], "DrawLine pen2 (5,0) (5,5)");
    assert_eq!(log[7], "PushTransform [1,0,0,-1,0.28,4.83]");
    assert_eq!(log[8], "DrawText \"1\" font3 brush4 (0,0)");
    assert_eq!(log[9], "PopTransform");
    assert_eq!(log[10], "PushTransform [1,0,0,-1,5.28,4.83]");
    assert_eq!(log[11], "DrawText \"2\" font3 brush4 (0,0)");
    assert_eq!(log[12], "PopTransform");
    assert_eq!(log[13], "PopTransform");
    assert_eq!(log.len(), 14);

    // Another color: the objects exist already and nothing is drawn.
    let other = Arc::new(SymColor::new(SymLayer::Normal));
    let mut g2 = LoggingGraphicsTarget::new();
    def.draw(&mut g2, location, size, 0.0, &other, &RenderOptions::default()).unwrap();
    assert!(g2.log().iter().all(|l| !l.starts_with("Draw")), "{:?}", g2.log());
}

/// A point definition: the bounds are the glyph bounds limited to the radius, and a small glyph gets a dim
/// bubble of 6 logical pixels when highlighted.
#[test]
fn point_definition() {
    let mut map = TestMap::new();
    let red = map.color(0.0, 1.0, 1.0, 0.0);
    let map = map.into_ref();
    let def = PointSymDef::new("dot", "1", dot(&red, 1.0), true).unwrap();
    assert!(PointSymDef::new("bad", "2", Glyph::new(), true).is_err());
    assert_eq!(def.calc_bounds(p(5.0, 5.0), 30.0).x, 4.5);
    let options = HighlightOptions {
        logical_pixel_size: 1.0,
        style: HighlightStyle::HighFidelity,
        ..HighlightOptions::default()
    };
    assert_eq!(def.highlight_bounds(p(0.0, 0.0), &options), RectangleF::new(-6.0, -6.0, 12.0, 12.0));

    let mut g = LoggingGraphicsTarget::new();
    assert!(def.draw_highlight(&mut g, p(0.0, 0.0), 0.0, None, &options).is_err());
    def.set_map(Some(map)).unwrap();
    def.draw_highlight(&mut g, p(0.0, 0.0), 0.0, None, &options).unwrap();
    let dim = cmyk_text(CmykColor::from_rgba(1.0, 0.0, 0.0, 0.25));
    let full = cmyk_text(CmykColor::from_rgba(1.0, 0.0, 0.0, 1.0));
    assert_eq!(
        g.log(),
        [
            format!("CreateSolidBrush brush1 {dim}"),
            "FillEllipse brush1 (0,0) 6 6".to_string(),
            format!("CreateSolidBrush brush2 {full}"),
            "FillEllipse brush2 (0,0) 0.5 0.5".to_string(),
        ]
    );
}

/// The text of a color in the log.
fn cmyk_text(c: CmykColor) -> String {
    format!("cmyka({},{},{},{},{})", c.cyan, c.magenta, c.yellow, c.black, c.alpha)
}

/// A destination map that knows nothing.
struct NoMap;

impl CopyToMapContext for NoMap {
    /// No color matches.
    fn sym_color_from_sym_color(&self, _other: &Arc<SymColor>) -> Option<Arc<SymColor>> {
        None
    }

    /// No definition matches.
    fn symdef_from_symbol_id(&self, _symbol_id: &str) -> Option<SymDefHandle> {
        None
    }
}

/// The map rules: a color of another map is refused, and a definition stays in its map; the special
/// definitions draw in their layers; copies keep the parameters.
#[test]
fn map_rules_and_special_definitions() {
    let mut map1 = TestMap::new();
    let red = map1.color(0.0, 1.0, 1.0, 0.0);
    let map1 = map1.into_ref();
    let map2 = TestMap::new().into_ref();
    let def = LineSymDef::new("l", "1", Some(Arc::clone(&red)), 1.0, LineJoinMode::Miter, LineCapMode::Flat);
    assert!(def.set_map(Some(Arc::clone(&map2))).is_err());
    def.set_map(None).unwrap();
    def.set_map(Some(Arc::clone(&map1))).unwrap();
    assert!(def.set_map(Some(map2)).is_err());
    assert!(def.containing_map().is_some());
    def.base().add_symbol(crate::symbol::SymbolId::new());
    assert_eq!(def.base().symbols().len(), 1);
    assert!(def.base().set_toolbox_image(crate::toolbox_icon::ToolboxIcon::new()).is_err());

    let copy = def.copy_to_map(&NoMap).unwrap();
    let SymDefHandle::Line(copy) = copy else { panic!("not a line") };
    assert_eq!((copy.name(), copy.symbol_id()), ("l", "1"));
    assert!(copy.containing_map().is_none() && copy.id() != def.id());

    let image = Arc::new(SymColor::new(SymLayer::Image));
    let layout = Arc::new(SymColor::new(SymLayer::Layout));
    let image_def = ImageSymDef::new(SymLayer::Image);
    assert!(image_def.has_color(&image) && !image_def.has_color(&layout) && !image_def.has_color(&red));
    assert_eq!((image_def.name(), image_def.symbol_id()), ("Image object", "-3"));
    assert!(image_def.sort_symbols_for_drawing());
    let graphics = GraphicsSymDef::new();
    assert!(graphics.has_color(&red) && !graphics.has_color(&image));
    let hole = SymDefHandle::Hole;
    assert_eq!(hole.sym_def().name(), "Hole");
    assert!(!hole.sym_def().has_color(&red) && hole.same_as(&SymDefHandle::Hole));

    let area = AreaSymDef::new(
        "a",
        "2",
        None,
        Some(Arc::new(LineSymDef::new("b", "3", None, 0.0, LineJoinMode::Miter, LineCapMode::Flat))),
    );
    assert!(matches!(area.depends_on_symdef(), Some(SymDefHandle::Line(_))));
}
