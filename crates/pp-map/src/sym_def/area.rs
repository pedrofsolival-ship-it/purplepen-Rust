//! `AreaSymDef`: the definition of an area symbol, with a fill, hatchings, patterns and a border.

use super::{
    AreaLikeSymDef, CopyToMapContext, LineLikeSymDef, LineSymDef, SymDef, SymDefBase, SymDefHandle, check_glyph,
    glyph_bounds, glyph_radius, lock, map_color, map_color_or_keep, same_color,
};
use crate::glyph::{Glyph, GlyphPartFilter};
use crate::render_options::{HighlightOptions, HighlightStyle, RenderOptions};
use crate::sym_path::{SymPathWithHoles, dotnet_max_f32, dotnet_max_f64, dotnet_min_f64};
use crate::symbol::{MapRef, symbol_helpers};
use pp_dotnet::random::DotNetRandom;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{
    Matrix, PointF, RectangleF, SizeF, bounds_of_rotated_rectangle, bounds_of_transformed_rectangle,
};
use pp_graphics::graphics_target::{GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::graphics_util::MITER_LIMIT;
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// How a hatching or pattern follows the rotation of the symbol and the map (`AreaSymDef.RotateMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RotateMode {
    /// Always rotate the pattern when rotating the map or the object.
    #[default]
    Always,
    /// Only a manual setting of the direction; the pattern does not rotate with the object or the map.
    ManualOnly,
    /// The direction never influences the rendering (even if already set).
    Never,
}

/// How a pattern meets the boundary of the area (`AreaSymDef.PatternFillMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PatternFillMode {
    /// Clip at the boundary of the area (the only option until OCAD 12), value 0.
    #[default]
    Clip = 0,
    /// Draw the elements completely inside the area, value 1.
    CompletelyInside = 1,
    /// Draw the elements with the center inside the area, value 2.
    CenterInside = 2,
    /// Draw the elements with any part inside the area, value 3.
    PartiallyInside = 3,
}

/// A hatching of an area (`AreaSymDef.HatchInfo`). Equality compares the color by identity.
#[derive(Debug, Clone)]
pub struct HatchInfo {
    /// The color of the hatch lines (`hatchColor`).
    pub hatch_color: Arc<SymColor>,
    /// The width of the hatch lines (`hatchWidth`).
    pub hatch_width: f32,
    /// The spacing of the hatch lines (`hatchSpacing`).
    pub hatch_spacing: f32,
    /// The offset of the hatch lines from zero, for OpenMapper compatibility (`hatchOffset`).
    pub hatch_offset: f32,
    /// The angle of the hatching (`hatchAngle`).
    pub hatch_angle: f32,
    /// The rotation mode (`hatchRotateMode`).
    pub hatch_rotate_mode: RotateMode,
}

impl PartialEq for HatchInfo {
    /// Field by field, the color by identity.
    fn eq(&self, other: &HatchInfo) -> bool {
        Arc::ptr_eq(&self.hatch_color, &other.hatch_color)
            && self.hatch_width == other.hatch_width
            && self.hatch_spacing == other.hatch_spacing
            && self.hatch_offset == other.hatch_offset
            && self.hatch_angle == other.hatch_angle
            && self.hatch_rotate_mode == other.hatch_rotate_mode
    }
}

/// A pattern of an area (`AreaSymDef.PatternInfo`).
#[derive(Debug, Clone, Default)]
pub struct PatternInfo {
    /// Offset alternate rows by half the width (`offsetRows`).
    pub offset_rows: bool,
    /// The width of a pattern element (`patternWidth`).
    pub pattern_width: f32,
    /// The height of a pattern element (`patternHeight`).
    pub pattern_height: f32,
    /// The angle of the pattern (`patternAngle`).
    pub pattern_angle: f32,
    /// The horizontal offset of the pattern (`patternOffsetX`).
    pub pattern_offset_x: f32,
    /// The vertical offset of the pattern (`patternOffsetY`).
    pub pattern_offset_y: f32,
    /// The pattern element (`patternGlyph`); it must be complete.
    pub pattern_glyph: Glyph,
    /// The rotation mode (`patternRotateMode`).
    pub pattern_rotate_mode: RotateMode,
    /// The fill mode (`patternFillMode`).
    pub pattern_fill_mode: PatternFillMode,
    /// An irregular pattern (`irregular`).
    pub irregular: bool,
    /// The irregularity in x, from 0 to 1 (`irregularVarX`).
    pub irregular_var_x: f32,
    /// The irregularity in y, from 0 to 1 (`irregularVarY`).
    pub irregular_var_y: f32,
    /// The minimum distance between elements (`irregularMinDist`).
    pub irregular_min_dist: f32,
}

