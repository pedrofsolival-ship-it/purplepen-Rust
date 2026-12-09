//! The glyph of the map model (`MapModel/Glyph.cs`): the drawing of a point symbol, or of a part of a line or
//! area symbol, as a list of lines, areas, circles and filled circles around (0, 0).
//!
//! Ported here: building the glyph, its radius and bounding box, hit testing, the colors (`HasColor`,
//! `CopyToMap`, `CheckColors`) and the geometric helpers of the parts (`CircleBorderPoints`, `TransformPoint`,
//! `TransformDiameter`). Hit testing uses `SymbolHelpers.HitTestLine` and `SymbolHelpers.HitTestArea` of
//! `MapModel/Symbol.cs`, ported here as private functions (with the default `MapHitTestOptions`, which is what
//! the glyph uses).
//!
//! The drawing (batch 3): `Glyph.Draw`, `Glyph.DrawHighlight`, `Glyph.DrawCore`, `Glyph.DrawSimple`,
//! `GlyphPart.Draw` and the `GlyphPartFilter` delegate they take. A part is its own pen key (`this` in C#),
//! through a [`KeyCell`]; a color gives its brush key with `SymColor::get_brush_key`.
//!
//! Differences from the C# class:
//!
//! - a color is shared as `Arc<SymColor>` and compared by identity (`Arc::ptr_eq`), like the C# references;
//!   `CopyToMap` takes the map's `SymColorFromSymColor` as a closure and `CheckColors` the [`MapId`] of the
//!   map, because `Map` is ported in a later batch;
//! - the line path and the area path of a part are `Option`s (the C# `null` for the other kinds);
//! - `GetParts` returns a slice instead of a copy of the array (it cannot be modified either way);
//! - the `MapUsageException`s of `CheckConstructed` are error values.

use crate::render_options::RenderOptions;
use crate::sym_path::{SymPath, SymPathWithHoles, dotnet_max_f32};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{Matrix, PointF, RectangleF, distance, distance_f, transform_point, transform_points};
use pp_graphics::graphics_target::{GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget, KeyCell};
use pp_graphics::graphics_util::{LineStyle, MITER_LIMIT, create_solid_pen, create_solid_pen_brush};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::{MapId, SymColor};
use std::sync::Arc;

/// The kind of a part of a glyph (`GlyphPartKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlyphPartKind {
    /// A line along a path.
    Line,
    /// A filled area with possible holes.
    Area,
    /// A circle outline.
    Circle,
    /// A filled circle.
    FilledCircle,
}

/// One part of a glyph (`Glyph.GlyphPart`).
#[derive(Debug, Clone)]
pub struct GlyphPart {
    /// The kind of the part.
    pub kind: GlyphPartKind,
    /// The color of the part (compared by identity).
    pub color: Arc<SymColor>,
    /// The line width (lines and circles).
    pub line_width: f32,
    /// The diameter (circles and filled circles).
    pub circle_diam: f32,
    /// The line cap (lines).
    pub line_cap: LineCapMode,
    /// The line join (lines).
    pub line_join: LineJoinMode,
    /// The path (lines); `None` for the other kinds.
    pub path: Option<SymPath>,
    /// The area (areas); `None` for the other kinds.
    pub area_path: Option<SymPathWithHoles>,
    /// The center (circles and filled circles).
    pub point: PointF,
    /// The identity of the part as the key of its pen (`this` in `GlyphPart.Draw`).
    key: KeyCell,
}

impl GlyphPart {
    /// A part of a kind and color with all other values zero or empty.
    fn empty(kind: GlyphPartKind, color: Arc<SymColor>) -> GlyphPart {
        GlyphPart {
            kind,
            color,
            line_width: 0.0,
            circle_diam: 0.0,
            line_cap: LineCapMode::default(),
            line_join: LineJoinMode::default(),
            path: None,
            area_path: None,
            point: PointF::default(),
            key: KeyCell::default(),
        }
    }

    /// A copy of the part with its color replaced by the matching color of another map (`CopyToMap`);
    /// `sym_color_from_sym_color` is `Map.SymColorFromSymColor` of the new map.
    pub fn copy_to_map(&self, sym_color_from_sym_color: &dyn Fn(&Arc<SymColor>) -> Arc<SymColor>) -> GlyphPart {
        GlyphPart { color: sym_color_from_sym_color(&self.color), ..self.clone() }
    }

    /// Eight points on the border of the circle, used to filter the drawing (`CircleBorderPoints`).
    pub fn circle_border_points(&self) -> [PointF; 8] {
        debug_assert!(matches!(self.kind, GlyphPartKind::Circle | GlyphPartKind::FilledCircle));
        let halfsqrt2 = 2.0f64.sqrt() as f32 / 2.0;
        let radius = self.circle_diam / 2.0;
        let p = self.point;
        [
            PointF::new(p.x, p.y + radius),
            PointF::new(p.x, p.y - radius),
            PointF::new(p.x + radius, p.y),
            PointF::new(p.x - radius, p.y),
            PointF::new(p.x + radius * halfsqrt2, p.y + radius * halfsqrt2),
            PointF::new(p.x - radius * halfsqrt2, p.y + radius * halfsqrt2),
            PointF::new(p.x + radius * halfsqrt2, p.y - radius * halfsqrt2),
            PointF::new(p.x - radius * halfsqrt2, p.y - radius * halfsqrt2),
        ]
    }

    /// The point transformed by the extra transform of the drawing, if any (`TransformPoint`).
    pub fn transform_point(pt: PointF, extra_transform: Option<&Matrix>) -> PointF {
        match extra_transform {
            None => pt,
            Some(m) => transform_point(pt, m),
        }
    }

