//! The drawing of the viewer with the Skia back end: the map display as a [`ThreadsafeDrawing`]
//! (`AvPurplePen/CacheableMapDisplay.cs`), the highlights (`AvPurplePen/HighlightDrawing.cs`) and the frame
//! composed in memory when a highlight inverts the map below it (the `Difference` blending of `HighlightDrawing`,
//! which egui cannot do on the screen).
//!
//! The Skia graphics targets are created and dropped inside each call (they hold `Rc`), so only plain pixels cross
//! threads.

use super::cache::{Layer, RenderedImage, ThreadsafeDrawing};
use super::geom::{MatrixD, RectD};
use pp_core::geometry::RectangleF;
use pp_core::highlights::MapViewerHighlight;
use pp_core::map_display::MapDisplay;
use pp_core::swop_color_converter::SwopColorConverter;
use pp_graphics::graphics_target::{ColorConverter, GraphicsError, GraphicsTarget};
use pp_skia::SkiaGraphicsTarget;
use pp_skia::skia_safe as sk;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The map display drawn by the cache (`CacheableMapDisplay`): an immutable snapshot of the display of the
/// controller and its bounds.
pub struct CacheableMapDisplay {
    /// The snapshot.
    display: Arc<MapDisplay>,
    /// `mapDisplay.Bounds`, read when the snapshot was taken.
    bounds: RectD,
}

impl std::fmt::Debug for CacheableMapDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheableMapDisplay").field("bounds", &self.bounds).finish_non_exhaustive()
    }
}

impl CacheableMapDisplay {
    /// A drawing of a map display snapshot.
    pub fn new(display: Arc<MapDisplay>) -> CacheableMapDisplay {
        let bounds = RectD::from_rectangle_f(display.bounds());
        CacheableMapDisplay { display, bounds }
    }

    /// The snapshot.
    pub fn display(&self) -> &Arc<MapDisplay> {
        &self.display
    }
}

/// A raster surface like the `WriteableBitmap` of `SkiaWriteableBitmapUtil.DrawToBitmap`: BGRA, premultiplied,
/// unknown pixel geometry.
fn new_surface(width: i32, height: i32) -> Result<sk::Surface, String> {
    let info = sk::ImageInfo::new((width, height), sk::ColorType::BGRA8888, sk::AlphaType::Premul, None);
    let props = sk::SurfaceProps::new(sk::SurfacePropsFlags::default(), sk::PixelGeometry::Unknown);
    sk::surfaces::raster(&info, None, Some(&props)).ok_or_else(|| format!("cannot create a {width} x {height} surface"))
}

/// The premultiplied RGBA pixels of a surface.
fn read_rgba(surface: &mut sk::Surface) -> Result<RenderedImage, String> {
    let (width, height) = (surface.width(), surface.height());
    let info = sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let row_bytes = info.min_row_bytes();
    let mut rgba = vec![0u8; info.compute_byte_size(row_bytes)];
    if surface.read_pixels(&info, &mut rgba, row_bytes, (0, 0)) {
        Ok(RenderedImage { rgba, width, height })
    } else {
        Err("cannot read the pixels of the map".to_string())
    }
}

/// `GeometryUtil.CreateRectangleTransform` in single precision: maps `source` onto `dest` without flipping.
pub fn rectangle_transform(source: sk::Rect, dest: sk::Rect) -> sk::Matrix {
    let scale_x = dest.width() / source.width();
    let scale_y = dest.height() / source.height();
    let translate_x = dest.left - source.left * scale_x;
    let translate_y = dest.top - source.top * scale_y;
    sk::Matrix::new_all(scale_x, 0.0, translate_x, 0.0, scale_y, translate_y, 0.0, 0.0, 1.0)
}

impl ThreadsafeDrawing for CacheableMapDisplay {
    fn bounds(&self) -> RectD {
        self.bounds
    }

    /// `InProgressRender.Start` and `ThreadsafeDraw`: the canvas maps the rectangle onto the bitmap without
    /// flipping (row 0 is the smallest y); the bitmap is transparent but for the white paper inside the bounds.
    fn render(&self, rect: RectD, pixel_size: (i32, i32), cancel: &AtomicBool) -> Result<RenderedImage, String> {
        let (width, height) = pixel_size;
        let mut surface = new_surface(width, height)?;
        let rect_to_draw =
            sk::Rect::new(rect.left() as f32, rect.top() as f32, rect.right() as f32, rect.bottom() as f32);
        {
            let canvas = surface.canvas();
            canvas.concat(&rectangle_transform(rect_to_draw, sk::Rect::new(0.0, 0.0, width as f32, height as f32)));
            let r = rect_to_draw;
            let min_resolution = (r.width() / width as f32).min(r.height() / height as f32);
            canvas.clear(sk::Color::TRANSPARENT);
            let b = &self.bounds;
            let (bl, bt, br, bb) = (b.left() as f32, b.top() as f32, b.right() as f32, b.bottom() as f32);
            let paper = sk::Rect::new(bl.max(r.left), bt.max(r.top), br.min(r.right), bb.min(r.bottom));
            if paper.width() > 0.0 && paper.height() > 0.0 {
                let mut paint = sk::Paint::default();
                paint.set_color(sk::Color::WHITE);
                paint.set_style(sk::PaintStyle::Fill);
                canvas.draw_rect(paper, &paint);
            }
            let converter: Arc<dyn ColorConverter> = SwopColorConverter::instance();
            let mut g = SkiaGraphicsTarget::new(canvas, Some(converter), 1.0);
            let check = || if cancel.load(Ordering::SeqCst) { Err(GraphicsError::Canceled) } else { Ok(()) };
            let vis = RectangleF::new(r.left, r.top, r.width(), r.height());
            self.display.draw(&mut g, vis, min_resolution, Some(&check)).map_err(|e| e.to_string())?;
        }
        read_rgba(&mut surface)
    }
}