/// The largest number of pixels of a pattern bitmap along a side (`MAX_PATTERN_SIZE`).
const MAX_PATTERN_SIZE: f32 = 80.0;
/// The smallest number of pixels of a pattern bitmap along a side (`MIN_PATTERN_SIZE`).
const MIN_PATTERN_SIZE: f32 = 10.0;

/// The definition of an area symbol (`AreaSymDef`).
#[derive(Debug)]
pub struct AreaSymDef {
    /// The common data.
    base: SymDefBase,
    /// The fill color, `None` for no fill (`fillColor`).
    fill_color: Option<Arc<SymColor>>,
    /// The border, `None` for none (`borderSymdef`).
    border_symdef: Option<Arc<LineSymDef>>,
    /// The hatchings (`hatchings`).
    hatchings: Vec<HatchInfo>,
    /// The pens of the hatchings, one for each (`hatchPens`).
    hatch_pens: Vec<GraphicsKey>,
    /// The patterns (`patterns`).
    patterns: Vec<PatternInfo>,
    /// The pattern brushes, by pattern index and color key (`patternBrushes`).
    pattern_brushes: Mutex<HashMap<(usize, GraphicsKey), GraphicsKey>>,
}

impl AreaSymDef {
    /// An area definition with a fill color and a border (`AreaSymDef(name, symbolId, color, borderSymdef)`).
    pub fn new(
        name: &str,
        symbol_id: &str,
        color: Option<Arc<SymColor>>,
        border_symdef: Option<Arc<LineSymDef>>,
    ) -> AreaSymDef {
        AreaSymDef {
            base: SymDefBase::new(name, symbol_id),
            fill_color: color,
            border_symdef,
            hatchings: Vec::new(),
            hatch_pens: Vec::new(),
            patterns: Vec::new(),
            pattern_brushes: Mutex::new(HashMap::new()),
        }
    }

    /// The fill color (`FillColor`).
    pub fn fill_color(&self) -> Option<&Arc<SymColor>> {
        self.fill_color.as_ref()
    }

    /// The border (`BorderSymdef`).
    pub fn border_symdef(&self) -> Option<&Arc<LineSymDef>> {
        self.border_symdef.as_ref()
    }

