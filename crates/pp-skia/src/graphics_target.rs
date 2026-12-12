//! `Skia_GraphicsTarget`, its pattern brush target (`Skia_BrushTarget`), `Skia_BitmapGraphicsTarget` and
//! `SkiaColorConverter` of `Map_SkiaStd/SkiaGraphicsTarget.cs`.
//!
//! Mapping of the C# types:
//!
//! - `Skia_GraphicsTarget(SKCanvas canvas, bool ownCanvas, ...)` is [`SkiaGraphicsTarget`]: a canvas the caller
//!   owns is borrowed ([`SkiaGraphicsTarget::new`], `ownCanvas` false); a canvas the target owns comes with its
//!   raster surface ([`SkiaGraphicsTarget::from_surface`], `ownCanvas` true). Dropping the target is `Dispose`.
//! - `Skia_BrushTarget` (a private subclass) is [`SkiaBrushTarget`]; it shares the brush table of the target that
//!   created it, where `FinishBrush` puts the new brush.
//! - `Skia_BitmapGraphicsTarget` is [`SkiaBitmapGraphicsTarget`]. It draws on a raster surface of the size and
//!   pixel format of its bitmap. See [`SkiaBitmapGraphicsTarget`] for the one deliberate deviation (when the
//!   drawing becomes visible in a shared bitmap).
//!
//! Text (`CreateFont`, `DrawText`, `DrawTextOutline`, batch 11a): the fonts are [`SkiaFont`]s, and the text is
//! shaped and drawn by their [`crate::text::EnhancedTypeface`] (see [`crate::text`]).

use crate::bitmap::{SkiaBitmap, image_of_bitmap, new_storage, raster_info};
use crate::text::SkiaFont;
use pp_graphics::cmyk_color::{CmykColor, to_color};
use pp_graphics::color::Color;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::{PointF, RectangleF, SizeF, rectangle_from_center_size};
use pp_graphics::graphics_target::{
    BitmapGraphicsTarget, BitmapScaling, BlendMode, BrushTarget, ColorConverter, GraphicsBitmap, GraphicsError,
    GraphicsKey, GraphicsPathPart, GraphicsPathPartKind, GraphicsResult, GraphicsTarget, TextEffects,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::matrix::Matrix;
use skia_safe as sk;
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::paint::{Cap, Join, Style};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, PoisonError, RwLock};

/// The converter of CMYK colors that the Skia back end uses by default (`SkiaColorConverter`): the conversion of
/// `ColorConverter.ToColor` ([`to_color`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaColorConverter;

impl ColorConverter for SkiaColorConverter {
    /// `ColorConverter.ToColor(cmykColor)`.
    fn to_color(&self, cmyk_color: CmykColor) -> Color {
        to_color(&cmyk_color)
    }
}

/// `GetSkMatrix`: the six elements of a [`Matrix`] as a Skia matrix (`ScaleX` = m11, `SkewY` = m12, `SkewX` =
/// m21, `ScaleY` = m22, `TransX` and `TransY` the offsets).
pub fn sk_matrix(source: &Matrix) -> sk::Matrix {
    let e = source.elements();
    sk::Matrix::new_all(e[0], e[2], e[4], e[1], e[3], e[5], 0.0, 0.0, 1.0)
}

/// `GetSKRect`: a rectangle as a Skia rectangle (left, top, right, bottom).
pub fn sk_rect(rect: RectangleF) -> sk::Rect {
    sk::Rect::from_ltrb(rect.left(), rect.top(), rect.right(), rect.bottom())
}

/// The Skia fill type of an area fill mode (`Alternate` is even-odd).
fn fill_type(winding_mode: AreaFillMode) -> sk::PathFillType {
    match winding_mode {
        AreaFillMode::Alternate => sk::PathFillType::EvenOdd,
        AreaFillMode::Winding => sk::PathFillType::Winding,
    }
}

/// `GetPath`: builds a Skia path from path parts. A part with too few points is the `IndexOutOfRangeException`
/// of the C# code, returned as [`GraphicsError::Argument`].
pub fn build_path(parts: &[GraphicsPathPart], winding_mode: AreaFillMode) -> GraphicsResult<sk::Path> {
    let mut builder = sk::PathBuilder::new_with_fill_type(fill_type(winding_mode));
    for part in parts {
        match part.kind {
            GraphicsPathPartKind::Start => {
                let p = part.points.first().ok_or_else(|| bad_part("a Start part has no point"))?;
                builder.move_to((p.x, p.y));
            }
            GraphicsPathPartKind::Lines => {
                for p in &part.points {
                    builder.line_to((p.x, p.y));
                }
            }
            GraphicsPathPartKind::Beziers => {
                if part.points.len() % 3 != 0 {
                    return Err(bad_part("the points of a Beziers part are not a multiple of 3"));
                }
                for c in part.points.as_chunks::<3>().0 {
                    builder.cubic_to((c[0].x, c[0].y), (c[1].x, c[1].y), (c[2].x, c[2].y));
                }
            }
            GraphicsPathPartKind::Close => {
                builder.close();
            }
        }
    }
    Ok(builder.detach())
}

/// The error of a malformed path part.
fn bad_part(message: &str) -> GraphicsError {
    GraphicsError::Argument(format!("Index was outside the bounds of the array: {message}"))
}

/// A polygon or polyline as a path (`DrawPolygon`, `DrawPolyline`, `FillPolygon`); `pts[0]` of an empty array is
/// an error in C#.
fn polygon_path(pts: &[PointF], close: bool, winding_mode: AreaFillMode) -> GraphicsResult<sk::Path> {
    let first = pts.first().ok_or_else(|| bad_part("the polygon has no point"))?;
    let mut builder = sk::PathBuilder::new_with_fill_type(fill_type(winding_mode));
    builder.move_to((first.x, first.y));
    for p in &pts[1..] {
        builder.line_to((p.x, p.y));
    }
    if close {
        builder.close();
    }
    Ok(builder.detach())
}

/// The sampling options of a scaling mode (`DrawBitmapPart`).
pub fn sampling_options(scaling_mode: BitmapScaling) -> sk::SamplingOptions {
    match scaling_mode {
        BitmapScaling::NearestNeighbor => sk::SamplingOptions::from(sk::FilterMode::Nearest),
        BitmapScaling::MediumQuality => sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Nearest),
        BitmapScaling::HighQuality => sk::SamplingOptions::from(sk::CubicResampler { b: 1.0 / 3.0, c: 1.0 / 3.0 }),
    }
}

/// The brush table, shared between a target and the pattern brush targets it creates (`brushMap`).
type SharedPaints = Rc<RefCell<HashMap<GraphicsKey, sk::Paint>>>;

/// Where a target draws: a canvas that the caller owns, or the canvas of a surface that the target owns.
enum CanvasSource<'a> {
    /// A borrowed canvas (`ownCanvas` false).
    Borrowed(&'a sk::Canvas),
    /// A surface and its canvas, owned (`ownCanvas` true).
    Owned(sk::Surface),
    /// The canvas was released (`canvas = null` after `FinishBrush`).
    Disposed,
}

