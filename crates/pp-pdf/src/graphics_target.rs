//! `Pdf_GraphicsTarget` of `PdfGraphicsTarget.cs` (phase 4, batch 4.3): the graphics target of a PDF page
//! ([`PdfGraphicsTarget`]), writing the content stream of the page with `pdf-writer` where C# draws with the
//! `XGraphics` of PDFsharp.
//!
//! What it writes, as PDFsharp does for the C# calls:
//! - transforms and clips save the graphics state (`q`) and the pops restore it (`Q`); a transform is prepended
//!   (`cm`), a clip is intersected (`W n`, `W* n` for the alternate fill mode);
//! - colors are written in the color model of the document: in CMYK the components unchanged (`k`, `K`), in RGB
//!   converted by `ColorConverter.ToColor` (`rg`, `RG`); an alpha below 1 is an extended graphics state with
//!   `/ca` or `/CA`; the only blend mode is Darken (`/BM /Darken`), as `XBlendMode.Darken`;
//! - pens give the line width, cap, join (the clipped miter join is a miter join) and miter limit;
//! - ellipses are four cubic Bezier curves and arcs are cubic Bezier curves of at most 90 degrees; arcs with a
//!   sweep of 0 or less are not drawn (C#: a sweep of 0 makes PDFsharp write a corrupt file);
//! - text is shaped by HarfBuzz ([`pp_skia::text::EnhancedTypeface`]) and drawn glyph by glyph at the positions
//!   of the shaping, in subset fonts embedded by `crate::subset_font`; a glyph whose cluster text is empty is
//!   not drawn (PDFsharp draws nothing for an empty string); outlined text is a path stroked with the pen, with
//!   the quadratic curves of TrueType converted to cubic curves;
//! - bitmaps are written as PNG by the bitmap (`WriteToStream`), decoded, and embedded as DeviceRGB images with
//!   a soft mask when some pixel is not opaque, interpolated unless the scaling is nearest neighbor; bitmaps of
//!   more than 4 000 000 pixels are drawn in quarters (`BITMAP_DRAW_LIMIT`).
//!
//! Deviations from the C# code:
//! - the graphics state (colors, pen, alpha) is written before every drawing that changes it, with the same
//!   values as PDFsharp, but not always in the same order or with the same number format;
//! - a polyline or polygon of fewer than 2 points is an error ([`GraphicsError::Argument`]), as the
//!   `ArgumentException` of PDFsharp;
//! - glyphs of a typeface that cannot be embedded (neither TrueType nor CFF) are filled as outlines.

use crate::error::PdfError;
use crate::importer::{Value, write_value};
use crate::writer::{DocumentState, ExtGStateKey, graphics_error, lock};
use pdf_writer::types::{LineCapStyle, LineJoinStyle};
use pdf_writer::{Content, Filter, Finish, Name, Rect, Ref, Str};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::{PointF, RectangleF, SizeF};
use pp_graphics::graphics_target::{
    BitmapScaling, BlendMode, BrushTarget, GraphicsBitmap, GraphicsBitmapFormat, GraphicsError, GraphicsKey,
    GraphicsPathPart, GraphicsPathPartKind, GraphicsResult, GraphicsTarget, TextEffects,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::matrix::Matrix;
use pp_graphics::pdf_writer::PdfPageTarget;
use pp_skia::SkiaFont;
use pp_skia::skia_safe as sk;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Bitmaps larger than this many pixels are drawn as smaller tiles (`BITMAP_DRAW_LIMIT`).
const BITMAP_DRAW_LIMIT: i64 = 4_000_000;

/// The constant of the four-curve approximation of a circle.
const KAPPA: f32 = 0.552_284_8;

/// A pen (`XPen`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pen {
    /// The color.
    color: CmykColor,
    /// The width.
    width: f32,
    /// The cap.
    cap: LineCapMode,
    /// The join.
    join: LineJoinMode,
    /// The miter limit.
    miter_limit: f32,
}

/// A color as written: the operands of `k`/`K` or `rg`/`RG`, and the alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
enum DeviceColor {
    /// DeviceCMYK components.
    Cmyk([f32; 4]),
    /// DeviceRGB components.
    Rgb([f32; 3]),
}

/// The parts of the PDF graphics state that this target writes, as last written (`None`: unknown, so written on
/// next use). Saved by `q` and restored by `Q` with the PDF state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct WrittenState {
    /// The fill color.
    fill: Option<DeviceColor>,
    /// The stroke color.
    stroke: Option<DeviceColor>,
    /// The fill alpha.
    fill_alpha: Option<f32>,
    /// The stroke alpha.
    stroke_alpha: Option<f32>,
    /// The blend mode (true for Darken).
    darken: Option<bool>,
    /// The line width.
    line_width: Option<f32>,
    /// The line cap.
    cap: Option<LineCapMode>,
    /// The line join (after mapping the clipped miter to miter).
    join: Option<LineJoinMode>,
    /// The miter limit.
    miter_limit: Option<f32>,
}