    /// Adds a hatching (`AddHatching`); an error once in a map.
    pub fn add_hatching(&mut self, hatch_info: HatchInfo) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.hatchings.push(hatch_info);
        self.hatch_pens.push(GraphicsKey::new());
        Ok(())
    }

    /// Whether there is a hatching (`HasHatching`).
    pub fn has_hatching(&self) -> bool {
        !self.hatchings.is_empty()
    }

    /// The hatchings (`GetHatchings`).
    pub fn get_hatchings(&self) -> &[HatchInfo] {
        &self.hatchings
    }

    /// Adds a pattern (`AddPattern`); an error once in a map or for an incomplete glyph.
    pub fn add_pattern(&mut self, pattern_info: PatternInfo) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        check_glyph(&pattern_info.pattern_glyph)?;
        self.patterns.push(pattern_info);
        Ok(())
    }

    /// Whether there is a pattern (`HasPattern`).
    pub fn has_pattern(&self) -> bool {
        !self.patterns.is_empty()
    }

    /// The patterns (`GetPatterns`).
    pub fn get_patterns(&self) -> &[PatternInfo] {
        &self.patterns
    }

    /// Creates the hatching pens that are not on the target yet (`CreatePensAndBrushes`).
    fn create_pens_and_brushes(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        for (hatch, &pen) in self.hatchings.iter().zip(&self.hatch_pens) {
            if !g.has_pen(pen)? {
                let brush = hatch.hatch_color.get_brush_key(g)?;
                g.create_pen_brush(pen, brush, hatch.hatch_width, LineCapMode::Flat, LineJoinMode::Miter, MITER_LIMIT)?;
            }
        }
        Ok(())
    }

    /// Draws the hatchings of a color inside the area, clipped to it (`DrawHatchings`).
    fn draw_hatchings(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        angle: f32,
        rotation_center: PointF,
        render_opts: &RenderOptions,
        color: &Arc<SymColor>,
    ) -> GraphicsResult<()> {
        // Precheck if any hatchings have the color before doing the expensive clip operation.
        if !self.hatchings.iter().any(|h| Arc::ptr_eq(&h.hatch_color, color)) {
            return Ok(());
        }

        // Set the clipping region to draw only inside the area.
        let clip_key = path.get_path_key(g)?;
        g.push_clip_path(clip_key)?;

        let mut result = Ok(());
        for (hatch, &pen) in self.hatchings.iter().zip(&self.hatch_pens) {
            if Arc::ptr_eq(&hatch.hatch_color, color) {
                result = AreaSymDef::draw_one_hatching(g, path, angle, rotation_center, render_opts, hatch, pen);
                if result.is_err() {
                    break;
                }
            }
        }

        let popped = g.pop_clip();
        result.and(popped)
    }

    /// Draws one hatching, rotated (`DrawOneHatching`).
    fn draw_one_hatching(
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        mut angle: f32,
        mut rotation_center: PointF,
        render_opts: &RenderOptions,
        hatch_info: &HatchInfo,
        hatch_pen: GraphicsKey,
    ) -> GraphicsResult<()> {
        if hatch_info.hatch_rotate_mode == RotateMode::Never {
            angle = 0.0;
            rotation_center = PointF::default();
        }

        // use a transform to rotate and then draw hatching.
        let mut matrix = Matrix::new();
        matrix.translate(rotation_center.x, rotation_center.y);
        matrix.rotate(angle);
        matrix.rotate(hatch_info.hatch_angle);
        g.push_transform(&matrix)?;

        let result = (|| -> GraphicsResult<()> {
            // Get the correct bounding rect, limited to the part of the area that can be visible.
            if let Some(area_bounds) =
                get_drawable_area_bounds(path, render_opts, hatch_info.hatch_spacing + hatch_info.hatch_width)
            {
                invert(&mut matrix)?;
                let bounding = bounds_of_transformed_rectangle(area_bounds, &matrix);
                symbol_helpers::draw_hatch_lines(
                    g,
                    hatch_pen,
                    hatch_info.hatch_spacing,
                    hatch_info.hatch_offset,
                    bounding,
                )?;
            }
            Ok(())
        })();

        // restore the transform
        let popped = g.pop_transform();
        result.and(popped)
    }

    /// Draws the patterns of a color (`DrawPatterns`): with a pattern brush when the options and the target
    /// allow it, otherwise glyph by glyph.
    fn draw_patterns(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        color: &Arc<SymColor>,
        angle: f32,
        rotation_center: PointF,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        for (i, pattern_info) in self.patterns.iter().enumerate() {
            let ignore_rotation = pattern_info.pattern_rotate_mode == RotateMode::Never;
            let (angle, rotation_center) =
                if ignore_rotation { (0.0, PointF::default()) } else { (angle, rotation_center) };

            if pattern_info.pattern_glyph.has_color(color) {
                // Faster to draw the pattern with a texture brush that has a bitmap of the pattern in it. Better
                // quality to do it all with glyph drawing. Choose based on the renderOptions.
                if render_opts.use_pattern_bitmaps
                    && g.supports_pattern_brushes()
                    && pattern_info.pattern_fill_mode == PatternFillMode::Clip
                    && !pattern_info.irregular
                    && !pattern_brush_too_pixelated(pattern_info, render_opts.min_resolution)
                {
                    self.create_pattern_brushes(i, render_opts.min_resolution, g)?;
                    self.draw_pattern_with_tex_brush(i, g, path, angle, rotation_center, color)?;
                } else {
                    draw_pattern(pattern_info, g, path, angle, rotation_center, color, render_opts)?;
                }
            }
        }
        Ok(())
    }

    /// Fills the area with the pattern brush of a pattern and a color (`DrawPatternWithTexBrush`).
    fn draw_pattern_with_tex_brush(
        &self,
        i_pattern: usize,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        angle: f32,
        rotation_center: PointF,
        color: &Arc<SymColor>,
    ) -> GraphicsResult<()> {
        let brush = lock(&self.pattern_brushes).get(&(i_pattern, color.graphics_key())).copied().ok_or_else(|| {
            GraphicsError::Argument("The pattern brush of this pattern and color was not created".to_string())
        })?;

        if angle != 0.0 {
            // Set the clipping region to draw only inside the area.
            let clip_key = path.get_path_key(g)?;
            g.push_clip_path(clip_key)?;

            // use a transform to rotate.
            let mut matrix = Matrix::new();
            matrix.translate(rotation_center.x, rotation_center.y);
            matrix.rotate(angle);
            g.push_transform(&matrix)?;

            let result = (|| -> GraphicsResult<()> {
                // Get the correct bounding rect.
                invert(&mut matrix)?;
                let bounding = bounds_of_transformed_rectangle(path.bounding_box(), &matrix);
                g.fill_rectangle(brush, bounding)
            })();

            // restore the clip region and the transform
            let popped = g.pop_transform();
            let clip_popped = g.pop_clip();
            result.and(popped).and(clip_popped)
        } else {
            path.fill(g, brush)
        }
    }

    /// Creates the pattern brushes of a pattern, one for each color of the map that the pattern glyph has
    /// (`CreatePatternBrushes`).
    fn create_pattern_brushes(
        &self,
        i_pattern: usize,
        pixel_size: f32,
        gt: &mut dyn GraphicsTarget,
    ) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        let pattern_info = &self.patterns[i_pattern];
        let (pw, ph) = (pattern_info.pattern_width, pattern_info.pattern_height);

        // Determine adjusted pixel size of the brush to create.
        let mut pixel_size = pixel_size;
        if pixel_size < pw / MAX_PATTERN_SIZE {
            pixel_size = pw / MAX_PATTERN_SIZE;
        }
        if pixel_size < ph / MAX_PATTERN_SIZE {
            pixel_size = ph / MAX_PATTERN_SIZE;
        }
        if pixel_size > pw / MIN_PATTERN_SIZE {
            pixel_size = pw / MIN_PATTERN_SIZE;
        }
        if pixel_size > ph / MIN_PATTERN_SIZE {
            pixel_size = ph / MIN_PATTERN_SIZE;
        }

        // Get size of bitmap to create with the image of the pattern.
        let width = f64::from(pw / pixel_size).round_ties_even() as f32;
        let height = f64::from(ph / pixel_size).round_ties_even() as f32;

        let bitmap_width = width as i32;
        let bitmap_height = (if pattern_info.offset_rows { height * 2.0 } else { height }) as i32;

        let render_opts =
            RenderOptions { min_resolution: pixel_size, use_pattern_bitmaps: false, ..RenderOptions::default() };

        for color in map.colors() {
            if !pattern_info.pattern_glyph.has_color(&color) {
                continue;
            }

            // Get (or create) the key of the pattern brush, under the lock: several render threads can draw the
            // same map at once.
            let brush_key_object = *lock(&self.pattern_brushes).entry((i_pattern, color.graphics_key())).or_default();

            if gt.has_brush(brush_key_object)? {
                continue;
            }

            // Calculate the brush box in rendering coordinates.
            let pattern_box = RectangleF::new(-pw / 2.0, -ph / 2.0, pw, ph);

            // Create the brush, with coordinates set up with (0,0) in center of the brush. The brush target is
            // dropped after FinishBrush, while the finished brush itself belongs to "gt".
            let brush_size = SizeF::new(pw, if pattern_info.offset_rows { ph * 2.0 } else { ph });
            let mut brush_target =
                gt.create_pattern_brush(brush_size, pattern_info.pattern_angle, bitmap_width, bitmap_height)?;

            // If the glyphPattern bounding box extend outside the brush box, then we need to render glyphPattern
            // more then once. This is calculated in both the vertical and horizontal directions.
            let mut m = Matrix::new();
            m.translate(pattern_info.pattern_offset_x, pattern_info.pattern_offset_y);
            m.rotate(-pattern_info.pattern_angle);
            let pattern_glyph_bounds = bounds_of_transformed_rectangle(glyph_bounds(&pattern_info.pattern_glyph), &m);

            let ceil = |value: f32| f64::from(value).ceil() as i32;
            let (mut row_start, mut row_end, mut col_start, mut col_end) = (0, 0, 0, 0);
            if pattern_box.top() > pattern_glyph_bounds.top() {
                row_start = -ceil((pattern_box.top() - pattern_glyph_bounds.top()) / ph);
            }
            if pattern_box.bottom() < pattern_glyph_bounds.bottom() {
                row_end = ceil((pattern_glyph_bounds.bottom() - pattern_box.bottom()) / ph);
            }
            if pattern_box.left() > pattern_glyph_bounds.left() {
                col_start = -ceil((pattern_box.left() - pattern_glyph_bounds.left()) / pw);
            }
            if pattern_box.right() < pattern_glyph_bounds.right() {
                col_end = ceil((pattern_glyph_bounds.right() - pattern_box.right()) / pw);
            }

            if pattern_info.offset_rows {
                row_start -= 1;
                row_end += 1;
                col_start -= 1;
            }

            // Draw the pattern into the bitmap
            for col in col_start..=col_end {
                for row in row_start..=row_end {
                    let mut matrix = Matrix::new();
                    matrix.translate(-col as f32 * pw, -row as f32 * ph);
                    matrix.translate(pattern_info.pattern_offset_x, pattern_info.pattern_offset_y);
                    if pattern_info.offset_rows && (row % 2) != 0 {
                        matrix.translate(-pw / 2.0, 0.0);
                    }
                    matrix.rotate(-pattern_info.pattern_angle);
                    brush_target.push_transform(&matrix)?;

                    pattern_info.pattern_glyph.draw(
                        &mut *brush_target,
                        PointF::new(0.0, 0.0),
                        0.0,
                        None,
                        None,
                        &color,
                        None,
                        &render_opts,
                    )?;

                    brush_target.pop_transform()?;
                }
            }

            // Get the brush
            brush_target.finish_brush(brush_key_object)?;
        }
        Ok(())
    }
}

