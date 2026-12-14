//! `Skia_Bitmap`, `Skia_Image` and `Skia_Pixmap` of `SkiaGraphicsTarget.cs` as one type, [`SkiaBitmap`], with
//! `SkiaBitmapGraphicsLoader` ([`SkiaBitmapGraphicsLoader`]) and `SkiaBitmapGraphicsTargetProvider`
//! ([`SkiaBitmapGraphicsTargetProvider`]).
//!
//! Mapping: the three C# classes wrap an `SKBitmap`, an `SKImage` and an `SKPixmap`. Here the pixels are always
//! an immutable raster `SkImage` in a shared, replaceable storage (`Arc<RwLock<Image>>`), and the C# class is the
//! [`SkiaBitmapKind`] of the bitmap. The kind decides what differs between the C# classes:
//!
//! | | `Bitmap` (`Skia_Bitmap`) | `Image` (`Skia_Image`) | `Pixmap` (`Skia_Pixmap`) |
//! |---|---|---|---|
//! | `MustCopyBitsForGraphicsTarget` | false | true | true |
//! | `GetGraphicsTarget(false)` | draws on this bitmap | `ArgumentException` | `ArgumentException` |
//! | default `GetOriginalFormat` | `Unknown` (the one-argument constructor) | `None` | `None` |
//!
//! `Crop` returns a `Pixmap` bitmap with the resolutions of the source and format `None`, as in C#. Deviation: the
//! C# crop of a `Skia_Bitmap` or `Skia_Pixmap` (`SKPixmap.ExtractSubset`) shares memory with its source, so later
//! drawing on the source shows in the crop; here the crop is a copy of the pixels at the time of the call.

use crate::bitmap_io::{self, BitmapWithResolution};
use crate::graphics_target::SkiaBitmapGraphicsTarget;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::color::Color;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_target::{
    BitmapGraphicsTarget, BitmapGraphicsTargetProvider, ColorConverter, GraphicsBitmap, GraphicsBitmapFormat,
    GraphicsBitmapLoader, GraphicsError, GraphicsResult,
};
use skia_safe as sk;
use std::sync::{Arc, PoisonError, RwLock};

/// Which C# class a [`SkiaBitmap`] stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkiaBitmapKind {
    /// `Skia_Bitmap` (an `SKBitmap`).
    Bitmap,
    /// `Skia_Image` (an `SKImage`).
    Image,
    /// `Skia_Pixmap` (an `SKPixmap`).
    Pixmap,
}

/// A bitmap of the Skia back end (`Skia_Bitmap`, `Skia_Image` and `Skia_Pixmap`; see the module documentation).
/// Clones share the pixels.
#[derive(Clone)]
pub struct SkiaBitmap {
    /// The C# class this bitmap stands for.
    kind: SkiaBitmapKind,
    /// The pixels, a raster image; `None` once disposed.
    pixels: Option<Arc<RwLock<sk::Image>>>,
    /// The format the bitmap was read from (`originalFormat`).
    original_format: GraphicsBitmapFormat,
    /// Horizontal resolution in dots per inch (`horizontalResolution`).
    horizontal_resolution: f64,
    /// Vertical resolution in dots per inch (`verticalResolution`).
    vertical_resolution: f64,
}

impl std::fmt::Debug for SkiaBitmap {
    /// The kind, size, format and resolutions.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkiaBitmap")
            .field("kind", &self.kind)
            .field("width", &self.pixel_width())
            .field("height", &self.pixel_height())
            .field("original_format", &self.original_format)
            .field("horizontal_resolution", &self.horizontal_resolution)
            .field("vertical_resolution", &self.vertical_resolution)
            .finish()
    }
}

/// An image info without color space (SkiaSharp removes the color space of decoded bitmaps).
pub(crate) fn raster_info(
    width: i32,
    height: i32,
    color_type: sk::ColorType,
    alpha_type: sk::AlphaType,
) -> sk::ImageInfo {
    sk::ImageInfo::new((width, height), color_type, alpha_type, None)
}