/// The canvas of a source; an error once it was released (the `NullReferenceException` of C#).
fn canvas_of<'s>(source: &'s mut CanvasSource<'_>) -> GraphicsResult<&'s sk::Canvas> {
    match source {
        CanvasSource::Borrowed(canvas) => Ok(canvas),
        CanvasSource::Owned(surface) => Ok(surface.canvas()),
        CanvasSource::Disposed => Err(GraphicsError::ObjectDisposed("SKCanvas".to_string())),
    }
}

/// A graphics target that draws on a Skia canvas (`Skia_GraphicsTarget`).
pub struct SkiaGraphicsTarget<'a> {
    /// The canvas (`canvas`, `ownCanvas`).
    canvas: CanvasSource<'a>,
    /// Converts CMYK colors to display colors (`colorConverter`).
    color_converter: Arc<dyn ColorConverter>,
    /// The color intensity, 1 is full intensity (`intensity`).
    intensity: f32,
    /// The pens (`penMap`).
    pens: HashMap<GraphicsKey, sk::Paint>,
    /// The brushes, shared with the pattern brush targets (`brushMap`).
    brushes: SharedPaints,
    /// The fonts (`fontMap`).
    fonts: HashMap<GraphicsKey, SkiaFont>,
    /// The paths (`pathMap`).
    paths: HashMap<GraphicsKey, sk::Path>,
    /// The saved anti-aliasing modes (`antiAliasStack`).
    anti_alias_stack: Vec<bool>,
    /// The saved blend modes (`blendModeStack`).
    blend_mode_stack: Vec<sk::BlendMode>,
    /// The anti-aliasing mode (`antiAlias`).
    anti_alias: bool,
    /// The blend mode (`blendMode`), `SrcOver` by default.
    blend_mode: sk::BlendMode,
    /// Anti-aliased paths are filled as Skia m119 fills small paths (decision D28, see
    /// [`SkiaGraphicsTarget::set_legacy_supersampling`]).
    legacy_supersampling: bool,
}