/// The inversion of a matrix (`Matrix.Invert`); an error for a matrix with no inverse.
fn invert(matrix: &mut Matrix) -> GraphicsResult<()> {
    matrix.invert().map_err(|e| GraphicsError::InvalidOperation(e.message))
}

/// Whether a pattern brush would be too pixelated at a pixel size (`PatternBrushTooPixelated`).
fn pattern_brush_too_pixelated(pattern_info: &PatternInfo, pixel_size: f32) -> bool {
    (pixel_size < pattern_info.pattern_width / MAX_PATTERN_SIZE)
        || (pixel_size < pattern_info.pattern_height / MAX_PATTERN_SIZE)
}

/// The bounding box of the part of an area that can show in this drawing (`GetDrawableAreaBounds`): the bounding
/// box of the area, limited to the zone being drawn (`draw_rect`, set by `Map.Draw`) enlarged by a margin, so
/// that glyphs or lines that cross its edge are still drawn. Without a zone the whole bounding box is used.
/// `None` when no part of the area can show.
fn get_drawable_area_bounds(path: &SymPathWithHoles, render_opts: &RenderOptions, margin: f32) -> Option<RectangleF> {
    let bounds = path.bounding_box();
    if render_opts.draw_rect.is_empty() {
        return Some(bounds);
    }

    let mut limit = render_opts.draw_rect;
    limit.inflate(margin, margin);
    if !limit.intersects_with(bounds) {
        return None;
    }

    Some(RectangleF::intersect(bounds, limit))
}