/// The page of another PDF file under the drawing of a copied page (`PdfDocument.AddPage(PdfPage)` of
/// PDFsharp): its boxes, its resources (renumbered into this document, with the resource categories as direct
/// dictionaries) and its content streams, which are drawn first, between a `q` and a `Q`.
#[derive(Debug, Clone)]
pub(crate) struct CopiedPage {
    /// The media box of the imported page.
    pub(crate) media_box: [f32; 4],
    /// The crop box of the imported page, when it has one.
    pub(crate) crop_box: Option<[f32; 4]>,
    /// The bleed, trim and art boxes of the imported page.
    pub(crate) other_boxes: Vec<(&'static [u8], Value)>,
    /// The rotation of the imported page.
    pub(crate) rotate: Option<i64>,
    /// The resources (a dictionary, renumbered).
    pub(crate) resources: Value,
    /// The content streams before the drawing: `q`, the imported contents, `Q`.
    pub(crate) contents: Vec<Ref>,
}
/// The graphics target of one PDF page (`Pdf_GraphicsTarget`). Coordinates are points with y downwards until
/// [`crate::PdfDocumentWriter::begin_page`] pushes the scale to hundredths of an inch.
pub struct PdfGraphicsTarget {
    /// The document.
    doc: Arc<Mutex<DocumentState>>,
    /// The page object.
    page: Ref,
    /// The page size in points.
    size: SizeF,
    /// The content stream.
    content: Content,
    /// The fonts used on the page: resource name and object.
    fonts: Vec<(String, Ref)>,
    /// The images drawn on the page: resource name and object.
    x_objects: Vec<(String, Ref)>,
    /// The extended graphics states used on the page: resource name and object.
    ext_gstates: Vec<(String, Ref)>,
    /// The pens (`penMap`).
    pens: HashMap<GraphicsKey, Pen>,
    /// The solid brushes (`brushMap`).
    brushes: HashMap<GraphicsKey, CmykColor>,
    /// The fonts (`fontMap`).
    font_map: HashMap<GraphicsKey, SkiaFont>,
    /// The paths (`pathMap`).
    paths: HashMap<GraphicsKey, (Vec<GraphicsPathPart>, AreaFillMode)>,
    /// The written graphics state.
    written: WrittenState,
    /// The written states saved by `q` (`stateStack`).
    saved: Vec<WrittenState>,
    /// The current blend mode (true for Darken).
    darken: bool,
    /// The blend modes saved by `push_blending` (`blendModeStack`).
    blend_stack: Vec<bool>,
    /// The imported page under the drawing (`BeginCopiedPage`), if any.
    copied: Option<CopiedPage>,
}

impl std::fmt::Debug for PdfGraphicsTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfGraphicsTarget").field("page", &self.page).field("size", &self.size).finish_non_exhaustive()
    }
}

/// `ToXLineCap`.
fn cap_style(cap: LineCapMode) -> LineCapStyle {
    match cap {
        LineCapMode::Flat => LineCapStyle::ButtCap,
        LineCapMode::Round => LineCapStyle::RoundCap,
        LineCapMode::Square => LineCapStyle::ProjectingSquareCap,
    }
}

/// `ToXLineJoin`: the clipped miter join is a miter join.
fn join_mode(join: LineJoinMode) -> LineJoinMode {
    match join {
        LineJoinMode::MiterClipped => LineJoinMode::Miter,
        other => other,
    }
}

/// The PDF join style of a join mode.
fn join_style(join: LineJoinMode) -> LineJoinStyle {
    match join {
        LineJoinMode::Bevel => LineJoinStyle::BevelJoin,
        LineJoinMode::Round => LineJoinStyle::RoundJoin,
        LineJoinMode::Miter | LineJoinMode::MiterClipped => LineJoinStyle::MiterJoin,
    }
}

/// The error of a missing key (`GetBrush`, `GetPen`, `GetFont`, `GetGraphicsPath`).
fn missing(what: &str) -> GraphicsError {
    GraphicsError::Argument(format!("Given key does not have a {what} created for it"))
}

/// The error of a key used twice.
fn duplicate(what: &str) -> GraphicsError {
    GraphicsError::InvalidOperation(format!("Key already has a {what} created for it"))
}

impl PdfGraphicsTarget {
    /// The target of a page of a size in points; the content starts with the flip to y downwards.
    pub(crate) fn new(doc: Arc<Mutex<DocumentState>>, page: Ref, size: SizeF) -> PdfGraphicsTarget {
        let mut content = Content::new();
        content.transform([1.0, 0.0, 0.0, -1.0, 0.0, size.height]);
        PdfGraphicsTarget {
            doc,
            page,
            size,
            content,
            fonts: Vec::new(),
            x_objects: Vec::new(),
            ext_gstates: Vec::new(),
            pens: HashMap::new(),
            brushes: HashMap::new(),
            font_map: HashMap::new(),
            paths: HashMap::new(),
            written: WrittenState::default(),
            saved: Vec::new(),
            darken: false,
            blend_stack: Vec::new(),
            copied: None,
        }
    }

    /// Whether the document is DeviceCMYK.
    fn cmyk_mode(&self) -> bool {
        lock(&self.doc).cmyk_mode
    }

    /// `ToXColor`: the color as written in the color model of the document, and its alpha.
    fn device_color(&self, color: CmykColor) -> (DeviceColor, f32) {
        if self.cmyk_mode() {
            (DeviceColor::Cmyk([color.cyan, color.magenta, color.yellow, color.black]), color.alpha)
        } else {
            // As on the screen (and not with the OCAD formula of `to_color`, which gives lighter, neon-like colors):
            // the CMYK colors of the map are converted to RGB with the SWOP profile.
            let c = pp_core::swop_color_converter::SwopColorConverter::instance().cmyk_to_rgb_color(color);
            let rgb = [f32::from(c.r) / 255.0, f32::from(c.g) / 255.0, f32::from(c.b) / 255.0];
            (DeviceColor::Rgb(rgb), f32::from(c.a) / 255.0)
        }
    }

    /// The resource name of an extended graphics state, added to the page on first use.
    fn ext_gstate_name(&mut self, key: ExtGStateKey) -> String {
        let r = lock(&self.doc).ext_gstate(key);
        if let Some((name, _)) = self.ext_gstates.iter().find(|(_, x)| *x == r) {
            return name.clone();
        }
        let name = format!("PPGS{}", r.get());
        self.ext_gstates.push((name.clone(), r));
        name
    }