/// A raster image of a size filled with zeros, or with a color (`new SKBitmap(...)`, `Erase`), in a new storage.
pub(crate) fn new_storage(
    width: i32,
    height: i32,
    color_type: sk::ColorType,
    alpha_type: sk::AlphaType,
    color: Option<sk::Color>,
) -> GraphicsResult<Arc<RwLock<sk::Image>>> {
    let info = raster_info(width, height, color_type, alpha_type);
    let mut surface = sk::surfaces::raster(&info, None, None)
        .ok_or_else(|| GraphicsError::Argument(format!("Cannot create a bitmap of {width} x {height}")))?;
    surface.canvas().clear(color.unwrap_or(sk::Color::TRANSPARENT));
    Ok(Arc::new(RwLock::new(surface.image_snapshot())))
}

/// A raster copy of an image (an image that is already raster is returned as is).
pub fn to_raster(image: sk::Image) -> GraphicsResult<sk::Image> {
    if image.peek_pixels().is_some() {
        return Ok(image);
    }
    image
        .make_raster_image(None, sk::image::CachingHint::Allow)
        .ok_or_else(|| GraphicsError::InvalidOperation("Cannot read the pixels of the image".to_string()))
}

/// Decodes an image file as `SKBitmap.Decode` does: the codec's own color type, premultiplied alpha instead of
/// unpremultiplied, no color space (no color management); `None` when Skia cannot decode it (`SkiaSharp 3`
/// throws an `ArgumentException` for an unknown format, which `Skia_FileLoader` turns into `null`).
pub fn decode_bitmap(data: &[u8]) -> Option<sk::Image> {
    let Some(mut codec) = sk::Codec::from_data_with_decoders(sk::Data::new_copy(data), &bitmap_io::decoders()) else {
        // The formats this Skia build cannot decode (WebP, TIFF) go through the fallback of `bitmap_io`.
        return bitmap_io::read_bitmap_from_stream(data).ok().map(|b| b.bitmap);
    };
    let codec_info = codec.info();
    let alpha_type = match codec_info.alpha_type() {
        sk::AlphaType::Unpremul => sk::AlphaType::Premul,
        other => other,
    };
    let info = raster_info(codec_info.width(), codec_info.height(), codec_info.color_type(), alpha_type);
    bitmap_io::decode_with_codec(&mut codec, &info).ok()
}

/// The image of a bitmap that the Skia back end can draw: the pixels of a [`SkiaBitmap`]. Any other
/// implementation is the `Debug.Fail("Unexpected IGraphicsBitmap implementation")` of C#.
pub(crate) fn image_of_bitmap(bm: &dyn GraphicsBitmap) -> GraphicsResult<sk::Image> {
    match bm.as_any().and_then(|any| any.downcast_ref::<SkiaBitmap>()) {
        Some(bitmap) => bitmap.image(),
        None => Err(GraphicsError::Argument("Unexpected IGraphicsBitmap implementation".to_string())),
    }
}

impl SkiaBitmap {
    /// A bitmap of a kind on a raster image.
    fn with(kind: SkiaBitmapKind, image: sk::Image, format: GraphicsBitmapFormat, h: f64, v: f64) -> SkiaBitmap {
        SkiaBitmap {
            kind,
            pixels: Some(Arc::new(RwLock::new(image))),
            original_format: format,
            horizontal_resolution: h,
            vertical_resolution: v,
        }
    }

    /// `new Skia_Bitmap(bitmap)`: format `Unknown`, 96 dpi.
    pub fn new_bitmap(image: sk::Image) -> GraphicsResult<SkiaBitmap> {
        Ok(SkiaBitmap::with(SkiaBitmapKind::Bitmap, to_raster(image)?, GraphicsBitmapFormat::Unknown, 96.0, 96.0))
    }

    /// `new Skia_Bitmap(bitmap, originalFormat)`: 96 dpi.
    pub fn new_bitmap_with_format(image: sk::Image, format: GraphicsBitmapFormat) -> GraphicsResult<SkiaBitmap> {
        Ok(SkiaBitmap::with(SkiaBitmapKind::Bitmap, to_raster(image)?, format, 96.0, 96.0))
    }

    /// `new Skia_Bitmap(bitmap, originalFormat, horizontalResolution, verticalResolution)`.
    pub fn new_bitmap_with_resolution(
        image: sk::Image,
        format: GraphicsBitmapFormat,
        horizontal_resolution: f64,
        vertical_resolution: f64,
    ) -> GraphicsResult<SkiaBitmap> {
        let image = to_raster(image)?;
        Ok(SkiaBitmap::with(SkiaBitmapKind::Bitmap, image, format, horizontal_resolution, vertical_resolution))
    }