/// Draws a group of highlights on a transparent bitmap of the pixel size of the view (`DrawGroup`), with
/// anti-aliasing, in physical pixels through `world_to_phys`.
pub fn render_highlights(
    group: &[&Arc<dyn MapViewerHighlight>],
    pixel_size: (i32, i32),
    world_to_phys: &MatrixD,
    layout_scale: f64,
) -> Result<RenderedImage, String> {
    let mut surface = new_surface(pixel_size.0.max(1), pixel_size.1.max(1))?;
    {
        let canvas = surface.canvas();
        canvas.clear(sk::Color::TRANSPARENT);
        let mut g = SkiaGraphicsTarget::new(canvas, None, 1.0);
        g.push_anti_aliasing(true).map_err(|e| e.to_string())?;
        let xform = world_to_phys.to_matrix();
        for highlight in group {
            highlight.draw_highlight(&mut g, &xform, layout_scale).map_err(|e| e.to_string())?;
        }
        g.pop_anti_aliasing().map_err(|e| e.to_string())?;
    }
    read_rgba(&mut surface)
}

/// The physical pixel rectangle `(left, top, right, bottom)` of a world rectangle.
pub fn world_rect_to_pixels(world_to_phys: &MatrixD, rect: RectD) -> (f32, f32, f32, f32) {
    use super::geom::PointD;
    let p0 = world_to_phys.transform(PointD::new(rect.left(), rect.bottom()));
    let p1 = world_to_phys.transform(PointD::new(rect.right(), rect.top()));
    (p0.x as f32, p0.y as f32, p1.x as f32, p1.y as f32)
}

/// An image of premultiplied RGBA pixels as a Skia image.
pub fn to_sk_image(image: &RenderedImage) -> Option<sk::Image> {
    let info = sk::ImageInfo::new((image.width, image.height), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    sk::images::raster_from_data(&info, sk::Data::new_copy(&image.rgba), (image.width as usize) * 4)
}

/// Composes the whole frame in memory, for inverting highlights: the surround color, the layers of the cache
/// (flipped as the viewer draws them), the normal highlights, then the inverting highlights with the `Difference`
/// blend mode.
pub fn compose_inverting_frame(
    pixel_size: (i32, i32),
    world_to_phys: &MatrixD,
    view_rect: RectD,
    surround: [u8; 4],
    layers: &[Layer],
    normal: Option<&RenderedImage>,
    inverting: &RenderedImage,
) -> Result<RenderedImage, String> {
    let mut surface = new_surface(pixel_size.0.max(1), pixel_size.1.max(1))?;
    {
        let canvas = surface.canvas();
        canvas.clear(sk::Color::from_argb(surround[3], surround[0], surround[1], surround[2]));
        let (cl, ct, cr, cb) = world_rect_to_pixels(world_to_phys, view_rect);
        canvas.save();
        canvas.clip_rect(sk::Rect::new(cl, ct, cr, cb), None, None);
        let mut paint = sk::Paint::default();
        let sampling = sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::None);
        for layer in layers {
            match layer {
                Layer::Paper(rect) => {
                    let (l, t, r, b) = world_rect_to_pixels(world_to_phys, *rect);
                    paint.set_color(sk::Color::WHITE);
                    canvas.draw_rect(sk::Rect::new(l, t, r, b), &paint);
                }
                Layer::Image { rect, image, .. } => {
                    let Some(img) = to_sk_image(image) else { continue };
                    let (l, t, r, b) = world_rect_to_pixels(world_to_phys, *rect);
                    canvas.save();
                    canvas.translate((0.0, t + b));
                    canvas.scale((1.0, -1.0));
                    canvas.draw_image_rect_with_sampling_options(
                        &img,
                        None,
                        sk::Rect::new(l, t, r, b),
                        sampling,
                        &sk::Paint::default(),
                    );
                    canvas.restore();
                }
            }
        }
        canvas.restore();
        if let Some(normal) = normal.and_then(to_sk_image) {
            canvas.draw_image(&normal, (0, 0), None);
        }
        if let Some(inv) = to_sk_image(inverting) {
            let mut p = sk::Paint::default();
            p.set_blend_mode(sk::BlendMode::Difference);
            canvas.draw_image(&inv, (0, 0), Some(&p));
        }
    }
    read_rgba(&mut surface)
}