    /// Writes `gs` for a key.
    fn set_ext_gstate(&mut self, key: ExtGStateKey) {
        let name = self.ext_gstate_name(key);
        self.content.set_parameters(Name(name.as_bytes()));
    }

    /// Writes the blend mode when it changed (`RealizeBlendMode`).
    fn realize_blend(&mut self) {
        if self.written.darken.unwrap_or(false) != self.darken {
            self.set_ext_gstate(ExtGStateKey::Blend(self.darken));
            self.written.darken = Some(self.darken);
        }
    }

    /// Writes the fill color and alpha when they changed (`RealizeFillColor`).
    fn realize_fill(&mut self, color: CmykColor) {
        self.realize_blend();
        let (device, alpha) = self.device_color(color);
        if self.written.fill != Some(device) {
            match device {
                DeviceColor::Cmyk([c, m, y, k]) => self.content.set_fill_cmyk(c, m, y, k),
                DeviceColor::Rgb([r, g, b]) => self.content.set_fill_rgb(r, g, b),
            };
            self.written.fill = Some(device);
        }
        if self.written.fill_alpha.unwrap_or(1.0) != alpha {
            self.set_ext_gstate(ExtGStateKey::FillAlpha(alpha.to_bits()));
            self.written.fill_alpha = Some(alpha);
        }
    }

    /// Writes the stroke color, alpha and pen when they changed (`RealizePen`).
    fn realize_pen(&mut self, pen: Pen) {
        self.realize_blend();
        let (device, alpha) = self.device_color(pen.color);
        if self.written.line_width != Some(pen.width) {
            self.content.set_line_width(pen.width);
            self.written.line_width = Some(pen.width);
        }
        if self.written.cap != Some(pen.cap) {
            self.content.set_line_cap(cap_style(pen.cap));
            self.written.cap = Some(pen.cap);
        }
        let join = join_mode(pen.join);
        if self.written.join != Some(join) {
            self.content.set_line_join(join_style(join));
            self.written.join = Some(join);
        }
        if join == LineJoinMode::Miter && self.written.miter_limit != Some(pen.miter_limit) {
            self.content.set_miter_limit(pen.miter_limit);
            self.written.miter_limit = Some(pen.miter_limit);
        }
        if self.written.stroke != Some(device) {
            match device {
                DeviceColor::Cmyk([c, m, y, k]) => self.content.set_stroke_cmyk(c, m, y, k),
                DeviceColor::Rgb([r, g, b]) => self.content.set_stroke_rgb(r, g, b),
            };
            self.written.stroke = Some(device);
        }
        if self.written.stroke_alpha.unwrap_or(1.0) != alpha {
            self.set_ext_gstate(ExtGStateKey::StrokeAlpha(alpha.to_bits()));
            self.written.stroke_alpha = Some(alpha);
        }
    }

    /// `q`.
    fn save_state(&mut self) {
        self.content.save_state();
        self.saved.push(self.written);
    }

    /// `Q` (`gfx.Restore(stateStack.Pop())`); an error when nothing was saved (`Stack.Pop` of an empty stack).
    fn restore_state(&mut self) -> GraphicsResult<()> {
        let written = self.saved.pop().ok_or_else(|| GraphicsError::InvalidOperation("Stack empty.".to_string()))?;
        self.content.restore_state();
        self.written = written;
        Ok(())
    }

    /// The pen of a key (`GetPen`).
    fn pen(&self, key: GraphicsKey) -> GraphicsResult<Pen> {
        self.pens.get(&key).copied().ok_or_else(|| missing("pen"))
    }

    /// The color of a brush (`GetBrush`).
    fn brush(&self, key: GraphicsKey) -> GraphicsResult<CmykColor> {
        self.brushes.get(&key).copied().ok_or_else(|| missing("brush"))
    }

    /// Appends a path given as parts (`GetXGraphicsPath`); false when nothing was appended.
    fn append_parts(&mut self, parts: &[GraphicsPathPart]) -> bool {
        let mut start = PointF::new(0.0, 0.0);
        let mut current: Option<PointF> = None;
        let mut any = false;
        for part in parts {
            match part.kind {
                GraphicsPathPartKind::Start => {
                    if let Some(p) = part.points.first() {
                        start = *p;
                    }
                    current = None;
                }
                GraphicsPathPartKind::Lines | GraphicsPathPartKind::Beziers => {
                    if part.points.is_empty() {
                        continue;
                    }
                    match current {
                        None => {
                            self.content.move_to(start.x, start.y);
                        }
                        Some(c) if c != start => {
                            self.content.line_to(start.x, start.y);
                        }
                        Some(_) => {}
                    }
                    if part.kind == GraphicsPathPartKind::Lines {
                        for p in &part.points {
                            self.content.line_to(p.x, p.y);
                        }
                    } else {
                        for c in part.points.as_chunks::<3>().0 {
                            self.content.cubic_to(c[0].x, c[0].y, c[1].x, c[1].y, c[2].x, c[2].y);
                        }
                    }
                    if let Some(last) = part.points.last() {
                        start = *last;
                        current = Some(*last);
                    }
                    any = true;
                }
                GraphicsPathPartKind::Close => {
                    if current.is_some() {
                        self.content.close_path();
                    }
                    current = None;
                }
            }
        }
        any
    }

    /// Appends a polyline, closed when asked.
    fn append_polyline(&mut self, pts: &[PointF], close: bool) -> GraphicsResult<()> {
        if pts.len() < 2 {
            return Err(GraphicsError::Argument("An array with at least 2 points is required.".to_string()));
        }
        self.content.move_to(pts[0].x, pts[0].y);
        for p in &pts[1..] {
            self.content.line_to(p.x, p.y);
        }
        if close {
            self.content.close_path();
        }
        Ok(())
    }

