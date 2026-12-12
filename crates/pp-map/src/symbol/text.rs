//! The text and bitmap symbols of `Symbol.cs` (batch 11b of phase 3, formerly batch 4b): [`LineTextSymbol`],
//! [`TextSymbol`], [`ImageTextSymbol`] and [`ImageBitmapSymbol`], the `ITextLikeSymbol` interface
//! ([`TextLikeSymbol`]) and `SymbolHelpers.FindClosestInsertionPoint` ([`find_closest_insertion_point`]).
//!
//! Differences from the C# classes:
//!
//! - `ITextLikeSymbol.Text` is [`TextLikeSymbol::text_lines`] and `CloneDetached(string[])` is
//!   [`TextLikeSymbol::clone_detached_with_text`];
//! - [`ImageTextSymbol`] takes the metrics of its font from the map of its definition, as C#, with the fallback
//!   of [`crate::sym_def::FallbackTextFaceMetrics`] when there are none (C# throws);
//! - [`ImageBitmapSymbol`] holds its bitmap as an `Arc` (shared by nothing else; `Dispose` is `Drop`, which C#
//!   leaves undone: "How does Dispose get called on this bitmap?");
//! - [`find_closest_insertion_point`] skips the columns that have no insertion point, where C# dereferences
//!   `null`.

use super::{
    HitTestResult, LineLikeSymbol, MapRef, RectLikeSymbol, Symbol, SymbolBase, SymbolHitOrder, SymbolId, no_map,
    symbol_helpers,
};
use crate::map::FileLoader;
use crate::render_options::{HighlightOptions, MapHitTestOptions, RenderOptions};
use crate::sym_def::{
    ImageSymDef, InsertionPointLocation, SymDef, SymDefHandle, TextBlock, TextCoord, TextSymDef,
    TextSymDefHorizAlignment, TextSymDefVertAlignment, WrapTextProperties, WrappedText, break_lines,
    break_unwrapped_lines, get_next_text_segment, map_face_metrics_or_fallback, next_text_element, utf16_len,
};
use crate::sym_path::{SymPath, SymPathWithHoles};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{
    Matrix, PointF, RectangleF, SizeF, angle, bounds_of_rotated_rectangle, distance_f, distance_from_line_segment,
    distance_from_rectangle, mid_point, move_distance, transform_angle, transform_distance, transform_point,
};
use pp_graphics::graphics_target::{
    BitmapScaling, GraphicsBitmap, GraphicsKey, GraphicsResult, GraphicsTarget, TextEffects, TextFaceMetrics,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use std::fmt;
use std::sync::Arc;

/// A symbol whose content is text (`ITextLikeSymbol`).
pub trait TextLikeSymbol: Symbol {
    /// The lines of the text, unwrapped (`Text`).
    fn text_lines(&self) -> Vec<String>;

    /// The three points of the insertion line at a coordinate of the unwrapped text, `None` outside the text
    /// (`FindInsertionPoint`).
    fn find_insertion_point(&self, text_coord: TextCoord) -> Option<InsertionPointLocation>;

    /// The coordinate of the text closest to a point (`FindClosestInsertionPoint`).
    fn find_closest_insertion_point(&self, point: PointF) -> TextCoord;

    /// A detached copy with another text (`CloneDetached(string[])`).
    fn clone_detached_with_text(&self, new_text: &[String]) -> Box<dyn TextLikeSymbol>;
}

/// The coordinate of the text of a symbol closest to a point: every insertion point is tried, which is slow but
/// simple, as in C# (`SymbolHelpers.FindClosestInsertionPoint`).
pub fn find_closest_insertion_point(symbol: &dyn TextLikeSymbol, point: PointF) -> TextCoord {
    let mut closest_distance = 1e20f64;
    let mut closest = TextCoord::default();
    for (line, text) in symbol.text_lines().iter().enumerate() {
        // The column can be just beyond the end of the line.
        for col in 0..=utf16_len(text) {
            let coord = TextCoord::new(line as i32, col);
            let Some(insertion_point) = symbol.find_insertion_point(coord) else { continue };
            let distance =
                f64::from(distance_from_line_segment(insertion_point.ascent, insertion_point.descent, point));
            if distance < closest_distance {
                closest_distance = distance;
                closest = coord;
            }
        }
    }
    closest
}

/// The text definition of a handle, or the error of a wrong kind.
fn text_def(handle: Option<&SymDefHandle>, current: &Arc<TextSymDef>) -> Result<Arc<TextSymDef>, MapUsageException> {
    match handle {
        None => Ok(Arc::clone(current)),
        Some(SymDefHandle::Text(d)) => Ok(Arc::clone(d)),
        Some(other) => Err(other.wrong_kind("text")),
    }
}

/// The image definition of a handle, or the error of a wrong kind.
fn image_def(handle: Option<&SymDefHandle>, current: &Arc<ImageSymDef>) -> Result<Arc<ImageSymDef>, MapUsageException> {
    match handle {
        None => Ok(Arc::clone(current)),
        Some(SymDefHandle::Image(d)) => Ok(Arc::clone(d)),
        Some(other) => Err(other.wrong_kind("image")),
    }
}

/// The highlight of a rectangle path: the dim fill and the boundary (`DrawAreaHighlight` of a path).
fn draw_rect_highlight(
    g: &mut dyn GraphicsTarget,
    base: &SymbolBase,
    path: SymPath,
    options: &HighlightOptions,
) -> GraphicsResult<()> {
    let map = base.require_map()?;
    symbol_helpers::draw_area_highlight(g, map.as_ref(), &SymPathWithHoles::new(path, None), options)
}

/// The corners, size and baseline point of a text box (`GetCornerPoints`): the four corners from the location,
/// in the direction of the alignment, rotated around the location.
fn corner_points(
    location: PointF,
    size: SizeF,
    rotation: f32,
    ascent: f32,
    align: TextSymDefHorizAlignment,
) -> ([PointF; 4], SizeF, PointF) {
    // Left and justified start at the location, right goes left from it, anything else (center, and the default
    // alignment of the definition, which C# also sends to its center branch) is centered.
    let (start, x1) = match align {
        TextSymDefHorizAlignment::Left | TextSymDefHorizAlignment::Justified => (location, location.x + size.width),
        TextSymDefHorizAlignment::Right => (location, location.x - size.width),
        _ => {
            let start = PointF::new(location.x - size.width / 2.0, location.y);
            (start, start.x + size.width)
        }
    };
    let mut pts = [
        start,
        PointF::new(x1, start.y),
        PointF::new(x1, start.y - size.height),
        PointF::new(start.x, start.y - size.height),
    ];
    let mut baseline = PointF::new(pts[0].x, pts[0].y - ascent);
    if rotation != 0.0 {
        let mut mat = Matrix::new();
        mat.rotate_at(rotation, location);
        for p in &mut pts {
            *p = mat.transform_point(*p);
        }
        baseline = mat.transform_point(baseline);
    }
    (pts, size, baseline)
}

// ---------------------------------------------------------------------------------------------------------------
// LineTextSymbol
// ---------------------------------------------------------------------------------------------------------------

/// A text along a line (`LineTextSymbol`).
#[derive(Debug)]
pub struct LineTextSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<TextSymDef>,
    /// The path.
    path: SymPath,
    /// The text.
    text: String,
    /// The horizontal alignment (`HorizontalAlignment`).
    horiz_alignment: TextSymDefHorizAlignment,
    /// The vertical alignment (`VerticalAlignment`).
    vert_alignment: TextSymDefVertAlignment,
}

