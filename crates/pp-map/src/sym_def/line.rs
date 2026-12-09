//! `LineSymDef`: the definition of a line symbol, with its main and second lines, dashes, double lines,
//! glyphs along the line, shortening of the ends and pointy ends.

use super::dashes::{DashParams, DecreaseRanges, LocationKind, compute_dash_distances, compute_decrease_factor};
use super::{
    AtomicF32, CopyToMapContext, LineLikeSymDef, SymDef, SymDefBase, SymDefHandle, check_glyph, color_value,
    copy_glyph_to_map, glyph_radius, map_color, same_color,
};
use crate::glyph::Glyph;
use crate::render_options::{HighlightOptions, HighlightStyle, RenderOptions};
use crate::sym_path::{DistanceMetric, PointKind, SymPath, dotnet_max_f32, dotnet_min_f32};
use crate::symbol::{MapContext, MapRef, symbol_helpers};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::errors::MapUsageException;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::{Matrix, PointF, RectangleF, miter_factor, move_distance};
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::graphics_util::{LineStyle, MITER_LIMIT, create_solid_pen};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use std::sync::Arc;

/// How the spacing of dashes and glyphs is computed (`LineSymDef.SpacingMethod`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SpacingMethod {
    /// As OCAD does.
    #[default]
    Ocad,
    /// As OpenMapper lays out dashes.
    OpenMapperDashes,
    /// As OpenMapper lays out mid symbols.
    OpenMapperMidSymbols,
}

/// The dashes of a line (`LineSymDef.DashInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DashInfo {
    /// The length of the dashes (solid parts) (`dashLength`).
    pub dash_length: f32,
    /// The length of the first dash (`firstDashLength`).
    pub first_dash_length: f32,
    /// The length of the last dash (`lastDashLength`).
    pub last_dash_length: f32,
    /// Halve the first and last dash on a closed curve, for OpenMapper compatibility
    /// (`halfEndDashLengthWhenClosed`).
    pub half_end_dash_length_when_closed: bool,
    /// The length of the gaps (undrawn parts) (`gapLength`).
    pub gap_length: f32,
    /// The minimum number of gaps in the line (`minGaps`).
    pub min_gaps: i32,
    /// The number of secondary gaps in the middle dashes, 0 for none (`secondaryMiddleGaps`).
    pub secondary_middle_gaps: i32,
    /// The length of the secondary gaps of the middle dashes (`secondaryMiddleLength`).
    pub secondary_middle_length: f32,
    /// The number of secondary gaps in the first and last dashes, 0 for none (`secondaryEndGaps`).
    pub secondary_end_gaps: i32,
    /// The length of the secondary gaps of the first and last dashes (`secondaryEndLength`).
    pub secondary_end_length: f32,
    /// The method of computing the dash spacing (`spacingMethod`).
    pub spacing_method: SpacingMethod,
}

/// The double lines of a line (`LineSymDef.DoubleLineInfo`). Equality compares the colors by identity.
#[derive(Debug, Clone, Default)]
pub struct DoubleLineInfo {
    /// The color between the double lines, `None` for none (`doubleFillColor`).
    pub double_fill_color: Option<Arc<SymColor>>,
    /// The color of the left line (`doubleLeftColor`).
    pub double_left_color: Option<Arc<SymColor>>,
    /// The color of the right line (`doubleRightColor`).
    pub double_right_color: Option<Arc<SymColor>>,
    /// The distance between the double lines, and the thickness of the fill (`doubleThick`).
    pub double_thick: f32,
    /// The thickness of the left line (`doubleLeftWidth`).
    pub double_left_width: f32,
    /// The thickness of the right line (`doubleRightWidth`).
    pub double_right_width: f32,
    /// Whether the fill is dashed (`doubleFillDashed`).
    pub double_fill_dashed: bool,
    /// Whether the left line is dashed (`doubleLeftDashed`).
    pub double_left_dashed: bool,
    /// Whether the right line is dashed (`doubleRightDashed`).
    pub double_right_dashed: bool,
    /// The dashes of the dashed parts (`doubleDashes`).
    pub double_dashes: DashInfo,
}

impl PartialEq for DoubleLineInfo {
    /// Field by field, the colors by identity (the C# struct equality compares the references).
    fn eq(&self, other: &DoubleLineInfo) -> bool {
        same_color(self.double_fill_color.as_ref(), other.double_fill_color.as_ref())
            && same_color(self.double_left_color.as_ref(), other.double_left_color.as_ref())
            && same_color(self.double_right_color.as_ref(), other.double_right_color.as_ref())
            && self.double_thick == other.double_thick
            && self.double_left_width == other.double_left_width
            && self.double_right_width == other.double_right_width
            && self.double_fill_dashed == other.double_fill_dashed
            && self.double_left_dashed == other.double_left_dashed
            && self.double_right_dashed == other.double_right_dashed
            && self.double_dashes == other.double_dashes
    }
}

/// The shortening of the ends of a line (`LineSymDef.ShortenInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShortenInfo {
    /// The amount to shorten the beginning of the line (`shortenBeginning`).
    pub shorten_beginning: f32,
    /// The amount to shorten the end of the line (`shortenEnd`).
    pub shorten_end: f32,
    /// Draw pointed tips in the shortened parts (`pointyEnds`).
    pub pointy_ends: bool,
}

/// Where glyphs are placed along a line (`LineSymDef.GlyphLocation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlyphLocation {
    /// At the start of the path (without shortening).
    #[default]
    Start,
    /// At the end of the path (without shortening).
    End,
    /// At the corner points.
    Corners,
    /// At the corner points, but never at the ends.
    CornersIgnoreEnds,
    /// At the explicit dash points.
    DashPoints,
    /// At the explicit dash points, but never at the ends.
    DashPointsIgnoreEnds,
    /// At the centers of the main dashes of the dash information.
    DashCenters,
    /// At the gaps between the main dashes.
    GapCenters,
    /// Spaced at the given distances.
    Spaced,
    /// Spaced at the given distances, then moved by an offset, and the last one removed.
    SpacedOffset,
    /// Spaced at the given distances, with decreasing size and spacing.
    SpacedDecrease,
}