    /// A diameter transformed by the extra transform of the drawing, if any: the absolute x of the
    /// transformed point (diameter, 0) (`TransformDiameter`).
    pub fn transform_diameter(diameter: f32, extra_transform: Option<&Matrix>) -> f32 {
        match extra_transform {
            None => diameter,
            Some(m) => transform_point(PointF::new(diameter, 0.0), m).x.abs(),
        }
    }

    /// The largest distance of the part from (0, 0), line widths and miters included (`Radius`). Zero for a
    /// line or area part without its path (a `NullReferenceException` in C#).
    pub fn radius(&self) -> f32 {
        let origin = PointF::new(0.0, 0.0);
        match self.kind {
            GlyphPartKind::Line => {
                let Some(path) = &self.path else {
                    return 0.0;
                };
                let mut width = self.line_width;
                if self.line_join == LineJoinMode::Miter {
                    width *= path.max_miter();
                }
                path.find_max_distance(origin) + width / 2.0
            }
            GlyphPartKind::Area => self.area_path.as_ref().map_or(0.0, |area| area.find_max_distance(origin)),
            GlyphPartKind::Circle | GlyphPartKind::FilledCircle => {
                (f64::from(self.circle_diam / 2.0) + distance(self.point, origin)) as f32
            }
        }
    }

    /// The bounding box of the part, `None` when nothing is drawn (`BoundingBox`).
    pub fn bounding_box(&self) -> Option<RectangleF> {
        match self.kind {
            GlyphPartKind::Line => {
                let path = self.path.as_ref()?;
                if self.line_width > 0.0 && !path.is_zero_length() {
                    let mut width = self.line_width;
                    if self.line_join == LineJoinMode::Miter {
                        width *= path.max_miter();
                    }
                    let mut bounding = path.bounding_box();
                    bounding.inflate(width / 2.0, width / 2.0);
                    Some(bounding)
                } else {
                    None
                }
            }
            GlyphPartKind::Area => self.area_path.as_ref().map(SymPathWithHoles::bounding_box),
            GlyphPartKind::Circle => {
                if self.line_width > 0.0 && self.circle_diam > self.line_width {
                    Some(self.circle_bounds())
                } else {
                    None
                }
            }
            GlyphPartKind::FilledCircle => {
                if self.circle_diam > 0.0 {
                    Some(self.circle_bounds())
                } else {
                    None
                }
            }
        }
    }

    /// The square around the circle of the part.
    fn circle_bounds(&self) -> RectangleF {
        let circle_radius = self.circle_diam / 2.0;
        RectangleF::new(self.point.x - circle_radius, self.point.y - circle_radius, self.circle_diam, self.circle_diam)
    }

    /// Whether the point is within `distance` of the drawn part, and the actual distance (`HitTest`). A line or
    /// area part without its path gives (false, `f32::MAX`).
    pub fn hit_test(&self, point_test: PointF, distance: f32) -> (bool, f32) {
        match self.kind {
            GlyphPartKind::Line => match &self.path {
                Some(path) => hit_test_line(path, self.line_width, point_test, distance),
                None => (false, f32::MAX),
            },
            GlyphPartKind::Area => match &self.area_path {
                Some(area) => hit_test_area(area, point_test, distance),
                None => (false, f32::MAX),
            },
            GlyphPartKind::FilledCircle => {
                let circle_radius = self.circle_diam / 2.0;
                let d = distance_f(self.point, point_test);
                let actual_distance = dotnet_max_f32(0.0, d - circle_radius);
                (actual_distance <= distance, actual_distance)
            }
            GlyphPartKind::Circle => {
                let circle_radius = self.circle_diam / 2.0;
                let d = distance_f(self.point, point_test);
                let actual_distance =
                    if d >= circle_radius { d - circle_radius } else { (circle_radius - self.line_width) - d };
                let actual_distance = dotnet_max_f32(0.0, actual_distance);
                (actual_distance <= distance, actual_distance)
            }
        }
    }

    /// Does nothing (`FreeGDIObjects`).
    pub fn free_gdi_objects(&self) {}
}

/// `SymbolHelpers.HitTestLine`: whether the point is within `distance` of a line of the given width, and the
/// distance from the edge of the line (zero inside it).
fn hit_test_line(path: &SymPath, width: f32, point: PointF, distance: f32) -> (bool, f32) {
    let actual_distance = dotnet_max_f32(0.0, path.distance_from_point_only(point) - (width / 2.0));
    (actual_distance <= distance, actual_distance)
}

/// `SymbolHelpers.HitTestArea` with the default `MapHitTestOptions` (no option set): zero inside the area,
/// otherwise the distance from the boundary of the main path or of a hole when within `distance`.
fn hit_test_area(path: &SymPathWithHoles, point: PointF, distance: f32) -> (bool, f32) {
    if path.is_inside(point) {
        return (true, 0.0);
    }
    let mut min_distance = path.main_path().distance_from_point_only(point);
    for hole in path.holes().unwrap_or_default() {
        let d = hole.distance_from_point_only(point);
        if d < min_distance {
            min_distance = d;
        }
    }
    if min_distance <= distance { (true, min_distance) } else { (false, f32::MAX) }
}

