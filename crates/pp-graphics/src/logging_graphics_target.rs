//! A graphics target that writes each call as a line of text (a debugging and testing back end; it has no
//! counterpart in the C# code, where the tests compare bitmaps).
//!
//! The line of a call starts with the name of the method in the C# spelling (`DrawLine`, `FillPolygon`, ...).
//! Pens, brushes, paths and fonts are named in order of creation (`pen1`, `brush2`, `path3`, `font4`), so the
//! text does not depend on the numbers of the [`GraphicsKey`] values. A pattern brush target writes to the same
//! log, with its lines indented by two spaces. Numbers are written with the `Display` of `f32` (`1`, `0.75`).
//!
//! [`LoggingBitmap`] and [`LoggingBitmapLoader`] are bitmaps that only have a size, and a loader for them, so
//! the recording of bitmaps can be tested without an image library.

use crate::cmyk_color::CmykColor;
use crate::color::Color;
use crate::fill_mode::AreaFillMode;
use crate::geometry::{PointF, RectangleF, SizeF};
use crate::graphics_target::{
    BitmapGraphicsTarget, BitmapScaling, BlendMode, BrushTarget, ColorConverter, GraphicsBitmap, GraphicsBitmapFormat,
    GraphicsBitmapLoader, GraphicsError, GraphicsKey, GraphicsPathPart, GraphicsResult, GraphicsTarget, TextEffects,
};
use crate::line_cap::LineCapMode;
use crate::line_join::LineJoinMode;
use crate::matrix::Matrix;
use std::collections::HashMap;
use std::fmt::Debug;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The kinds of named objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A path.
    Path,
    /// A brush.
    Brush,
    /// A pen.
    Pen,
    /// A font.
    Font,
}

/// The state shared between a logging target and the pattern brush targets it makes.
#[derive(Debug, Default)]
struct Shared {
    /// The lines written so far.
    log: Vec<String>,
    /// The kind and name number of each created object.
    objects: HashMap<GraphicsKey, (Kind, usize)>,
    /// The number of objects created so far.
    created: usize,
}

/// A graphics target that logs its calls as text.
#[derive(Debug)]
pub struct LoggingGraphicsTarget {
    /// The log and the objects, shared with the brush targets.
    shared: Arc<Mutex<Shared>>,
    /// The indentation of the lines (two spaces per level of pattern brush).
    indent: usize,
    /// The intensity.
    intensity: f32,
    /// Whether `push_blending` is supported.
    supports_blending: bool,
    /// Whether pattern brushes are supported.
    supports_patterns: bool,
}

impl Default for LoggingGraphicsTarget {
    /// The same as [`LoggingGraphicsTarget::new`].
    fn default() -> LoggingGraphicsTarget {
        LoggingGraphicsTarget::new()
    }
}

/// `x,y` of a point in parentheses.
fn pt(p: PointF) -> String {
    format!("({},{})", p.x, p.y)
}

/// A list of points, separated by spaces.
fn pts(points: &[PointF]) -> String {
    points.iter().map(|p| pt(*p)).collect::<Vec<_>>().join(" ")
}

/// A rectangle as `(x,y,width,height)`.
fn rect(r: RectangleF) -> String {
    format!("({},{},{},{})", r.x, r.y, r.width, r.height)
}

/// Path parts as `Kind(points)` separated by spaces.
fn parts_text(parts: &[GraphicsPathPart]) -> String {
    parts.iter().map(|p| format!("{:?}({})", p.kind, pts(&p.points))).collect::<Vec<_>>().join(" ")
}

/// A CMYK color as `cmyka(c,m,y,k,a)`.
fn cmyk(c: CmykColor) -> String {
    format!("cmyka({},{},{},{},{})", c.cyan, c.magenta, c.yellow, c.black, c.alpha)
}

impl LoggingGraphicsTarget {
    /// A target that supports blending and pattern brushes.
    pub fn new() -> LoggingGraphicsTarget {
        LoggingGraphicsTarget {
            shared: Arc::new(Mutex::new(Shared::default())),
            indent: 0,
            intensity: 1.0,
            supports_blending: true,
            supports_patterns: true,
        }
    }

    /// A target whose `push_blending` returns false.
    pub fn without_blending() -> LoggingGraphicsTarget {
        LoggingGraphicsTarget { supports_blending: false, ..LoggingGraphicsTarget::new() }
    }