    /// Appends an ellipse as four cubic Bezier curves.
    fn append_ellipse(&mut self, center: PointF, rx: f32, ry: f32) {
        let (cx, cy) = (center.x, center.y);
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        self.content.move_to(cx + rx, cy);
        self.content.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
        self.content.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
        self.content.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
        self.content.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
        self.content.close_path();
    }

    /// Appends an arc of a circle (angles in degrees, clockwise with y downwards) as cubic Bezier curves of at most
    /// 90 degrees.
    fn append_arc(&mut self, center: PointF, radius: f32, start_angle: f32, sweep_angle: f32) {
        let segments = (f64::from(sweep_angle.abs()) / 90.0).ceil().max(1.0) as usize;
        let step = f64::from(sweep_angle).to_radians() / segments as f64;
        let (cx, cy, r) = (f64::from(center.x), f64::from(center.y), f64::from(radius));
        let mut a = f64::from(start_angle).to_radians();
        let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
        self.content.move_to((cx + r * a.cos()) as f32, (cy + r * a.sin()) as f32);
        for _ in 0..segments {
            let b = a + step;
            let (p0x, p0y) = (cx + r * a.cos(), cy + r * a.sin());
            let (p3x, p3y) = (cx + r * b.cos(), cy + r * b.sin());
            let (p1x, p1y) = (p0x - k * a.sin(), p0y + k * a.cos());
            let (p2x, p2y) = (p3x + k * b.sin(), p3y - k * b.cos());
            self.content.cubic_to(p1x as f32, p1y as f32, p2x as f32, p2y as f32, p3x as f32, p3y as f32);
            a = b;
        }
    }

    /// Appends a Skia path (`AddSkiaPathToPdfPath`): quadratic curves become cubic curves, conics are first
    /// converted to quadratic curves.
    fn append_sk_path(&mut self, path: &sk::Path) {
        let points = path.points();
        let weights = path.conic_weights();
        let (mut ip, mut iw) = (0usize, 0usize);
        let mut last = sk::Point::new(0.0, 0.0);
        for verb in path.verbs() {
            match verb {
                sk::PathVerb::Move => {
                    if let Some(p) = points.get(ip) {
                        self.content.move_to(p.x, p.y);
                        last = *p;
                    }
                    ip += 1;
                }
                sk::PathVerb::Line => {
                    if let Some(p) = points.get(ip) {
                        self.content.line_to(p.x, p.y);
                        last = *p;
                    }
                    ip += 1;
                }
                sk::PathVerb::Quad => {
                    if let (Some(p1), Some(p2)) = (points.get(ip), points.get(ip + 1)) {
                        self.quad_to(last, *p1, *p2);
                        last = *p2;
                    }
                    ip += 2;
                }
                sk::PathVerb::Conic => {
                    if let (Some(p1), Some(p2), Some(w)) = (points.get(ip), points.get(ip + 1), weights.get(iw)) {
                        let pow2 = 2;
                        let mut quads = vec![sk::Point::new(0.0, 0.0); 1 + 2 * (1 << pow2)];
                        if let Some(count) = sk::Path::convert_conic_to_quads(last, *p1, *p2, *w, &mut quads, pow2) {
                            for q in 0..count {
                                self.quad_to(quads[2 * q], quads[1 + 2 * q], quads[2 + 2 * q]);
                            }
                        }
                        last = *p2;
                    }
                    ip += 2;
                    iw += 1;
                }
                sk::PathVerb::Cubic => {
                    if let (Some(p1), Some(p2), Some(p3)) = (points.get(ip), points.get(ip + 1), points.get(ip + 2)) {
                        self.content.cubic_to(p1.x, p1.y, p2.x, p2.y, p3.x, p3.y);
                        last = *p3;
                    }
                    ip += 3;
                }
                sk::PathVerb::Close => {
                    self.content.close_path();
                }
            }
        }
    }

    /// A quadratic curve from `p0` as a cubic curve.
    fn quad_to(&mut self, p0: sk::Point, p1: sk::Point, p2: sk::Point) {
        let (p0x, p0y, p1x, p1y, p2x, p2y) =
            (f64::from(p0.x), f64::from(p0.y), f64::from(p1.x), f64::from(p1.y), f64::from(p2.x), f64::from(p2.y));
        let c1x = p0x + (2.0 / 3.0) * (p1x - p0x);
        let c1y = p0y + (2.0 / 3.0) * (p1y - p0y);
        let c2x = p2x + (2.0 / 3.0) * (p1x - p2x);
        let c2y = p2y + (2.0 / 3.0) * (p1y - p2y);
        self.content.cubic_to(c1x as f32, c1y as f32, c2x as f32, c2y as f32, p2.x, p2.y);
    }

    /// Fills the current path with a fill mode.
    fn fill(&mut self, mode: AreaFillMode) {
        match mode {
            AreaFillMode::Alternate => self.content.fill_even_odd(),
            AreaFillMode::Winding => self.content.fill_nonzero(),
        };
    }

    /// Clips to the current path with a fill mode and ends it.
    fn clip(&mut self, mode: AreaFillMode) {
        match mode {
            AreaFillMode::Alternate => self.content.clip_even_odd(),
            AreaFillMode::Winding => self.content.clip_nonzero(),
        };
        self.content.end_path();
    }