/// A glyph: the parts of a point symbol or of a part of a line or area symbol (`Glyph`). Parts are added,
/// then [`Glyph::construction_complete`] computes the radius and bounding box.
#[derive(Debug, Clone, Default)]
pub struct Glyph {
    /// The largest distance of the glyph from (0, 0).
    radius: f32,
    /// The bounding box of the drawn parts.
    bounding_box: RectangleF,
    /// The parts, in drawing order.
    parts: Vec<GlyphPart>,
    /// True if the glyph is a single, possibly filled, circle at (0, 0).
    simple: bool,
    /// True once `construction_complete` has been called.
    constructed: bool,
}

impl Glyph {
    /// An empty glyph under construction (`new Glyph()`).
    pub fn new() -> Glyph {
        Glyph::default()
    }

    /// The parts of the glyph (`GetParts`, `internal` in C#).
    pub fn get_parts(&self) -> &[GlyphPart] {
        &self.parts
    }

    /// The largest distance of the glyph from (0, 0) (`Radius`); an error before `construction_complete`.
    pub fn radius(&self) -> Result<f32, MapUsageException> {
        self.check_constructed()?;
        Ok(self.radius)
    }

    /// The bounding box of the drawn parts (`BoundingBox`); an error before `construction_complete`.
    pub fn bounding_box(&self) -> Result<RectangleF, MapUsageException> {
        self.check_constructed()?;
        Ok(self.bounding_box)
    }

    /// True when the glyph has no part (`IsEmpty`); an error before `construction_complete`.
    pub fn is_empty(&self) -> Result<bool, MapUsageException> {
        self.check_constructed()?;
        Ok(self.parts.is_empty())
    }

    /// True if the glyph is a single, possibly filled, circle at (0, 0) (the private `simple` field, which
    /// selects the fast drawing of `DrawSimple` in batch 3).
    pub fn is_simple(&self) -> bool {
        self.simple
    }

    /// True when a part uses this very color (identity, not value); always false for a special layer color
    /// (`HasColor`, `internal` in C#).
    pub fn has_color(&self, color: &Arc<SymColor>) -> bool {
        debug_assert!(self.constructed);
        if color.is_special_layer() {
            return false;
        }
        self.parts.iter().any(|part| Arc::ptr_eq(&part.color, color))
    }

    /// Whether the point is within `distance` of a drawn part, and the smallest actual distance (`f32::MAX`
    /// when there is no hit) (`HitTest`); an error before `construction_complete`.
    pub fn hit_test(&self, point: PointF, distance: f32) -> Result<(bool, f32), MapUsageException> {
        let mut actual_distance = f32::MAX;
        self.check_constructed()?;

        // Check the bounding box first.
        let mut bounds = self.bounding_box;
        bounds.inflate(distance, distance);
        if !bounds.contains_point(point) {
            return Ok((false, actual_distance));
        }

        let mut hit = false;
        for part in &self.parts {
            let (part_hit, d) = part.hit_test(point, distance);
            if part_hit {
                hit = true;
                if d < actual_distance {
                    actual_distance = d;
                }
            }
        }
        Ok((hit, actual_distance))
    }

    /// Adds a line along a path (`AddLine`).
    pub fn add_line(
        &mut self,
        color: Arc<SymColor>,
        path: SymPath,
        width: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) {
        path.check_constructed();
        let mut part = GlyphPart::empty(GlyphPartKind::Line, color);
        part.line_width = width;
        part.path = Some(path);
        part.line_join = line_join;
        part.line_cap = line_cap;
        self.add_glyph_part(part);
    }

    /// Adds a filled area (`AddArea`).
    pub fn add_area(&mut self, color: Arc<SymColor>, path: SymPathWithHoles) {
        let mut part = GlyphPart::empty(GlyphPartKind::Area, color);
        part.area_path = Some(path);
        self.add_glyph_part(part);
    }

    /// Adds a circle outline (`AddCircle`).
    pub fn add_circle(&mut self, color: Arc<SymColor>, center: PointF, width: f32, diameter: f32) {
        let mut part = GlyphPart::empty(GlyphPartKind::Circle, color);
        part.line_width = width;
        part.circle_diam = diameter;
        part.point = center;
        self.add_glyph_part(part);
    }

    /// Adds a filled circle (`AddFilledCircle`).
    pub fn add_filled_circle(&mut self, color: Arc<SymColor>, center: PointF, diameter: f32) {
        let mut part = GlyphPart::empty(GlyphPartKind::FilledCircle, color);
        part.circle_diam = diameter;
        part.point = center;
        self.add_glyph_part(part);
    }

    /// Appends a part and updates the `simple` flag (`AddGlyphPart`).
    fn add_glyph_part(&mut self, part: GlyphPart) {
        let cur_len = self.parts.len();
        self.simple = cur_len == 0
            && matches!(part.kind, GlyphPartKind::Circle | GlyphPartKind::FilledCircle)
            && part.point.x == 0.0
            && part.point.y == 0.0;
        self.parts.push(part);
    }

    /// Ends the construction: computes the radius and the bounding box (`ConstructionComplete`). An error if
    /// already called.
    pub fn construction_complete(&mut self) -> Result<(), MapUsageException> {
        if self.constructed {
            return Err(MapUsageException::new("Cannot modify a Glyph after ConstructionComplete() has been called"));
        }
        self.constructed = true;

        // The radius (the largest distance of this glyph from (0, 0)) and the bounding box.
        self.radius = 0.0;
        self.bounding_box = RectangleF::default();
        let mut first = true;
        for part in &self.parts {
            let part_radius = part.radius();
            if part_radius > self.radius {
                self.radius = part_radius;
            }
            if let Some(part_bounding_box) = part.bounding_box() {
                self.bounding_box =
                    if first { part_bounding_box } else { RectangleF::union(self.bounding_box, part_bounding_box) };
                first = false;
            }
        }
        Ok(())
    }