impl LineTextSymbol {
    /// A line text symbol (`new LineTextSymbol(def, path, text, horizAlignment, vertAlignment)`).
    pub fn new(
        def: Arc<TextSymDef>,
        path: SymPath,
        text: String,
        horiz_alignment: TextSymDefHorizAlignment,
        vert_alignment: TextSymDefVertAlignment,
    ) -> LineTextSymbol {
        path.check_constructed();
        let bounds = def.calc_bounds_on_path(&path);
        LineTextSymbol { base: SymbolBase::new(bounds), def, path, text, horiz_alignment, vert_alignment }
    }

    /// The text (`Text`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text definition.
    pub fn text_def(&self) -> &Arc<TextSymDef> {
        &self.def
    }

    /// The horizontal alignment (`HorizontalAlignment`).
    pub fn horizontal_alignment(&self) -> TextSymDefHorizAlignment {
        self.horiz_alignment
    }

    /// The vertical alignment (`VerticalAlignment`).
    pub fn vertical_alignment(&self) -> TextSymDefVertAlignment {
        self.vert_alignment
    }
}

impl Symbol for LineTextSymbol {
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The text definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Text(Arc::clone(&self.def))
    }

    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounds of the path grown by the height of the font.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed path.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        Ok(Box::new(LineTextSymbol::new(
            text_def(new_symdef, &self.def)?,
            self.path.transform(transform),
            self.text.clone(),
            self.horiz_alignment,
            self.vert_alignment,
        )))
    }

    /// Hit tests the graphemes along the path.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance) = self.def.hit_test_text_on_path(
            &self.path,
            &self.text,
            point_test,
            distance_test,
            self.horiz_alignment,
            self.vert_alignment,
        );
        HitTestResult { hit, actual_distance, hole_index: -1 }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws the text along the path.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.def.draw_text_on_path(g, &self.path, &self.text, color, self.horiz_alignment, self.vert_alignment)
    }

    /// The line highlight of the path, 3 logical pixels wide.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        symbol_helpers::draw_line_highlight(
            g,
            map.as_ref(),
            &self.path,
            (options.logical_pixel_size * 3.0) as f32,
            LineJoinMode::Miter,
            LineCapMode::Flat,
            options,
        )
    }

    /// The bounds of the line highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::line_highlight_bounds(&self.path, (options.logical_pixel_size * 3.0) as f32, options)
    }

    /// `Text`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Text
    }

    /// The line text symbol itself.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_text_like(&self) -> Option<&dyn TextLikeSymbol> {
        Some(self)
    }
}

impl LineLikeSymbol for LineTextSymbol {
    fn path(&self) -> &SymPath {
        &self.path
    }

    /// A copy along another path.
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn LineLikeSymbol> {
        Box::new(LineTextSymbol::new(
            Arc::clone(&self.def),
            new_path.clone(),
            self.text.clone(),
            self.horiz_alignment,
            self.vert_alignment,
        ))
    }
}

impl TextLikeSymbol for LineTextSymbol {
    /// The text as a single line.
    fn text_lines(&self) -> Vec<String> {
        vec![self.text.clone()]
    }

    /// Only line 0 has insertion points.
    fn find_insertion_point(&self, text_coord: TextCoord) -> Option<InsertionPointLocation> {
        if text_coord.line != 0 {
            return None;
        }
        self.def.find_insertion_point_on_path(
            &self.path,
            &self.text,
            text_coord.col,
            self.horiz_alignment,
            self.vert_alignment,
        )
    }

    fn find_closest_insertion_point(&self, point: PointF) -> TextCoord {
        find_closest_insertion_point(self, point)
    }