/// A glyph drawn along a line (`LineSymDef.GlyphInfo`).
#[derive(Debug, Clone, Default)]
pub struct GlyphInfo {
    /// The glyph (`glyph`); it must be complete.
    pub glyph: Glyph,
    /// Where on the line to draw it (`location`).
    pub location: GlyphLocation,
    /// The distance for the spaced locations (`distance`).
    pub distance: f32,
    /// The first distance for the spaced locations (`firstDistance`).
    pub first_distance: f32,
    /// The last distance for the spaced locations (`lastDistance`).
    pub last_distance: f32,
    /// The minimum number of glyphs for the spaced locations and gap centers; for gap centers the larger of
    /// this and the minimum number of gaps is used (`minimum`).
    pub minimum: i32,
    /// The number of glyphs at each location (`number`).
    pub number: i32,
    /// The spacing of the glyphs when the number is more than 1 (`spacing`).
    pub spacing: f32,
    /// The offset of [`GlyphLocation::SpacedOffset`] (`offset`).
    pub offset: f32,
    /// The final size factor, between 1 and 0 ([`GlyphLocation::SpacedDecrease`] only) (`decreaseLimit`).
    pub decrease_limit: f32,
    /// Decrease towards both ends instead of one ([`GlyphLocation::SpacedDecrease`] only) (`decreaseBothEnds`).
    pub decrease_both_ends: bool,
    /// The glyph is not stretched at corners (`noScaleAtCorners`).
    pub no_scale_at_corners: bool,
    /// The way to compute the spacing (`spacingMethod`).
    pub spacing_method: SpacingMethod,
}

/// The keys of the pens and brushes of a line on a graphics target (`LineSymDefPens`).
#[derive(Debug, Default)]
struct LineSymDefPens {
    /// The pen of the main line (`mainPen`).
    main_pen: GraphicsKey,
    /// The pen of the second line (`secondPen`).
    second_pen: GraphicsKey,
    /// The brush of the pointy ends (`pointyEndsBrush`).
    pointy_ends_brush: GraphicsKey,
    /// The pen of the fill of a double line (`doubleFillPen`).
    double_fill_pen: GraphicsKey,
    /// The pen of the left line of a double line (`doubleLeftPen`).
    double_left_pen: GraphicsKey,
    /// The pen of the right line of a double line (`doubleRightPen`).
    double_right_pen: GraphicsKey,
}

/// The largest stretch of a glyph at a corner (`CORNER_GLYPH_STRETCH_LIMIT`).
const CORNER_GLYPH_STRETCH_LIMIT: f32 = 3.0;

/// The definition of a line symbol (`LineSymDef`).
#[derive(Debug)]
pub struct LineSymDef {
    /// The common data.
    base: SymDefBase,
    /// The color of the main line, `None` for none (`lineColor`).
    line_color: Option<Arc<SymColor>>,
    /// The thickness of the main line (`thickness`).
    thickness: f32,
    /// The ends of the main line (`lineCap`).
    line_cap: LineCapMode,
    /// The corners of the main line (`lineJoin`).
    line_join: LineJoinMode,
    /// The color of the second line, `None` for none (`secondLineColor`).
    second_line_color: Option<Arc<SymColor>>,
    /// The thickness of the second line (`secondThickness`).
    second_thickness: f32,
    /// The corners of the second line (`secondLineJoin`).
    second_line_join: LineJoinMode,
    /// The ends of the second line (`secondLineCap`).
    second_line_cap: LineCapMode,
    /// The dashes of the main line (`dashInfo`).
    dash_info: DashInfo,
    /// Whether the main line is dashed (`isDashed`).
    is_dashed: bool,
    /// Whether the line has double lines (`isDoubleLine`).
    is_double_line: bool,
    /// The double lines (`doubleLines`).
    double_lines: DoubleLineInfo,
    /// The shortening of the ends (`shortenInfo`).
    shorten_info: ShortenInfo,
    /// The glyphs along the line, `None` for none (`glyphs`).
    glyphs: Option<Vec<GlyphInfo>>,
    /// The pens for normal drawing (`drawingPens`).
    drawing_pens: LineSymDefPens,
    /// The pens for drawing the highlight (`highlightPens`).
    highlight_pens: LineSymDefPens,
    /// The largest thickness, computed by `set_map` (`maxThickness`).
    max_thickness: AtomicF32,
    /// The largest thickness of a mitered part, computed by `set_map` (`maxMiteredThickness`).
    max_mitered_thickness: AtomicF32,
    /// The thickness for hit testing and highlighting, computed by `set_map` (`highlightThickness`).
    highlight_thickness: AtomicF32,
}

impl LineSymDef {
    /// A line definition with a main line (`LineSymDef(name, symbolId, color, thick, lineJoin, lineCap)`).
    pub fn new(
        name: &str,
        symbol_id: &str,
        color: Option<Arc<SymColor>>,
        thick: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> LineSymDef {
        LineSymDef {
            base: SymDefBase::new(name, symbol_id),
            line_color: color,
            thickness: thick,
            line_cap,
            line_join,
            second_line_color: None,
            second_thickness: 0.0,
            second_line_join: LineJoinMode::default(),
            second_line_cap: LineCapMode::default(),
            dash_info: DashInfo::default(),
            is_dashed: false,
            is_double_line: false,
            double_lines: DoubleLineInfo::default(),
            shorten_info: ShortenInfo::default(),
            glyphs: None,
            drawing_pens: LineSymDefPens::default(),
            highlight_pens: LineSymDefPens::default(),
            max_thickness: AtomicF32::default(),
            max_mitered_thickness: AtomicF32::default(),
            highlight_thickness: AtomicF32::default(),
        }
    }

    /// Sets the second line (`SetSecondLine`); an error once in a map.
    pub fn set_second_line(
        &mut self,
        second_line_color: Option<Arc<SymColor>>,
        second_thickness: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.second_line_color = second_line_color;
        self.second_thickness = second_thickness;
        self.second_line_join = line_join;
        self.second_line_cap = line_cap;
        Ok(())
    }

    /// Sets the dashes; the line is dashed when a gap length is positive (`SetDashInfo`); an error once in a map.
    pub fn set_dash_info(&mut self, dash_info: DashInfo) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.dash_info = dash_info;
        self.is_dashed = dash_info.gap_length > 0.0
            || dash_info.secondary_middle_length > 0.0
            || dash_info.secondary_end_length > 0.0;
        Ok(())
    }