    /// A target that does not support pattern brushes.
    pub fn without_pattern_brushes() -> LoggingGraphicsTarget {
        LoggingGraphicsTarget { supports_patterns: false, ..LoggingGraphicsTarget::new() }
    }

    /// The lines written so far (a copy).
    pub fn log(&self) -> Vec<String> {
        self.lock().log.clone()
    }

    /// Locks the shared state.
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes a line.
    fn line(&self, text: String) {
        let indent = " ".repeat(self.indent);
        self.lock().log.push(format!("{indent}{text}"));
    }

    /// The name of an object (`pen1`), or `?` when the key was not created.
    fn name(&self, key: GraphicsKey) -> String {
        match self.lock().objects.get(&key) {
            Some((Kind::Path, n)) => format!("path{n}"),
            Some((Kind::Brush, n)) => format!("brush{n}"),
            Some((Kind::Pen, n)) => format!("pen{n}"),
            Some((Kind::Font, n)) => format!("font{n}"),
            None => "?".to_string(),
        }
    }

    /// Names a new object and returns its name; an error when the key is in use.
    fn create(&self, key: GraphicsKey, kind: Kind) -> GraphicsResult<String> {
        {
            let mut shared = self.lock();
            if shared.objects.contains_key(&key) {
                return Err(GraphicsError::InvalidOperation("Key already has an object created for it".to_string()));
            }
            shared.created += 1;
            let n = shared.created;
            shared.objects.insert(key, (kind, n));
        }
        Ok(self.name(key))
    }

    /// Whether an object of a kind exists.
    fn has(&self, key: GraphicsKey, kind: Kind) -> bool {
        self.lock().objects.get(&key).is_some_and(|(k, _)| *k == kind)
    }

    /// An error if a pen, brush or font key is not created.
    fn require(&self, key: GraphicsKey, kind: Kind) -> GraphicsResult<String> {
        if self.has(key, kind) {
            Ok(self.name(key))
        } else {
            Err(GraphicsError::Argument(format!("Given key does not have a {kind:?} created for it")))
        }
    }
}

impl GraphicsTarget for LoggingGraphicsTarget {
    /// The intensity.
    fn intensity(&self) -> f32 {
        self.intensity
    }

    /// Writes `SetIntensity` and forgets the pens and brushes.
    fn set_intensity(&mut self, value: f32) -> GraphicsResult<()> {
        self.intensity = value;
        self.lock().objects.retain(|_, (k, _)| !matches!(k, Kind::Pen | Kind::Brush));
        self.line(format!("SetIntensity {value}"));
        Ok(())
    }

    /// Writes `PushTransform` with the six elements of the matrix.
    fn push_transform(&mut self, matrix: &Matrix) -> GraphicsResult<()> {
        let e = matrix.elements();
        self.line(format!("PushTransform [{},{},{},{},{},{}]", e[0], e[1], e[2], e[3], e[4], e[5]));
        Ok(())
    }

    /// Writes `PopTransform`.
    fn pop_transform(&mut self) -> GraphicsResult<()> {
        self.line("PopTransform".to_string());
        Ok(())
    }

    /// Writes `PushClipPath`.
    fn push_clip_path(&mut self, path_key: GraphicsKey) -> GraphicsResult<()> {
        let name = self.require(path_key, Kind::Path)?;
        self.line(format!("PushClipPath {name}"));
        Ok(())
    }

    /// Writes `PushClipRect`.
    fn push_clip_rect(&mut self, rectangle: RectangleF) -> GraphicsResult<()> {
        self.line(format!("PushClipRect {}", rect(rectangle)));
        Ok(())
    }

    /// Writes `PushClipRects`.
    fn push_clip_rects(&mut self, rectangles: &[RectangleF]) -> GraphicsResult<()> {
        let list = rectangles.iter().map(|r| rect(*r)).collect::<Vec<_>>().join(" ");
        self.line(format!("PushClipRects {list}"));
        Ok(())
    }

    /// Writes `PushClipParts`.
    fn push_clip_parts(&mut self, parts: &[GraphicsPathPart], winding_mode: AreaFillMode) -> GraphicsResult<()> {
        self.line(format!("PushClipParts {} {winding_mode:?}", parts_text(parts)));
        Ok(())
    }

    /// Writes `PopClip`.
    fn pop_clip(&mut self) -> GraphicsResult<()> {
        self.line("PopClip".to_string());
        Ok(())
    }