/// Draws a pattern glyph by glyph, rotated, inside the area (`DrawPattern`).
fn draw_pattern(
    pattern_info: &PatternInfo,
    g: &mut dyn GraphicsTarget,
    path: &SymPathWithHoles,
    angle: f32,
    rotation_center: PointF,
    color: &Arc<SymColor>,
    render_opts: &RenderOptions,
) -> GraphicsResult<()> {
    let clip = pattern_info.pattern_fill_mode == PatternFillMode::Clip;
    // Set the clipping region to draw only inside the area.
    if clip {
        let clip_key = path.get_path_key(g)?;
        g.push_clip_path(clip_key)?;
    }

    // use a transform to rotate
    let mut matrix = Matrix::new();
    matrix.translate(rotation_center.x, rotation_center.y);
    matrix.rotate(angle);
    matrix.rotate(pattern_info.pattern_angle);
    matrix.translate(pattern_info.pattern_offset_x, pattern_info.pattern_offset_y);
    let pushed = g.push_transform(&matrix);

    let result = pushed.and_then(|()| {
        let inner = (|| -> GraphicsResult<()> {
            // Get the correct bounding rect, limited to the part of the area that can be visible. The pattern
            // grid is aligned to the origin (not to this rectangle), so limiting it does not move any glyph.
            let margin = 2.0 * dotnet_max_f32(pattern_info.pattern_width, pattern_info.pattern_height);
            if let Some(area_bounds) = get_drawable_area_bounds(path, render_opts, margin) {
                invert(&mut matrix)?;
                let bounding = bounds_of_transformed_rectangle(area_bounds, &matrix);

                // The transformed path is only used by the glyph filters (fill modes other than Clip).
                let transformed_path = if clip { None } else { Some(path.transform(&matrix)) };
                draw_pattern_rows(pattern_info, transformed_path.as_ref(), g, bounding, color, render_opts)?;
            }
            Ok(())
        })();
        // restore the transform
        inner.and(g.pop_transform())
    });

    // restore the clip region
    if clip { result.and(g.pop_clip()) } else { result }
}