    /// `new Skia_Image(image)`: format `None`, 96 dpi.
    pub fn new_image(image: sk::Image) -> GraphicsResult<SkiaBitmap> {
        Ok(SkiaBitmap::with(SkiaBitmapKind::Image, to_raster(image)?, GraphicsBitmapFormat::None, 96.0, 96.0))
    }

    /// `new Skia_Image(image, horizontalResolution, verticalResolution)`.
    pub fn new_image_with_resolution(image: sk::Image, h: f64, v: f64) -> GraphicsResult<SkiaBitmap> {
        Ok(SkiaBitmap::with(SkiaBitmapKind::Image, to_raster(image)?, GraphicsBitmapFormat::None, h, v))
    }

    /// `new Skia_Pixmap(pixmap)`: format `None`, 96 dpi. The pixels are those of the image (C# shares the memory
    /// of the `SKBitmap` the pixmap was peeked from; here they are an immutable snapshot).
    pub fn new_pixmap(image: sk::Image) -> GraphicsResult<SkiaBitmap> {
        Ok(SkiaBitmap::with(SkiaBitmapKind::Pixmap, to_raster(image)?, GraphicsBitmapFormat::None, 96.0, 96.0))
    }

    /// `new Skia_Pixmap(pixmap, horizontalResolution, verticalResolution)`.
    pub fn new_pixmap_with_resolution(image: sk::Image, h: f64, v: f64) -> GraphicsResult<SkiaBitmap> {
        Ok(SkiaBitmap::with(SkiaBitmapKind::Pixmap, to_raster(image)?, GraphicsBitmapFormat::None, h, v))
    }

    /// `new Skia_Bitmap(SKBitmap.Decode(data))`: `None` when Skia cannot decode the data.
    pub fn decode(data: &[u8]) -> Option<SkiaBitmap> {
        let image = decode_bitmap(data)?;
        Some(SkiaBitmap::with(SkiaBitmapKind::Bitmap, image, GraphicsBitmapFormat::Unknown, 96.0, 96.0))
    }

    /// A `Skia_Bitmap` on an existing storage (`FinishBitmap`: format `Unknown`, 96 dpi).
    pub(crate) fn from_storage(storage: Arc<RwLock<sk::Image>>) -> SkiaBitmap {
        SkiaBitmap {
            kind: SkiaBitmapKind::Bitmap,
            pixels: Some(storage),
            original_format: GraphicsBitmapFormat::Unknown,
            horizontal_resolution: 96.0,
            vertical_resolution: 96.0,
        }
    }

    /// The C# class this bitmap stands for.
    pub fn kind(&self) -> SkiaBitmapKind {
        self.kind
    }

    /// The pixel storage; an error once disposed.
    pub fn storage(&self) -> GraphicsResult<Arc<RwLock<sk::Image>>> {
        self.pixels.clone().ok_or_else(disposed)
    }

    /// The current pixels as a raster image (`Bitmap`, `Image` or `Pixmap` property); an error once disposed.
    pub fn image(&self) -> GraphicsResult<sk::Image> {
        let storage = self.pixels.as_ref().ok_or_else(disposed)?;
        Ok(storage.read().unwrap_or_else(PoisonError::into_inner).clone())
    }

    /// `Dispose`: releases the pixels of this bitmap (clones keep theirs).
    pub fn dispose(&mut self) {
        self.pixels = None;
    }

    /// The bitmap with its format and resolutions (`BitmapWithResolution` / `PixmapWithResolution`).
    pub fn with_resolution(&self, format: GraphicsBitmapFormat) -> GraphicsResult<BitmapWithResolution> {
        Ok(BitmapWithResolution {
            bitmap: self.image()?,
            format,
            horizontal_resolution: self.horizontal_resolution,
            vertical_resolution: self.vertical_resolution,
        })
    }
}

/// The error of a disposed bitmap.
fn disposed() -> GraphicsError {
    GraphicsError::ObjectDisposed("SkiaBitmap".to_string())
}

impl GraphicsBitmap for SkiaBitmap {
    /// `Disposed`.
    fn disposed(&self) -> bool {
        self.pixels.is_none()
    }