    /// Draws one image (`XImage.FromStream` and `DrawImage`): the PNG of the bitmap, decoded and embedded.
    fn draw_image(
        &mut self,
        bm: &dyn GraphicsBitmap,
        rectangle: RectangleF,
        scaling: BitmapScaling,
    ) -> GraphicsResult<()> {
        let mut png = Vec::new();
        if !bm.write_to_stream(GraphicsBitmapFormat::Png, &mut png, 100)? {
            return Ok(());
        }
        let Some(image) = sk::Image::from_encoded(sk::Data::new_copy(&png)) else {
            return Err(GraphicsError::InvalidOperation("cannot decode the PNG of the bitmap".to_string()));
        };
        let (width, height) = (image.width(), image.height());
        let info = sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
        let row_bytes = info.min_row_bytes();
        let mut rgba = vec![0u8; info.compute_byte_size(row_bytes)];
        if !image.read_pixels(&info, &mut rgba, row_bytes, (0, 0), sk::image::CachingHint::Allow) {
            return Err(GraphicsError::InvalidOperation("cannot read the pixels of the bitmap".to_string()));
        }
        let pixels = rgba.as_chunks::<4>().0;
        let rgb: Vec<u8> = pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let opaque = pixels.iter().all(|p| p[3] == 255);
        let rgb = crate::deflate(&rgb).map_err(graphics_error)?;
        let alpha = if opaque {
            None
        } else {
            Some(crate::deflate(&pixels.iter().map(|p| p[3]).collect::<Vec<u8>>()).map_err(graphics_error)?)
        };
        let interpolate = scaling != BitmapScaling::NearestNeighbor;
        let image_ref = {
            let mut doc = lock(&self.doc);
            let image_ref = doc.allocate();
            let mask_ref = alpha.as_ref().map(|_| doc.allocate());
            let mut xobject = doc.pdf.image_xobject(image_ref, &rgb);
            xobject.width(width).height(height).bits_per_component(8);
            xobject.filter(Filter::FlateDecode);
            xobject.color_space().device_rgb();
            xobject.interpolate(interpolate);
            if let Some(mask) = mask_ref {
                xobject.s_mask(mask);
            }
            xobject.finish();
            if let (Some(mask), Some(alpha)) = (mask_ref, alpha.as_ref()) {
                let mut xobject = doc.pdf.image_xobject(mask, alpha);
                xobject.width(width).height(height).bits_per_component(8);
                xobject.filter(Filter::FlateDecode);
                xobject.color_space().device_gray();
                xobject.interpolate(interpolate);
                xobject.finish();
            }
            image_ref
        };
        let name = format!("PPIm{}", image_ref.get());
        self.x_objects.push((name.clone(), image_ref));
        self.realize_blend();
        self.content.save_state();
        self.content.transform([
            rectangle.width,
            0.0,
            0.0,
            -rectangle.height,
            rectangle.x,
            rectangle.y + rectangle.height,
        ]);
        self.content.x_object(Name(name.as_bytes()));
        self.content.restore_state();
        Ok(())
    }

    /// `DrawBitmapPartSplit`: draws a part too large for one piece as four quarters.
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap_part_split(
        &mut self,
        bm: &dyn GraphicsBitmap,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        let (x_src_split, y_src_split) = (x + width / 2, y + height / 2);
        let x_dest_split = rectangle.x + rectangle.width * (x_src_split - x) as f32 / width as f32;
        let y_dest_split = rectangle.y + rectangle.height * (y_src_split - y) as f32 / height as f32;
        let (right, bottom) = (rectangle.x + rectangle.width, rectangle.y + rectangle.height);
        let ltrb = |l: f32, t: f32, r: f32, b: f32| RectangleF::new(l, t, r - l, b - t);
        self.draw_bitmap_part(
            bm,
            x,
            y,
            x_src_split - x,
            y_src_split - y,
            ltrb(rectangle.x, rectangle.y, x_dest_split, y_dest_split),
            scaling_mode,
        )?;
        self.draw_bitmap_part(
            bm,
            x_src_split,
            y,
            x + width - x_src_split,
            y_src_split - y,
            ltrb(x_dest_split, rectangle.y, right, y_dest_split),
            scaling_mode,
        )?;
        self.draw_bitmap_part(
            bm,
            x,
            y_src_split,
            x_src_split - x,
            y + height - y_src_split,
            ltrb(rectangle.x, y_dest_split, x_dest_split, bottom),
            scaling_mode,
        )?;
        self.draw_bitmap_part(
            bm,
            x_src_split,
            y_src_split,
            x + width - x_src_split,
            y + height - y_src_split,
            ltrb(x_dest_split, y_dest_split, right, bottom),
            scaling_mode,
        )
    }

    /// The resource name of a font of the document, added to the page on first use.
    fn font_name(&mut self, font_ref: Ref) -> String {
        if let Some((name, _)) = self.fonts.iter().find(|(_, r)| *r == font_ref) {
            return name.clone();
        }
        let name = format!("PPF{}", font_ref.get());
        self.fonts.push((name.clone(), font_ref));
        name
    }

    /// Puts an imported page under the drawing (`BeginCopiedPage`).
    pub(crate) fn set_copied_page(&mut self, copied: CopiedPage) {
        self.copied = Some(copied);
    }

    /// Draws the form XObject of an imported page (`XGraphics.DrawImage(XPdfForm, XRect)` of `BeginCopiedPartialPage`)
    /// with its media box top left corner at (0, 0) and one point of the page as 100/72 units, y downwards.
    pub(crate) fn draw_form(&mut self, form: Ref, media_box: [f32; 4]) {
        let name = format!("PPFm{}", form.get());
        self.x_objects.push((name.clone(), form));
        let scale = 100.0 / 72.0;
        self.content.save_state();
        self.content.transform([scale, 0.0, 0.0, -scale, -media_box[0] * scale, media_box[3] * scale]);
        self.content.x_object(Name(name.as_bytes()));
        self.content.restore_state();
    }