    /// A copy with the first line of the new text.
    fn clone_detached_with_text(&self, new_text: &[String]) -> Box<dyn TextLikeSymbol> {
        Box::new(LineTextSymbol::new(
            Arc::clone(&self.def),
            self.path.clone(),
            new_text.first().cloned().unwrap_or_default(),
            self.horiz_alignment,
            self.vert_alignment,
        ))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// TextSymbol
// ---------------------------------------------------------------------------------------------------------------

/// A text at a point, or formatted in a box (`TextSymbol`).
#[derive(Debug)]
pub struct TextSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<TextSymDef>,
    /// The lines of text (`text`).
    text: Vec<String>,
    /// The text after wrapping, with the widths and the coordinate mapping.
    wrapped: WrappedText,
    /// The location (`location`).
    location: PointF,
    /// The size of the text (`size`).
    size: SizeF,
    /// The rotation in degrees (`rotation`).
    rotation: f32,
    /// The width of formatted text, 0 for unformatted text (`width`).
    width: f32,
    /// The horizontal alignment (`horizAlignment`).
    horiz_alignment: TextSymDefHorizAlignment,
    /// The vertical alignment (`vertAlignment`).
    vert_alignment: TextSymDefVertAlignment,
}

impl TextSymbol {
    /// A text symbol (`new TextSymbol(def, text, location, angle, width, horizAlignment, vertAlignment)`): the
    /// text is broken into lines, wrapped to `width` when it is positive, and the bounds are computed.
    pub fn new(
        def: Arc<TextSymDef>,
        text: Vec<String>,
        location: PointF,
        angle: f32,
        width: f32,
        horiz_alignment: TextSymDefHorizAlignment,
        vert_alignment: TextSymDefVertAlignment,
    ) -> TextSymbol {
        let wrapped = if width > 0.0 {
            def.break_lines(&text, width, horiz_alignment)
        } else {
            def.break_unwrapped_lines(&text, horiz_alignment)
        };
        let block = TextBlock {
            text: &wrapped.lines,
            line_widths: &wrapped.line_widths,
            location,
            angle,
            full_width: width,
            horiz_alignment,
            vert_alignment,
        };
        let (bounds, size) = def.calc_bounds(&block);
        TextSymbol {
            base: SymbolBase::new(bounds),
            def,
            text,
            wrapped,
            location,
            size,
            rotation: angle,
            width,
            horiz_alignment,
            vert_alignment,
        }
    }

    /// The block of wrapped text for the definition.
    fn block(&self) -> TextBlock<'_> {
        TextBlock {
            text: &self.wrapped.lines,
            line_widths: &self.wrapped.line_widths,
            location: self.location,
            angle: self.rotation,
            full_width: self.width,
            horiz_alignment: self.horiz_alignment,
            vert_alignment: self.vert_alignment,
        }
    }

    /// The lines of text (`Text`).
    pub fn text(&self) -> &[String] {
        &self.text
    }

    /// The text definition.
    pub fn text_def(&self) -> &Arc<TextSymDef> {
        &self.def
    }

    /// The lines after wrapping, with paragraph marks (`WrappedText`).
    pub fn wrapped_text(&self) -> &[String] {
        &self.wrapped.lines
    }

    /// The width of each wrapped line.
    pub fn wrapped_line_widths(&self) -> &[f32] {
        &self.wrapped.line_widths
    }

    /// Whether at least one line was wrapped (`DidWrapAtLeastOneLine`).
    pub fn did_wrap_at_least_one_line(&self) -> bool {
        self.wrapped.did_wrap_at_least_one_line
    }

    /// The location (`Location`).
    pub fn location(&self) -> PointF {
        self.location
    }

    /// The size of the text (`TextSize`).
    pub fn text_size(&self) -> SizeF {
        self.size
    }

    /// The rotation in degrees (`Rotation`).
    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    /// The width of formatted text, 0 for unformatted (`Width`).
    pub fn width(&self) -> f32 {
        self.width
    }

    /// The horizontal alignment (`HorizontalAlignment`).
    pub fn horizontal_alignment(&self) -> TextSymDefHorizAlignment {
        self.horiz_alignment
    }

    /// The vertical alignment (`VerticalAlignment`).
    pub fn vertical_alignment(&self) -> TextSymDefVertAlignment {
        self.vert_alignment
    }

    /// The four corners of the text, its size and the baseline point (`GetCornerPoints`).
    pub fn get_corner_points(&self) -> ([PointF; 4], SizeF, PointF) {
        corner_points(self.location, self.size, self.rotation, self.def.font_ascent(), self.def.font_alignment())
    }

    /// The highlight path (`GetHighlightPath`).
    fn highlight_path(&self) -> SymPath {
        self.def.get_highlight_path(&self.block())
    }

    /// A formatted copy in a rectangle path (`CloneDetachedFormatted`).
    fn clone_detached_formatted(&self, new_path: &SymPath) -> TextSymbol {
        let pts = new_path.points();
        let mut new_location = pts[3];
        let mut new_width = distance_f(pts[0], pts[1]);
        let new_rotation = angle(pts[0], pts[1]);
        // From unformatted to formatted, a little slop avoids a change of the wrapping by rounding errors.
        if self.width == 0.0 {
            new_width += 0.01;
        }
        new_location = move_distance(
            new_location,
            self.def.vert_offset(self.vert_alignment, &self.wrapped.lines),
            new_rotation - 90.0,
        );
        TextSymbol::new(
            Arc::clone(&self.def),
            self.text.clone(),
            new_location,
            new_rotation,
            new_width,
            self.horiz_alignment,
            self.vert_alignment,
        )
    }

    /// An unformatted copy in a rectangle path (`CloneDetachedUnformatted`).
    fn clone_detached_unformatted(&self, new_path: &SymPath) -> TextSymbol {
        let pts = new_path.points();
        let new_location = match self.def.font_alignment() {
            TextSymDefHorizAlignment::Right => pts[2],
            TextSymDefHorizAlignment::Center => mid_point(pts[2], pts[3]),
            _ => pts[3],
        };
        let new_rotation = angle(pts[0], pts[1]);
        let new_location = move_distance(
            new_location,
            self.def.vert_offset(self.vert_alignment, &self.wrapped.lines),
            new_rotation - 90.0,
        );
        TextSymbol::new(
            Arc::clone(&self.def),
            self.text.clone(),
            new_location,
            new_rotation,
            0.0,
            self.horiz_alignment,
            self.vert_alignment,
        )
    }
}