    /// Writes `PushAntiAliasing`.
    fn push_anti_aliasing(&mut self, anti_alias: bool) -> GraphicsResult<()> {
        self.line(format!("PushAntiAliasing {anti_alias}"));
        Ok(())
    }

    /// Writes `PopAntiAliasing`.
    fn pop_anti_aliasing(&mut self) -> GraphicsResult<()> {
        self.line("PopAntiAliasing".to_string());
        Ok(())
    }

    /// Writes `PushBlending`; returns whether blending is supported.
    fn push_blending(&mut self, blend_mode: BlendMode) -> GraphicsResult<bool> {
        self.line(format!("PushBlending {blend_mode:?}"));
        Ok(self.supports_blending)
    }

    /// Writes `PopBlending`.
    fn pop_blending(&mut self) -> GraphicsResult<()> {
        self.line("PopBlending".to_string());
        Ok(())
    }

    /// Writes `CreatePath`.
    fn create_path(
        &mut self,
        key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let name = self.create(key, Kind::Path)?;
        self.line(format!("CreatePath {name} {} {winding_mode:?}", parts_text(parts)));
        Ok(())
    }

    /// Writes `CreateSolidBrush`.
    fn create_solid_brush(&mut self, key: GraphicsKey, color: CmykColor) -> GraphicsResult<()> {
        let name = self.create(key, Kind::Brush)?;
        self.line(format!("CreateSolidBrush {name} {}", cmyk(color)));
        Ok(())
    }

    /// Whether pattern brushes are supported.
    fn supports_pattern_brushes(&self) -> bool {
        self.supports_patterns
    }

    /// Writes `CreatePatternBrush` and returns a target that logs the pattern, indented.
    fn create_pattern_brush(
        &mut self,
        size: SizeF,
        angle: f32,
        bitmap_width: i32,
        bitmap_height: i32,
    ) -> GraphicsResult<Box<dyn BrushTarget>> {
        if !self.supports_patterns {
            return Err(GraphicsError::NotSupported("Pattern brushes are not supported".to_string()));
        }
        self.line(format!(
            "CreatePatternBrush ({},{}) {angle} {bitmap_width}x{bitmap_height}",
            size.width, size.height
        ));
        Ok(Box::new(LoggingGraphicsTarget {
            shared: Arc::clone(&self.shared),
            indent: self.indent + 2,
            intensity: self.intensity,
            supports_blending: self.supports_blending,
            supports_patterns: self.supports_patterns,
        }))
    }

    /// Writes `CreatePenBrush`.
    fn create_pen_brush(
        &mut self,
        key: GraphicsKey,
        brush_key: GraphicsKey,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let brush = self.require(brush_key, Kind::Brush)?;
        let name = self.create(key, Kind::Pen)?;
        self.line(format!("CreatePenBrush {name} {brush} {width} {caps:?} {join:?} {miter_limit}"));
        Ok(())
    }

    /// Writes `CreatePen`.
    fn create_pen(
        &mut self,
        key: GraphicsKey,
        color: CmykColor,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let name = self.create(key, Kind::Pen)?;
        self.line(format!("CreatePen {name} {} {width} {caps:?} {join:?} {miter_limit}", cmyk(color)));
        Ok(())
    }

    /// Writes `CreateFont`.
    fn create_font(
        &mut self,
        key: GraphicsKey,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<()> {
        let name = self.create(key, Kind::Font)?;
        self.line(format!("CreateFont {name} {family_name} {em_height} {}", effects.0));
        Ok(())
    }

    /// Whether a path was created.
    fn has_path(&self, path_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.has(path_key, Kind::Path))
    }