    /// An error when `construction_complete` has not been called (`CheckConstructed`, `internal` in C#).
    pub fn check_constructed(&self) -> Result<(), MapUsageException> {
        if self.constructed {
            Ok(())
        } else {
            Err(MapUsageException::new("ConstructionComplete not called on a Glyph before is it used"))
        }
    }

    /// A completed copy of the glyph with its colors replaced by those of another map (`CopyToMap`);
    /// `sym_color_from_sym_color` is `Map.SymColorFromSymColor` of the new map.
    pub fn copy_to_map(&self, sym_color_from_sym_color: &dyn Fn(&Arc<SymColor>) -> Arc<SymColor>) -> Glyph {
        let mut new_glyph = Glyph::new();
        for part in &self.parts {
            new_glyph.add_glyph_part(part.copy_to_map(sym_color_from_sym_color));
        }
        // A new glyph is not constructed yet, so this cannot fail.
        let _ = new_glyph.construction_complete();
        new_glyph
    }

    /// An error when a part has a color that is not in the map (`CheckColors`, `internal` in C#).
    pub fn check_colors(&self, map: MapId) -> Result<(), MapUsageException> {
        if self.parts.iter().any(|part| part.color.containing_map() != Some(map)) {
            return Err(MapUsageException::new("Glyph contains colors that are not in the containing map"));
        }
        Ok(())
    }

    /// Does nothing (`FreeGdiObjects`).
    pub fn free_gdi_objects(&self) {
        for part in &self.parts {
            part.free_gdi_objects();
        }
    }
}

/// A filter that decides whether a part of a glyph is drawn (`GlyphPartFilter`): it gets the points of the part
/// (the border points for a circle) and its center, and returns false to skip the part.
pub type GlyphPartFilter<'a> = &'a dyn Fn(&[PointF], PointF) -> bool;

/// The drawing of a glyph part (batch 3).
impl GlyphPart {
    /// The color of the part with the transformation of its map, or an error for a color without a value.
    fn color_value(&self) -> GraphicsResult<CmykColor> {
        self.color.transformed_color_value().ok_or_else(|| {
            GraphicsError::InvalidOperation("A glyph part of a special layer color cannot be drawn".to_string())
        })
    }

    /// Draws the part (`GlyphPart.Draw`), for normal and highlight drawing. When `highlight_brush` is given the
    /// part is drawn with it, otherwise with its own color. `gaps` is only used for circles, and is a set of gaps
    /// in the circle in degrees. `extra_transform` is applied to the paths and circle diameters but not to pen
    /// widths. `filter` can skip the part.
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        gaps: Option<&[f32]>,
        extra_transform: Option<&Matrix>,
        highlight_brush: Option<GraphicsKey>,
        filter: Option<GlyphPartFilter<'_>>,
    ) -> GraphicsResult<()> {
        match self.kind {
            GlyphPartKind::Line => {
                let Some(path) = &self.path else {
                    return Ok(());
                };
                if self.line_width > 0.0 && !path.is_zero_length() {
                    if let Some(f) = filter
                        && !f(path.points(), path.area_centroid())
                    {
                        // Filter has decided not to draw this.
                        return Ok(());
                    }

                    let pen = if let Some(brush) = highlight_brush {
                        let pen = GraphicsKey::new();
                        g.create_pen_brush(pen, brush, self.line_width, self.line_cap, self.line_join, MITER_LIMIT)?;
                        pen
                    } else {
                        let pen = self.key.key();
                        if !g.has_pen(pen)? {
                            g.create_pen(
                                pen,
                                self.color_value()?,
                                self.line_width,
                                self.line_cap,
                                self.line_join,
                                MITER_LIMIT,
                            )?;
                        }
                        pen
                    };

                    match extra_transform {
                        Some(m) => path.draw_transformed(g, pen, m)?,
                        None => path.draw(g, pen)?,
                    }
                }
            }
            GlyphPartKind::Area => {
                let Some(area_path) = &self.area_path else {
                    return Ok(());
                };
                if let Some(f) = filter
                    && !f(area_path.main_path().points(), area_path.main_path().area_centroid())
                {
                    // Filter has decided not to draw this.
                    return Ok(());
                }

                let area_brush = match highlight_brush {
                    Some(brush) => brush,
                    None => self.color.get_brush_key(g)?,
                };

                match extra_transform {
                    Some(m) => area_path.fill_transformed(g, area_brush, m)?,
                    None => area_path.fill(g, area_brush)?,
                }
            }
            GlyphPartKind::Circle => {
                if self.line_width > 0.0 && self.circle_diam > self.line_width {
                    if let Some(f) = filter
                        && !f(&self.circle_border_points(), self.point)
                    {
                        // Filter has decided not to draw this.
                        return Ok(());
                    }

                    let center_point = GlyphPart::transform_point(self.point, extra_transform);

                    let pen = if let Some(brush) = highlight_brush {
                        let pen = GraphicsKey::new();
                        create_solid_pen_brush(g, pen, brush, self.line_width, LineStyle::Mitered)?;
                        pen
                    } else {
                        let pen = self.key.key();
                        if !g.has_pen(pen)? {
                            create_solid_pen(g, pen, self.color_value()?, self.line_width, LineStyle::Mitered)?;
                        }
                        pen
                    };

                    let mut circle_radius =
                        (GlyphPart::transform_diameter(self.circle_diam, extra_transform) - self.line_width) / 2.0;

                    if circle_radius < 0.0 {
                        // only happens with transform -- go to filled circle.
                        circle_radius = GlyphPart::transform_diameter(self.circle_diam, extra_transform) / 2.0;
                        let brush = match highlight_brush {
                            Some(brush) => brush,
                            None => self.color.get_brush_key(g)?,
                        };
                        g.fill_ellipse(brush, center_point, circle_radius, circle_radius)?;
                    } else {
                        match gaps.filter(|gaps| !gaps.is_empty()) {
                            None => g.draw_ellipse(pen, center_point, circle_radius, circle_radius)?,
                            Some(gaps) => {
                                // There are gaps in the circle. The arcs to draw are from end of one gap to
                                // start of the next.
                                for i in (1..gaps.len()).step_by(2) {
                                    let start_arc = gaps[i];
                                    let end_arc = if i == gaps.len() - 1 { gaps[0] } else { gaps[i + 1] };
                                    let sweep = ((f64::from(end_arc - start_arc) + 360.0) % 360.0) as f32;
                                    g.draw_arc(pen, center_point, circle_radius, start_arc, sweep)?;
                                }
                            }
                        }
                    }
                }
            }
            GlyphPartKind::FilledCircle => {
                if self.circle_diam > 0.0 {
                    if let Some(f) = filter
                        && !f(&self.circle_border_points(), self.point)
                    {
                        // Filter has decided not to draw this.
                        return Ok(());
                    }

                    let center_point = GlyphPart::transform_point(self.point, extra_transform);
                    let circle_radius = GlyphPart::transform_diameter(self.circle_diam, extra_transform) / 2.0;
                    let brush = match highlight_brush {
                        Some(brush) => brush,
                        None => self.color.get_brush_key(g)?,
                    };
                    g.fill_ellipse(brush, center_point, circle_radius, circle_radius)?;
                }
            }
        }
        Ok(())
    }
}

