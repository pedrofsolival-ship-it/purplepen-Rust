//! `IGraphicsTarget.cs` of `Graphics2D`: the drawing abstraction of the map model, with its related types.
//!
//! Differences from the C# interfaces:
//!
//! - the `object` keys of pens, brushes, fonts and paths are [`GraphicsKey`] values. A key is a unique number, so
//!   two keys are equal exactly when they are the same C# object (reference equality). [`KeyCell`] gives an
//!   object (a color, a path, a glyph part) the lazily created key that stands for `this` in the C# code;
//! - the overloaded methods have one name per overload (`push_clip_path`, `push_clip_rect`, `push_clip_rects`,
//!   `push_clip_parts`, `draw_path` and `draw_path_parts`, `fill_path` and `fill_path_parts`, `create_pen` and
//!   `create_pen_brush`);
//! - a call that can throw in C# returns a [`GraphicsResult`] (the exceptions are the variants of
//!   [`GraphicsError`]);
//! - `IDisposable` is `Drop`; the properties with a setter are `x()` and `set_x()`;
//! - `Stream` is a byte slice for reading and a `Vec<u8>` for writing;
//! - the interfaces that are factories or shared services take `Arc<dyn ...>` where C# shares a reference.
//!
//! The back ends (Skia in batch 10, PDF in phase 4) implement [`GraphicsTarget`]; the recording back end is in
//! [`crate::recording_graphics_target`].

use crate::cmyk_color::CmykColor;
use crate::color::Color;
use crate::fill_mode::AreaFillMode;
use crate::geometry::{PointF, RectangleF, SizeF};
use crate::line_cap::LineCapMode;
use crate::line_join::LineJoinMode;
use crate::matrix::Matrix;
use std::fmt;
use std::ops::BitOr;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

pub use crate::graphics_bitmap_format::GraphicsBitmapFormat;

/// The key of a path, brush, pen or font on a graphics target (the `object` key of the C# interface). Keys are
/// unique: two keys are equal only if they come from the same [`GraphicsKey::new`] call or a copy of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GraphicsKey(u64);

/// The next key number.
static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

impl GraphicsKey {
    /// A new key, different from every other key (`new object()`).
    pub fn new() -> GraphicsKey {
        GraphicsKey(NEXT_KEY.fetch_add(1, Ordering::Relaxed))
    }
}

impl Default for GraphicsKey {
    /// A new key (the same as [`GraphicsKey::new`]).
    fn default() -> GraphicsKey {
        GraphicsKey::new()
    }
}

/// A lazily created [`GraphicsKey`] stored in an object that is its own key in the C# code (`this` passed as the
/// key). Cloning gives a fresh, unset cell (a clone is another object); equality ignores the cell.
#[derive(Debug, Default)]
pub struct KeyCell(OnceLock<GraphicsKey>);

impl KeyCell {
    /// The key of the owner, created on first use.
    pub fn key(&self) -> GraphicsKey {
        *self.0.get_or_init(GraphicsKey::new)
    }
}

impl Clone for KeyCell {
    /// A fresh cell: the clone has another identity.
    fn clone(&self) -> KeyCell {
        KeyCell::default()
    }
}

impl PartialEq for KeyCell {
    /// Always equal: the identity of an object does not take part in its value equality.
    fn eq(&self, _other: &KeyCell) -> bool {
        true
    }
}

/// The exceptions that a graphics target, a bitmap or a recording can raise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphicsError {
    /// `InvalidOperationException`.
    InvalidOperation(String),
    /// `ArgumentException` (for example a key that has no object created for it).
    Argument(String),
    /// `ObjectDisposedException`, with the name of the object.
    ObjectDisposed(String),
    /// `NotSupportedException`.
    NotSupported(String),
    /// `OperationCanceledException`.
    Canceled,
    /// `IOException`: a file could not be read or written (batch 5.6, an error with a kind, for example a file locked
    /// by another program): the kind of the system error and its message.
    Io(std::io::ErrorKind, String),
}

impl fmt::Display for GraphicsError {
    /// Writes the message of the exception.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphicsError::InvalidOperation(m) | GraphicsError::Argument(m) | GraphicsError::NotSupported(m) => {
                write!(f, "{m}")
            }
            GraphicsError::ObjectDisposed(name) => write!(f, "Cannot access a disposed object: {name}"),
            GraphicsError::Canceled => write!(f, "The operation was canceled."),
            GraphicsError::Io(_, m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for GraphicsError {}

/// The result of a call on a graphics target.
pub type GraphicsResult<T> = Result<T, GraphicsError>;

/// Horizontal alignment of text (`TextAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextAlignment {
    /// Left.
    #[default]
    Left,
    /// Centered.
    Center,
    /// Right.
    Right,
}