impl<'a> SkiaGraphicsTarget<'a> {
    /// A target that draws on a canvas the caller owns (`new Skia_GraphicsTarget(canvas, false, colorConverter,
    /// intensity)`); `None` uses [`SkiaColorConverter`].
    pub fn new(
        canvas: &'a sk::Canvas,
        color_converter: Option<Arc<dyn ColorConverter>>,
        intensity: f32,
    ) -> SkiaGraphicsTarget<'a> {
        SkiaGraphicsTarget::with_source(CanvasSource::Borrowed(canvas), color_converter, intensity)
    }

    /// A target with a canvas source.
    fn with_source(
        canvas: CanvasSource<'a>,
        color_converter: Option<Arc<dyn ColorConverter>>,
        intensity: f32,
    ) -> SkiaGraphicsTarget<'a> {
        SkiaGraphicsTarget {
            canvas,
            color_converter: color_converter.unwrap_or_else(|| Arc::new(SkiaColorConverter)),
            intensity,
            pens: HashMap::new(),
            brushes: Rc::new(RefCell::new(HashMap::new())),
            fonts: HashMap::new(),
            paths: HashMap::new(),
            anti_alias_stack: Vec::new(),
            blend_mode_stack: Vec::new(),
            anti_alias: false,
            blend_mode: sk::BlendMode::SrcOver,
            legacy_supersampling: false,
        }
    }

    /// The canvas, `None` once it was released (`Canvas`).
    pub fn canvas(&mut self) -> Option<&sk::Canvas> {
        canvas_of(&mut self.canvas).ok()
    }

    /// The color converter of the target.
    pub fn color_converter(&self) -> &Arc<dyn ColorConverter> {
        &self.color_converter
    }

    /// Deviation for decision D28 (2026-11-20): when `true`, anti-aliased paths and ellipses (solid color,
    /// source-over, not hairlines) are drawn as Skia m119 (the Skia of the C# code) draws them: the stroke outline,
    /// the supersampling scan converter that m119 uses for small paths and its blending (see [`crate::legacy_aa`]),
    /// instead of the analytic scan converter of `skia-safe` (m157); everything else is drawn as before. Used only
    /// for the toolbox icons of the description symbols
    /// ([`pp_graphics::graphics_target::BitmapGraphicsTargetProvider::create_toolbox_icon_target`]), whose
    /// quantization to the OCAD icon palette makes the difference visible in the OCAD files. `false` by default.
    pub fn set_legacy_supersampling(&mut self, legacy: bool) {
        self.legacy_supersampling = legacy;
    }

    /// `ConvertColor`: the color lightened by the intensity, then converted.
    fn convert_color(&self, cmyk_color: CmykColor) -> sk::Color {
        let mut cmyk_color = cmyk_color;
        if self.intensity < 1.0 {
            let i = self.intensity;
            cmyk_color = CmykColor::from_cmyka(
                cmyk_color.cyan * i,
                cmyk_color.magenta * i,
                cmyk_color.yellow * i,
                cmyk_color.black * i,
                cmyk_color.alpha,
            );
        }
        let c = self.color_converter.to_color(cmyk_color);
        sk::Color::from_argb(c.a, c.r, c.g, c.b)
    }

    /// `UpdateAntialiasAndBlending` on a copy of a stored paint.
    fn with_state(&self, paint: &sk::Paint) -> sk::Paint {
        let mut paint = paint.clone();
        paint.set_anti_alias(self.anti_alias);
        paint.set_blend_mode(self.blend_mode);
        paint
    }

    /// `GetBrushPaint`.
    fn brush_paint(&self, brush_key: GraphicsKey) -> GraphicsResult<sk::Paint> {
        let brushes = self.brushes.try_borrow().map_err(|_| busy())?;
        match brushes.get(&brush_key) {
            Some(paint) => Ok(self.with_state(paint)),
            None => Err(GraphicsError::Argument("Given key does not have a brush created for it".to_string())),
        }
    }

    /// `GetPenPaint`.
    fn pen_paint(&self, pen_key: GraphicsKey) -> GraphicsResult<sk::Paint> {
        match self.pens.get(&pen_key) {
            Some(paint) => Ok(self.with_state(paint)),
            None => Err(GraphicsError::Argument("Given key does not have a pen created for it".to_string())),
        }
    }

    /// `GetSkPath`.
    fn sk_path(&self, path_key: GraphicsKey) -> GraphicsResult<&sk::Path> {
        self.paths
            .get(&path_key)
            .ok_or_else(|| GraphicsError::Argument("Given key does not have a path created for it".to_string()))
    }

    /// `CreatePenCore`: a stroking copy of a base paint.
    fn create_pen_core(
        &mut self,
        pen_key: GraphicsKey,
        base_paint: &sk::Paint,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        if self.pens.contains_key(&pen_key) {
            return Err(GraphicsError::InvalidOperation("Key already has a pen created for it".to_string()));
        }
        let mut paint = base_paint.clone();
        paint.set_style(Style::Stroke);
        paint.set_stroke_width(width);
        paint.set_stroke_cap(match caps {
            LineCapMode::Flat => Cap::Butt,
            LineCapMode::Round => Cap::Round,
            LineCapMode::Square => Cap::Square,
        });
        match join {
            LineJoinMode::Bevel => {
                paint.set_stroke_join(Join::Bevel);
            }
            LineJoinMode::Miter => {
                paint.set_stroke_join(Join::Miter);
                paint.set_stroke_miter(miter_limit);
            }
            LineJoinMode::Round => {
                paint.set_stroke_join(Join::Round);
            }
            LineJoinMode::MiterClipped => {
                return Err(GraphicsError::Argument("bad line join".to_string()));
            }
        }
        self.pens.insert(pen_key, paint);
        Ok(())
    }

    /// `PushClip(SKPath)`: saves the canvas and intersects the clip (no anti-aliasing, the SkiaSharp default).
    fn push_clip_sk_path(&mut self, path: &sk::Path) -> GraphicsResult<()> {
        let canvas = canvas_of(&mut self.canvas)?;
        canvas.save();
        canvas.clip_path(path, sk::ClipOp::Intersect, false);
        Ok(())
    }

    /// Draws a path with a pen (`DrawSKPath`).
    fn draw_sk_path(&mut self, pen_key: GraphicsKey, path: &sk::Path) -> GraphicsResult<()> {
        let paint = self.pen_paint(pen_key)?;
        self.draw_path_with_paint(path, &paint)
    }

    /// Fills a path with a brush (`FillSKPath`).
    fn fill_sk_path(&mut self, brush_key: GraphicsKey, path: &sk::Path) -> GraphicsResult<()> {
        let paint = self.brush_paint(brush_key)?;
        self.draw_path_with_paint(path, &paint)
    }

    /// `canvas.DrawPath(path, paint)`, filled as Skia m119 does when the target emulates its supersampling
    /// ([`SkiaGraphicsTarget::set_legacy_supersampling`]).
    fn draw_path_with_paint(&mut self, path: &sk::Path, paint: &sk::Paint) -> GraphicsResult<()> {
        if !(self.legacy_supersampling && self.draw_supersampled(path, paint)?) {
            canvas_of(&mut self.canvas)?.draw_path(path, paint);
        }
        Ok(())
    }

    /// `canvas.DrawOval(oval, paint)`; with the emulation of Skia m119, the oval is the path that the m119 raster
    /// device draws for it (`SkBitmapDevice::drawOval`: `SkPath::addOval`).
    fn draw_oval_with_paint(&mut self, oval: sk::Rect, paint: &sk::Paint) -> GraphicsResult<()> {
        if !(self.legacy_supersampling && self.draw_supersampled(&sk::Path::oval(oval, None), paint)?) {
            canvas_of(&mut self.canvas)?.draw_oval(oval, paint);
        }
        Ok(())
    }

    /// Draws an anti-aliased path as Skia m119 does (`SkDraw::drawPath`: the stroke is turned into its outline in
    /// local coordinates, the outline is mapped to the device and filled by the scan converter that m119 chooses,
    /// see [`crate::legacy_aa`]); the coverage is then blended with the color of the paint as m119 blends, inside
    /// the clip of the canvas (a rectangle). Returns `false`, having drawn nothing, for what is left to m157: no
    /// anti-aliasing, a shader or another blend mode than source-over, a hairline stroke, a path effect, a clip
    /// that is not a rectangle.
    fn draw_supersampled(&mut self, path: &sk::Path, paint: &sk::Paint) -> GraphicsResult<bool> {
        if !paint.is_anti_alias() || paint.shader().is_some() || paint.as_blend_mode() != Some(sk::BlendMode::SrcOver) {
            return Ok(false);
        }
        let canvas = canvas_of(&mut self.canvas)?;
        let matrix = canvas.local_to_device_as_3x3();
        if matrix.has_perspective() || paint.path_effect().is_some() {
            return Ok(false);
        }
        let fill_path = if paint.style() == Style::Fill {
            path.clone()
        } else {
            if paint.style() == Style::Stroke && crate::legacy_aa::treat_as_hairline(paint.stroke_width(), &matrix) {
                return Ok(false);
            }
            match crate::legacy_aa::stroke_path(path, paint, &matrix) {
                Some(stroked) => stroked,
                None => {
                    let mut builder = sk::PathBuilder::new();
                    if !sk::path_utils::fill_path_with_paint(path, paint, &mut builder, None, matrix) {
                        return Ok(false);
                    }
                    builder.detach()
                }
            }
        };
        let device_path = fill_path.with_transform(&matrix);
        let size = canvas.base_layer_size();
        let coverage = if crate::legacy_aa::uses_analytic_aa(&device_path, paint.style() == Style::Fill) {
            // The analytic coverage of m157 (the scan converter of m119 for these paths), blended as m119 does.
            crate::legacy_aa::analytic_coverage(&device_path, size.width, size.height)
        } else {
            crate::legacy_aa::supersampled_coverage(&device_path, size.width, size.height)
        };
        let Some(coverage) = coverage else {
            return Ok(true);
        };
        // The blitter of m119 (`SkARGB32_Blitter::blitAntiH`) blends with its own integer arithmetic; the pixels
        // are blended here the same way, inside the clip (a rectangle; any other clip is left to Skia).
        let info = sk::ImageInfo::new(size, sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
        let row_bytes = info.min_row_bytes();
        let mut pixels = vec![0u8; info.compute_byte_size(row_bytes)];
        let clip = canvas.device_clip_bounds();
        if !canvas.is_clip_rect() || !canvas.read_pixels(&info, &mut pixels, row_bytes, (0, 0)) {
            return Ok(false);
        }
        if let Some(clip) = clip {
            crate::legacy_aa::blend_coverage(&mut pixels, size.width, &coverage, clip, paint.color());
            if !canvas.write_pixels(&info, &pixels, row_bytes, (0, 0)) {
                return Err(GraphicsError::InvalidOperation("Cannot write the blended pixels".to_string()));
            }
        }
        Ok(true)
    }

    /// Takes the surface of an owned canvas and releases the canvas (`canvas.Dispose(); canvas = null`).
    fn take_surface(&mut self) -> Option<sk::Surface> {
        match std::mem::replace(&mut self.canvas, CanvasSource::Disposed) {
            CanvasSource::Owned(surface) => Some(surface),
            other => {
                self.canvas = other;
                None
            }
        }
    }

    /// The surface of an owned canvas.
    fn surface_mut(&mut self) -> Option<&mut sk::Surface> {
        match &mut self.canvas {
            CanvasSource::Owned(surface) => Some(surface),
            _ => None,
        }
    }
}

impl SkiaGraphicsTarget<'static> {
    /// A target that owns a raster surface and draws on its canvas (`new Skia_GraphicsTarget(surface.Canvas,
    /// true, colorConverter, intensity)`).
    pub fn from_surface(
        surface: sk::Surface,
        color_converter: Option<Arc<dyn ColorConverter>>,
        intensity: f32,
    ) -> SkiaGraphicsTarget<'static> {
        SkiaGraphicsTarget::with_source(CanvasSource::Owned(surface), color_converter, intensity)
    }

    /// The surface of the target, when it owns one.
    pub fn surface(&mut self) -> Option<&mut sk::Surface> {
        self.surface_mut()
    }
}