    /// Sets the glyphs along the line (`SetGlyphs`); an error once in a map or for an incomplete glyph.
    pub fn set_glyphs(&mut self, glyphs: Option<Vec<GlyphInfo>>) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        if let Some(glyphs) = &glyphs {
            for glyph_info in glyphs {
                check_glyph(&glyph_info.glyph)?;
            }
        }
        self.glyphs = glyphs;
        Ok(())
    }

    /// Sets the double lines (`SetDoubleLines`); an error once in a map.
    pub fn set_double_lines(&mut self, double_line_info: DoubleLineInfo) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.is_double_line = true;
        self.double_lines = double_line_info;
        Ok(())
    }

    /// Sets the shortening of the ends (`SetShortening`); an error once in a map.
    pub fn set_shortening(&mut self, shorten_info: ShortenInfo) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.shorten_info = shorten_info;
        Ok(())
    }

    /// The color of the main line (`LineColor`).
    pub fn line_color(&self) -> Option<&Arc<SymColor>> {
        self.line_color.as_ref()
    }

    /// The thickness of the main line (`LineThickness`).
    pub fn line_thickness(&self) -> f32 {
        self.thickness
    }

    /// The ends of the main line (`MainLineCap`).
    pub fn main_line_cap(&self) -> LineCapMode {
        self.line_cap
    }

    /// The corners of the main line (`MainLineJoin`).
    pub fn main_line_join(&self) -> LineJoinMode {
        self.line_join
    }

    /// Whether there is a second line (`HasSecondLine`).
    pub fn has_second_line(&self) -> bool {
        self.second_line_color.is_some() && self.second_thickness > 0.0
    }

    /// The color of the second line (`SecondLineColor`).
    pub fn second_line_color(&self) -> Option<&Arc<SymColor>> {
        self.second_line_color.as_ref()
    }

    /// The thickness of the second line (`SecondThickness`).
    pub fn second_thickness(&self) -> f32 {
        self.second_thickness
    }

    /// The corners of the second line (`SecondLineJoin`).
    pub fn second_line_join(&self) -> LineJoinMode {
        self.second_line_join
    }

    /// The ends of the second line (`SecondLineCap`).
    pub fn second_line_cap(&self) -> LineCapMode {
        self.second_line_cap
    }

    /// Whether the main line is dashed (`IsDashed`).
    pub fn is_dashed(&self) -> bool {
        self.is_dashed
    }

    /// The dashes (`Dashes`).
    pub fn dashes(&self) -> DashInfo {
        self.dash_info
    }

    /// Whether the line has double lines (`IsDoubleLine`).
    pub fn is_double_line(&self) -> bool {
        self.is_double_line
    }

    /// The double lines (`DoubleLines`).
    pub fn double_lines(&self) -> &DoubleLineInfo {
        &self.double_lines
    }

    /// A copy of the glyphs along the line (`Glyphs`).
    pub fn glyphs(&self) -> Option<Vec<GlyphInfo>> {
        self.glyphs.clone()
    }

    /// The shortening of the ends (`Shortening`).
    pub fn shortening(&self) -> ShortenInfo {
        self.shorten_info
    }

    /// Whether an end is shortened (`IsShortened`).
    pub fn is_shortened(&self) -> bool {
        self.shorten_info.shorten_beginning > 0.0 || self.shorten_info.shorten_end > 0.0
    }

    /// Creates the pens and brushes that are not on the target yet (`CreatePens`); `highlight` makes them in the
    /// highlight color of the map.
    fn create_pens(
        &self,
        g: &mut dyn GraphicsTarget,
        pens: &LineSymDefPens,
        highlight: bool,
        map: &dyn MapContext,
    ) -> GraphicsResult<()> {
        let value = |color: &SymColor| -> GraphicsResult<CmykColor> {
            if highlight { Ok(map.highlight_color()) } else { color_value(color) }
        };

        if let Some(line_color) = &self.line_color
            && self.thickness > 0.0
        {
            let main_color_value = value(line_color)?;

            if !g.has_pen(pens.main_pen)? {
                if self.shorten_info.shorten_beginning > 0.0 && self.shorten_info.pointy_ends {
                    // Always use round line cap with pointy ends.
                    g.create_pen(
                        pens.main_pen,
                        main_color_value,
                        self.thickness,
                        LineCapMode::Round,
                        self.line_join,
                        MITER_LIMIT,
                    )?;
                } else {
                    g.create_pen(
                        pens.main_pen,
                        main_color_value,
                        self.thickness,
                        self.line_cap,
                        self.line_join,
                        MITER_LIMIT,
                    )?;
                }
            }

            if self.shorten_info.pointy_ends && !g.has_brush(pens.pointy_ends_brush)? {
                g.create_solid_brush(pens.pointy_ends_brush, main_color_value)?;
            }
        }

        if let Some(second_line_color) = &self.second_line_color
            && self.second_thickness > 0.0
        {
            let second_line_color_value = value(second_line_color)?;

            if !g.has_pen(pens.second_pen)? {
                g.create_pen(
                    pens.second_pen,
                    second_line_color_value,
                    self.second_thickness,
                    self.second_line_cap,
                    self.second_line_join,
                    MITER_LIMIT,
                )?;
            }
        }

        if self.is_double_line {
            let dl = &self.double_lines;
            if let Some(fill_color) = &dl.double_fill_color {
                let double_fill_color_value = value(fill_color)?;

                if !g.has_pen(pens.double_fill_pen)? {
                    create_solid_pen(
                        g,
                        pens.double_fill_pen,
                        double_fill_color_value,
                        dl.double_thick,
                        LineStyle::Mitered,
                    )?;
                }
            }
            if let Some(left_color) = &dl.double_left_color
                && dl.double_left_width > 0.0
            {
                let double_left_color_value = value(left_color)?;

                if !g.has_pen(pens.double_left_pen)? {
                    create_solid_pen(
                        g,
                        pens.double_left_pen,
                        double_left_color_value,
                        dl.double_left_width,
                        LineStyle::FlatRounded,
                    )?;
                }
            }
            if let Some(right_color) = &dl.double_right_color
                && dl.double_right_width > 0.0
            {
                let double_right_color_value = value(right_color)?;
                if !g.has_pen(pens.double_right_pen)? {
                    create_solid_pen(
                        g,
                        pens.double_right_pen,
                        double_right_color_value,
                        dl.double_right_width,
                        LineStyle::FlatRounded,
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Draws the line along a path, the given color only, or everything in the highlight color
    /// (`DrawCore`).
    fn draw_core(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        color: Option<&Arc<SymColor>>,
        render_opts: &RenderOptions,
        highlight: bool,
    ) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        debug_assert!(highlight || color.is_some());

        let pens = if highlight { &self.highlight_pens } else { &self.drawing_pens };

        if path.is_zero_length() {
            return Ok(()); // Don't draw anything for a zero-length path.
        }

        self.create_pens(g, pens, highlight, map.as_ref())?;

        let metric = map.map_distance_metric();
        let (shortened, paths_without_shortening) = self.get_path_parts(path, metric);
        let paths_with_shortening: &[SymPath] = shortened.as_deref().unwrap_or(&paths_without_shortening);
        let uses = |c: &Option<Arc<SymColor>>| highlight || (c.is_some() && same_color(c.as_ref(), color));

        if self.line_color.is_some() && uses(&self.line_color) && self.thickness > 0.0 {
            if !self.is_dashed {
                // simple drawing.
                for p in paths_with_shortening {
                    p.draw(g, pens.main_pen)?;
                }
            } else {
                // Draw the dashed line.
                for p in paths_with_shortening {
                    draw_dashed(g, p, pens.main_pen, &self.dash_info, render_opts, metric)?;
                }
            }
        }

        // Draw the pointy ends of the line. If shortening has removed the whole line, this is all the line!
        if self.line_color.is_some()
            && uses(&self.line_color)
            && self.shorten_info.pointy_ends
            && self.thickness > 0.0
            && (self.shorten_info.shorten_beginning > 0.0 || self.shorten_info.shorten_end > 0.0)
        {
            self.draw_pointy_ends(
                g,
                map.as_ref(),
                path,
                self.shorten_info.shorten_beginning,
                self.shorten_info.shorten_end,
                self.thickness,
                pens.pointy_ends_brush,
            )?;
        }

        if self.second_line_color.is_some() && uses(&self.second_line_color) && self.second_thickness > 0.0 {
            // note that shortened path not used for secondary line, the full length path is.
            for p in &paths_without_shortening {
                p.draw(g, pens.second_pen)?;
            }
        }

        // Double lines don't use the shortened path, but the full-length path.
        if self.is_double_line {
            let dl = &self.double_lines;
            if dl.double_fill_color.is_some() && uses(&dl.double_fill_color) {
                if dl.double_fill_dashed {
                    for p in &paths_without_shortening {
                        draw_dashed(g, p, pens.double_fill_pen, &dl.double_dashes, render_opts, metric)?;
                    }
                } else {
                    for p in &paths_without_shortening {
                        p.draw(g, pens.double_fill_pen)?;
                    }
                }
            }

            if dl.double_left_color.is_some() && uses(&dl.double_left_color) && dl.double_left_width > 0.0 {
                for subpath in path.get_subpaths(SymPath::DOUBLE_LEFT_STARTSTOPFLAG) {
                    let offset_right = -(dl.double_thick + dl.double_left_width) / 2.0;
                    if dl.double_left_dashed {
                        draw_dashed_with_offset(
                            g,
                            &subpath,
                            pens.double_left_pen,
                            &dl.double_dashes,
                            offset_right,
                            MITER_LIMIT,
                            render_opts,
                            metric,
                        )?;
                    } else {
                        let left_path = subpath.offset_right(offset_right, MITER_LIMIT);
                        left_path.draw(g, pens.double_left_pen)?;
                    }
                }
            }

            if dl.double_right_color.is_some() && uses(&dl.double_right_color) && dl.double_right_width > 0.0 {
                for subpath in path.get_subpaths(SymPath::DOUBLE_RIGHT_STARTSTOPFLAG) {
                    let offset_right = (dl.double_thick + dl.double_right_width) / 2.0;
                    if dl.double_right_dashed {
                        draw_dashed_with_offset(
                            g,
                            &subpath,
                            pens.double_right_pen,
                            &dl.double_dashes,
                            offset_right,
                            MITER_LIMIT,
                            render_opts,
                            metric,
                        )?;
                    } else {
                        let right_path = subpath.offset_right(offset_right, MITER_LIMIT);
                        right_path.draw(g, pens.double_right_pen)?;
                    }
                }
            }
        }

        if let Some(glyphs) = &self.glyphs {
            for glyph_info in glyphs {
                if highlight || color.is_some_and(|c| glyph_info.glyph.has_color(c)) {
                    if matches!(glyph_info.location, GlyphLocation::Start | GlyphLocation::End)
                        && !paths_with_shortening.is_empty()
                    {
                        // start and end only apply to the full path, ignoring cut parts and shortening.
                        self.draw_glyphs(g, map.as_ref(), glyph_info, path, path, color, render_opts, highlight)?;
                    } else {
                        for (i, short_path) in paths_with_shortening.iter().enumerate() {
                            let long_path = paths_without_shortening.get(i).unwrap_or(path);
                            self.draw_glyphs(
                                g,
                                map.as_ref(),
                                glyph_info,
                                short_path,
                                long_path,
                                color,
                                render_opts,
                                highlight,
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Applies the shortening and the start/stop flags to get the paths to draw, which may be none
    /// (`GetPathParts`): the paths with shortening (`None` when there is no shortening, the same as those without)
    /// and the paths without shortening.
    fn get_path_parts(&self, path: &SymPath, metric: DistanceMetric) -> (Option<Vec<SymPath>>, Vec<SymPath>) {
        let without_shortening = path.get_subpaths(SymPath::MAIN_STARTSTOPFLAG);

        if self.shorten_info.shorten_beginning > 0.0 || self.shorten_info.shorten_end > 0.0 {
            let with_shortening =
                match path.shorten_metric(self.shorten_info.shorten_beginning, self.shorten_info.shorten_end, metric) {
                    None => Vec::new(),
                    Some(shortened_path) => shortened_path.get_subpaths(SymPath::MAIN_STARTSTOPFLAG),
                };
            (Some(with_shortening), without_shortening)
        } else {
            (None, without_shortening)
        }
    }

    /// Draws or highlights a glyph (`DrawGlyph`).
    #[allow(clippy::too_many_arguments)]
    fn draw_glyph(
        g: &mut dyn GraphicsTarget,
        map: &dyn MapContext,
        glyph: &Glyph,
        location: PointF,
        angle: f32,
        extra_transform: Option<&Matrix>,
        color: Option<&Arc<SymColor>>,
        render_opts: &RenderOptions,
        highlight: bool,
    ) -> GraphicsResult<()> {
        if highlight {
            let brush = map.get_highlight_brush(g)?;
            glyph.draw_highlight(g, location, angle, extra_transform, None, brush)
        } else if let Some(color) = color {
            glyph.draw(g, location, angle, extra_transform, None, color, None, render_opts)
        } else {
            Ok(())
        }
    }

    /// Draws the glyphs of one kind along a path (`DrawGlyphs`). `long_path` is the same as `path` unless the
    /// ends are shortened: then `path` is the shortened path (used for all glyphs except start and end), and
    /// `long_path` is used for the start and end.
    #[allow(clippy::too_many_arguments)]
    fn draw_glyphs(
        &self,
        g: &mut dyn GraphicsTarget,
        map: &dyn MapContext,
        glyph_info: &GlyphInfo,
        path: &SymPath,
        long_path: &SymPath,
        color: Option<&Arc<SymColor>>,
        render_opts: &RenderOptions,
        highlight: bool,
    ) -> GraphicsResult<()> {
        debug_assert!(highlight || color.is_some());
        let metric = map.map_distance_metric();
        let gi = glyph_info;

        // Figure out the distances of the glyphs along the line.
        let mut distances: Vec<f32> = match gi.location {
            GlyphLocation::Corners
            | GlyphLocation::CornersIgnoreEnds
            | GlyphLocation::DashPoints
            | GlyphLocation::DashPointsIgnoreEnds => {
                let ignore_dash_corners_at_ends =
                    matches!(gi.location, GlyphLocation::CornersIgnoreEnds | GlyphLocation::DashPointsIgnoreEnds);
                // Corner points/dash points are done somewhat differently. Only can have 1 symbol. There is an
                // interesting feature in OCAD where the dimensions of corner glyphs are stretched a certain amount
                // at very acute angles. This is so that power line crossbars always extend beyond the power lines
                // themselves. This is handled by stretching the glyph based on the subtended angle at the corner.
                let kind = if matches!(gi.location, GlyphLocation::DashPoints | GlyphLocation::DashPointsIgnoreEnds) {
                    PointKind::Dash
                } else {
                    PointKind::Corner
                };
                if let Some((points, perp_angles, subtended_angles)) =
                    path.find_corner_or_dash_points(kind, ignore_dash_corners_at_ends)
                {
                    for i in 0..points.len() {
                        let subtended_angle = subtended_angles[i];
                        let mut stretch = if subtended_angle != 0.0
                            && !gi.no_scale_at_corners
                            && matches!(gi.location, GlyphLocation::Corners | GlyphLocation::CornersIgnoreEnds)
                        {
                            miter_factor(subtended_angle)
                        } else {
                            1.0
                        };
                        stretch = dotnet_min_f32(stretch, CORNER_GLYPH_STRETCH_LIMIT);

                        let mut stretch_matrix = Matrix::new();
                        stretch_matrix.scale(1.0, stretch);
                        LineSymDef::draw_glyph(
                            g,
                            map,
                            &gi.glyph,
                            points[i],
                            perp_angles[i] + 90.0,
                            Some(&stretch_matrix),
                            color,
                            render_opts,
                            highlight,
                        )?;
                    }
                }
                return Ok(());
            }
            GlyphLocation::Spaced => {
                let mut params = DashParams::new(
                    LocationKind::GapCenters,
                    gi.spacing_method,
                    gi.distance,
                    gi.first_distance,
                    gi.last_distance,
                    0.0,
                    false,
                    gi.minimum,
                );
                params.offset = 0.0;
                compute_dash_distances(path, &params, None, metric)
            }
            GlyphLocation::SpacedOffset => {
                let mut params = DashParams::new(
                    LocationKind::GapCentersOffset,
                    gi.spacing_method,
                    gi.distance,
                    gi.first_distance,
                    gi.last_distance,
                    0.0,
                    false,
                    gi.minimum,
                );
                params.offset = gi.offset;
                compute_dash_distances(path, &params, None, metric)
            }
            GlyphLocation::SpacedDecrease => {
                let mut decrease_ranges = DecreaseRanges::default();
                let mut params = DashParams::new(
                    LocationKind::GapCentersDecrease,
                    gi.spacing_method,
                    gi.distance,
                    gi.first_distance,
                    gi.last_distance,
                    0.0,
                    false,
                    gi.minimum,
                );
                params.decrease_limit = gi.decrease_limit;
                params.decrease_both_ends = gi.decrease_both_ends;
                let mut distances = compute_dash_distances(path, &params, Some(&mut decrease_ranges), metric);

                if let Some(&first_distance) = distances.first() {
                    for n in 0..gi.number {
                        distances[0] = first_distance - ((gi.number - 1 - n * 2) as f32 * (gi.spacing / 2.0));

                        let (points, perp_angles) =
                            path.find_points_along_line_metric(&distances, metric).unwrap_or_default();

                        for i in 0..points.len() {
                            let decrease_factor =
                                compute_decrease_factor(i as i32, &decrease_ranges, gi.decrease_limit);

                            if decrease_factor >= 0.001 {
                                let mut matrix_transform = Matrix::new();
                                matrix_transform.scale(decrease_factor, decrease_factor);
                                LineSymDef::draw_glyph(
                                    g,
                                    map,
                                    &gi.glyph,
                                    points[i],
                                    perp_angles[i],
                                    Some(&matrix_transform),
                                    color,
                                    render_opts,
                                    highlight,
                                )?;
                            }
                        }
                    }
                }

                return Ok(());
            }
            GlyphLocation::DashCenters => {
                let d = &self.dash_info;
                let params = DashParams::new(
                    LocationKind::DashCenters,
                    d.spacing_method,
                    d.dash_length,
                    d.first_dash_length,
                    d.last_dash_length,
                    d.gap_length,
                    d.half_end_dash_length_when_closed,
                    d.min_gaps,
                );
                compute_dash_distances(path, &params, None, metric)
            }
            GlyphLocation::GapCenters => {
                // OCAD doesn't respect the "0 minimum gaps" for the symbols, although it does for the gaps.
                // Always have at least one symbol. This is handled on import by having glyphInfo.minimum be 1.
                let d = &self.dash_info;
                let params = DashParams::new(
                    LocationKind::GapCenters,
                    d.spacing_method,
                    d.dash_length,
                    d.first_dash_length,
                    d.last_dash_length,
                    d.gap_length,
                    d.half_end_dash_length_when_closed,
                    gi.minimum.max(d.min_gaps),
                );
                compute_dash_distances(path, &params, None, metric)
            }
            GlyphLocation::Start => vec![0.0],
            GlyphLocation::End => {
                vec![if map.use_euclidean_metric() { long_path.length() } else { long_path.bizzarro_length() }]
            }
        };

        let Some(&first_distance) = distances.first() else {
            return Ok(());
        };

        for n in 0..gi.number {
            distances[0] = first_distance - ((gi.number - 1 - n * 2) as f32 * (gi.spacing / 2.0));

            let found = if gi.location != GlyphLocation::Start && gi.location != GlyphLocation::End {
                if long_path.first_point() != path.first_point() && self.shorten_info.shorten_beginning > 0.0 {
                    // This is a shortened path, convert distances back into the long path.
                    distances[0] += self.shorten_info.shorten_beginning;
                    long_path.find_points_along_line_metric(&distances, metric)
                } else {
                    path.find_points_along_line_metric(&distances, metric)
                }
            } else {
                long_path.find_points_along_line_metric(&distances, metric)
            };
            let (points, perp_angles) = found.unwrap_or_default();

            for i in 0..points.len() {
                LineSymDef::draw_glyph(
                    g,
                    map,
                    &gi.glyph,
                    points[i],
                    perp_angles[i],
                    None,
                    color,
                    render_opts,
                    highlight,
                )?;
            }
        }
        Ok(())
    }

    /// Draws the pointy ends of a line (`DrawPointyEnds`): a tip of five points at each shortened end.
    #[allow(clippy::too_many_arguments)]
    fn draw_pointy_ends(
        &self,
        g: &mut dyn GraphicsTarget,
        map: &dyn MapContext,
        long_path: &SymPath,
        pointy_length_start: f32,
        pointy_length_end: f32,
        line_width: f32,
        brush: GraphicsKey,
    ) -> GraphicsResult<()> {
        // Get locations of points at the tip, half-way, and base of the pointy tips.
        let length = if map.use_euclidean_metric() { long_path.length() } else { long_path.bizzarro_length() };
        let distances: [f32; 6] = if length >= pointy_length_start + pointy_length_end {
            [
                0.0,
                pointy_length_start / 2.0,
                pointy_length_start / 2.0,
                length - pointy_length_end - pointy_length_start,
                pointy_length_end / 2.0,
                pointy_length_end / 2.0,
            ]
        } else {
            let scale_factor = length / (pointy_length_start + pointy_length_end);
            [
                0.0,
                (pointy_length_start / 2.0) * scale_factor,
                (pointy_length_start / 2.0) * scale_factor,
                0.0,
                (pointy_length_end / 2.0) * scale_factor,
                (pointy_length_end / 2.0) * scale_factor,
            ]
        };
        let (points_along_path, angles) =
            long_path.find_points_along_line_metric(&distances, map.map_distance_metric()).unwrap_or_default();
        if points_along_path.len() < 6 {
            return Ok(());
        }

        // Each pointy tip is composed of a polygon of 5 points.
        let mut tip_corners = [PointF::default(); 5];
        let midpoint_width = line_width * 0.666; // Makes a sort of curvy tip.

        if pointy_length_start > 0.0 {
            // Draw point at beginning.
            tip_corners[0] = points_along_path[0];
            tip_corners[1] = move_distance(points_along_path[1], midpoint_width / 2.0, angles[1] - 90.0);
            tip_corners[4] = move_distance(points_along_path[1], midpoint_width / 2.0, angles[1] + 90.0);
            tip_corners[2] = move_distance(points_along_path[2], line_width / 2.0, angles[2] - 90.0);
            tip_corners[3] = move_distance(points_along_path[2], line_width / 2.0, angles[2] + 90.0);
            g.fill_polygon(brush, &tip_corners, AreaFillMode::Winding)?;
        }

        if pointy_length_end > 0.0 {
            // Draw point at end.
            tip_corners[0] = points_along_path[5];
            tip_corners[1] = move_distance(points_along_path[4], midpoint_width / 2.0, angles[4] - 90.0);
            tip_corners[4] = move_distance(points_along_path[4], midpoint_width / 2.0, angles[4] + 90.0);
            tip_corners[2] = move_distance(points_along_path[3], line_width / 2.0, angles[3] - 90.0);
            tip_corners[3] = move_distance(points_along_path[3], line_width / 2.0, angles[3] + 90.0);
            g.fill_polygon(brush, &tip_corners, AreaFillMode::Winding)?;
        }
        Ok(())
    }
}

/// Draws a dashed line (`DrawDashed`).
fn draw_dashed(
    g: &mut dyn GraphicsTarget,
    path: &SymPath,
    pen_key: GraphicsKey,
    dashes: &DashInfo,
    render_opts: &RenderOptions,
    distance_metric: DistanceMetric,
) -> GraphicsResult<()> {
    draw_dashed_with_offset(g, path, pen_key, dashes, 0.0, 1.0, render_opts, distance_metric)
}

/// Draws a dashed line offset to the right; solid when there are no dashes or the gaps are smaller than the
/// resolution (`DrawDashedWithOffset`).
#[allow(clippy::too_many_arguments)]
fn draw_dashed_with_offset(
    g: &mut dyn GraphicsTarget,
    path: &SymPath,
    pen_key: GraphicsKey,
    dashes: &DashInfo,
    offset_right: f32,
    miter_limit: f32,
    render_opts: &RenderOptions,
    distance_metric: DistanceMetric,
) -> GraphicsResult<()> {
    let mut params = DashParams::new(
        LocationKind::DashAndGapLengths,
        dashes.spacing_method,
        dashes.dash_length,
        dashes.first_dash_length,
        dashes.last_dash_length,
        dashes.gap_length,
        dashes.half_end_dash_length_when_closed,
        dashes.min_gaps,
    );
    params.num_end_sec_gaps = dashes.secondary_end_gaps;
    params.length_end_sec_gaps = dashes.secondary_end_length;
    params.num_middle_sec_gaps = dashes.secondary_middle_gaps;
    params.length_middle_sec_gaps = dashes.secondary_middle_length;
    let distances = compute_dash_distances(path, &params, None, distance_metric);

    let min_resolution = render_opts.min_resolution;
    if distances.is_empty()
        || (dashes.gap_length < min_resolution
            && (dashes.secondary_middle_gaps == 0 || dashes.secondary_middle_length < min_resolution)
            && (dashes.secondary_end_gaps == 0 || dashes.secondary_end_length < min_resolution))
    {
        // No dashes, or the dashes are too small to be visible. Draw solid.
        if offset_right != 0.0 {
            let offset_path = path.offset_right(offset_right, miter_limit);
            offset_path.draw(g, pen_key)
        } else {
            path.draw(g, pen_key)
        }
    } else {
        path.draw_dashed_offset_metric(g, pen_key, &distances, 0.0, offset_right, miter_limit, distance_metric)
    }
}

impl SymDef for LineSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Sets the map, checks the colors and computes the thicknesses (`SetMap`).
    fn set_map(&self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        let map_id = new_map.as_ref().map(|m| m.map_id());
        self.base.set_map(new_map)?;

        let Some(map_id) = map_id else {
            return Ok(());
        };
        self.base.check_color(self.line_color.as_ref())?;
        self.base.check_color(self.second_line_color.as_ref())?;
        self.base.check_color(self.double_lines.double_fill_color.as_ref())?;
        self.base.check_color(self.double_lines.double_left_color.as_ref())?;
        self.base.check_color(self.double_lines.double_right_color.as_ref())?;

        // compute the max thickness of this line.
        let mut max_thickness = 0.0f32;
        let mut max_mitered_thickness = self.max_mitered_thickness.load();
        if self.line_color.is_some() && self.thickness > max_thickness {
            max_thickness = self.thickness;
        }
        if self.line_color.is_some() && self.line_join == LineJoinMode::Miter && self.thickness > max_mitered_thickness
        {
            max_mitered_thickness = self.thickness;
        }

        if self.second_line_color.is_some() && self.second_thickness > max_thickness {
            max_thickness = self.second_thickness;
        }
        if self.second_line_color.is_some()
            && self.second_line_join == LineJoinMode::Miter
            && self.second_thickness > max_mitered_thickness
        {
            max_mitered_thickness = self.second_thickness;
        }

        if self.is_double_line {
            let dl = &self.double_lines;
            let double_thickness = 2.0 * dotnet_max_f32(dl.double_left_width, dl.double_right_width) + dl.double_thick;
            if double_thickness > max_thickness {
                max_thickness = double_thickness;
            }
            if double_thickness > max_mitered_thickness {
                max_mitered_thickness = double_thickness;
            }
        }

        let mut highlight_thickness = max_thickness; // don't include glyph size in the highlight thickness.

        let store = |max: f32, mitered: f32, highlight: f32| {
            self.max_thickness.store(max);
            self.max_mitered_thickness.store(mitered);
            self.highlight_thickness.store(highlight);
        };

        if let Some(glyphs) = &self.glyphs {
            for glyph_info in glyphs {
                if let Err(e) = glyph_info.glyph.check_colors(map_id) {
                    store(max_thickness, max_mitered_thickness, highlight_thickness);
                    return Err(e);
                }

                let glyph_radius = glyph_radius(&glyph_info.glyph);

                if glyph_radius * 2.0 > max_thickness {
                    max_thickness = glyph_radius * 2.0;
                }
                if glyph_info.location == GlyphLocation::Corners && glyph_radius * 2.0 > max_mitered_thickness {
                    max_mitered_thickness = glyph_radius * 2.0;
                }
            }
        }

        // If a line symbol has no thickness other than glyphs, then include glyphs (e.g., narrow marsh).
        if highlight_thickness == 0.0 {
            highlight_thickness = max_thickness;
        }
        store(max_thickness, max_mitered_thickness, highlight_thickness);
        Ok(())
    }

    /// Whether a line, a double line part or a glyph has the color (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        if color.is_special_layer() {
            return false;
        }
        let is = |c: &Option<Arc<SymColor>>| c.as_ref().is_some_and(|c| Arc::ptr_eq(c, color));
        let dl = &self.double_lines;

        if (is(&self.line_color) && self.thickness > 0.0)
            || (is(&self.second_line_color) && self.second_thickness > 0.0)
            || (self.is_double_line && is(&dl.double_fill_color))
            || (self.is_double_line && dl.double_left_width > 0.0 && is(&dl.double_left_color))
            || (self.is_double_line && dl.double_right_width > 0.0 && is(&dl.double_right_color))
        {
            return true;
        }

        if let Some(glyphs) = &self.glyphs {
            for glyph_info in glyphs {
                if glyph_info.glyph.has_color(color) {
                    return true;
                }
            }
        }

        false
    }

    /// A copy with the colors of another map (`CopyToMap`).
    fn copy_to_map(&self, map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        let mut new_symdef = LineSymDef::new(
            self.name(),
            self.symbol_id(),
            map_color(map, self.line_color.as_ref()),
            self.thickness,
            self.line_join,
            self.line_cap,
        );
        if self.second_line_color.is_some() {
            new_symdef.set_second_line(
                map_color(map, self.second_line_color.as_ref()),
                self.second_thickness,
                self.second_line_join,
                self.second_line_cap,
            )?;
        }
        if self.is_dashed {
            new_symdef.set_dash_info(self.dash_info)?;
        }
        if self.is_double_line {
            let mut double_line_info = self.double_lines.clone();
            double_line_info.double_fill_color = map_color(map, double_line_info.double_fill_color.as_ref());
            double_line_info.double_left_color = map_color(map, double_line_info.double_left_color.as_ref());
            double_line_info.double_right_color = map_color(map, double_line_info.double_right_color.as_ref());
            new_symdef.set_double_lines(double_line_info)?;
        }
        if let Some(glyphs) = &self.glyphs {
            let new_glyphs = glyphs
                .iter()
                .map(|g| GlyphInfo { glyph: copy_glyph_to_map(&g.glyph, map), ..g.clone() })
                .collect::<Vec<_>>();
            new_symdef.set_glyphs(Some(new_glyphs))?;
        }
        if self.is_shortened() {
            new_symdef.set_shortening(self.shorten_info)?;
        }
        Ok(SymDefHandle::Line(Arc::new(new_symdef)))
    }
}

impl LineLikeSymDef for LineSymDef {
    /// The largest thickness, including glyphs, computed by `set_map` (`MaxThickness`).
    fn max_thickness(&self) -> f32 {
        self.max_thickness.load()
    }

    /// The thickness for hit testing and highlighting, computed by `set_map` (`HighlightThickness`).
    fn highlight_thickness(&self) -> f32 {
        self.highlight_thickness.load()
    }

    /// Whether the main line or a part of the double line is dashed (`HasDashes`).
    fn has_dashes(&self) -> bool {
        if self.is_dashed {
            return true;
        }
        let dl = &self.double_lines;
        self.is_double_line && (dl.double_fill_dashed || dl.double_left_dashed || dl.double_right_dashed)
    }

    /// The bounding box of the path, inflated by the thickness and the miters (`CalcBounds`).
    fn calc_bounds(&self, path: &SymPath) -> RectangleF {
        let mut line_thickness = self.max_thickness.load();
        let max_mitered_thickness = self.max_mitered_thickness.load();

        // If the path has sharp mitered corners, the thickness is increased.
        if max_mitered_thickness > 0.0 {
            let miter_thickness = dotnet_min_f32(path.max_miter(), MITER_LIMIT) * max_mitered_thickness;
            if miter_thickness > line_thickness {
                line_thickness = miter_thickness;
            }
        }

        let mut box_ = path.bounding_box();
        box_.inflate(line_thickness / 2.0, line_thickness / 2.0);
        box_
    }

    /// Draws one color of the line along a path (`Draw`).
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.draw_core(g, path, Some(color), render_opts, false)
    }

    /// Draws the highlight: a simple line in low fidelity or when thin, otherwise the whole line in the
    /// highlight color (`DrawHighlight`).
    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        let highlight_thickness = self.highlight_thickness();
        if options.style == HighlightStyle::LowFidelity
            || highlight_thickness < symbol_helpers::minimum_line_width(options)
        {
            let map = self.base.require_map()?;
            symbol_helpers::draw_line_highlight(
                g,
                map.as_ref(),
                path,
                highlight_thickness,
                self.line_join,
                self.line_cap,
                options,
            )
        } else {
            let render_opts =
                RenderOptions { min_resolution: options.min_resolution as f32, ..RenderOptions::default() };
            self.draw_core(g, path, None, &render_opts, true)
        }
    }

    /// The definition itself (the cast `(LineSymDef) symdef`).
    fn into_line_sym_def(self: Arc<Self>) -> Option<Arc<LineSymDef>> {
        Some(self)
    }
}