    /// The page dictionary of a copied page: the boxes and rotation of the imported page, its resources with the
    /// resources of the drawing added, its contents followed by the content of the drawing, and the transparency
    /// group of the document: as PDFsharp, the group of the imported page is replaced by a group in the color space
    /// of the document (the C# copy of the DeviceCMYK page of `Lincoln-CMYK.pdf` in an RGB document has a
    /// DeviceRGB group).
    fn copied_page_dict(&self, copied: CopiedPage, pages: Ref, content: Ref, cmyk: bool) -> Value {
        let rect = |r: [f32; 4]| Value::Array(r.iter().map(|&v| Value::Real(f64::from(v))).collect());
        let reference = |r: Ref| Value::Ref(r.get() as u32, 0);
        let mut resources = match copied.resources {
            Value::Dict(d) => d,
            _ => Vec::new(),
        };
        for (category, entries) in
            [(&b"Font"[..], &self.fonts), (&b"XObject"[..], &self.x_objects), (&b"ExtGState"[..], &self.ext_gstates)]
        {
            if entries.is_empty() {
                continue;
            }
            let ours = entries.iter().map(|(name, r)| (name.as_bytes().to_vec(), reference(*r)));
            match resources.iter_mut().find(|(k, _)| k == category) {
                Some((_, Value::Dict(dict))) => dict.extend(ours),
                Some((_, other)) => *other = Value::Dict(ours.collect()),
                None => resources.push((category.to_vec(), Value::Dict(ours.collect()))),
            }
        }
        let mut contents: Vec<Value> = copied.contents.iter().map(|r| reference(*r)).collect();
        contents.push(reference(content));
        let group = Value::Dict(vec![
            (b"Type".to_vec(), Value::Name(b"Group".to_vec())),
            (b"S".to_vec(), Value::Name(b"Transparency".to_vec())),
            (b"CS".to_vec(), Value::Name(if cmyk { b"DeviceCMYK".to_vec() } else { b"DeviceRGB".to_vec() })),
        ]);
        let mut page = vec![
            (b"Type".to_vec(), Value::Name(b"Page".to_vec())),
            (b"Parent".to_vec(), reference(pages)),
            (b"MediaBox".to_vec(), rect(copied.media_box)),
        ];
        if let Some(crop) = copied.crop_box {
            page.push((b"CropBox".to_vec(), rect(crop)));
        }
        for (key, value) in copied.other_boxes {
            page.push((key.to_vec(), value));
        }
        if let Some(rotate) = copied.rotate {
            page.push((b"Rotate".to_vec(), Value::Int(rotate)));
        }
        page.push((b"Resources".to_vec(), Value::Dict(resources)));
        page.push((b"Contents".to_vec(), Value::Array(contents)));
        page.push((b"Group".to_vec(), group));
        Value::Dict(page)
    }

    /// Writes the page into the document (the `Dispose` of the target at `EndPage`): the content stream, closed
    /// with a `Q` for every state still saved, and the page with its boxes, resources and transparency group.
    pub fn finish(mut self) -> Result<(), PdfError> {
        while self.saved.pop().is_some() {
            self.content.restore_state();
        }
        let content = std::mem::replace(&mut self.content, Content::new()).finish();
        let content = crate::deflate(&content)?;
        let mut doc = lock(&self.doc);
        let content_ref = doc.allocate();
        let pages = doc.pages;
        let cmyk = doc.cmyk_mode;
        doc.pdf.stream(content_ref, &content).filter(Filter::FlateDecode);
        if let Some(copied) = self.copied.take() {
            let page = self.copied_page_dict(copied, pages, content_ref, cmyk);
            write_value(doc.pdf.indirect(self.page), &page);
            return Ok(());
        }
        let rect = Rect::new(0.0, 0.0, self.size.width, self.size.height);
        let mut page = doc.pdf.page(self.page);
        page.parent(pages)
            .media_box(rect)
            .crop_box(rect)
            .bleed_box(rect)
            .trim_box(rect)
            .art_box(rect)
            .contents(content_ref);
        {
            let mut group = page.group();
            group.transparency();
            if cmyk {
                group.color_space().device_cmyk();
            } else {
                group.color_space().device_rgb();
            }
        }
        let mut resources = page.resources();
        if !self.fonts.is_empty() {
            let mut fonts = resources.fonts();
            for (name, r) in &self.fonts {
                fonts.pair(Name(name.as_bytes()), *r);
            }
        }
        if !self.x_objects.is_empty() {
            let mut x_objects = resources.x_objects();
            for (name, r) in &self.x_objects {
                x_objects.pair(Name(name.as_bytes()), *r);
            }
        }
        if !self.ext_gstates.is_empty() {
            let mut states = resources.ext_g_states();
            for (name, r) in &self.ext_gstates {
                states.pair(Name(name.as_bytes()), *r);
            }
        }
        resources.finish();
        page.finish();
        Ok(())
    }
}

impl PdfPageTarget for PdfGraphicsTarget {
    fn finish_page(self: Box<Self>) -> GraphicsResult<()> {
        (*self).finish().map_err(graphics_error)
    }
}

impl GraphicsTarget for PdfGraphicsTarget {
    /// `Intensity`: always 1.
    fn intensity(&self) -> f32 {
        1.0
    }

    /// Only an intensity of 1 is supported.
    fn set_intensity(&mut self, value: f32) -> GraphicsResult<()> {
        if value != 1.0 {
            return Err(GraphicsError::Argument("Only intensities of 1.0 are supported".to_string()));
        }
        Ok(())
    }

    /// `PushTransform`: saves the state and prepends the matrix.
    fn push_transform(&mut self, matrix: &Matrix) -> GraphicsResult<()> {
        self.save_state();
        let e = matrix.elements();
        self.content.transform([e[0], e[1], e[2], e[3], e[4], e[5]]);
        Ok(())
    }

    fn pop_transform(&mut self) -> GraphicsResult<()> {
        self.restore_state()
    }

    fn push_clip_path(&mut self, path_key: GraphicsKey) -> GraphicsResult<()> {
        let (parts, mode) = self.paths.get(&path_key).cloned().ok_or_else(|| missing("path"))?;
        self.push_clip_parts(&parts, mode)
    }