/// The error of a brush table that is in use (cannot happen with single-threaded use).
fn busy() -> GraphicsError {
    GraphicsError::InvalidOperation("The brush table is in use".to_string())
}

/// The error of `GetFont` for a key without a font.
fn no_font() -> GraphicsError {
    GraphicsError::Argument("Given key does not have a font created for it".to_string())
}

impl GraphicsTarget for SkiaGraphicsTarget<'_> {
    /// `Intensity` getter.
    fn intensity(&self) -> f32 {
        self.intensity
    }

    /// `Intensity` setter: the pens and brushes have colors based on the intensity, so they are destroyed.
    fn set_intensity(&mut self, value: f32) -> GraphicsResult<()> {
        self.pens.clear();
        self.brushes.try_borrow_mut().map_err(|_| busy())?.clear();
        self.intensity = value;
        Ok(())
    }

    /// `PushTransform`: saves the canvas and concatenates the matrix.
    fn push_transform(&mut self, matrix: &Matrix) -> GraphicsResult<()> {
        let canvas = canvas_of(&mut self.canvas)?;
        canvas.save();
        canvas.concat(&sk_matrix(matrix));
        Ok(())
    }

    /// `PopTransform`: restores the canvas.
    fn pop_transform(&mut self) -> GraphicsResult<()> {
        canvas_of(&mut self.canvas)?.restore();
        Ok(())
    }

    /// `PushClip(object)`.
    fn push_clip_path(&mut self, path_key: GraphicsKey) -> GraphicsResult<()> {
        let path = self.sk_path(path_key)?.clone();
        self.push_clip_sk_path(&path)
    }

    /// `PushClip(RectangleF)`: saves the canvas and intersects the clip with the rectangle.
    fn push_clip_rect(&mut self, rectangle: RectangleF) -> GraphicsResult<()> {
        let canvas = canvas_of(&mut self.canvas)?;
        canvas.save();
        canvas.clip_rect(sk_rect(rectangle), sk::ClipOp::Intersect, false);
        Ok(())
    }

    /// `PushClip(RectangleF[])`: a path of clockwise rectangles.
    fn push_clip_rects(&mut self, rectangles: &[RectangleF]) -> GraphicsResult<()> {
        let mut builder = sk::PathBuilder::new();
        for rect in rectangles {
            builder.add_rect(sk_rect(*rect), sk::PathDirection::CW, None);
        }
        let path = builder.detach();
        self.push_clip_sk_path(&path)
    }

    /// `PushClip(List, AreaFillMode)`.
    fn push_clip_parts(&mut self, parts: &[GraphicsPathPart], winding_mode: AreaFillMode) -> GraphicsResult<()> {
        let path = build_path(parts, winding_mode)?;
        self.push_clip_sk_path(&path)
    }

    /// `PopClip`: restores the canvas.
    fn pop_clip(&mut self) -> GraphicsResult<()> {
        canvas_of(&mut self.canvas)?.restore();
        Ok(())
    }

    /// `PushAntiAliasing`.
    fn push_anti_aliasing(&mut self, anti_alias: bool) -> GraphicsResult<()> {
        self.anti_alias_stack.push(self.anti_alias);
        self.anti_alias = anti_alias;
        Ok(())
    }

    /// `PopAntiAliasing`; popping an empty stack is the `InvalidOperationException` of `Stack.Pop`.
    fn pop_anti_aliasing(&mut self) -> GraphicsResult<()> {
        self.anti_alias =
            self.anti_alias_stack.pop().ok_or_else(|| GraphicsError::InvalidOperation("Stack empty.".to_string()))?;
        Ok(())
    }

    /// `PushBlending`: drawing with the Skia blend mode of the same name (`Darken` is idempotent, so no layer is
    /// needed; `Difference` and `Screen` serve the route choice lines on the screen).
    fn push_blending(&mut self, blend_mode: BlendMode) -> GraphicsResult<bool> {
        let new_mode = match blend_mode {
            BlendMode::Darken => sk::BlendMode::Darken,
            BlendMode::Difference => sk::BlendMode::Difference,
            BlendMode::Screen => sk::BlendMode::Screen,
        };
        self.blend_mode_stack.push(self.blend_mode);
        self.blend_mode = new_mode;
        Ok(true)
    }

    /// `PopBlending`.
    fn pop_blending(&mut self) -> GraphicsResult<()> {
        self.blend_mode =
            self.blend_mode_stack.pop().ok_or_else(|| GraphicsError::InvalidOperation("Stack empty.".to_string()))?;
        Ok(())
    }

    /// `CreatePath`.
    fn create_path(
        &mut self,
        key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        if self.paths.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a path created for it".to_string()));
        }
        let path = build_path(parts, winding_mode)?;
        self.paths.insert(key, path);
        Ok(())
    }

    /// `CreateSolidBrush`.
    fn create_solid_brush(&mut self, key: GraphicsKey, color: CmykColor) -> GraphicsResult<()> {
        let color = self.convert_color(color);
        let mut brushes = self.brushes.try_borrow_mut().map_err(|_| busy())?;
        if brushes.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a brush created for it".to_string()));
        }
        let mut paint = sk::Paint::default();
        paint.set_color(color);
        paint.set_style(Style::Fill);
        brushes.insert(key, paint);
        Ok(())
    }

    /// `SupportsPatternBrushes`: true.
    fn supports_pattern_brushes(&self) -> bool {
        true
    }

    /// `CreatePatternBrush`: a transparent N32 premultiplied surface of the bitmap size, translated to its
    /// center and scaled so that the pattern size fills it.
    fn create_pattern_brush(
        &mut self,
        size: SizeF,
        angle: f32,
        bitmap_width: i32,
        bitmap_height: i32,
    ) -> GraphicsResult<Box<dyn BrushTarget>> {
        let info = raster_info(bitmap_width, bitmap_height, sk::ColorType::N32, sk::AlphaType::Premul);
        let mut surface = sk::surfaces::raster(&info, None, None).ok_or_else(|| {
            GraphicsError::Argument(format!("Cannot create a pattern bitmap of {bitmap_width} x {bitmap_height}"))
        })?;
        let canvas = surface.canvas();
        canvas.clear(sk::Color::TRANSPARENT);
        canvas.translate((bitmap_width as f32 / 2.0, bitmap_height as f32 / 2.0));
        canvas.scale((bitmap_width as f32 / size.width, bitmap_height as f32 / size.height));

        let mut target =
            SkiaGraphicsTarget::from_surface(surface, Some(Arc::clone(&self.color_converter)), self.intensity);
        target.anti_alias = true;
        Ok(Box::new(SkiaBrushTarget { target, owner_brushes: Rc::clone(&self.brushes), size, angle }))
    }

    /// `CreatePen(object, object, ...)`: a pen from the paint of a brush (pattern brushes included).
    fn create_pen_brush(
        &mut self,
        key: GraphicsKey,
        brush_key: GraphicsKey,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let brush_paint = self.brush_paint(brush_key)?;
        self.create_pen_core(key, &brush_paint, width, caps, join, miter_limit)
    }

    /// `CreatePen(object, CmykColor, ...)`.
    fn create_pen(
        &mut self,
        key: GraphicsKey,
        color: CmykColor,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let mut paint = sk::Paint::default();
        paint.set_color(self.convert_color(color));
        self.create_pen_core(key, &paint, width, caps, join, miter_limit)
    }

    /// A pen of the exact screen color, without the color converter (nor the intensity).
    fn create_screen_pen(
        &mut self,
        key: GraphicsKey,
        rgba: [f32; 4],
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut paint = sk::Paint::default();
        paint.set_color(sk::Color::from_argb(byte(rgba[3]), byte(rgba[0]), byte(rgba[1]), byte(rgba[2])));
        self.create_pen_core(key, &paint, width, caps, join, miter_limit)
    }

    /// `CreateFont`: a [`SkiaFont`]; a key that already has a font is an error, as in C#.
    fn create_font(
        &mut self,
        key: GraphicsKey,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<()> {
        if self.fonts.contains_key(&key) {
            return Err(GraphicsError::InvalidOperation("Key already has a font created for it".to_string()));
        }
        let font = SkiaFont::new(family_name, em_height, effects)?;
        self.fonts.insert(key, font);
        Ok(())
    }

    /// `HasPath`.
    fn has_path(&self, path_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.paths.contains_key(&path_key))
    }

    /// `HasBrush`.
    fn has_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.brushes.try_borrow().map_err(|_| busy())?.contains_key(&brush_key))
    }

    /// `HasPen`.
    fn has_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.pens.contains_key(&pen_key))
    }

    /// `HasFont`.
    fn has_font(&self, font_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.fonts.contains_key(&font_key))
    }

    /// `DrawLine`: `canvas.DrawLine`.
    fn draw_line(&mut self, pen_key: GraphicsKey, start: PointF, finish: PointF) -> GraphicsResult<()> {
        let paint = self.pen_paint(pen_key)?;
        canvas_of(&mut self.canvas)?.draw_line((start.x, start.y), (finish.x, finish.y), &paint);
        Ok(())
    }

    /// `DrawArc`: a path with `AddArc` on the circle.
    fn draw_arc(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GraphicsResult<()> {
        let oval = sk_rect(rectangle_from_center_size(center, SizeF::new(radius * 2.0, radius * 2.0)));
        let mut builder = sk::PathBuilder::new();
        builder.add_arc(oval, start_angle, sweep_angle);
        let path = builder.detach();
        self.draw_sk_path(pen_key, &path)
    }

    /// `DrawEllipse`: `canvas.DrawOval`.
    fn draw_ellipse(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let paint = self.pen_paint(pen_key)?;
        let oval = sk_rect(rectangle_from_center_size(center, SizeF::new(radius_x * 2.0, radius_y * 2.0)));
        self.draw_oval_with_paint(oval, &paint)
    }

    /// `FillEllipse`: `canvas.DrawOval`.
    fn fill_ellipse(
        &mut self,
        brush_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let paint = self.brush_paint(brush_key)?;
        let oval = sk_rect(rectangle_from_center_size(center, SizeF::new(radius_x * 2.0, radius_y * 2.0)));
        self.draw_oval_with_paint(oval, &paint)
    }

    /// `DrawRectangle`: `canvas.DrawRect`.
    fn draw_rectangle(&mut self, pen_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        let paint = self.pen_paint(pen_key)?;
        canvas_of(&mut self.canvas)?.draw_rect(sk_rect(rect), &paint);
        Ok(())
    }

    /// `FillRectangle`: `canvas.DrawRect`.
    fn fill_rectangle(&mut self, brush_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        let paint = self.brush_paint(brush_key)?;
        canvas_of(&mut self.canvas)?.draw_rect(sk_rect(rect), &paint);
        Ok(())
    }

    /// `DrawPolygon`: a closed path.
    fn draw_polygon(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        let path = polygon_path(pts, true, AreaFillMode::Winding)?;
        self.draw_sk_path(pen_key, &path)
    }

    /// `DrawPolyline`: an open path.
    fn draw_polyline(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        let path = polygon_path(pts, false, AreaFillMode::Winding)?;
        self.draw_sk_path(pen_key, &path)
    }

    /// `FillPolygon`: a closed path with the fill type of the mode.
    fn fill_polygon(
        &mut self,
        brush_key: GraphicsKey,
        pts: &[PointF],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let path = polygon_path(pts, true, winding_mode)?;
        self.fill_sk_path(brush_key, &path)
    }

    /// `DrawPath(object, object)`.
    fn draw_path(&mut self, pen_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let paint = self.pen_paint(pen_key)?;
        let path = self
            .paths
            .get(&path_key)
            .ok_or_else(|| GraphicsError::Argument("Given key does not have a path created for it".to_string()))?;
        canvas_of(&mut self.canvas)?.draw_path(path, &paint);
        Ok(())
    }

    /// `DrawPath(object, List)`: the parts with the winding fill type.
    fn draw_path_parts(&mut self, pen_key: GraphicsKey, parts: &[GraphicsPathPart]) -> GraphicsResult<()> {
        let path = build_path(parts, AreaFillMode::Winding)?;
        self.draw_sk_path(pen_key, &path)
    }

    /// `FillPath(object, object)`.
    fn fill_path(&mut self, brush_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let paint = self.brush_paint(brush_key)?;
        let path = self
            .paths
            .get(&path_key)
            .ok_or_else(|| GraphicsError::Argument("Given key does not have a path created for it".to_string()))?;
        canvas_of(&mut self.canvas)?.draw_path(path, &paint);
        Ok(())
    }

    /// `FillPath(object, List, AreaFillMode)`.
    fn fill_path_parts(
        &mut self,
        brush_key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let path = build_path(parts, winding_mode)?;
        self.fill_sk_path(brush_key, &path)
    }

    /// `DrawText`: the text with its upper-left corner at a point, filled with the color and shader of a brush (a
    /// new paint with the anti-aliasing and blend mode of the target, as in C#; underline is not drawn, as in C#).
    fn draw_text(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        brush_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let font = self.fonts.get(&font_key).ok_or_else(no_font)?;
        let brush_paint = self.brush_paint(brush_key)?;
        let mut paint = sk::Paint::default();
        paint.set_color(brush_paint.color());
        paint.set_shader(brush_paint.shader());
        paint.set_anti_alias(self.anti_alias);
        paint.set_blend_mode(self.blend_mode);
        let canvas = canvas_of(&mut self.canvas)?;
        let origin = sk::Point::new(upper_left.x, upper_left.y);
        font.enhanced_typeface().draw_text(canvas, text, origin, font.em_height(), &paint);
        Ok(())
    }

    /// `DrawTextOutline`: the outline of the text with its upper-left corner at a point, stroked with the color,
    /// shader, width, join, cap and miter limit of a pen.
    fn draw_text_outline(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        pen_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let font = self.fonts.get(&font_key).ok_or_else(no_font)?;
        let pen_paint = self.pen_paint(pen_key)?;
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(self.anti_alias);
        paint.set_blend_mode(self.blend_mode);
        paint.set_style(Style::Stroke);
        paint.set_color(pen_paint.color());
        paint.set_shader(pen_paint.shader());
        paint.set_stroke_width(pen_paint.stroke_width());
        paint.set_stroke_join(pen_paint.stroke_join());
        paint.set_stroke_cap(pen_paint.stroke_cap());
        paint.set_stroke_miter(pen_paint.stroke_miter());
        let canvas = canvas_of(&mut self.canvas)?;
        let origin = sk::Point::new(upper_left.x, upper_left.y);
        font.enhanced_typeface().draw_text(canvas, text, origin, font.em_height(), &paint);
        Ok(())
    }

    /// `DrawBitmap`: the whole bitmap.
    fn draw_bitmap(
        &mut self,
        bm: &dyn GraphicsBitmap,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        self.draw_bitmap_part(bm, 0, 0, bm.pixel_width(), bm.pixel_height(), rectangle, scaling_mode)
    }

    /// `DrawBitmapPart`: `canvas.DrawImage(image, source, dest, sampling, paint)` with an anti-aliased paint,
    /// the current blend mode and, when the intensity is below 1, the lighting color filter
    /// (multiply by the intensity, add 1 - intensity). A bitmap that is not a [`SkiaBitmap`] is the
    /// `Debug.Fail("Unexpected IGraphicsBitmap implementation")` of C#, returned as [`GraphicsError::Argument`].
    fn draw_bitmap_part(
        &mut self,
        bm: &dyn GraphicsBitmap,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        let image = image_of_bitmap(bm)?;
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_blend_mode(self.blend_mode);
        if self.intensity < 1.0 {
            let i = self.intensity;
            let mul = sk::Color4f::new(i, i, i, 1.0).to_color();
            let add = sk::Color4f::new(1.0 - i, 1.0 - i, 1.0 - i, 1.0).to_color();
            if let Some(lighting) = sk::color_filters::lighting(mul, add) {
                paint.set_color_filter(lighting);
            }
        }
        let source = sk_rect(RectangleF::new(x as f32, y as f32, width as f32, height as f32));
        canvas_of(&mut self.canvas)?.draw_image_rect_with_sampling_options(
            &image,
            Some((&source, SrcRectConstraint::Fast)),
            sk_rect(rectangle),
            sampling_options(scaling_mode),
            &paint,
        );
        Ok(())
    }
}