impl Symbol for TextSymbol {
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The text definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Text(Arc::clone(&self.def))
    }

    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounds of the text, framing and underline included.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed location, rotation and width.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        Ok(Box::new(TextSymbol::new(
            text_def(new_symdef, &self.def)?,
            self.text.clone(),
            transform_point(self.location, transform),
            transform_angle(self.rotation, transform),
            transform_distance(self.width, transform),
            self.horiz_alignment,
            self.vert_alignment,
        )))
    }

    /// Hit tests the lines of text.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance) = self.def.hit_test(&self.block(), point_test, distance_test);
        HitTestResult { hit, actual_distance, hole_index: -1 }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws the text.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.def.draw(g, &self.block(), color, render_opts)
    }

    /// The area highlight of the text rectangle.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        draw_rect_highlight(g, &self.base, self.highlight_path(), options)
    }

    /// The bounds of the area highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::area_highlight_bounds(&SymPathWithHoles::new(self.highlight_path(), None), options)
    }

    /// `Text`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Text
    }

    /// The text symbol itself.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_text_like(&self) -> Option<&dyn TextLikeSymbol> {
        Some(self)
    }
}

impl RectLikeSymbol for TextSymbol {
    /// The rectangle of the highlight.
    fn path(&self) -> SymPath {
        self.highlight_path()
    }

    /// True.
    fn can_rotate(&self) -> bool {
        true
    }

    /// A formatted copy in the rectangle, or an unformatted one when no line wraps.
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn RectLikeSymbol> {
        let formatted = self.clone_detached_formatted(new_path);
        if formatted.did_wrap_at_least_one_line() {
            Box::new(formatted)
        } else {
            Box::new(self.clone_detached_unformatted(new_path))
        }
    }
}

impl TextLikeSymbol for TextSymbol {
    fn text_lines(&self) -> Vec<String> {
        self.text.clone()
    }

    /// The coordinate is mapped to the wrapped text first.
    fn find_insertion_point(&self, text_coord: TextCoord) -> Option<InsertionPointLocation> {
        let line = usize::try_from(text_coord.line).ok().and_then(|l| self.text.get(l))?;
        if text_coord.col < 0 || text_coord.col > utf16_len(line) {
            return None;
        }
        let wrapped_coord = self.wrapped.coord_mapper.wrapped_from_unwrapped(text_coord);
        // At least one line is needed.
        let empty_lines = [String::new()];
        let empty_widths = [0.0f32];
        let (lines, widths): (&[String], &[f32]) = if self.wrapped.lines.is_empty() {
            (&empty_lines, &empty_widths)
        } else {
            (&self.wrapped.lines, &self.wrapped.line_widths)
        };
        let block = TextBlock { text: lines, line_widths: widths, ..self.block() };
        self.def.find_insertion_point(wrapped_coord, &block)
    }

    fn find_closest_insertion_point(&self, point: PointF) -> TextCoord {
        find_closest_insertion_point(self, point)
    }

    fn clone_detached_with_text(&self, new_text: &[String]) -> Box<dyn TextLikeSymbol> {
        Box::new(TextSymbol::new(
            Arc::clone(&self.def),
            new_text.to_vec(),
            self.location,
            self.rotation,
            self.width,
            self.horiz_alignment,
            self.vert_alignment,
        ))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// ImageTextSymbol
// ---------------------------------------------------------------------------------------------------------------

/// A text of the image or layout layer, with its own color and font (`ImageTextSymbol`).
#[derive(Debug)]
pub struct ImageTextSymbol {
    /// The common data; the symbol is its own brush key.
    base: SymbolBase,
    /// The key of the font (`this` as font key in C#).
    font_key: GraphicsKey,
    /// The definition.
    def: Arc<ImageSymDef>,
    /// The lines of text (`unwrappedText`).
    unwrapped_text: Vec<String>,
    /// The text after wrapping (no paragraph marks).
    wrapped: WrappedText,
    /// The color of the text, a real color (`textColor`).
    text_color: CmykColor,
    /// The location (`location`).
    location: PointF,
    /// The size of the text (`size`).
    size: SizeF,
    /// The rotation in degrees (`rotation`).
    rotation: f32,
    /// The width of formatted text, 0 for unformatted (`width`).
    width: f32,
    /// Whether the symbol is visible (`isVisible`).
    is_visible: bool,
    /// The sort order (`sortOrder`).
    sort_order: i32,
    /// The font name (`fontName`).
    font_name: String,
    /// The ascent of the font (`FontAscent`).
    font_ascent: f32,
    /// The descent of the font (`FontDescent`).
    font_descent: f32,
    /// The font size in mm (`FontSize`).
    font_size: f32,
    /// The distance between lines, 1.2 times the font size (`lineSpacing`).
    line_spacing: f32,
}

impl ImageTextSymbol {
    /// An image text symbol (`new ImageTextSymbol(def, text, textColor, fontName, fontSize, location, angle,
    /// width, isVisible, sortOrder)`): left aligned, wrapped to `width` when positive, no paragraph marks.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        def: Arc<ImageSymDef>,
        text: Vec<String>,
        text_color: CmykColor,
        font_name: &str,
        font_size: f32,
        location: PointF,
        angle: f32,
        width: f32,
        is_visible: bool,
        sort_order: i32,
    ) -> ImageTextSymbol {
        let metrics = Self::metrics_of(&def, font_name, font_size);
        let props = Self::wrap_properties(metrics.as_ref());
        let wrapped =
            if width > 0.0 { break_lines(&props, &text, width) } else { break_unwrapped_lines(&props, &text) };
        let mut symbol = ImageTextSymbol {
            base: SymbolBase::new(RectangleF::default()),
            font_key: GraphicsKey::new(),
            def,
            unwrapped_text: text,
            wrapped,
            text_color,
            location,
            size: SizeF::default(),
            rotation: angle,
            width,
            is_visible,
            sort_order,
            font_name: font_name.to_string(),
            font_ascent: metrics.ascent(),
            font_descent: metrics.descent(),
            font_size,
            line_spacing: font_size * 1.2,
        };
        symbol.calc_bounds();
        symbol
    }

    /// The metrics of the font, from the map of the definition.
    fn metrics_of(def: &ImageSymDef, font_name: &str, font_size: f32) -> Box<dyn TextFaceMetrics> {
        map_face_metrics_or_fallback(def.containing_map().as_ref(), font_name, font_size, TextEffects::REGULAR)
    }

    /// The wrapping properties of layout text.
    fn wrap_properties(metrics: &dyn TextFaceMetrics) -> WrapTextProperties<'_> {
        WrapTextProperties {
            text_face_metrics: metrics,
            tabs: None,
            char_spacing: 0.0,
            word_spacing: 1.0,
            font_align: TextSymDefHorizAlignment::Left,
            first_indent: 0.0,
            rest_indent: 0.0,
            add_paragraph_marks: false,
        }
    }