    fn push_clip_rect(&mut self, rectangle: RectangleF) -> GraphicsResult<()> {
        self.save_state();
        self.content.rect(rectangle.x, rectangle.y, rectangle.width, rectangle.height);
        self.clip(AreaFillMode::Winding);
        Ok(())
    }

    /// `PushClip(RectangleF[])`: the rectangles as one path in the alternate fill mode (the default of
    /// `XGraphicsPath`).
    fn push_clip_rects(&mut self, rectangles: &[RectangleF]) -> GraphicsResult<()> {
        self.save_state();
        if rectangles.is_empty() {
            // An empty path clips everything.
            self.content.rect(0.0, 0.0, 0.0, 0.0);
        }
        for r in rectangles {
            self.content.rect(r.x, r.y, r.width, r.height);
        }
        self.clip(AreaFillMode::Alternate);
        Ok(())
    }

    fn push_clip_parts(&mut self, parts: &[GraphicsPathPart], winding_mode: AreaFillMode) -> GraphicsResult<()> {
        self.save_state();
        if !self.append_parts(parts) {
            self.content.rect(0.0, 0.0, 0.0, 0.0);
        }
        self.clip(winding_mode);
        Ok(())
    }

    fn pop_clip(&mut self) -> GraphicsResult<()> {
        self.restore_state()
    }

    /// Not supported (C#: nothing).
    fn push_anti_aliasing(&mut self, _anti_alias: bool) -> GraphicsResult<()> {
        Ok(())
    }

    /// Not supported (C#: nothing).
    fn pop_anti_aliasing(&mut self) -> GraphicsResult<()> {
        Ok(())
    }

    /// `PushBlending`: Darken is supported (`XBlendMode.Darken`).
    fn push_blending(&mut self, blend_mode: BlendMode) -> GraphicsResult<bool> {
        self.blend_stack.push(self.darken);
        self.darken = blend_mode == BlendMode::Darken;
        Ok(self.darken)
    }

    fn pop_blending(&mut self) -> GraphicsResult<()> {
        self.darken =
            self.blend_stack.pop().ok_or_else(|| GraphicsError::InvalidOperation("Stack empty.".to_string()))?;
        Ok(())
    }

    fn create_path(
        &mut self,
        key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        if self.paths.contains_key(&key) {
            return Err(duplicate("path"));
        }
        self.paths.insert(key, (parts.to_vec(), winding_mode));
        Ok(())
    }

    fn create_solid_brush(&mut self, key: GraphicsKey, color: CmykColor) -> GraphicsResult<()> {
        if self.brushes.contains_key(&key) {
            return Err(duplicate("brush"));
        }
        self.brushes.insert(key, color);
        Ok(())
    }

    fn supports_pattern_brushes(&self) -> bool {
        false
    }

    /// Not supported (`NotSupportedException`).
    fn create_pattern_brush(
        &mut self,
        _size: SizeF,
        _angle: f32,
        _bitmap_width: i32,
        _bitmap_height: i32,
    ) -> GraphicsResult<Box<dyn BrushTarget>> {
        Err(GraphicsError::NotSupported("Pattern brushes are not supported in PDF.".to_string()))
    }

    fn create_pen_brush(
        &mut self,
        key: GraphicsKey,
        brush_key: GraphicsKey,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        let color = self.brush(brush_key)?;
        self.create_pen(key, color, width, caps, join, miter_limit)
    }

    fn create_pen(
        &mut self,
        key: GraphicsKey,
        color: CmykColor,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        if self.pens.contains_key(&key) {
            return Err(duplicate("pen"));
        }
        self.pens.insert(key, Pen { color, width, cap: caps, join, miter_limit });
        Ok(())
    }

    /// `CreateFont`: a [`SkiaFont`], which gives the shaping and the typefaces of the text.
    fn create_font(
        &mut self,
        key: GraphicsKey,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<()> {
        if self.font_map.contains_key(&key) {
            return Err(duplicate("font"));
        }
        self.font_map.insert(key, SkiaFont::new(family_name, em_height, effects)?);
        Ok(())
    }

    fn has_path(&self, path_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.paths.contains_key(&path_key))
    }