/// Vertical alignment of text (`VerticalTextAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VerticalTextAlignment {
    /// Top.
    #[default]
    Top,
    /// Centered.
    Center,
    /// Bottom.
    Bottom,
}

/// How drawing is combined with what is already there (`BlendMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// The darker of the two colors in each component.
    Darken,
    /// The absolute difference of the two colors: white drawn this way inverts what is below (screen only).
    Difference,
    /// The inverse of the product of the inverses: lightens what is below with the color drawn (screen only).
    Screen,
}

/// Style flags of a font (`TextEffects`, a `[Flags]` enumeration).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TextEffects(pub u32);

impl TextEffects {
    /// No effects, value 0 (`Regular`).
    pub const REGULAR: TextEffects = TextEffects(0);
    /// Bold, value 1.
    pub const BOLD: TextEffects = TextEffects(0x1);
    /// Italic, value 2.
    pub const ITALIC: TextEffects = TextEffects(0x2);
    /// Underline, value 4.
    pub const UNDERLINE: TextEffects = TextEffects(0x4);
    /// Strikeout, value 8.
    pub const STRIKEOUT: TextEffects = TextEffects(0x8);

    /// Whether all the flags of `other` are set (`HasFlag`).
    pub fn contains(self, other: TextEffects) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for TextEffects {
    type Output = TextEffects;

    /// The union of the flags.
    fn bitor(self, rhs: TextEffects) -> TextEffects {
        TextEffects(self.0 | rhs.0)
    }
}

/// The kinds of a part of a path (`GraphicsPathPartKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GraphicsPathPartKind {
    /// Starts a figure; 1 point.
    Start,
    /// Straight segments; n points, n >= 1.
    Lines,
    /// Cubic Bezier segments; 3n points, n >= 1.
    Beziers,
    /// Closes the figure; 0 points.
    Close,
}

/// One part of a path (`GraphicsPathPart`).
#[derive(Debug, Clone, PartialEq)]
pub struct GraphicsPathPart {
    /// The kind of the part.
    pub kind: GraphicsPathPartKind,
    /// The points of the part (empty for `Close`; the C# `null` is an empty vector).
    pub points: Vec<PointF>,
}

impl GraphicsPathPart {
    /// A part of a kind with points (`new GraphicsPathPart(kind, points)`).
    pub fn new(kind: GraphicsPathPartKind, points: Vec<PointF>) -> GraphicsPathPart {
        GraphicsPathPart { kind, points }
    }
}

/// The metrics of a font face at a size (`ITextFaceMetrics`).
pub trait TextFaceMetrics: Send + Sync {
    /// The height of the em square (`EmHeight`).
    fn em_height(&self) -> f32;
    /// The ascent (`Ascent`).
    fn ascent(&self) -> f32;
    /// The descent (`Descent`).
    fn descent(&self) -> f32;
    /// The height of capital letters (`CapHeight`).
    fn cap_height(&self) -> f32;
    /// The width of a space (`SpaceWidth`).
    fn space_width(&self) -> f32;
    /// The recommended distance between lines (`RecommendedLineSpacing`).
    fn recommended_line_spacing(&self) -> f32;
    /// The width of a text (`GetTextWidth`).
    fn get_text_width(&self, text: &str) -> f32;
    /// The size of a text (`GetTextSize`).
    fn get_text_size(&self, text: &str) -> SizeF;
    /// A tight bounding box of the text starting at a point, based on the shapes of the characters, so with no
    /// descenders there is no space for descenders (`GetTightBoundingBox`).
    fn get_tight_bounding_box(&self, start_point: PointF, text: &str) -> RectangleF;
}

/// A source of font face metrics (`ITextMetrics`).
pub trait TextMetrics: Send + Sync {
    /// The metrics of a font face (`GetTextFaceMetrics`).
    fn get_text_face_metrics(
        &self,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<Box<dyn TextFaceMetrics>>;
    /// Whether a font family is installed (`TextFaceIsInstalled`).
    fn text_face_is_installed(&self, family_name: &str) -> bool;
}

/// How a bitmap is scaled when it is drawn (`BitmapScaling`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BitmapScaling {
    /// Nearest neighbor.
    NearestNeighbor,
    /// Medium quality.
    MediumQuality,
    /// High quality.
    HighQuality,
}