/// The drawing of a glyph (batch 3).
impl Glyph {
    /// Draws the glyph at a point with a rotation, for one color (`Draw`, `internal` in C#). `extra_transform`
    /// is applied only to certain parts (paths and locations, not line widths). A glyph filter and an extra
    /// transform cannot both be given.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        pt: PointF,
        angle: f32,
        extra_transform: Option<&Matrix>,
        gaps: Option<&[f32]>,
        color: &Arc<SymColor>,
        filter: Option<GlyphPartFilter<'_>>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        debug_assert!(
            filter.is_none() || extra_transform.is_none(),
            "Code doesn't handle extraTransform and filter both non-null"
        );
        self.draw_core(g, pt, angle, extra_transform, gaps, Some(color), None, filter)
    }

    /// Draws the whole glyph with a highlight brush (`DrawHighlight`, `internal` in C#).
    pub fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        pt: PointF,
        angle: f32,
        extra_transform: Option<&Matrix>,
        gaps: Option<&[f32]>,
        highlight_brush: GraphicsKey,
    ) -> GraphicsResult<()> {
        self.draw_core(g, pt, angle, extra_transform, gaps, None, Some(highlight_brush), None)
    }

    /// Draws the parts of a color, or all parts with the highlight brush (`DrawCore`). `extra_transform` is
    /// applied only to certain parts (paths and locations, not line widths).
    #[allow(clippy::too_many_arguments)]
    fn draw_core(
        &self,
        g: &mut dyn GraphicsTarget,
        pt: PointF,
        angle: f32,
        extra_transform: Option<&Matrix>,
        gaps: Option<&[f32]>,
        color: Option<&Arc<SymColor>>,
        highlight_brush: Option<GraphicsKey>,
        filter: Option<GlyphPartFilter<'_>>,
    ) -> GraphicsResult<()> {
        debug_assert!(self.constructed);

        if self.simple && gaps.is_none() && extra_transform.is_none() && filter.is_none() {
            if highlight_brush.is_some() || color.is_some_and(|c| Arc::ptr_eq(c, &self.parts[0].color)) {
                self.draw_simple(g, pt, highlight_brush)?;
            }
            return Ok(());
        }

        let mut matrix = Matrix::new();
        matrix.translate(pt.x, pt.y);
        matrix.rotate_at(angle, PointF::new(0.0, 0.0));
        let filter_with_transform = |points: &[PointF], center: PointF| -> bool {
            match filter {
                Some(f) => f(&transform_points(points, &matrix), transform_point(center, &matrix)),
                None => true,
            }
        };
        let filter_ref: Option<GlyphPartFilter<'_>> = filter.map(|_| &filter_with_transform as GlyphPartFilter<'_>);

        let mut transform_applied = false;
        for part in &self.parts {
            if highlight_brush.is_some() || color.is_some_and(|c| Arc::ptr_eq(&part.color, c)) {
                // Establish transformation matrix.
                if !transform_applied {
                    transform_applied = true;
                    g.push_transform(&matrix)?;
                }
                part.draw(g, gaps, extra_transform, highlight_brush, filter_ref)?;
            }
        }

        if transform_applied {
            g.pop_transform()?;
        }
        Ok(())
    }

    /// Draws a simple glyph (one circle or filled circle at the origin) directly at a point (`DrawSimple`).
    fn draw_simple(
        &self,
        g: &mut dyn GraphicsTarget,
        pt: PointF,
        highlight_brush: Option<GraphicsKey>,
    ) -> GraphicsResult<()> {
        let part = &self.parts[0];
        debug_assert!(matches!(part.kind, GlyphPartKind::Circle | GlyphPartKind::FilledCircle));
        debug_assert!(part.point.x == 0.0 && part.point.y == 0.0);

        if part.kind == GlyphPartKind::Circle {
            if part.line_width > 0.0 && part.circle_diam > 0.0 {
                let pen = if highlight_brush.is_some() { GraphicsKey::new() } else { part.key.key() };

                let brush = match highlight_brush {
                    Some(brush) => brush,
                    None => part.color.get_brush_key(g)?,
                };
                if !g.has_pen(pen)? {
                    create_solid_pen_brush(g, pen, brush, part.line_width, LineStyle::Mitered)?;
                }

                let mut circle_radius = (part.circle_diam - part.line_width) / 2.0;
                if circle_radius < 0.0 {
                    circle_radius = part.circle_diam / 2.0;
                    g.fill_ellipse(brush, pt, circle_radius, circle_radius)?;
                } else {
                    g.draw_ellipse(pen, pt, circle_radius, circle_radius)?;
                }
            }
        } else if part.circle_diam > 0.0 {
            // filled circle
            let circle_radius = part.circle_diam / 2.0;
            let brush = match highlight_brush {
                Some(brush) => brush,
                None => part.color.get_brush_key(g)?,
            };
            g.fill_ellipse(brush, pt, circle_radius, circle_radius)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sym_path::PointKind;
    use pp_graphics::sym_color::SymLayer;

    /// A new normal color.
    fn color() -> Arc<SymColor> {
        Arc::new(SymColor::new(SymLayer::Normal))
    }

    /// Shorthand for a point.
    fn p(x: f32, y: f32) -> PointF {
        PointF::new(x, y)
    }

    /// A single circle at (0, 0) is simple; radius, bounding box and hit tests of a circle.
    #[test]
    fn circle_glyph() {
        let c = color();
        let mut glyph = Glyph::new();
        assert!(glyph.radius().is_err());
        assert!(glyph.hit_test(p(0.0, 0.0), 1.0).is_err());
        glyph.add_circle(c.clone(), p(0.0, 0.0), 0.5, 4.0);
        assert!(glyph.is_simple());
        glyph.construction_complete().unwrap();
        assert!(glyph.construction_complete().is_err());
        assert_eq!(glyph.radius().unwrap(), 2.0);
        assert_eq!(glyph.bounding_box().unwrap(), RectangleF::new(-2.0, -2.0, 4.0, 4.0));
        assert!(!glyph.is_empty().unwrap());
        // Outside the circle, inside the ring, and too far inside.
        assert_eq!(glyph.hit_test(p(2.5, 0.0), 1.0).unwrap(), (true, 0.5));
        assert_eq!(glyph.hit_test(p(1.0, 0.0), 1.0).unwrap(), (true, 0.5));
        assert_eq!(glyph.hit_test(p(0.0, 0.0), 1.0).unwrap(), (false, f32::MAX));
        // Outside the inflated bounding box (right edge excluded).
        assert_eq!(glyph.hit_test(p(3.0, 0.0), 1.0).unwrap(), (false, f32::MAX));
        assert!(glyph.has_color(&c));
        assert!(!glyph.has_color(&color()));
        assert!(!glyph.has_color(&Arc::new(SymColor::new(SymLayer::Layout))));
    }

    /// A line with a mitered corner, an area and a filled circle: radius, bounding box, hit tests.
    #[test]
    fn mixed_glyph() {
        let (c1, c2) = (color(), color());
        let mut glyph = Glyph::new();
        let line = SymPath::with_kinds(
            &[p(0.0, 0.0), p(3.0, 4.0), p(6.0, 0.0)],
            &[PointKind::Normal, PointKind::Corner, PointKind::Normal],
        )
        .unwrap();
        glyph.add_line(c1.clone(), line, 1.0, LineJoinMode::Miter, LineCapMode::Flat);
        assert!(!glyph.is_simple());
        let square = SymPath::create_rectangle_path(RectangleF::new(10.0, 10.0, 2.0, 2.0));
        glyph.add_area(c2.clone(), SymPathWithHoles::new(square, None));
        glyph.add_filled_circle(c1.clone(), p(-5.0, 0.0), 2.0);
        glyph.construction_complete().unwrap();

        // The miter at the corner is 1 / sin(subtended / 2) = 1 / 0.6.
        let miter = glyph.get_parts()[0].path.as_ref().unwrap().max_miter();
        assert!((miter - 1.0 / 0.6).abs() < 1e-4);
        assert!((glyph.get_parts()[0].radius() - (6.0 + miter / 2.0)).abs() < 1e-5);
        assert_eq!(glyph.get_parts()[2].radius(), 6.0);
        // The area reaches (12, 12).
        assert_eq!(glyph.radius().unwrap(), (12.0f64 * 12.0 * 2.0).sqrt() as f32);
        let bounds = glyph.bounding_box().unwrap();
        assert_eq!(bounds.x, -6.0);
        assert_eq!((bounds.right(), bounds.bottom()), (12.0, 12.0));
        let line_bounds = glyph.get_parts()[0].bounding_box().unwrap();
        assert!((line_bounds.x + miter / 2.0).abs() < 1e-6);

        // Inside the area, near the line, on the filled circle, nowhere.
        assert_eq!(glyph.hit_test(p(11.0, 11.0), 0.1).unwrap(), (true, 0.0));
        let (hit, d) = glyph.hit_test(p(3.0, 5.0), 1.0).unwrap();
        assert!(hit && (d - 0.5).abs() < 1e-6);
        assert_eq!(glyph.hit_test(p(-5.5, 0.0), 0.0).unwrap(), (true, 0.0));
        assert_eq!(glyph.hit_test(p(8.0, 8.0), 0.1).unwrap(), (false, f32::MAX));
        assert!(glyph.has_color(&c2));
    }

    /// Copy to another map, color checks, and the part helpers.
    #[test]
    fn colors_and_helpers() {
        let c = color();
        let mut glyph = Glyph::new();
        glyph.add_filled_circle(c.clone(), p(1.0, 0.0), 2.0);
        glyph.add_circle(c.clone(), p(0.0, 0.0), 1.0, 1.0);
        glyph.construction_complete().unwrap();
        // A circle no wider than its line is not drawn.
        assert_eq!(glyph.get_parts()[1].bounding_box(), None);
        assert_eq!(glyph.bounding_box().unwrap(), RectangleF::new(0.0, -1.0, 2.0, 2.0));
        assert!(glyph.check_colors(MapId(1)).is_err());

        let mut mapped = SymColor::new(SymLayer::Normal);
        mapped.set_map(Some(MapId(1))).unwrap();
        let mapped = Arc::new(mapped);
        let copy = glyph.copy_to_map(&|_| mapped.clone());
        assert!(copy.check_colors(MapId(1)).is_ok());
        assert!(copy.has_color(&mapped));
        assert!(!copy.has_color(&c));
        assert_eq!(copy.radius().unwrap(), glyph.radius().unwrap());

        let part = &glyph.get_parts()[0];
        let border = part.circle_border_points();
        assert_eq!(border[0], p(1.0, 1.0));
        assert_eq!(border[3], p(0.0, 0.0));
        let mut scale = Matrix::new();
        scale.scale(-2.0, 2.0);
        assert_eq!(GlyphPart::transform_diameter(3.0, Some(&scale)), 6.0);
        assert_eq!(GlyphPart::transform_diameter(3.0, None), 3.0);
        assert_eq!(GlyphPart::transform_point(p(1.0, 1.0), Some(&scale)), p(-2.0, 2.0));
        let empty = {
            let mut g = Glyph::new();
            g.construction_complete().unwrap();
            g
        };
        assert!(empty.is_empty().unwrap());
        assert_eq!(empty.bounding_box().unwrap(), RectangleF::default());
    }

    use pp_graphics::logging_graphics_target::LoggingGraphicsTarget;
    use pp_graphics::recording_graphics_target::RecordingGraphicsTarget;

    /// A normal color with a CMYK value.
    fn valued_color(c: f32, m: f32, y: f32, k: f32) -> Arc<SymColor> {
        let mut color = SymColor::new(SymLayer::Normal);
        color.set_cmyk(c, m, y, k);
        Arc::new(color)
    }

    /// Drawing a simple circle glyph: a brush for the color, a pen from that brush, one ellipse; another color
    /// draws nothing.
    #[test]
    fn draw_simple_circle_glyph() {
        let red = valued_color(0.0, 1.0, 1.0, 0.0);
        let mut glyph = Glyph::new();
        glyph.add_circle(Arc::clone(&red), PointF::new(0.0, 0.0), 1.0, 10.0);
        glyph.construction_complete().unwrap();
        assert!(glyph.is_simple());

        let mut g = LoggingGraphicsTarget::new();
        let opts = RenderOptions::default();
        glyph.draw(&mut g, p(3.0, 4.0), 0.0, None, None, &red, None, &opts).unwrap();
        glyph.draw(&mut g, p(5.0, 6.0), 0.0, None, None, &red, None, &opts).unwrap();
        glyph.draw(&mut g, p(7.0, 8.0), 0.0, None, None, &valued_color(0.0, 0.0, 0.0, 1.0), None, &opts).unwrap();
        assert_eq!(
            g.log(),
            [
                "CreateSolidBrush brush1 cmyka(0,1,1,0,1)",
                "CreatePenBrush pen2 brush1 1 Flat Miter 5",
                "DrawEllipse pen2 (3,4) 4.5 4.5",
                "DrawEllipse pen2 (5,6) 4.5 4.5",
            ]
        );
    }

    /// Highlight drawing uses the given brush for every part, with a new pen each time.
    #[test]
    fn draw_highlight_uses_the_highlight_brush() {
        let red = valued_color(0.0, 1.0, 1.0, 0.0);
        let mut glyph = Glyph::new();
        glyph.add_filled_circle(Arc::clone(&red), PointF::new(0.0, 0.0), 4.0);
        glyph.construction_complete().unwrap();

        let mut g = LoggingGraphicsTarget::new();
        let brush = GraphicsKey::new();
        g.create_solid_brush(brush, CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0)).unwrap();
        glyph.draw_highlight(&mut g, p(1.0, 2.0), 0.0, None, None, brush).unwrap();
        assert_eq!(g.log(), ["CreateSolidBrush brush1 cmyka(1,0,0,0,1)", "FillEllipse brush1 (1,2) 2 2"]);
    }

    /// A glyph with several parts is drawn inside a transform, a line with its own pen, a circle with gaps as
    /// arcs; the filter can skip parts.
    #[test]
    fn draw_complex_glyph_with_transform_gaps_and_filter() {
        let red = valued_color(0.0, 1.0, 1.0, 0.0);
        let blue = valued_color(1.0, 1.0, 0.0, 0.0);
        let mut glyph = Glyph::new();
        glyph.add_line(
            Arc::clone(&red),
            SymPath::new(&[p(0.0, 0.0), p(5.0, 0.0)]).unwrap(),
            1.0,
            LineJoinMode::Miter,
            LineCapMode::Flat,
        );
        glyph.add_circle(Arc::clone(&red), p(0.0, 0.0), 2.0, 20.0);
        glyph.add_filled_circle(Arc::clone(&blue), p(1.0, 1.0), 2.0);
        glyph.construction_complete().unwrap();
        assert!(!glyph.is_simple());
        let opts = RenderOptions::default();

        let mut g = LoggingGraphicsTarget::new();
        let gaps = [10.0, 20.0, 100.0, 110.0];
        glyph.draw(&mut g, p(10.0, 20.0), 0.0, None, Some(&gaps), &red, None, &opts).unwrap();
        let log = g.log();
        assert_eq!(log[0], "PushTransform [1,0,0,1,10,20]");
        assert_eq!(log[1], "CreatePen pen1 cmyka(0,1,1,0,1) 1 Flat Miter 5");
        assert_eq!(log[2], "DrawPolyline pen1 (0,0) (5,0)");
        assert_eq!(log[3], "CreatePen pen2 cmyka(0,1,1,0,1) 2 Flat Miter 5");
        assert_eq!(log.len(), 7, "{log:?}");
        assert_eq!(log[4], "DrawArc pen2 (0,0) 9 20 80");
        assert_eq!(log[5], "DrawArc pen2 (0,0) 9 110 260");
        assert_eq!(log[6], "PopTransform");

        // The blue part only.
        let mut g = LoggingGraphicsTarget::new();
        glyph.draw(&mut g, p(0.0, 0.0), 0.0, None, None, &blue, None, &opts).unwrap();
        assert_eq!(g.log().last().map(String::as_str), Some("PopTransform"));
        assert!(g.log().iter().any(|l| l.starts_with("FillEllipse")));

        // A filter that rejects everything leaves only the transform.
        let reject = |_: &[PointF], _: PointF| false;
        let mut g = LoggingGraphicsTarget::new();
        glyph.draw(&mut g, p(0.0, 0.0), 0.0, None, None, &red, Some(&reject), &opts).unwrap();
        assert_eq!(g.log(), ["PushTransform [1,0,0,1,0,0]", "PopTransform"]);

        // The filter sees the points in the coordinates of the target (translated by the glyph location).
        let seen = std::sync::Mutex::new(Vec::new());
        let record = |points: &[PointF], center: PointF| {
            seen.lock().unwrap().push((points.len(), center));
            true
        };
        let mut g = LoggingGraphicsTarget::new();
        glyph.draw(&mut g, p(100.0, 0.0), 0.0, None, None, &blue, Some(&record), &opts).unwrap();
        assert_eq!(seen.lock().unwrap().as_slice(), [(8, p(101.0, 1.0))]);
    }

    /// An extra transform applies to the path and the diameters, not to the pen width; an area part is filled.
    #[test]
    fn draw_with_extra_transform_and_area() {
        let red = valued_color(0.0, 1.0, 1.0, 0.0);
        let mut glyph = Glyph::new();
        glyph.add_area(
            Arc::clone(&red),
            SymPathWithHoles::new(SymPath::create_rectangle_path(RectangleF::new(0.0, 0.0, 2.0, 2.0)), None),
        );
        glyph.add_circle(Arc::clone(&red), p(0.0, 0.0), 1.0, 4.0);
        glyph.construction_complete().unwrap();
        let mut scale = Matrix::new();
        scale.scale(2.0, 2.0);

        let mut g = LoggingGraphicsTarget::new();
        glyph.draw(&mut g, p(0.0, 0.0), 0.0, Some(&scale), None, &red, None, &RenderOptions::default()).unwrap();
        let log = g.log();
        assert!(log.iter().any(|l| l == "FillPolygon brush1 (0,0) (4,0) (4,4) (0,4) (0,0) Alternate"), "{log:?}");
        // The circle diameter 4 becomes 8 and the pen width 1 stays: radius (8 - 1) / 2.
        assert!(log.iter().any(|l| l == "DrawEllipse pen2 (0,0) 3.5 3.5"), "{log:?}");
    }

    /// A glyph drawn into a recorder and played back gives the same calls as drawing directly.
    #[test]
    fn recorded_glyph_drawing_matches_direct_drawing() {
        let red = valued_color(0.0, 1.0, 1.0, 0.0);
        let mut glyph = Glyph::new();
        glyph.add_circle(Arc::clone(&red), p(0.0, 0.0), 1.0, 10.0);
        glyph.add_filled_circle(Arc::clone(&red), p(3.0, 0.0), 2.0);
        glyph.construction_complete().unwrap();
        let opts = RenderOptions::default();
        let draw = |g: &mut dyn GraphicsTarget| {
            glyph.draw(g, p(3.0, 4.0), 45.0, None, None, &red, None, &opts).unwrap();
            glyph.draw(g, p(9.0, 4.0), 0.0, None, None, &red, None, &opts).unwrap();
        };
        let mut direct = LoggingGraphicsTarget::new();
        draw(&mut direct);
        let mut recorder =
            RecordingGraphicsTarget::new(Arc::new(pp_graphics::logging_graphics_target::LoggingBitmapLoader));
        draw(&mut recorder);
        recorder.end_recording().unwrap();
        let mut played = LoggingGraphicsTarget::new();
        recorder.playback(&mut played).unwrap();
        assert_eq!(direct.log(), played.log());
        assert!(direct.log().iter().filter(|l| l.starts_with("PushTransform")).count() == 2);
    }
}