    fn has_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.brushes.contains_key(&brush_key))
    }

    fn has_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.pens.contains_key(&pen_key))
    }

    fn has_font(&self, font_key: GraphicsKey) -> GraphicsResult<bool> {
        Ok(self.font_map.contains_key(&font_key))
    }

    fn draw_line(&mut self, pen_key: GraphicsKey, start: PointF, finish: PointF) -> GraphicsResult<()> {
        let pen = self.pen(pen_key)?;
        self.realize_pen(pen);
        self.content.move_to(start.x, start.y);
        self.content.line_to(finish.x, finish.y);
        self.content.stroke();
        Ok(())
    }

    fn draw_arc(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GraphicsResult<()> {
        let pen = self.pen(pen_key)?;
        // A sweep angle of 0 makes PDFsharp write a corrupt PDF, so C# draws only positive sweeps.
        if sweep_angle > 0.0 {
            self.realize_pen(pen);
            self.append_arc(center, radius, start_angle, sweep_angle);
            self.content.stroke();
        }
        Ok(())
    }

    fn draw_ellipse(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let pen = self.pen(pen_key)?;
        self.realize_pen(pen);
        self.append_ellipse(center, radius_x, radius_y);
        self.content.stroke();
        Ok(())
    }

    fn fill_ellipse(
        &mut self,
        brush_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        let color = self.brush(brush_key)?;
        self.realize_fill(color);
        self.append_ellipse(center, radius_x, radius_y);
        self.fill(AreaFillMode::Winding);
        Ok(())
    }

    fn draw_rectangle(&mut self, pen_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        let pen = self.pen(pen_key)?;
        self.realize_pen(pen);
        self.content.rect(rect.x, rect.y, rect.width, rect.height);
        self.content.stroke();
        Ok(())
    }

    fn fill_rectangle(&mut self, brush_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        let color = self.brush(brush_key)?;
        self.realize_fill(color);
        self.content.rect(rect.x, rect.y, rect.width, rect.height);
        self.fill(AreaFillMode::Winding);
        Ok(())
    }

    fn draw_polygon(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        let pen = self.pen(pen_key)?;
        self.realize_pen(pen);
        self.append_polyline(pts, true)?;
        self.content.stroke();
        Ok(())
    }

    fn draw_polyline(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        let pen = self.pen(pen_key)?;
        self.realize_pen(pen);
        self.append_polyline(pts, false)?;
        self.content.stroke();
        Ok(())
    }

    fn fill_polygon(
        &mut self,
        brush_key: GraphicsKey,
        pts: &[PointF],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let color = self.brush(brush_key)?;
        self.realize_fill(color);
        self.append_polyline(pts, true)?;
        self.fill(winding_mode);
        Ok(())
    }

    fn draw_path(&mut self, pen_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let (parts, _) = self.paths.get(&path_key).cloned().ok_or_else(|| missing("path"))?;
        self.draw_path_parts(pen_key, &parts)
    }

    fn draw_path_parts(&mut self, pen_key: GraphicsKey, parts: &[GraphicsPathPart]) -> GraphicsResult<()> {
        let pen = self.pen(pen_key)?;
        self.realize_pen(pen);
        if self.append_parts(parts) {
            self.content.stroke();
        }
        Ok(())
    }

    fn fill_path(&mut self, brush_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        let (parts, mode) = self.paths.get(&path_key).cloned().ok_or_else(|| missing("path"))?;
        self.fill_path_parts(brush_key, &parts, mode)
    }

    fn fill_path_parts(
        &mut self,
        brush_key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        let color = self.brush(brush_key)?;
        self.realize_fill(color);
        if self.append_parts(parts) {
            self.fill(winding_mode);
        }
        Ok(())
    }

    /// `DrawText`: the glyphs shaped by HarfBuzz, each at its position on the baseline, in the embedded subset of
    /// its typeface (the typeface of a fallback font for the characters the main typeface lacks).
    fn draw_text(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        brush_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let font = self.font_map.get(&font_key).cloned().ok_or_else(|| missing("font"))?;
        let color = self.brush(brush_key)?;
        let em = font.em_height();
        let glyphs = font.enhanced_typeface().get_glyph_positions(text, sk::Point::new(upper_left.x, upper_left.y), em);
        if glyphs.is_empty() {
            return Ok(());
        }
        self.realize_fill(color);
        let mut in_text = false;
        let mut current_font: Option<Ref> = None;
        for glyph in &glyphs {
            // PDFsharp draws nothing for an empty string.
            let Some(first) = glyph.glyph_text.chars().next() else {
                continue;
            };
            let embedded = lock(&self.doc).use_glyph(&glyph.typeface, glyph.glyph_id, first);
            match embedded {
                Some((font_ref, cid)) => {
                    if !in_text {
                        self.content.begin_text();
                        in_text = true;
                    }
                    if current_font != Some(font_ref) {
                        let name = self.font_name(font_ref);
                        self.content.set_font(Name(name.as_bytes()), em);
                        current_font = Some(font_ref);
                    }
                    self.content.set_text_matrix([1.0, 0.0, 0.0, -1.0, glyph.position.x, glyph.position.y]);
                    self.content.show(Str(&cid.to_be_bytes()));
                }
                None => {
                    if in_text {
                        self.content.end_text();
                        in_text = false;
                        current_font = None;
                    }
                    let sk_font = sk::Font::from_typeface(glyph.typeface.clone(), em);
                    if let Some(path) = sk_font.get_path(glyph.glyph_id) {
                        let path = path.with_offset((glyph.position.x, glyph.position.y));
                        self.append_sk_path(&path);
                        self.fill(AreaFillMode::Winding);
                    }
                }
            }
        }
        if in_text {
            self.content.end_text();
        }
        Ok(())
    }

    /// `DrawTextOutline`: the outlines of the shaped glyphs (`EnhancedTypeface.GetTextPath`) stroked with the pen.
    fn draw_text_outline(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        pen_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        let font = self.font_map.get(&font_key).cloned().ok_or_else(|| missing("font"))?;
        let pen = self.pen(pen_key)?;
        let path =
            font.enhanced_typeface().get_text_path(text, sk::Point::new(upper_left.x, upper_left.y), font.em_height());
        self.realize_pen(pen);
        if path.count_verbs() > 0 {
            self.append_sk_path(&path);
            self.content.stroke();
        }
        Ok(())
    }

    fn draw_bitmap(
        &mut self,
        bm: &dyn GraphicsBitmap,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        if i64::from(bm.pixel_width()) * i64::from(bm.pixel_height()) > BITMAP_DRAW_LIMIT {
            // Very large bitmaps aren't drawn in one piece.
            return self.draw_bitmap_part_split(bm, 0, 0, bm.pixel_width(), bm.pixel_height(), rectangle, scaling_mode);
        }
        self.draw_image(bm, rectangle, scaling_mode)
    }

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
        if i64::from(width) * i64::from(height) > BITMAP_DRAW_LIMIT {
            // Very large bitmaps aren't drawn in one piece.
            return self.draw_bitmap_part_split(bm, x, y, width, height, rectangle, scaling_mode);
        }
        let cropped = bm.crop(x, y, width, height)?;
        self.draw_image(cropped.as_ref(), rectangle, scaling_mode)
    }
}