    /// The size of the text and its rectangle before the rotation.
    fn text_rect(&self) -> (RectangleF, SizeF) {
        let line_count = self.wrapped.lines.len() as i32;
        let height = self.font_ascent + self.font_descent + ((line_count - 1) as f32 * self.line_spacing);
        let mut full_width = 0.0f32;
        for &w in &self.wrapped.line_widths {
            if w > full_width {
                full_width = w;
            }
        }
        let size = SizeF::new(full_width, height);
        (RectangleF::new(self.location.x, self.location.y - size.height, size.width, size.height), size)
    }

    /// Computes the size and the bounding box (`CalcBounds`).
    fn calc_bounds(&mut self) {
        let (mut rect, size) = self.text_rect();
        self.size = size;
        if self.rotation != 0.0 {
            rect = bounds_of_rotated_rectangle(rect, self.location, self.rotation);
        }
        self.base.set_bounding_box(rect);
    }

    /// The highlight path (`GetHighlightPath`).
    pub fn get_highlight_path(&self) -> SymPath {
        let (rect, _) = self.text_rect();
        let mut path = SymPath::create_rectangle_path(rect);
        if self.rotation != 0.0 {
            let mut matrix = Matrix::new();
            matrix.rotate_at(self.rotation, self.location);
            path = path.transform(&matrix);
        }
        path
    }

    /// The matrix from the text coordinates (y down) to the map.
    fn text_matrix(&self) -> Matrix {
        let mut matrix = Matrix::new();
        matrix.translate(self.location.x, self.location.y);
        matrix.scale(1.0, -1.0);
        if self.rotation != 0.0 {
            matrix.rotate_at(-self.rotation, PointF::new(0.0, 0.0));
        }
        matrix
    }

    /// The lines of text (`Text`).
    pub fn text(&self) -> &[String] {
        &self.unwrapped_text
    }

    /// The lines after wrapping (`WrappedText`).
    pub fn wrapped_text(&self) -> &[String] {
        &self.wrapped.lines
    }

    /// The color of the text (`TextColor`).
    pub fn text_color(&self) -> CmykColor {
        self.text_color
    }

    /// The location (`Location`).
    pub fn location(&self) -> PointF {
        self.location
    }

    /// The size of the text (`TextSize`).
    pub fn text_size(&self) -> SizeF {
        self.size
    }

    /// The rotation (`Rotation`).
    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    /// The width (`Width`).
    pub fn width(&self) -> f32 {
        self.width
    }

    /// The font name (`FontName`).
    pub fn font_name(&self) -> &str {
        &self.font_name
    }

    /// The font size (`FontSize`).
    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    /// The ascent of the font (`FontAscent`).
    pub fn font_ascent(&self) -> f32 {
        self.font_ascent
    }

    /// The descent of the font (`FontDescent`).
    pub fn font_descent(&self) -> f32 {
        self.font_descent
    }

    /// Whether at least one line was wrapped (`DidWrapAtLeastOneLine`).
    pub fn did_wrap_at_least_one_line(&self) -> bool {
        self.wrapped.did_wrap_at_least_one_line
    }

    /// The four corners of the text, its size and the baseline point (`GetCornerPoints`).
    pub fn get_corner_points(&self) -> ([PointF; 4], SizeF, PointF) {
        corner_points(self.location, self.size, self.rotation, self.font_ascent, TextSymDefHorizAlignment::Left)
    }

    /// A copy with the same content at another place.
    fn with_place(&self, location: PointF, angle: f32, width: f32) -> ImageTextSymbol {
        ImageTextSymbol::new(
            Arc::clone(&self.def),
            self.unwrapped_text.clone(),
            self.text_color,
            &self.font_name,
            self.font_size,
            location,
            angle,
            width,
            self.is_visible,
            self.sort_order,
        )
    }
}

impl Symbol for ImageTextSymbol {
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The image or layout definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Image(Arc::clone(&self.def))
    }

    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed location, rotation and width.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        Ok(Box::new(ImageTextSymbol::new(
            image_def(new_symdef, &self.def)?,
            self.unwrapped_text.clone(),
            self.text_color,
            &self.font_name,
            self.font_size,
            transform_point(self.location, transform),
            transform_angle(self.rotation, transform),
            transform_distance(self.width, transform),
            self.is_visible,
            self.sort_order,
        )))
    }

    /// Hit tests each line as a rectangle of the height of the font.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let mut matrix = self.text_matrix();
        let _ = matrix.invert();
        let point_test = matrix.transform_point(point_test);
        let mut min_distance = f32::MAX;
        let mut pt = PointF::new(0.0, 0.0);
        for line_width in &self.wrapped.line_widths {
            let rect = RectangleF::new(pt.x, pt.y, *line_width, self.font_ascent + self.font_descent);
            let distance = distance_from_rectangle(rect, point_test);
            if distance < min_distance {
                min_distance = distance;
            }
            pt.y += self.line_spacing;
        }
        HitTestResult { hit: min_distance <= distance_test, actual_distance: min_distance, hole_index: -1 }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws the lines with a brush of the map-transformed text color, when the definition draws the color.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if !self.def.has_color(color) {
            return Ok(());
        }
        let brush = self.base.key();
        if !g.has_brush(brush)? {
            let map = self.base.map.as_ref().ok_or_else(no_map)?;
            g.create_solid_brush(brush, map.transform_color(self.text_color))?;
        }
        if !g.has_font(self.font_key)? {
            g.create_font(self.font_key, &self.font_name, self.font_size, TextEffects::REGULAR)?;
        }
        g.push_transform(&self.text_matrix())?;
        let mut result = Ok(());
        let mut pt = PointF::new(0.0, 0.0);
        for line in &self.wrapped.lines {
            result = g.draw_text(line, self.font_key, brush, pt);
            if result.is_err() {
                break;
            }
            pt.y += self.line_spacing;
        }
        let popped = g.pop_transform();
        result.and(popped)
    }

    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        draw_rect_highlight(g, &self.base, self.get_highlight_path(), options)
    }

    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::area_highlight_bounds(&SymPathWithHoles::new(self.get_highlight_path(), None), options)
    }

    /// `Text`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Text
    }

    fn is_visible(&self) -> bool {
        self.is_visible
    }

    fn sort_order(&self) -> i32 {
        self.sort_order
    }

    /// The image text symbol itself.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_text_like(&self) -> Option<&dyn TextLikeSymbol> {
        Some(self)
    }
}