    /// Whether a brush was created.
    fn has_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.has(brush_key, Kind::Brush))
    }

    /// Whether a pen was created.
    fn has_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.has(pen_key, Kind::Pen))
    }

    /// Whether a font was created.
    fn has_font(&self, font_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.has(font_key, Kind::Font))
    }

    /// Writes `DrawLine`.
    fn draw_line(&mut self, pen_key: GraphicsKey, start: PointF, finish: PointF) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawLine {pen} {} {}", pt(start), pt(finish)));
        Ok(())
    }

    /// Writes `DrawArc`.
    fn draw_arc(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawArc {pen} {} {radius} {start_angle} {sweep_angle}", pt(center)));
        Ok(())
    }

    /// Writes `DrawEllipse`.
    fn draw_ellipse(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawEllipse {pen} {} {radius_x} {radius_y}", pt(center)));
        Ok(())
    }

    /// Writes `FillEllipse`.
    fn fill_ellipse(
        &mut self,
        brush_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let brush = self.require(brush_key, Kind::Brush)?;
        self.line(format!("FillEllipse {brush} {} {radius_x} {radius_y}", pt(center)));
        Ok(())
    }

    /// Writes `DrawRectangle`.
    fn draw_rectangle(&mut self, pen_key: GraphicsKey, r: RectangleF) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawRectangle {pen} {}", rect(r)));
        Ok(())
    }

    /// Writes `FillRectangle`.
    fn fill_rectangle(&mut self, brush_key: GraphicsKey, r: RectangleF) -> GraphicsResult<()> {
        let brush = self.require(brush_key, Kind::Brush)?;
        self.line(format!("FillRectangle {brush} {}", rect(r)));
        Ok(())
    }

    /// Writes `DrawPolygon`.
    fn draw_polygon(&mut self, pen_key: GraphicsKey, points: &[PointF]) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawPolygon {pen} {}", pts(points)));
        Ok(())
    }

    /// Writes `DrawPolyline`.
    fn draw_polyline(&mut self, pen_key: GraphicsKey, points: &[PointF]) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawPolyline {pen} {}", pts(points)));
        Ok(())
    }

    /// Writes `FillPolygon`.
    fn fill_polygon(
        &mut self,
        brush_key: GraphicsKey,
        points: &[PointF],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let brush = self.require(brush_key, Kind::Brush)?;
        self.line(format!("FillPolygon {brush} {} {winding_mode:?}", pts(points)));
        Ok(())
    }

    /// Writes `DrawPath`.
    fn draw_path(&mut self, pen_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        let path = self.require(path_key, Kind::Path)?;
        self.line(format!("DrawPath {pen} {path}"));
        Ok(())
    }

    /// Writes `DrawPathParts`.
    fn draw_path_parts(&mut self, pen_key: GraphicsKey, parts: &[GraphicsPathPart]) -> GraphicsResult<()> {
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawPathParts {pen} {}", parts_text(parts)));
        Ok(())
    }

    /// Writes `FillPath`.
    fn fill_path(&mut self, brush_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let brush = self.require(brush_key, Kind::Brush)?;
        let path = self.require(path_key, Kind::Path)?;
        self.line(format!("FillPath {brush} {path}"));
        Ok(())
    }

    /// Writes `FillPathParts`.
    fn fill_path_parts(
        &mut self,
        brush_key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let brush = self.require(brush_key, Kind::Brush)?;
        self.line(format!("FillPathParts {brush} {} {winding_mode:?}", parts_text(parts)));
        Ok(())
    }

    /// Writes `DrawText`.
    fn draw_text(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        brush_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let font = self.require(font_key, Kind::Font)?;
        let brush = self.require(brush_key, Kind::Brush)?;
        self.line(format!("DrawText \"{text}\" {font} {brush} {}", pt(upper_left)));
        Ok(())
    }

    /// Writes `DrawTextOutline`.
    fn draw_text_outline(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        pen_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let font = self.require(font_key, Kind::Font)?;
        let pen = self.require(pen_key, Kind::Pen)?;
        self.line(format!("DrawTextOutline \"{text}\" {font} {pen} {}", pt(upper_left)));
        Ok(())
    }

    /// Writes `DrawBitmap` with the pixel size of the bitmap.
    fn draw_bitmap(
        &mut self,
        bm: &dyn GraphicsBitmap,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        self.line(format!(
            "DrawBitmap {}x{} {} {scaling_mode:?}",
            bm.pixel_width(),
            bm.pixel_height(),
            rect(rectangle)
        ));
        Ok(())
    }

    /// Writes `DrawBitmapPart`.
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
        self.line(format!(
            "DrawBitmapPart {}x{} ({x},{y},{width},{height}) {} {scaling_mode:?}",
            bm.pixel_width(),
            bm.pixel_height(),
            rect(rectangle)
        ));
        Ok(())
    }
}