/// The target of a pattern brush (`Skia_BrushTarget`): draws on its own transparent surface; `FinishBrush`
/// makes an image shader of it in the brush table of the target that created it.
pub struct SkiaBrushTarget {
    /// The target that draws the pattern (anti-aliased, with the converter and intensity of the owner).
    target: SkiaGraphicsTarget<'static>,
    /// The brush table of the owning target (`owningTarget.brushMap`).
    owner_brushes: SharedPaints,
    /// The size of the pattern.
    size: SizeF,
    /// The rotation of the pattern, in degrees.
    angle: f32,
}

impl BrushTarget for SkiaBrushTarget {
    /// `FinishBrush`: releases the canvas, then registers in the owner a paint with an image shader of the
    /// pattern: repeat tiling, cubic resampler (1/3, 1/3), local matrix rotate(angle), scale(size / pixels),
    /// translate(-pixels / 2).
    fn finish_brush(&mut self, brush_key: GraphicsKey) -> GraphicsResult<()> {
        let mut surface = self
            .target
            .take_surface()
            .ok_or_else(|| GraphicsError::ObjectDisposed("The pattern brush was already finished".to_string()))?;
        let image = surface.image_snapshot();
        drop(surface);

        let mut owner = self.owner_brushes.try_borrow_mut().map_err(|_| busy())?;
        if owner.contains_key(&brush_key) {
            return Err(GraphicsError::InvalidOperation("Key already has a brush created for it".to_string()));
        }

        let (w, h) = (image.width() as f32, image.height() as f32);
        let mut transform = Matrix::new();
        transform.rotate(self.angle);
        transform.scale(self.size.width / w, self.size.height / h);
        transform.translate(-w / 2.0, -h / 2.0);

        let sampling = sk::SamplingOptions::from(sk::CubicResampler { b: 1.0 / 3.0, c: 1.0 / 3.0 });
        let shader = image
            .to_shader((sk::TileMode::Repeat, sk::TileMode::Repeat), sampling, &sk_matrix(&transform))
            .ok_or_else(|| GraphicsError::InvalidOperation("Cannot create the pattern shader".to_string()))?;
        let mut paint = sk::Paint::default();
        paint.set_shader(shader);
        paint.set_anti_alias(true);
        owner.insert(brush_key, paint);
        Ok(())
    }
}