impl RectLikeSymbol for ImageTextSymbol {
    fn path(&self) -> SymPath {
        self.get_highlight_path()
    }

    fn can_rotate(&self) -> bool {
        true
    }

    /// A formatted copy in the rectangle (`CloneDetachedFormatted`), or an unformatted one when no line wraps
    /// (`CloneDetachedUnformatted`).
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn RectLikeSymbol> {
        let pts = new_path.points();
        let new_rotation = angle(pts[0], pts[1]);
        let formatted = self.with_place(pts[3], new_rotation, distance_f(pts[0], pts[1]));
        if formatted.did_wrap_at_least_one_line() {
            Box::new(formatted)
        } else {
            Box::new(self.with_place(pts[3], new_rotation, 0.0))
        }
    }
}

impl TextLikeSymbol for ImageTextSymbol {
    fn text_lines(&self) -> Vec<String> {
        self.unwrapped_text.clone()
    }

    /// The coordinate is mapped to the wrapped text; spaces are measured as text, as in C#.
    fn find_insertion_point(&self, text_coord: TextCoord) -> Option<InsertionPointLocation> {
        let coord = self.wrapped.coord_mapper.wrapped_from_unwrapped(text_coord);
        let line = usize::try_from(coord.line).ok().and_then(|l| self.wrapped.lines.get(l))?;
        if coord.col < 0 || coord.col > utf16_len(line) {
            return None;
        }
        let metrics = Self::metrics_of(&self.def, &self.font_name, self.font_size);
        let matrix = self.text_matrix();
        let mut pt = PointF::new(0.0, 0.0);
        for _ in 0..coord.line {
            pt.y += self.line_spacing;
        }
        let (mut index, mut byte_index) = (0i32, 0usize);
        let mut by_graphemes = false;
        loop {
            if index >= coord.col {
                let mut insert = pt;
                let ascent = matrix.transform_point(insert);
                insert.y += self.font_ascent;
                let baseline = matrix.transform_point(insert);
                insert.y += self.font_descent;
                let descent = matrix.transform_point(insert);
                return Some(InsertionPointLocation { baseline, ascent, descent });
            }
            let rest = &line[byte_index..];
            let mut segment;
            if by_graphemes {
                segment = next_text_element(rest);
            } else {
                segment = get_next_text_segment(rest).unwrap_or("");
                if !segment.is_empty() && utf16_len(segment) > coord.col - index {
                    by_graphemes = true;
                    segment = next_text_element(rest);
                }
            }
            if segment.is_empty() {
                return None;
            }
            pt.x += metrics.get_text_width(segment);
            index += utf16_len(segment);
            byte_index += segment.len();
        }
    }

    fn find_closest_insertion_point(&self, point: PointF) -> TextCoord {
        find_closest_insertion_point(self, point)
    }

    fn clone_detached_with_text(&self, new_text: &[String]) -> Box<dyn TextLikeSymbol> {
        Box::new(ImageTextSymbol::new(
            Arc::clone(&self.def),
            new_text.to_vec(),
            self.text_color,
            &self.font_name,
            self.font_size,
            self.location,
            self.rotation,
            self.width,
            self.is_visible,
            self.sort_order,
        ))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// ImageBitmapSymbol
// ---------------------------------------------------------------------------------------------------------------

/// A bitmap of the layout layer (`ImageBitmapSymbol`): centered on its location, its size the pixel size times
/// the millimeters per pixel. The bitmap is loaded by the file loader when the symbol is created; a symbol whose
/// bitmap cannot be loaded is not visible (and its bounding box stays empty at the origin, as in C#).
pub struct ImageBitmapSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<ImageSymDef>,
    /// The location of the center (`location`).
    location: PointF,
    /// The bitmap file data, used instead of the file when present (`embeddedData`).
    embedded_data: Option<Vec<u8>>,
    /// The loader of the bitmap (`fileLoader`).
    file_loader: Option<Arc<dyn FileLoader>>,
    /// The file name (`fileName`).
    file_name: Option<String>,
    /// The horizontal size of a pixel in mm (`mmPerPixX`).
    mm_per_pix_x: f32,
    /// The vertical size of a pixel in mm (`mmPerPixY`).
    mm_per_pix_y: f32,
    /// The rotation around the center in degrees, counterclockwise (not in the C#: the turned images of the
    /// event).
    angle: f32,
    /// The bitmap (`bitmap`).
    bitmap: Option<Arc<dyn GraphicsBitmap>>,
    /// Whether the symbol is visible (`isVisible`).
    is_visible: bool,
    /// The sort order (`sortOrder`).
    sort_order: i32,
}

impl fmt::Debug for ImageBitmapSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageBitmapSymbol")
            .field("base", &self.base)
            .field("location", &self.location)
            .field("file_name", &self.file_name)
            .field("embedded_data", &self.embedded_data.as_ref().map(Vec::len))
            .field("mm_per_pix_x", &self.mm_per_pix_x)
            .field("mm_per_pix_y", &self.mm_per_pix_y)
            .field("angle", &self.angle)
            .field("bitmap", &self.bitmap.as_ref().map(|b| (b.pixel_width(), b.pixel_height())))
            .field("is_visible", &self.is_visible)
            .field("sort_order", &self.sort_order)
            .finish()
    }
}