    /// `PixelWidth`: 0 once disposed.
    fn pixel_width(&self) -> i32 {
        self.image().map_or(0, |image| image.width())
    }

    /// `PixelHeight`: 0 once disposed.
    fn pixel_height(&self) -> i32 {
        self.image().map_or(0, |image| image.height())
    }

    /// `MustCopyBitsForGraphicsTarget`: false for `Skia_Bitmap`, true for the other two.
    fn must_copy_bits_for_graphics_target(&self) -> bool {
        self.kind != SkiaBitmapKind::Bitmap
    }

    /// `HorizontalResolution` getter.
    fn horizontal_resolution(&self) -> f64 {
        self.horizontal_resolution
    }

    /// `HorizontalResolution` setter.
    fn set_horizontal_resolution(&mut self, value: f64) {
        self.horizontal_resolution = value;
    }

    /// `VerticalResolution` getter.
    fn vertical_resolution(&self) -> f64 {
        self.vertical_resolution
    }

    /// `VerticalResolution` setter.
    fn set_vertical_resolution(&mut self, value: f64) {
        self.vertical_resolution = value;
    }

    /// `GetOriginalFormat`.
    fn get_original_format(&self) -> GraphicsBitmapFormat {
        self.original_format
    }

    /// `GetPixel`: the unpremultiplied color of a pixel; a point outside the bitmap is an argument error.
    fn get_pixel(&self, x: i32, y: i32) -> GraphicsResult<Color> {
        let image = self.image()?;
        if x < 0 || y < 0 || x >= image.width() || y >= image.height() {
            return Err(GraphicsError::Argument(format!("Pixel ({x}, {y}) is outside the bitmap")));
        }
        let pixmap = image
            .peek_pixels()
            .ok_or_else(|| GraphicsError::InvalidOperation("The bitmap has no raster pixels".to_string()))?;
        let c = pixmap.get_color((x, y));
        Ok(Color::from_argb(c.a(), c.r(), c.g(), c.b()))
    }

    /// `Crop`: a `Skia_Pixmap` of the part of the bitmap (intersected with the bitmap, as
    /// `SKPixmap.ExtractSubset`), with the same resolutions and format `None`.
    fn crop(&self, x: i32, y: i32, width: i32, height: i32) -> GraphicsResult<Box<dyn GraphicsBitmap>> {
        let image = self.image()?;
        let rect = sk::IRect::intersect(
            &sk::IRect::from_xywh(x, y, width, height),
            &sk::IRect::from_wh(image.width(), image.height()),
        )
        .ok_or_else(|| GraphicsError::Argument("The crop rectangle is outside the bitmap".to_string()))?;
        let info = raster_info(rect.width(), rect.height(), image.color_type(), image.alpha_type());
        let row_bytes = info.min_row_bytes();
        let mut pixels = vec![0u8; info.compute_byte_size(row_bytes)];
        if !image.read_pixels(&info, &mut pixels, row_bytes, (rect.left, rect.top), sk::image::CachingHint::Allow) {
            return Err(GraphicsError::InvalidOperation("Cannot read the pixels to crop".to_string()));
        }
        let cropped = sk::images::raster_from_data(&info, sk::Data::new_copy(&pixels), row_bytes)
            .ok_or_else(|| GraphicsError::InvalidOperation("Cannot create the cropped image".to_string()))?;
        Ok(Box::new(SkiaBitmap::with(
            SkiaBitmapKind::Pixmap,
            cropped,
            GraphicsBitmapFormat::None,
            self.horizontal_resolution,
            self.vertical_resolution,
        )))
    }

    /// `WriteToStream`: [`bitmap_io::write_bitmap_to_stream`] with the resolutions of the bitmap. Always true, as
    /// in C#; a format that cannot be written is an error (see [`bitmap_io`]).
    fn write_to_stream(
        &self,
        format: GraphicsBitmapFormat,
        stream: &mut Vec<u8>,
        quality: i32,
    ) -> GraphicsResult<bool> {
        bitmap_io::write_bitmap_to_stream(&self.with_resolution(format)?, stream, quality)?;
        Ok(true)
    }