/// A graphics target that draws on a bitmap (`Skia_BitmapGraphicsTarget`); like the C# class it supports the
/// blending mode `Darken`.
///
/// Deviation from C#: the C# target draws directly in the pixels of its `SKBitmap`. Here the target draws on its
/// own raster surface of the same size and pixel format, initialized with the pixels of the bitmap, and the
/// drawing is stored back in the bitmap's shared pixel storage when [`BitmapGraphicsTarget::finish_bitmap`] is
/// called and again when the target is dropped (Rust gives no safe way to keep a canvas over pixels that a
/// `Send + Sync` bitmap also owns). Callers that use the bitmap after `FinishBitmap` or after disposing the target,
/// which is what the C# code does, see the same pixels.
pub struct SkiaBitmapGraphicsTarget {
    /// The target that draws on the surface.
    target: SkiaGraphicsTarget<'static>,
    /// The pixel storage of the bitmap being drawn.
    storage: Arc<RwLock<sk::Image>>,
    /// The width in pixels.
    width: i32,
    /// The height in pixels.
    height: i32,
}

impl SkiaBitmapGraphicsTarget {
    /// A target on a new bitmap (`Skia_BitmapGraphicsTarget(pixelWidth, pixelHeight, alpha, initialColor,
    /// rectangle, inverted, colorConverter, intensity)`): N32 pixels, opaque unless `alpha`; the rectangle is
    /// mapped onto the bitmap (y up when `inverted`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pixel_width: i32,
        pixel_height: i32,
        alpha: bool,
        initial_color: Option<CmykColor>,
        rectangle: RectangleF,
        inverted: bool,
        color_converter: Option<Arc<dyn ColorConverter>>,
        intensity: f32,
    ) -> GraphicsResult<SkiaBitmapGraphicsTarget> {
        let alpha_type = if alpha { sk::AlphaType::Premul } else { sk::AlphaType::Opaque };
        let storage = new_storage(pixel_width, pixel_height, sk::ColorType::N32, alpha_type, None)?;
        let transform = bitmap_transform(pixel_width, pixel_height, rectangle, inverted);
        SkiaBitmapGraphicsTarget::with_transform(storage, initial_color, &transform, color_converter, intensity, None)
    }

    /// A target that draws on a bitmap (`Skia_BitmapGraphicsTarget(bitmap, initialColor, rectangle, inverted,
    /// colorConverter, intensity)`). The drawing goes to the pixels shared by `bitmap` and its clones.
    pub fn on_bitmap(
        bitmap: &SkiaBitmap,
        initial_color: Option<CmykColor>,
        rectangle: RectangleF,
        inverted: bool,
        color_converter: Option<Arc<dyn ColorConverter>>,
        intensity: f32,
    ) -> GraphicsResult<SkiaBitmapGraphicsTarget> {
        let storage = bitmap.storage()?;
        let transform = bitmap_transform(bitmap.pixel_width(), bitmap.pixel_height(), rectangle, inverted);
        SkiaBitmapGraphicsTarget::with_transform(storage, initial_color, &transform, color_converter, intensity, None)
    }

    /// A target on a pixel storage with a transform and an optional clip path in bitmap coordinates, applied
    /// before the transform (`Skia_BitmapGraphicsTarget(bitmap, initialColor, transform, colorConverter,
    /// intensity, clipPath)`).
    pub fn with_transform(
        storage: Arc<RwLock<sk::Image>>,
        initial_color: Option<CmykColor>,
        transform: &Matrix,
        color_converter: Option<Arc<dyn ColorConverter>>,
        intensity: f32,
        clip_path: Option<&sk::Path>,
    ) -> GraphicsResult<SkiaBitmapGraphicsTarget> {
        let image = storage.read().unwrap_or_else(PoisonError::into_inner).clone();
        let (width, height) = (image.width(), image.height());
        let info = raster_info(width, height, image.color_type(), image.alpha_type());
        let mut surface = sk::surfaces::raster(&info, None, None)
            .ok_or_else(|| GraphicsError::Argument(format!("Cannot create a surface of {width} x {height}")))?;
        if let Some(pixmap) = image.peek_pixels() {
            surface.write_pixels_from_pixmap(&pixmap, (0, 0));
        }

        // GetCanvas: the clip is in bitmap coordinates, before the transform.
        let canvas = surface.canvas();
        if let Some(clip_path) = clip_path {
            canvas.clip_path(clip_path, sk::ClipOp::Intersect, false);
        }
        canvas.concat(&sk_matrix(transform));
        if let Some(initial_color) = initial_color {
            let converter: Arc<dyn ColorConverter> =
                color_converter.clone().unwrap_or_else(|| Arc::new(SkiaColorConverter));
            let c = converter.to_color(initial_color);
            canvas.clear(sk::Color::from_argb(c.a, c.r, c.g, c.b));
        }

        let target = SkiaGraphicsTarget::from_surface(surface, color_converter, intensity);
        Ok(SkiaBitmapGraphicsTarget { target, storage, width, height })
    }

    /// Fills anti-aliased paths as Skia m119 does (decision D28, see
    /// [`SkiaGraphicsTarget::set_legacy_supersampling`]).
    pub fn set_legacy_supersampling(&mut self, legacy: bool) {
        self.target.set_legacy_supersampling(legacy);
    }

    /// The pixel storage that the target draws to.
    pub fn storage(&self) -> &Arc<RwLock<sk::Image>> {
        &self.storage
    }

    /// The target that draws (its canvas and surface).
    pub fn inner(&mut self) -> &mut SkiaGraphicsTarget<'static> {
        &mut self.target
    }

    /// Stores the pixels drawn so far in the bitmap.
    fn store_pixels(&mut self) {
        if let Some(surface) = self.target.surface_mut() {
            let snapshot = surface.image_snapshot();
            *self.storage.write().unwrap_or_else(PoisonError::into_inner) = snapshot;
        }
    }
}