/// Reads bitmaps from streams and creates empty bitmaps (`IGraphicsBitmapLoader`).
pub trait GraphicsBitmapLoader: Send + Sync {
    /// Decodes a bitmap from the bytes of an image file (`ReadBitmapFromStream`); `None` when it cannot be read.
    fn read_bitmap_from_stream(&self, data: &[u8]) -> GraphicsResult<Option<Box<dyn GraphicsBitmap>>>;
    /// Creates an empty bitmap, filled with a color when given (`CreateEmptyBitmap`).
    fn create_empty_bitmap(
        &self,
        width: i32,
        height: i32,
        initial_color: Option<Color>,
    ) -> GraphicsResult<Box<dyn GraphicsBitmap>>;
}

/// A bitmap (`IGraphicsBitmap`). Disposing is `Drop`.
pub trait GraphicsBitmap: Send + Sync {
    /// Whether the bitmap was disposed (`Disposed`).
    fn disposed(&self) -> bool;
    /// The width in pixels (`PixelWidth`).
    fn pixel_width(&self) -> i32;
    /// The height in pixels (`PixelHeight`).
    fn pixel_height(&self) -> i32;
    /// If true, `copy_bits` must be true in `get_graphics_target` (`MustCopyBitsForGraphicsTarget`).
    fn must_copy_bits_for_graphics_target(&self) -> bool;
    /// The horizontal resolution in dots per inch, 96 if unknown (`HorizontalResolution` getter).
    fn horizontal_resolution(&self) -> f64;
    /// Sets the horizontal resolution (`HorizontalResolution` setter).
    fn set_horizontal_resolution(&mut self, value: f64);
    /// The vertical resolution in dots per inch, 96 if unknown (`VerticalResolution` getter).
    fn vertical_resolution(&self) -> f64;
    /// Sets the vertical resolution (`VerticalResolution` setter).
    fn set_vertical_resolution(&mut self, value: f64);
    /// The format the bitmap was read from, `None` if it was not read from a stream, `Other` if the format is
    /// not in the enumeration, `Unknown` if it was read but the format is not known (`GetOriginalFormat`).
    fn get_original_format(&self) -> GraphicsBitmapFormat;
    /// A single pixel; not fast (`GetPixel`).
    fn get_pixel(&self, x: i32, y: i32) -> GraphicsResult<Color>;
    /// A new bitmap with a part of this one (`Crop`).
    fn crop(&self, x: i32, y: i32, width: i32, height: i32) -> GraphicsResult<Box<dyn GraphicsBitmap>>;
    /// Writes the bitmap in a format; false when the format is not supported (`WriteToStream`).
    fn write_to_stream(&self, format: GraphicsBitmapFormat, stream: &mut Vec<u8>, quality: i32)
    -> GraphicsResult<bool>;
    /// A target that draws on the bitmap (`GetGraphicsTarget`). With `copy_bits` false it draws on this bitmap;
    /// with true it draws on a copy that only `finish_bitmap` returns. When
    /// `must_copy_bits_for_graphics_target` is true, `copy_bits` must be true.
    fn get_graphics_target(
        &mut self,
        copy_bits: bool,
        color_converter: Option<Arc<dyn ColorConverter>>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>>;
    /// The bitmap as [`std::any::Any`], so that a back end can recognize its own bitmaps (the `bm is Skia_Bitmap`
    /// tests of the C# back ends). The default, `None`, is for bitmaps that no back end needs to recognize.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}

/// Creates targets that draw on new bitmaps (`IBitmapGraphicsTargetProvider`).
pub trait BitmapGraphicsTargetProvider: Send + Sync {
    /// A target for a new bitmap of a size filled with a color (`CreateBitmapGraphicsTarget`).
    fn create_bitmap_graphics_target(
        &self,
        width: i32,
        height: i32,
        initial_color: CmykColor,
        color_converter: Arc<dyn ColorConverter>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>>;

    /// A target for the toolbox icon of a symbol (the `CreateBitmapGraphicsTarget` of `SymbolDB.CreateSymdef`).
    /// Deviation for decision D28 (2026-11-20): a back end may draw these icons as the graphics library of the
    /// C# code does where its own library differs (the Skia back end fills them with the supersampling
    /// anti-aliasing of Skia m119). The default is [`BitmapGraphicsTargetProvider::create_bitmap_graphics_target`].
    fn create_toolbox_icon_target(
        &self,
        width: i32,
        height: i32,
        initial_color: CmykColor,
        color_converter: Arc<dyn ColorConverter>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>> {
        self.create_bitmap_graphics_target(width, height, initial_color, color_converter)
    }
}

/// The drawing target (`IGraphicsTarget`). A pen, brush, font or path is created under a [`GraphicsKey`] and
/// then used by key. Transforms, clips, anti-aliasing and blending are stacks: every push has a pop.
pub trait GraphicsTarget {
    /// The intensity (`Intensity` getter).
    fn intensity(&self) -> f32;
    /// Sets the intensity; this destroys all brushes and pens (`Intensity` setter).
    fn set_intensity(&mut self, value: f32) -> GraphicsResult<()>;

    /// Prepends a transform to the target (`PushTransform`).
    fn push_transform(&mut self, matrix: &Matrix) -> GraphicsResult<()>;
    /// Removes the last transform (`PopTransform`).
    fn pop_transform(&mut self) -> GraphicsResult<()>;

    /// Clips to a path created with `create_path` (`PushClip(object)`).
    fn push_clip_path(&mut self, path_key: GraphicsKey) -> GraphicsResult<()>;
    /// Clips to a rectangle (`PushClip(RectangleF)`).
    fn push_clip_rect(&mut self, rectangle: RectangleF) -> GraphicsResult<()>;
    /// Clips to a set of rectangles (`PushClip(RectangleF[])`).
    fn push_clip_rects(&mut self, rectangles: &[RectangleF]) -> GraphicsResult<()>;
    /// Clips to a path given as parts (`PushClip(List, AreaFillMode)`).
    fn push_clip_parts(&mut self, parts: &[GraphicsPathPart], winding_mode: AreaFillMode) -> GraphicsResult<()>;
    /// Removes the last clip (`PopClip`).
    fn pop_clip(&mut self) -> GraphicsResult<()>;

    /// Sets the anti-aliasing mode (`PushAntiAliasing`).
    fn push_anti_aliasing(&mut self, anti_alias: bool) -> GraphicsResult<()>;
    /// Restores the anti-aliasing mode (`PopAntiAliasing`).
    fn pop_anti_aliasing(&mut self) -> GraphicsResult<()>;

    /// Sets the blending mode; false when the target does not support it (`PushBlending`).
    fn push_blending(&mut self, blend_mode: BlendMode) -> GraphicsResult<bool>;
    /// Restores the blending mode (`PopBlending`).
    fn pop_blending(&mut self) -> GraphicsResult<()>;

    /// Creates a path (`CreatePath`).
    fn create_path(
        &mut self,
        key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()>;

    /// Creates a solid brush (`CreateSolidBrush`).
    fn create_solid_brush(&mut self, key: GraphicsKey, color: CmykColor) -> GraphicsResult<()>;
    /// Whether pattern brushes are supported (`SupportsPatternBrushes`).
    fn supports_pattern_brushes(&self) -> bool;
    /// Creates a pattern brush; the drawing on the returned target is the pattern, and `finish_brush` makes the
    /// brush (`CreatePatternBrush`).
    fn create_pattern_brush(
        &mut self,
        size: SizeF,
        angle: f32,
        bitmap_width: i32,
        bitmap_height: i32,
    ) -> GraphicsResult<Box<dyn BrushTarget>>;
    /// Creates a pen from a brush (`CreatePen(object, object, ...)`).
    fn create_pen_brush(
        &mut self,
        key: GraphicsKey,
        brush_key: GraphicsKey,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()>;
    /// Creates a pen from a color (`CreatePen(object, CmykColor, ...)`).
    fn create_pen(
        &mut self,
        key: GraphicsKey,
        color: CmykColor,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()>;

    /// Creates a pen of an exact screen color (red, green, blue and alpha from 0 to 1), not converted through the
    /// CMYK color profile, for what is only drawn on the screen (the route choice lines). Not in C#; by default it is
    /// `create_pen` with `CmykColor::from_rgba`.
    fn create_screen_pen(
        &mut self,
        key: GraphicsKey,
        rgba: [f32; 4],
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let [r, g, b, a] = rgba;
        self.create_pen(key, CmykColor::from_rgba(r, g, b, a), width, caps, join, miter_limit)
    }

    /// Creates a font (`CreateFont`).
    fn create_font(
        &mut self,
        key: GraphicsKey,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<()>;

    /// Whether a path exists under the key (`HasPath`).
    fn has_path(&self, path_key: GraphicsKey) -> GraphicsResult<bool>;
    /// Whether a brush exists under the key (`HasBrush`).
    fn has_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<bool>;
    /// Whether a pen exists under the key (`HasPen`).
    fn has_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<bool>;
    /// Whether a font exists under the key (`HasFont`).
    fn has_font(&self, font_key: GraphicsKey) -> GraphicsResult<bool>;

    /// Draws a line with a pen (`DrawLine`).
    fn draw_line(&mut self, pen_key: GraphicsKey, start: PointF, finish: PointF) -> GraphicsResult<()>;
    /// Draws an arc with a pen (`DrawArc`).
    fn draw_arc(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GraphicsResult<()>;
    /// Draws an ellipse with a pen (`DrawEllipse`).
    fn draw_ellipse(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()>;
    /// Fills an ellipse with a brush (`FillEllipse`).
    fn fill_ellipse(
        &mut self,
        brush_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()>;
    /// Draws a rectangle with a pen (`DrawRectangle`).
    fn draw_rectangle(&mut self, pen_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()>;
    /// Fills a rectangle with a brush (`FillRectangle`).
    fn fill_rectangle(&mut self, brush_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()>;
    /// Draws a closed polygon with a pen (`DrawPolygon`).
    fn draw_polygon(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()>;
    /// Draws an open polyline with a pen (`DrawPolyline`).
    fn draw_polyline(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()>;
    /// Fills a polygon with a brush (`FillPolygon`).
    fn fill_polygon(
        &mut self,
        brush_key: GraphicsKey,
        pts: &[PointF],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()>;
    /// Draws a path created with `create_path` (`DrawPath(object, object)`).
    fn draw_path(&mut self, pen_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()>;
    /// Draws a path given as parts (`DrawPath(object, List)`).
    fn draw_path_parts(&mut self, pen_key: GraphicsKey, parts: &[GraphicsPathPart]) -> GraphicsResult<()>;
    /// Fills a path created with `create_path` (`FillPath(object, object)`).
    fn fill_path(&mut self, brush_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()>;
    /// Fills a path given as parts (`FillPath(object, List, AreaFillMode)`).
    fn fill_path_parts(
        &mut self,
        brush_key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()>;
    /// Draws text with the upper-left corner at a point (`DrawText`).
    fn draw_text(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        brush_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()>;
    /// Draws the outline of text with the upper-left corner at a point (`DrawTextOutline`).
    fn draw_text_outline(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        pen_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()>;
    /// Draws a bitmap in a rectangle (`DrawBitmap`).
    fn draw_bitmap(
        &mut self,
        bm: &dyn GraphicsBitmap,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()>;
    /// Draws a part of a bitmap, in pixels, in a rectangle (`DrawBitmapPart`).
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap_part(
        &mut self,
        bm: &dyn GraphicsBitmap,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()>;
}

/// The target of a pattern brush (`IBrushTarget`).
pub trait BrushTarget: GraphicsTarget {
    /// Finishes the pattern and registers the brush under a key (`FinishBrush`).
    fn finish_brush(&mut self, brush_key: GraphicsKey) -> GraphicsResult<()>;
}

/// A target that draws on a bitmap (`IBitmapGraphicsTarget`).
pub trait BitmapGraphicsTarget: GraphicsTarget {
    /// The width in pixels (`PixelWidth`).
    fn pixel_width(&self) -> i32;
    /// The height in pixels (`PixelHeight`).
    fn pixel_height(&self) -> i32;
    /// Finishes drawing and returns the bitmap (`FinishBitmap`).
    fn finish_bitmap(&mut self) -> GraphicsResult<Box<dyn GraphicsBitmap>>;
}

/// Converts CMYK colors to RGB colors for a back end (`IColorConverter`).
pub trait ColorConverter: Send + Sync {
    /// The RGB color of a CMYK color (`ToColor`).
    fn to_color(&self, cmyk_color: CmykColor) -> Color;
}

/// Finds and registers fonts (`IFontLoader`).
pub trait FontLoader: Send + Sync {
    /// Whether a font family is installed (`FontFamilyIsInstalled`).
    fn font_family_is_installed(&self, family_name: &str) -> bool;
    /// Whether a font variant is installed; with `ignore_private_fonts` only system fonts count
    /// (`FontVariantIsInstalled`).
    fn font_variant_is_installed(
        &self,
        family_name: &str,
        text_effects: TextEffects,
        ignore_private_fonts: bool,
    ) -> bool;
    /// Registers a font file for a family and variant (`AddFontFile`).
    fn add_font_file(&self, family_name: &str, text_effects: TextEffects, font_file_path: &str) -> GraphicsResult<()>;
    /// All font family names, private and system (`GetFontFamilies`).
    fn get_font_families(&self) -> Vec<String>;
}