/// Draws the rows of a pattern over a rectangle (`DrawPatternRows`). `transformed_path` is the area in the
/// coordinates of the pattern, for the fill modes other than clipping.
fn draw_pattern_rows(
    pattern_info: &PatternInfo,
    transformed_path: Option<&SymPathWithHoles>,
    g: &mut dyn GraphicsTarget,
    bounding_rect: RectangleF,
    color: &Arc<SymColor>,
    render_opts: &RenderOptions,
) -> GraphicsResult<()> {
    let (pw, ph) = (pattern_info.pattern_width, pattern_info.pattern_height);
    let pattern_glyph_bounds = bounds_of_rotated_rectangle(
        glyph_bounds(&pattern_info.pattern_glyph),
        PointF::new(0.0, 0.0),
        -pattern_info.pattern_angle,
    );
    let pattern_bounds = RectangleF::new(-pw / 2.0, -ph / 2.0, pw, ph);

    let top_line_count = f64::from((bounding_rect.top() - pattern_glyph_bounds.bottom() + pattern_bounds.bottom()) / ph)
        .round_ties_even() as i64;
    // A long times a float is a float in C#.
    let top_line = f64::from(top_line_count as f32 * ph);
    let bottom_line = (f64::from((bounding_rect.bottom() - pattern_glyph_bounds.top() + pattern_bounds.top()) / ph)
        .round_ties_even()
        + 0.5)
        * f64::from(ph);
    let left_line = f64::from((bounding_rect.left() - pattern_glyph_bounds.right() + pattern_bounds.right()) / pw)
        .round_ties_even()
        * f64::from(pw);
    let right_line = (f64::from((bounding_rect.right() - pattern_glyph_bounds.left() + pattern_bounds.left()) / pw)
        .round_ties_even()
        + 0.5)
        * f64::from(pw);
    let offset_left_line = left_line - f64::from(pw / 2.0);
    let offset_right_line = right_line + f64::from(pw / 2.0);
    let first_line_offset = (top_line_count & 1) != 0;

    let mut offset_this_line = pattern_info.offset_rows && first_line_offset;

    let completely_inside =
        |points: &[PointF], _center: PointF| transformed_path.is_some_and(|p| points.iter().all(|&pt| p.is_inside(pt)));
    let center_inside = |_points: &[PointF], center: PointF| transformed_path.is_some_and(|p| p.is_inside(center));
    let partially_inside =
        |points: &[PointF], _center: PointF| transformed_path.is_some_and(|p| points.iter().any(|&pt| p.is_inside(pt)));
    let filter: Option<GlyphPartFilter<'_>> = match pattern_info.pattern_fill_mode {
        PatternFillMode::Clip => None,
        PatternFillMode::CompletelyInside => Some(&completely_inside),
        PatternFillMode::CenterInside => Some(&center_inside),
        PatternFillMode::PartiallyInside => Some(&partially_inside),
    };

    let mut y = top_line;
    while y <= bottom_line {
        let (start, end) =
            if offset_this_line { (offset_left_line, offset_right_line) } else { (left_line, right_line) };
        let mut x = start;
        while x <= end {
            let location = handle_irregularity(pattern_info, x, y);
            pattern_info.pattern_glyph.draw(
                g,
                location,
                -pattern_info.pattern_angle,
                None,
                None,
                color,
                filter,
                render_opts,
            )?;
            x += f64::from(pw);
        }

        if pattern_info.offset_rows {
            offset_this_line = !offset_this_line;
        }
        y += f64::from(ph);
    }
    Ok(())
}

/// `Math.Round(value, 2)` of .NET (to even, through a multiplication by 100).
fn round2(value: f64) -> f64 {
    if value.abs() < 1e16 { (value * 100.0).round_ties_even() / 100.0 } else { value }
}

/// `Double.GetHashCode` of .NET: the two halves of the bits combined, 0 for both zeros and the same value for
/// all NaNs.
fn double_hash_code(value: f64) -> i32 {
    let mut bits = value.to_bits() as i64;
    if ((bits.wrapping_sub(1)) & 0x7FFF_FFFF_FFFF_FFFF) >= 0x7FF0_0000_0000_0000 {
        bits &= 0x7FF0_0000_0000_0000;
    }
    (bits as i32) ^ ((bits >> 32) as i32)
}