impl Drop for SkiaBitmapGraphicsTarget {
    /// `Dispose`: the drawing is stored in the bitmap (see the type documentation).
    fn drop(&mut self) {
        self.store_pixels();
    }
}

impl BitmapGraphicsTarget for SkiaBitmapGraphicsTarget {
    /// `PixelWidth`.
    fn pixel_width(&self) -> i32 {
        self.width
    }

    /// `PixelHeight`.
    fn pixel_height(&self) -> i32 {
        self.height
    }

    /// `FinishBitmap`: a new `Skia_Bitmap` on the pixels (format `Unknown`, 96 dpi, as `new Skia_Bitmap(bitmap)`).
    fn finish_bitmap(&mut self) -> GraphicsResult<Box<dyn GraphicsBitmap>> {
        self.store_pixels();
        Ok(Box::new(SkiaBitmap::from_storage(Arc::clone(&self.storage))))
    }
}

/// `GetTransform` of `Skia_BitmapGraphicsTarget`: maps the rectangle onto the bitmap, centered, with the scale of
/// the widths (y scale negative when inverted).
pub fn bitmap_transform(width: i32, height: i32, rectangle: RectangleF, inverted: bool) -> Matrix {
    let (w, h) = (width as f32, height as f32);
    let scale_factor = w / rectangle.width;
    let center =
        PointF::new((rectangle.left() + rectangle.right()) / 2.0, (rectangle.top() + rectangle.bottom()) / 2.0);
    let mut matrix = Matrix::new();
    matrix.translate(w / 2.0, h / 2.0);
    matrix.scale(scale_factor, if inverted { -scale_factor } else { scale_factor });
    matrix.translate(-center.x, -center.y);
    matrix
}