    /// `GetGraphicsTarget`: a `Skia_Image` or `Skia_Pixmap` must copy (`ArgumentException` otherwise); a
    /// `Skia_Bitmap` draws on itself unless `copy_bits`. The target maps the bitmap rectangle onto itself, with no
    /// initial color and intensity 1.
    fn get_graphics_target(
        &mut self,
        copy_bits: bool,
        color_converter: Option<Arc<dyn ColorConverter>>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>> {
        if !copy_bits && self.kind != SkiaBitmapKind::Bitmap {
            return Err(GraphicsError::Argument("Pixmap must be copied for graphics target".to_string()));
        }
        let storage = if copy_bits { Arc::new(RwLock::new(self.image()?)) } else { self.storage()? };
        let (w, h) = (self.pixel_width() as f32, self.pixel_height() as f32);
        let target = SkiaBitmapGraphicsTarget::with_transform(
            storage,
            None,
            &crate::graphics_target::bitmap_transform(w as i32, h as i32, RectangleF::new(0.0, 0.0, w, h), false),
            color_converter,
            1.0,
            None,
        )?;
        Ok(Box::new(target))
    }

    /// The bitmap itself, so that the Skia targets recognize it.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

/// Reads bitmaps with [`bitmap_io`] and creates empty bitmaps (`SkiaBitmapGraphicsLoader`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaBitmapGraphicsLoader;

impl GraphicsBitmapLoader for SkiaBitmapGraphicsLoader {
    /// `ReadBitmapFromStream`: [`bitmap_io::read_bitmap_from_stream`] as a `Skia_Bitmap` with the format and
    /// resolutions of the file. An unknown or undecodable format is an error, as the exceptions of the C# code.
    fn read_bitmap_from_stream(&self, data: &[u8]) -> GraphicsResult<Option<Box<dyn GraphicsBitmap>>> {
        let bwr = bitmap_io::read_bitmap_from_stream(data)?;
        let bitmap = SkiaBitmap::new_bitmap_with_resolution(
            bwr.bitmap,
            bwr.format,
            bwr.horizontal_resolution,
            bwr.vertical_resolution,
        )?;
        Ok(Some(Box::new(bitmap)))
    }

    /// `CreateEmptyBitmap`: an N32 premultiplied `Skia_Bitmap`, cleared with the color when given (zeros
    /// otherwise; C# leaves the memory uninitialized).
    fn create_empty_bitmap(
        &self,
        width: i32,
        height: i32,
        initial_color: Option<Color>,
    ) -> GraphicsResult<Box<dyn GraphicsBitmap>> {
        let color = initial_color.map(|c| sk::Color::from_argb(c.a, c.r, c.g, c.b));
        let storage = new_storage(width, height, sk::ColorType::N32, sk::AlphaType::Premul, color)?;
        Ok(Box::new(SkiaBitmap::from_storage(storage)))
    }
}

/// Creates targets on new bitmaps (`SkiaBitmapGraphicsTargetProvider`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaBitmapGraphicsTargetProvider;

impl BitmapGraphicsTargetProvider for SkiaBitmapGraphicsTargetProvider {
    /// `CreateBitmapGraphicsTarget`: a bitmap with alpha, filled with the color, the rectangle (0, 0, width,
    /// height) not inverted.
    fn create_bitmap_graphics_target(
        &self,
        width: i32,
        height: i32,
        initial_color: CmykColor,
        color_converter: Arc<dyn ColorConverter>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>> {
        let target = SkiaBitmapGraphicsTarget::new(
            width,
            height,
            true,
            Some(initial_color),
            RectangleF::from_ltrb(0.0, 0.0, width as f32, height as f32),
            false,
            Some(color_converter),
            1.0,
        )?;
        Ok(Box::new(target))
    }

    /// The target of a toolbox icon: as [`Self::create_bitmap_graphics_target`], with the supersampling
    /// anti-aliasing of Skia m119 (decision D28, see
    /// [`crate::graphics_target::SkiaGraphicsTarget::set_legacy_supersampling`]).
    fn create_toolbox_icon_target(
        &self,
        width: i32,
        height: i32,
        initial_color: CmykColor,
        color_converter: Arc<dyn ColorConverter>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>> {
        let mut target = SkiaBitmapGraphicsTarget::new(
            width,
            height,
            true,
            Some(initial_color),
            RectangleF::from_ltrb(0.0, 0.0, width as f32, height as f32),
            false,
            Some(color_converter),
            1.0,
        )?;
        target.set_legacy_supersampling(true);
        Ok(Box::new(target))
    }
}