/// Moves a pattern location by a random amount when the pattern is irregular (`HandleIrregularity`). The
/// randomness is deterministic, seeded by the location, so that overlapping areas match.
fn handle_irregularity(pattern_info: &PatternInfo, x: f64, y: f64) -> PointF {
    if !pattern_info.irregular {
        return PointF::new(x as f32, y as f32);
    }

    // Irregularity is desired. Figure out the maximum displacement (either positive or negative) in each
    // direction. First get max displacements based on percentage.
    let (pw, ph) = (pattern_info.pattern_width, pattern_info.pattern_height);
    let radius = glyph_radius(&pattern_info.pattern_glyph);
    let mut max_x_displacement = f64::from(pw / 2.0 * pattern_info.irregular_var_x);
    let mut max_y_displacement = f64::from(ph / 2.0 * pattern_info.irregular_var_y);

    // Then, if the max displacement based on radius of pattern is smaller, use that.
    max_x_displacement = dotnet_min_f64(max_x_displacement, f64::from(pw / 2.0 - radius));
    max_y_displacement = dotnet_min_f64(max_y_displacement, f64::from(ph / 2.0 - radius));

    // Then, if the max displacement based on nearest distance is smaller, use that.
    max_x_displacement =
        dotnet_min_f64(max_x_displacement, max_x_displacement - f64::from(pattern_info.irregular_min_dist * 0.5));
    if pattern_info.offset_rows {
        max_y_displacement = dotnet_min_f64(
            max_y_displacement,
            f64::from((ph - (radius * 2.0 + pattern_info.irregular_min_dist) * 0.85) * 0.5),
        );
    } else {
        max_y_displacement =
            dotnet_min_f64(max_y_displacement, max_y_displacement - f64::from(pattern_info.irregular_min_dist * 0.5));
    }

    // But max displacement can't be smaller than zero.
    max_x_displacement = dotnet_max_f64(0.0, max_x_displacement);
    max_y_displacement = dotnet_max_f64(0.0, max_y_displacement);

    // Now get random displacement in X and Y from the max displacement. The randomness actually needs to be
    // deterministic according to the x and y location, so that if different areas overlap they achieve the same
    // randomness. We create a seed based on x and y.
    let mut seed: i32 = 17;
    seed = seed.wrapping_mul(23).wrapping_add(double_hash_code(round2(x)));
    seed = seed.wrapping_mul(23).wrapping_add(double_hash_code(round2(y)));
    let mut rand = DotNetRandom::new(seed);
    let x_displacement = (rand.next_double() * 2.0 - 1.0) * max_x_displacement;
    let y_displacement = (rand.next_double() * 2.0 - 1.0) * max_y_displacement;

    PointF::new((x + x_displacement) as f32, (y + y_displacement) as f32)
}

impl SymDef for AreaSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Sets the map and checks the colors (`SetMap`).
    fn set_map(&self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        let map_id = new_map.as_ref().map(|m| m.map_id());
        self.base.set_map(new_map)?;

        if let Some(map_id) = map_id {
            self.base.check_color(self.fill_color.as_ref())?;
            for hatch_info in &self.hatchings {
                self.base.check_color(Some(&hatch_info.hatch_color))?;
            }
            for pattern_info in &self.patterns {
                pattern_info.pattern_glyph.check_colors(map_id)?;
            }
        }
        Ok(())
    }

    /// Whether the fill, the border, a hatching or a pattern has the color (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        if color.is_special_layer() {
            return false;
        }

        if same_color(Some(color), self.fill_color.as_ref()) {
            return true;
        }

        if self.border_symdef.as_ref().is_some_and(|b| b.has_color(color)) {
            return true;
        }

        if self.hatchings.iter().any(|h| Arc::ptr_eq(&h.hatch_color, color)) {
            return true;
        }

        self.patterns.iter().any(|p| p.pattern_glyph.has_color(color))
    }

    /// The border (`DependsOnSymdef`).
    fn depends_on_symdef(&self) -> Option<SymDefHandle> {
        self.border_symdef.as_ref().map(|b| SymDefHandle::Line(Arc::clone(b) as Arc<dyn LineLikeSymDef>))
    }

    /// A copy with the colors and border of another map (`CopyToMap`). As in C#, the patterns are not copied
    /// (the C# code makes the new pattern infos but never adds them).
    fn copy_to_map(&self, map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        let new_border_symdef = match &self.border_symdef {
            None => None,
            Some(border) => match map.symdef_from_symbol_id(border.symbol_id()) {
                None => None,
                Some(SymDefHandle::Line(line)) => Some(
                    line.into_line_sym_def()
                        .ok_or_else(|| MapUsageException::new("The border of an area symbol must be a line symbol"))?,
                ),
                Some(other) => return Err(other.wrong_kind("border of an area")),
            },
        };
        let mut new_symdef =
            AreaSymDef::new(self.name(), self.symbol_id(), map_color(map, self.fill_color.as_ref()), new_border_symdef);

        for hatch_info in &self.hatchings {
            let new_hatch_info =
                HatchInfo { hatch_color: map_color_or_keep(map, &hatch_info.hatch_color), ..hatch_info.clone() };
            new_symdef.add_hatching(new_hatch_info)?;
        }

        Ok(SymDefHandle::Area(Arc::new(new_symdef)))
    }
}