impl BrushTarget for LoggingGraphicsTarget {
    /// Writes `FinishBrush` and names the brush.
    fn finish_brush(&mut self, brush_key: GraphicsKey) -> GraphicsResult<()> {
        let name = self.create(brush_key, Kind::Brush)?;
        self.line(format!("FinishBrush {name}"));
        Ok(())
    }
}

/// A bitmap that has only a size and resolutions; its PNG form is a text with the size.
#[derive(Debug, Clone)]
pub struct LoggingBitmap {
    /// The width in pixels.
    width: i32,
    /// The height in pixels.
    height: i32,
    /// The horizontal resolution.
    horizontal_resolution: f64,
    /// The vertical resolution.
    vertical_resolution: f64,
}

impl LoggingBitmap {
    /// A bitmap of a size, with resolution 96.
    pub fn new(width: i32, height: i32) -> LoggingBitmap {
        LoggingBitmap { width, height, horizontal_resolution: 96.0, vertical_resolution: 96.0 }
    }
}

impl GraphicsBitmap for LoggingBitmap {
    /// Never disposed.
    fn disposed(&self) -> bool {
        false
    }

    /// The width.
    fn pixel_width(&self) -> i32 {
        self.width
    }

    /// The height.
    fn pixel_height(&self) -> i32 {
        self.height
    }

    /// False.
    fn must_copy_bits_for_graphics_target(&self) -> bool {
        false
    }

    /// The horizontal resolution.
    fn horizontal_resolution(&self) -> f64 {
        self.horizontal_resolution
    }

    /// Sets the horizontal resolution.
    fn set_horizontal_resolution(&mut self, value: f64) {
        self.horizontal_resolution = value;
    }

    /// The vertical resolution.
    fn vertical_resolution(&self) -> f64 {
        self.vertical_resolution
    }

    /// Sets the vertical resolution.
    fn set_vertical_resolution(&mut self, value: f64) {
        self.vertical_resolution = value;
    }

    /// `None`.
    fn get_original_format(&self) -> GraphicsBitmapFormat {
        GraphicsBitmapFormat::None
    }

    /// A transparent black pixel.
    fn get_pixel(&self, _x: i32, _y: i32) -> GraphicsResult<Color> {
        Ok(Color::default())
    }

    /// A bitmap of the size of the part.
    fn crop(&self, _x: i32, _y: i32, width: i32, height: i32) -> GraphicsResult<Box<dyn GraphicsBitmap>> {
        Ok(Box::new(LoggingBitmap { width, height, ..self.clone() }))
    }

    /// Writes `LOGBMP width height` for PNG and returns true; false for the other formats.
    fn write_to_stream(
        &self,
        format: GraphicsBitmapFormat,
        stream: &mut Vec<u8>,
        _quality: i32,
    ) -> GraphicsResult<bool> {
        if format != GraphicsBitmapFormat::Png {
            return Ok(false);
        }
        stream.extend_from_slice(format!("LOGBMP {} {}", self.width, self.height).as_bytes());
        Ok(true)
    }

    /// Not supported.
    fn get_graphics_target(
        &mut self,
        _copy_bits: bool,
        _color_converter: Option<Arc<dyn ColorConverter>>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>> {
        Err(GraphicsError::NotSupported("LoggingBitmap has no graphics target".to_string()))
    }
}

/// The loader of [`LoggingBitmap`] PNG data.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoggingBitmapLoader;

impl GraphicsBitmapLoader for LoggingBitmapLoader {
    /// Reads the `LOGBMP width height` text; `None` for other data.
    fn read_bitmap_from_stream(&self, data: &[u8]) -> GraphicsResult<Option<Box<dyn GraphicsBitmap>>> {
        let text = String::from_utf8_lossy(data);
        let mut words = text.split_whitespace();
        if words.next() != Some("LOGBMP") {
            return Ok(None);
        }
        let width = words.next().and_then(|w| w.parse::<i32>().ok());
        let height = words.next().and_then(|w| w.parse::<i32>().ok());
        Ok(match (width, height) {
            (Some(w), Some(h)) => Some(Box::new(LoggingBitmap::new(w, h)) as Box<dyn GraphicsBitmap>),
            _ => None,
        })
    }

    /// A bitmap of the size.
    fn create_empty_bitmap(
        &self,
        width: i32,
        height: i32,
        _initial_color: Option<Color>,
    ) -> GraphicsResult<Box<dyn GraphicsBitmap>> {
        Ok(Box::new(LoggingBitmap::new(width, height)))
    }
}