impl ImageBitmapSymbol {
    /// A bitmap symbol (`new ImageBitmapSymbol(def, fileName, location, mmPerPixX, mmPerPixY, embeddedData,
    /// isVisible, sortOrder, fileLoader)`): a visible symbol loads its bitmap (from the embedded data, else from
    /// the file) and becomes invisible when that fails.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        def: Arc<ImageSymDef>,
        file_name: Option<String>,
        location: PointF,
        mm_per_pix_x: f32,
        mm_per_pix_y: f32,
        embedded_data: Option<Vec<u8>>,
        is_visible: bool,
        sort_order: i32,
        file_loader: Option<Arc<dyn FileLoader>>,
    ) -> ImageBitmapSymbol {
        let mut symbol = ImageBitmapSymbol {
            base: SymbolBase::new(RectangleF::default()),
            def,
            location,
            embedded_data,
            file_loader,
            file_name,
            mm_per_pix_x,
            mm_per_pix_y,
            angle: 0.0,
            bitmap: None,
            is_visible,
            sort_order,
        };
        if is_visible {
            let bitmap = match (&symbol.embedded_data, &symbol.file_loader, &symbol.file_name) {
                (Some(data), Some(loader), _) => loader.load_bitmap_from_data(data),
                (None, Some(loader), Some(name)) => loader.load_bitmap(name, false),
                _ => None,
            };
            match bitmap {
                Some(bitmap) => {
                    let width = f64::from(bitmap.pixel_width()) * f64::from(mm_per_pix_x);
                    let height = f64::from(bitmap.pixel_height()) * f64::from(mm_per_pix_y);
                    symbol.base.set_bounding_box(RectangleF::new(
                        (f64::from(location.x) - width / 2.0) as f32,
                        (f64::from(location.y) - height / 2.0) as f32,
                        width as f32,
                        height as f32,
                    ));
                    symbol.bitmap = Some(Arc::from(bitmap));
                }
                None => symbol.is_visible = false,
            }
        }
        symbol
    }

    /// The location of the center (`Location`).
    pub fn location(&self) -> PointF {
        self.location
    }

    /// The same symbol turned around its center by an angle in degrees, counterclockwise (not in the C#).
    pub fn with_angle(mut self, angle: f32) -> ImageBitmapSymbol {
        self.angle = angle;
        if self.bitmap.is_some() && self.is_visible {
            let bounds = self.rect_path().bounding_box();
            self.base.set_bounding_box(bounds);
        }
        self
    }

    /// The rotation around the center in degrees, counterclockwise.
    pub fn angle(&self) -> f32 {
        self.angle
    }

    /// The rectangle of the bitmap before the rotation.
    fn unrotated_rect(&self) -> RectangleF {
        let Some(bitmap) = &self.bitmap else { return self.base.bounding_box() };
        let width = f64::from(bitmap.pixel_width()) * f64::from(self.mm_per_pix_x);
        let height = f64::from(bitmap.pixel_height()) * f64::from(self.mm_per_pix_y);
        RectangleF::new(
            (f64::from(self.location.x) - width / 2.0) as f32,
            (f64::from(self.location.y) - height / 2.0) as f32,
            width as f32,
            height as f32,
        )
    }

    /// The embedded bitmap file (`EmbeddedData`).
    pub fn embedded_data(&self) -> Option<&[u8]> {
        self.embedded_data.as_deref()
    }

    /// The file name (`FileName`).
    pub fn file_name(&self) -> Option<&str> {
        self.file_name.as_deref()
    }

    /// The horizontal size of a pixel in mm (`MmPerPixX`).
    pub fn mm_per_pix_x(&self) -> f32 {
        self.mm_per_pix_x
    }

    /// The vertical size of a pixel in mm (`MmPerPixY`).
    pub fn mm_per_pix_y(&self) -> f32 {
        self.mm_per_pix_y
    }

    /// The loaded bitmap, `None` when it could not be loaded or the symbol is not visible.
    pub fn bitmap(&self) -> Option<&dyn GraphicsBitmap> {
        self.bitmap.as_deref()
    }

    /// The rectangle path of the bitmap, turned by its angle.
    fn rect_path(&self) -> SymPath {
        let path = SymPath::create_rectangle_path(self.unrotated_rect());
        if self.angle == 0.0 {
            return path;
        }
        let mut rotation = Matrix::new();
        rotation.rotate_at(self.angle, self.location);
        path.transform(&rotation)
    }

    /// A copy with another definition, location and pixel size.
    fn with(&self, def: Arc<ImageSymDef>, location: PointF, mm_x: f32, mm_y: f32) -> ImageBitmapSymbol {
        self.with_unturned(def, location, mm_x, mm_y).with_angle(self.angle)
    }

    /// A copy with another definition, location and pixel size, not turned.
    fn with_unturned(&self, def: Arc<ImageSymDef>, location: PointF, mm_x: f32, mm_y: f32) -> ImageBitmapSymbol {
        ImageBitmapSymbol::new(
            def,
            self.file_name.clone(),
            location,
            mm_x,
            mm_y,
            self.embedded_data.clone(),
            self.is_visible,
            self.sort_order,
            self.file_loader.clone(),
        )
    }
}