impl AreaLikeSymDef for AreaSymDef {
    /// The definition itself (the cast `(AreaSymDef) symdef`).
    fn into_area_sym_def(self: Arc<Self>) -> Option<Arc<AreaSymDef>> {
        Some(self)
    }

    /// The highlight thickness of the border, 0 for none (`BorderHighlightThickness`).
    fn border_highlight_thickness(&self) -> f32 {
        self.border_symdef.as_ref().map_or(0.0, |b| b.highlight_thickness())
    }

    /// Whether the border has dashes (`HasDashes`).
    fn has_dashes(&self) -> bool {
        self.border_symdef.as_ref().is_some_and(|b| b.has_dashes())
    }

    /// The bounds of the border along the outside, or the bounding box of the path (`CalcBounds`).
    fn calc_bounds(&self, path: &SymPathWithHoles) -> RectangleF {
        match &self.border_symdef {
            Some(border) => border.calc_bounds(path.main_path()),
            None => path.bounding_box(),
        }
    }

    /// Draws one color: fill, hatchings, patterns, then the border of the outside and the holes (`Draw`).
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        color: &Arc<SymColor>,
        angle: f32,
        rotation_center: PointF,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.create_pens_and_brushes(g)?;

        if same_color(Some(color), self.fill_color.as_ref()) {
            let brush = color.get_brush_key(g)?;
            path.fill(g, brush)?;
        }

        if self.has_hatching() {
            self.draw_hatchings(g, path, angle, rotation_center, render_opts, color)?;
        }

        if self.has_pattern() {
            self.draw_patterns(g, path, color, angle, rotation_center, render_opts)?;
        }

        // Draw the border. The Draw routine on LineSymDef automatically takes into account the subpaths defined
        // by start/stop flags along the paths.
        if let Some(border) = &self.border_symdef
            && border.has_color(color)
        {
            // Draw main part of border.
            border.draw(g, path.main_path(), color, render_opts)?;

            // Draw the holes.
            if let Some(holes) = path.holes() {
                for hole in holes {
                    border.draw(g, hole, color, render_opts)?;
                }
            }
        }
        Ok(())
    }

    /// Highlights the area: the interior and the border highlight when the border is thick enough, otherwise the
    /// area highlight (`DrawHighlight`).
    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        if let Some(border) = &self.border_symdef
            && options.style == HighlightStyle::HighFidelity
            && border.highlight_thickness() > symbol_helpers::minimum_line_width(options)
        {
            // Just fill the interior, and highlight the border.
            symbol_helpers::fill_area_highlight(g, map.as_ref(), path, options)?;

            border.draw_highlight(g, path.main_path(), options)?;
            if let Some(holes) = path.holes() {
                for hole_path in holes {
                    border.draw_highlight(g, hole_path, options)?;
                }
            }
            Ok(())
        } else {
            symbol_helpers::draw_area_highlight(g, map.as_ref(), path, options)
        }
    }

    /// The bounding box when the border is highlighted, otherwise the area highlight bounds (`HighlightBounds`).
    fn highlight_bounds(
        &self,
        path: &SymPathWithHoles,
        bounding_box: RectangleF,
        options: &HighlightOptions,
    ) -> RectangleF {
        if options.style == HighlightStyle::HighFidelity
            && self
                .border_symdef
                .as_ref()
                .is_some_and(|b| b.highlight_thickness() > symbol_helpers::minimum_line_width(options))
        {
            bounding_box
        } else {
            symbol_helpers::area_highlight_bounds(path, options)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{double_hash_code, round2};

    /// The hash of doubles matches .NET: the halves of the bits combined; both zeros hash to 0.
    #[test]
    fn double_hash() {
        assert_eq!(double_hash_code(0.0), 0);
        assert_eq!(double_hash_code(-0.0), 0);
        // 1.0 = 0x3FF0000000000000: 0 ^ 0x3FF00000.
        assert_eq!(double_hash_code(1.0), 0x3FF0_0000);
        // -2.5 = 0xC004000000000000.
        assert_eq!(double_hash_code(-2.5), 0xC004_0000_u32 as i32);
        assert_eq!(round2(1.005), 1.0);
        assert_eq!(round2(2.125), 2.12);
    }
}