/// Implements [`GraphicsTarget`] for a wrapper type by delegating every call to a field.
macro_rules! delegate_graphics_target {
    ($ty:ty, $field:ident) => {
        impl GraphicsTarget for $ty {
            /// Delegated.
            fn intensity(&self) -> f32 {
                self.$field.intensity()
            }
            /// Delegated.
            fn set_intensity(&mut self, value: f32) -> GraphicsResult<()> {
                self.$field.set_intensity(value)
            }
            /// Delegated.
            fn push_transform(&mut self, matrix: &Matrix) -> GraphicsResult<()> {
                self.$field.push_transform(matrix)
            }
            /// Delegated.
            fn pop_transform(&mut self) -> GraphicsResult<()> {
                self.$field.pop_transform()
            }
            /// Delegated.
            fn push_clip_path(&mut self, path_key: GraphicsKey) -> GraphicsResult<()> {
                self.$field.push_clip_path(path_key)
            }
            /// Delegated.
            fn push_clip_rect(&mut self, rectangle: RectangleF) -> GraphicsResult<()> {
                self.$field.push_clip_rect(rectangle)
            }
            /// Delegated.
            fn push_clip_rects(&mut self, rectangles: &[RectangleF]) -> GraphicsResult<()> {
                self.$field.push_clip_rects(rectangles)
            }
            /// Delegated.
            fn push_clip_parts(
                &mut self,
                parts: &[GraphicsPathPart],
                winding_mode: AreaFillMode,
            ) -> GraphicsResult<()> {
                self.$field.push_clip_parts(parts, winding_mode)
            }
            /// Delegated.
            fn pop_clip(&mut self) -> GraphicsResult<()> {
                self.$field.pop_clip()
            }
            /// Delegated.
            fn push_anti_aliasing(&mut self, anti_alias: bool) -> GraphicsResult<()> {
                self.$field.push_anti_aliasing(anti_alias)
            }
            /// Delegated.
            fn pop_anti_aliasing(&mut self) -> GraphicsResult<()> {
                self.$field.pop_anti_aliasing()
            }
            /// Delegated.
            fn push_blending(&mut self, blend_mode: BlendMode) -> GraphicsResult<bool> {
                self.$field.push_blending(blend_mode)
            }
            /// Delegated.
            fn pop_blending(&mut self) -> GraphicsResult<()> {
                self.$field.pop_blending()
            }
            /// Delegated.
            fn create_path(
                &mut self,
                key: GraphicsKey,
                parts: &[GraphicsPathPart],
                winding_mode: AreaFillMode,
            ) -> GraphicsResult<()> {
                self.$field.create_path(key, parts, winding_mode)
            }
            /// Delegated.
            fn create_solid_brush(&mut self, key: GraphicsKey, color: CmykColor) -> GraphicsResult<()> {
                self.$field.create_solid_brush(key, color)
            }
            /// Delegated.
            fn supports_pattern_brushes(&self) -> bool {
                self.$field.supports_pattern_brushes()
            }
            /// Delegated.
            fn create_pattern_brush(
                &mut self,
                size: SizeF,
                angle: f32,
                bitmap_width: i32,
                bitmap_height: i32,
            ) -> GraphicsResult<Box<dyn BrushTarget>> {
                self.$field.create_pattern_brush(size, angle, bitmap_width, bitmap_height)
            }
            /// Delegated.
            fn create_pen_brush(
                &mut self,
                key: GraphicsKey,
                brush_key: GraphicsKey,
                width: f32,
                caps: LineCapMode,
                join: LineJoinMode,
                miter_limit: f32,
            ) -> GraphicsResult<()> {
                self.$field.create_pen_brush(key, brush_key, width, caps, join, miter_limit)
            }
            /// Delegated.
            fn create_pen(
                &mut self,
                key: GraphicsKey,
                color: CmykColor,
                width: f32,
                caps: LineCapMode,
                join: LineJoinMode,
                miter_limit: f32,
            ) -> GraphicsResult<()> {
                self.$field.create_pen(key, color, width, caps, join, miter_limit)
            }
            /// Delegated.
            fn create_font(
                &mut self,
                key: GraphicsKey,
                family_name: &str,
                em_height: f32,
                effects: TextEffects,
            ) -> GraphicsResult<()> {
                self.$field.create_font(key, family_name, em_height, effects)
            }
            /// Delegated.
            fn has_path(&self, path_key: GraphicsKey) -> GraphicsResult<bool> {
                self.$field.has_path(path_key)
            }
            /// Delegated.
            fn has_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<bool> {
                self.$field.has_brush(brush_key)
            }
            /// Delegated.
            fn has_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<bool> {
                self.$field.has_pen(pen_key)
            }
            /// Delegated.
            fn has_font(&self, font_key: GraphicsKey) -> GraphicsResult<bool> {
                self.$field.has_font(font_key)
            }
            /// Delegated.
            fn draw_line(&mut self, pen_key: GraphicsKey, start: PointF, finish: PointF) -> GraphicsResult<()> {
                self.$field.draw_line(pen_key, start, finish)
            }
            /// Delegated.
            fn draw_arc(
                &mut self,
                pen_key: GraphicsKey,
                center: PointF,
                radius: f32,
                start_angle: f32,
                sweep_angle: f32,
            ) -> GraphicsResult<()> {
                self.$field.draw_arc(pen_key, center, radius, start_angle, sweep_angle)
            }
            /// Delegated.
            fn draw_ellipse(
                &mut self,
                pen_key: GraphicsKey,
                center: PointF,
                radius_x: f32,
                radius_y: f32,
            ) -> GraphicsResult<()> {
                self.$field.draw_ellipse(pen_key, center, radius_x, radius_y)
            }
            /// Delegated.
            fn fill_ellipse(
                &mut self,
                brush_key: GraphicsKey,
                center: PointF,
                radius_x: f32,
                radius_y: f32,
            ) -> GraphicsResult<()> {
                self.$field.fill_ellipse(brush_key, center, radius_x, radius_y)
            }
            /// Delegated.
            fn draw_rectangle(&mut self, pen_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
                self.$field.draw_rectangle(pen_key, rect)
            }
            /// Delegated.
            fn fill_rectangle(&mut self, brush_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
                self.$field.fill_rectangle(brush_key, rect)
            }
            /// Delegated.
            fn draw_polygon(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
                self.$field.draw_polygon(pen_key, pts)
            }
            /// Delegated.
            fn draw_polyline(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
                self.$field.draw_polyline(pen_key, pts)
            }
            /// Delegated.
            fn fill_polygon(
                &mut self,
                brush_key: GraphicsKey,
                pts: &[PointF],
                winding_mode: AreaFillMode,
            ) -> GraphicsResult<()> {
                self.$field.fill_polygon(brush_key, pts, winding_mode)
            }
            /// Delegated.
            fn draw_path(&mut self, pen_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
                self.$field.draw_path(pen_key, path_key)
            }
            /// Delegated.
            fn draw_path_parts(&mut self, pen_key: GraphicsKey, parts: &[GraphicsPathPart]) -> GraphicsResult<()> {
                self.$field.draw_path_parts(pen_key, parts)
            }
            /// Delegated.
            fn fill_path(&mut self, brush_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
                self.$field.fill_path(brush_key, path_key)
            }
            /// Delegated.
            fn fill_path_parts(
                &mut self,
                brush_key: GraphicsKey,
                parts: &[GraphicsPathPart],
                winding_mode: AreaFillMode,
            ) -> GraphicsResult<()> {
                self.$field.fill_path_parts(brush_key, parts, winding_mode)
            }
            /// Delegated.
            fn draw_text(
                &mut self,
                text: &str,
                font_key: GraphicsKey,
                brush_key: GraphicsKey,
                upper_left: PointF,
            ) -> GraphicsResult<()> {
                self.$field.draw_text(text, font_key, brush_key, upper_left)
            }
            /// Delegated.
            fn draw_text_outline(
                &mut self,
                text: &str,
                font_key: GraphicsKey,
                pen_key: GraphicsKey,
                upper_left: PointF,
            ) -> GraphicsResult<()> {
                self.$field.draw_text_outline(text, font_key, pen_key, upper_left)
            }
            /// Delegated.
            fn draw_bitmap(
                &mut self,
                bm: &dyn GraphicsBitmap,
                rectangle: RectangleF,
                scaling_mode: BitmapScaling,
            ) -> GraphicsResult<()> {
                self.$field.draw_bitmap(bm, rectangle, scaling_mode)
            }
            /// Delegated.
            fn draw_bitmap_part(
                &mut self,
                bm: &dyn GraphicsBitmap,
                x: i32,
                y: i32,
                width: i32,
                height: i32,
                rectangle: RectangleF,
                scaling_mode: BitmapScaling,
            ) -> GraphicsResult<()> {
                self.$field.draw_bitmap_part(bm, x, y, width, height, rectangle, scaling_mode)
            }
        }
    };
}

delegate_graphics_target!(SkiaBrushTarget, target);
delegate_graphics_target!(SkiaBitmapGraphicsTarget, target);