impl Symbol for ImageBitmapSymbol {
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The layout definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Image(Arc::clone(&self.def))
    }

    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed location and pixel size (the bitmap is loaded again).
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        Ok(Box::new(
            self.with_unturned(
                image_def(new_symdef, &self.def)?,
                transform_point(self.location, transform),
                transform_distance(self.mm_per_pix_x, transform),
                transform_distance(self.mm_per_pix_y, transform),
            )
            .with_angle(transform_angle(self.angle, transform)),
        ))
    }

    /// Hit tests the rectangle of the bitmap as an area.
    fn hit_test(&self, point_test: PointF, distance_test: f32, options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance, hole_index) = symbol_helpers::hit_test_area(
            &SymPathWithHoles::new(self.rect_path(), None),
            point_test,
            distance_test,
            options,
        );
        HitTestResult { hit, actual_distance, hole_index }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws the bitmap in its rectangle, flipped so that it is the right way around, when the definition draws
    /// the color.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        let Some(bitmap) = &self.bitmap else { return Ok(()) };
        if !self.is_visible || !self.def.has_color(color) {
            return Ok(());
        }
        let mut matrix = Matrix::new();
        matrix.translate(self.location.x, self.location.y);
        if self.angle != 0.0 {
            matrix.rotate(self.angle);
        }
        matrix.scale(1.0, -1.0);
        matrix.translate(-self.location.x, -self.location.y);
        g.push_transform(&matrix)?;
        let result = g.draw_bitmap(bitmap.as_ref(), self.unrotated_rect(), BitmapScaling::HighQuality);
        let popped = g.pop_transform();
        result.and(popped)
    }

    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        draw_rect_highlight(g, &self.base, self.rect_path(), options)
    }

    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::area_highlight_bounds(&SymPathWithHoles::new(self.rect_path(), None), options)
    }

    /// `Bitmap`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Bitmap
    }

    fn is_visible(&self) -> bool {
        self.is_visible
    }

    fn sort_order(&self) -> i32 {
        self.sort_order
    }

    /// The bitmap symbol itself.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

impl RectLikeSymbol for ImageBitmapSymbol {
    /// The rectangle of the bitmap; an empty one at the location when it is not visible.
    fn path(&self) -> SymPath {
        if self.is_visible {
            self.rect_path()
        } else {
            SymPath::create_rectangle_path(RectangleF::new(self.location.x, self.location.y, 0.0, 0.0))
        }
    }

    /// False.
    fn can_rotate(&self) -> bool {
        false
    }

    /// A copy that fills the rectangle (the same copy when it is not visible).
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn RectLikeSymbol> {
        match (&self.bitmap, self.is_visible) {
            (Some(bitmap), true) => {
                let pts = new_path.points();
                let new_location = mid_point(pts[0], pts[2]);
                let width = distance_f(pts[0], pts[1]);
                let height = distance_f(pts[1], pts[2]);
                let mm_x = width / bitmap.pixel_width() as f32;
                let mm_y = height / bitmap.pixel_height() as f32;
                Box::new(self.with(Arc::clone(&self.def), new_location, mm_x, mm_y))
            }
            _ => Box::new(self.with(Arc::clone(&self.def), self.location, self.mm_per_pix_x, self.mm_per_pix_y)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sym_def::{Framing, FramingStyle, PreferredSymbolKind, TextFont};
    use pp_graphics::sym_color::SymLayer;

    /// A text definition in no map (so with the fallback metrics: zero ascent, descent and widths).
    fn text_def(alignment: TextSymDefHorizAlignment, framing: Option<Framing>) -> Arc<TextSymDef> {
        let mut def = TextSymDef::new("Text", "1.0", PreferredSymbolKind::NormalText, None);
        def.set_font(TextFont {
            font_name: "Arial".to_string(),
            font_size: 2.0,
            line_spacing: 3.0,
            word_spacing: 1.0,
            font_alignment: alignment,
            ..TextFont::default()
        })
        .unwrap();
        if let Some(framing) = framing {
            def.set_framing(framing).unwrap();
        }
        Arc::new(def)
    }

    #[test]
    fn text_bounds_follow_lines_and_alignment_with_fallback_metrics() {
        let lines = vec!["abc".to_string(), "de".to_string()];
        let def = text_def(TextSymDefHorizAlignment::Default, None);
        let sym = TextSymbol::new(
            Arc::clone(&def),
            lines.clone(),
            PointF::new(10.0, 20.0),
            0.0,
            0.0,
            TextSymDefHorizAlignment::Default,
            TextSymDefVertAlignment::Default,
        );
        // Two lines and a paragraph mark: height = 0 + 0 + 1 * 3 (line spacing) + 1 * 0 (paragraph spacing).
        assert_eq!(sym.wrapped_text().len(), 3);
        assert_eq!(sym.bounding_box(), RectangleF::new(10.0, 17.0, 0.0, 3.0));
        assert!(!sym.did_wrap_at_least_one_line());

        let centered = TextSymbol::new(
            text_def(TextSymDefHorizAlignment::Center, None),
            lines,
            PointF::new(10.0, 20.0),
            0.0,
            8.0,
            TextSymDefHorizAlignment::Default,
            TextSymDefVertAlignment::Default,
        );
        assert_eq!(centered.bounding_box(), RectangleF::new(6.0, 17.0, 8.0, 3.0));
        assert_eq!(centered.text_lines(), vec!["abc".to_string(), "de".to_string()]);
    }

    #[test]
    fn line_text_bounds_grow_by_the_framing() {
        let framing = Framing { framing_style: FramingStyle::Line, line_width: 0.5, ..Framing::default() };
        let path = SymPath::new(&[PointF::new(0.0, 0.0), PointF::new(10.0, 0.0)]).unwrap();
        let sym = LineTextSymbol::new(
            text_def(TextSymDefHorizAlignment::Left, Some(framing)),
            path,
            "abc".to_string(),
            TextSymDefHorizAlignment::Default,
            TextSymDefVertAlignment::Default,
        );
        assert_eq!(sym.bounding_box(), RectangleF::new(-0.5, -0.5, 11.0, 1.0));
        assert!(sym.find_insertion_point(TextCoord::new(1, 0)).is_none());
    }

    #[test]
    fn bitmap_without_loader_is_invisible_with_an_empty_box() {
        let def = Arc::new(ImageSymDef::new(SymLayer::Layout));
        let sym = ImageBitmapSymbol::new(
            def,
            Some("missing.png".to_string()),
            PointF::new(5.0, 5.0),
            0.1,
            0.1,
            None,
            true,
            3,
            None,
        );
        assert!(!sym.is_visible());
        assert_eq!(sym.bounding_box(), RectangleF::default());
        assert_eq!(sym.sort_order(), 3);
        assert_eq!(sym.hit_order(), SymbolHitOrder::Bitmap);
        assert_eq!(RectLikeSymbol::path(&sym).points()[0], PointF::new(5.0, 5.0));
    }
}
