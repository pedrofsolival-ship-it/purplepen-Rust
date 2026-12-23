//! `BitmapIO.cs`, `BitmapWithResolution` and `PixmapWithResolution` of `Map_SkiaStd`: reading bitmaps with their
//! format and resolution, and writing them in a format with a resolution.
//!
//! The C# code uses ImageSharp for what SkiaSharp lacks (the format, the resolution in DPI, GIF and TIFF). Here:
//!
//! - **Format and resolution** ([`identify`]) are read from the file headers with the rules of ImageSharp's
//!   decoders, followed by `BitmapIO.ConvertToDpi` (pixels per inch as is, per centimeter times 2.54, per meter
//!   times 0.0254, rounded to one decimal; aspect ratio or unknown units give 96):
//!   PNG `pHYs` (unit 1 is per meter, unit 0 is an aspect ratio; no chunk is 96 per inch); JPEG `JFIF` APP0 when
//!   both densities are above 0 (units 0 aspect ratio, 1 per inch, 2 per cm), otherwise the EXIF `XResolution`,
//!   `YResolution` and `ResolutionUnit` (1 none, 2 inch, the default, 3 cm) of IFD0 when both are above 0,
//!   otherwise 96; BMP `XPelsPerMeter` and `YPelsPerMeter` when both are above 0, otherwise 96 (ImageSharp turns
//!   its 96 per inch default into 3780 per meter, which converts back to 96.0); TIFF IFD0 `XResolution`,
//!   `YResolution` and `ResolutionUnit` (default inch); GIF and WebP always 96. A file whose format is not one of
//!   PNG, JPEG, GIF, BMP, TIFF and WebP is an error, as ImageSharp's `UnknownImageFormatException`.
//! - **Pixels** are decoded by Skia into N32 premultiplied pixels, as in C#. Skia cannot decode TIFF; C# then
//!   decodes with ImageSharp. Here the fallback of this module reads uncompressed, chunky, 8-bit gray, gray with
//!   alpha, RGB and RGBA TIFF files; the other ones (LZW, Deflate, PackBits, JPEG and fax compression, separate
//!   planes, 1 and 16 bits, CMYK) are read by the `image` crate, and those with a palette by the `tiff` crate under
//!   it. What none of them reads is a [`GraphicsError::NotSupported`] error. WebP, which the SkiaSharp of the
//!   C# code decodes but this Skia build cannot, is decoded by the `image` crate (decision D27).
//! - **Writing** converts the pixels to straight (unpremultiplied) RGBA, as C#, then: PNG with Skia's encoder plus
//!   a `pHYs` chunk (pixels per meter, rounded); JPEG with Skia's encoder at the quality, the alpha ignored on the
//!   straight colors, plus a `JFIF` APP0 with the densities in pixels per inch; BMP and TIFF with the small
//!   writers of this module (24-bit RGB, as ImageSharp's default encoders, with the resolution). GIF is quantized
//!   with the octree quantizer of ImageSharp 2.1 without dithering, as C#, and encoded by the `image` crate; WebP
//!   is written lossless by the `image` crate (deviation: ImageSharp writes lossy WebP at the quality; decision
//!   D27). `None`, `Other` and `Unknown` are the
//!   `ArgumentException` of `CreateEncoder`, returned as [`GraphicsError::Argument`].
//!
//! The encoded bytes are not those of ImageSharp (other compressors); the pixels and the resolutions read back are
//! the same.

use pp_graphics::graphics_target::{GraphicsBitmapFormat, GraphicsError, GraphicsResult};
use skia_safe as sk;

/// A bitmap with its file format and resolution (`BitmapWithResolution`, and `PixmapWithResolution`, which is
/// the same here: the pixels are a raster image in both cases).
#[derive(Debug, Clone)]
pub struct BitmapWithResolution {
    /// The pixels, a raster image (`Bitmap`).
    pub bitmap: sk::Image,
    /// The file format (`Format`).
    pub format: GraphicsBitmapFormat,
    /// Horizontal resolution in dots per inch (`HorizontalResolution`).
    pub horizontal_resolution: f64,
    /// Vertical resolution in dots per inch (`VerticalResolution`).
    pub vertical_resolution: f64,
}

/// `PixmapWithResolution`: the same type as [`BitmapWithResolution`].
pub type PixmapWithResolution = BitmapWithResolution;

/// The format and resolution of an image file, read without decoding its pixels (`Image.DetectFormat` and
/// `Image.Identify` followed by `ConvertToDpi`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageMetadata {
    /// The format.
    pub format: GraphicsBitmapFormat,
    /// Horizontal resolution in dots per inch.
    pub horizontal_resolution: f64,
    /// Vertical resolution in dots per inch.
    pub vertical_resolution: f64,
}

/// The units of a resolution (`PixelResolutionUnit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Units {
    /// An aspect ratio, no physical unit.
    AspectRatio,
    /// Pixels per inch.
    PerInch,
    /// Pixels per centimeter.
    PerCentimeter,
    /// Pixels per meter.
    PerMeter,
}

/// .NET `Math.Round(value, 1)`: to one decimal, ties to even.
fn round1(value: f64) -> f64 {
    (value * 10.0).round_ties_even() / 10.0
}

/// `ConvertToDpi`.
fn to_dpi(resolution: f64, units: Units) -> f64 {
    let dpi = match units {
        Units::PerInch => resolution,
        Units::PerCentimeter => resolution * 2.54,
        Units::PerMeter => resolution * 0.0254,
        Units::AspectRatio => 96.0,
    };
    round1(dpi)
}

/// 96 dots per inch in both directions.
fn default_dpi(format: GraphicsBitmapFormat) -> ImageMetadata {
    ImageMetadata { format, horizontal_resolution: 96.0, vertical_resolution: 96.0 }
}

/// The resolution in both directions with units.
fn dpi(format: GraphicsBitmapFormat, x: f64, y: f64, units: Units) -> ImageMetadata {
    ImageMetadata { format, horizontal_resolution: to_dpi(x, units), vertical_resolution: to_dpi(y, units) }
}

/// The format of an image file from its first bytes (`Image.DetectFormat`); `None` when unknown.
pub fn detect_format(data: &[u8]) -> Option<GraphicsBitmapFormat> {
    if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(GraphicsBitmapFormat::Png)
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(GraphicsBitmapFormat::Jpeg)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some(GraphicsBitmapFormat::Gif)
    } else if data.starts_with(b"BM") && data.len() >= 26 {
        Some(GraphicsBitmapFormat::Bmp)
    } else if data.starts_with(b"II*\0")
        || data.starts_with(b"MM\0*")
        || data.starts_with(b"II+\0")
        || data.starts_with(b"MM\0+")
    {
        Some(GraphicsBitmapFormat::Tiff)
    } else if data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        Some(GraphicsBitmapFormat::WebP)
    } else {
        None
    }
}

/// The format and resolution of an image file (see the module documentation for the rules). An unknown format
/// is an error.
pub fn identify(data: &[u8]) -> GraphicsResult<ImageMetadata> {
    let format = detect_format(data).ok_or_else(|| {
        GraphicsError::NotSupported("Image cannot be loaded: the image format is not known.".to_string())
    })?;
    Ok(match format {
        GraphicsBitmapFormat::Png => png_metadata(data),
        GraphicsBitmapFormat::Jpeg => jpeg_metadata(data),
        GraphicsBitmapFormat::Bmp => bmp_metadata(data),
        GraphicsBitmapFormat::Tiff => tiff_metadata(data),
        other => default_dpi(other),
    })
}

/// Reads a big-endian u32.
fn be_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

/// Reads a big-endian u16.
fn be_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

/// Reads a little-endian i32.
fn le_i32(data: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

/// PNG: the `pHYs` chunk before the image data.
fn png_metadata(data: &[u8]) -> ImageMetadata {
    let mut at = 8;
    while let (Some(length), Some(kind)) = (be_u32(data, at), data.get(at + 4..at + 8)) {
        if kind == b"IDAT" || kind == b"IEND" {
            break;
        }
        if kind == b"pHYs" {
            if let (Some(x), Some(y), Some(unit)) = (be_u32(data, at + 8), be_u32(data, at + 12), data.get(at + 16)) {
                let units = if *unit == 1 { Units::PerMeter } else { Units::AspectRatio };
                return dpi(GraphicsBitmapFormat::Png, f64::from(x), f64::from(y), units);
            }
            break;
        }
        at += 12 + length as usize;
    }
    default_dpi(GraphicsBitmapFormat::Png)
}

/// JPEG: the `JFIF` APP0 segment, else the resolution of the EXIF APP1 segment.
fn jpeg_metadata(data: &[u8]) -> ImageMetadata {
    let mut jfif: Option<(u8, u16, u16)> = None;
    let mut exif: Option<(f64, f64, u16)> = None;
    let mut at = 2;
    while at + 4 <= data.len() {
        if data[at] != 0xFF {
            break;
        }
        let marker = data[at + 1];
        if marker == 0xFF {
            at += 1; // Fill byte.
            continue;
        }
        if marker == 0xD8 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            at += 2;
            continue;
        }
        if marker == 0xDA || marker == 0xD9 {
            break; // Start of scan or end of image: no more metadata.
        }
        let Some(length) = be_u16(data, at + 2) else { break };
        let segment = data.get(at + 4..at + 2 + length as usize).unwrap_or(&[]);
        if marker == 0xE0 && segment.len() >= 12 && segment.starts_with(b"JFIF\0") && jfif.is_none() {
            let units = segment[7];
            if let (Some(x), Some(y)) = (be_u16(segment, 8), be_u16(segment, 10)) {
                jfif = Some((units, x, y));
            }
        }
        if marker == 0xE1 && segment.starts_with(b"Exif\0\0") && exif.is_none() {
            exif = exif_resolution(&segment[6..]);
        }
        at += 2 + length as usize;
    }
    // ImageSharp reads densities as signed 16-bit values; a JFIF segment is used when both are above 0.
    if let Some((units, x, y)) = jfif.filter(|(_, x, y)| (1..=0x7FFF).contains(x) && (1..=0x7FFF).contains(y)) {
        let units = match units {
            1 => Units::PerInch,
            2 => Units::PerCentimeter,
            _ => Units::AspectRatio,
        };
        return dpi(GraphicsBitmapFormat::Jpeg, f64::from(x), f64::from(y), units);
    }
    if let Some((x, y, unit)) = exif.filter(|(x, y, _)| *x > 0.0 && *y > 0.0) {
        return dpi(GraphicsBitmapFormat::Jpeg, x, y, exif_units(unit));
    }
    default_dpi(GraphicsBitmapFormat::Jpeg)
}

/// The units of an EXIF or TIFF `ResolutionUnit` (`UnitConverter.ExifProfileToResolutionUnit`: value - 1).
fn exif_units(unit: u16) -> Units {
    match unit {
        2 => Units::PerInch,
        3 => Units::PerCentimeter,
        4 => Units::PerMeter,
        _ => Units::AspectRatio,
    }
}

/// A TIFF structure (the EXIF block of a JPEG or a TIFF file): byte order and IFD reading.
struct TiffReader<'a> {
    /// The bytes, starting at the byte order mark.
    data: &'a [u8],
    /// Little-endian ("II") or big-endian ("MM").
    little: bool,
}

/// One IFD entry: tag, type, count and the 4 bytes of the value or offset.
#[derive(Debug, Clone, Copy)]
struct IfdEntry {
    /// The tag.
    tag: u16,
    /// The field type (3 SHORT, 4 LONG, 5 RATIONAL).
    kind: u16,
    /// The number of values.
    count: u32,
    /// The value or offset field.
    value: [u8; 4],
}

impl<'a> TiffReader<'a> {
    /// A reader over a TIFF header; `None` when the byte order mark is wrong.
    fn new(data: &'a [u8]) -> Option<TiffReader<'a>> {
        match data.get(..2)? {
            b"II" => Some(TiffReader { data, little: true }),
            b"MM" => Some(TiffReader { data, little: false }),
            _ => None,
        }
    }

    /// A u16 at an offset.
    fn u16(&self, at: usize) -> Option<u16> {
        let b: [u8; 2] = self.data.get(at..at + 2)?.try_into().ok()?;
        Some(if self.little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }

    /// A u32 at an offset.
    fn u32(&self, at: usize) -> Option<u32> {
        let b: [u8; 4] = self.data.get(at..at + 4)?.try_into().ok()?;
        Some(if self.little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    /// The entries of the first IFD.
    fn ifd0(&self) -> Option<Vec<IfdEntry>> {
        let offset = self.u32(4)? as usize;
        let count = self.u16(offset)? as usize;
        let mut entries = Vec::with_capacity(count);
        for i in 0..count {
            let at = offset + 2 + 12 * i;
            entries.push(IfdEntry {
                tag: self.u16(at)?,
                kind: self.u16(at + 2)?,
                count: self.u32(at + 4)?,
                value: self.data.get(at + 8..at + 12)?.try_into().ok()?,
            });
        }
        Some(entries)
    }

    /// Where the value field of a tag of the first IFD is in the file.
    fn value_position(&self, tag: u16) -> Option<usize> {
        let index = self.ifd0()?.iter().position(|e| e.tag == tag)?;
        Some(self.u32(4)? as usize + 2 + 12 * index + 8)
    }

    /// The value of an entry as a u32 slice element (SHORT or LONG), index `i`.
    fn int_value(&self, entry: &IfdEntry, i: usize) -> Option<u32> {
        let size = if entry.kind == 3 { 2 } else { 4 };
        let inline = size * entry.count as usize <= 4;
        let base = if inline { None } else { Some(self.value_u32(entry)? as usize) };
        let read = |at: usize, inline_bytes: &[u8]| -> Option<u32> {
            if entry.kind == 3 {
                match base {
                    None => {
                        let b: [u8; 2] = inline_bytes.get(at..at + 2)?.try_into().ok()?;
                        Some(u32::from(if self.little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) }))
                    }
                    Some(b) => self.u16(b + at).map(u32::from),
                }
            } else {
                match base {
                    None => {
                        let b: [u8; 4] = inline_bytes.get(at..at + 4)?.try_into().ok()?;
                        Some(if self.little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
                    }
                    Some(b) => self.u32(b + at),
                }
            }
        };
        if i >= entry.count as usize {
            return None;
        }
        read(i * size, &entry.value)
    }

    /// The value field of an entry as a u32 (an offset or an inline LONG).
    fn value_u32(&self, entry: &IfdEntry) -> Option<u32> {
        Some(if self.little { u32::from_le_bytes(entry.value) } else { u32::from_be_bytes(entry.value) })
    }

    /// A RATIONAL value.
    fn rational(&self, entry: &IfdEntry) -> Option<f64> {
        if entry.kind != 5 {
            return None;
        }
        let at = self.value_u32(entry)? as usize;
        let (n, d) = (self.u32(at)?, self.u32(at + 4)?);
        Some(if d == 0 { 0.0 } else { f64::from(n) / f64::from(d) })
    }

    /// The resolution tags of IFD0: x, y and the unit (default 2, inch).
    fn resolution(&self) -> Option<(Option<f64>, Option<f64>, u16)> {
        let entries = self.ifd0()?;
        let find = |tag: u16| entries.iter().find(|e| e.tag == tag);
        let x = find(282).and_then(|e| self.rational(e));
        let y = find(283).and_then(|e| self.rational(e));
        let unit = find(296).and_then(|e| self.int_value(e, 0)).map_or(2, |u| u as u16);
        Some((x, y, unit))
    }
}

/// The resolution of an EXIF block (IFD0 `XResolution`, `YResolution`, `ResolutionUnit`).
fn exif_resolution(tiff: &[u8]) -> Option<(f64, f64, u16)> {
    let reader = TiffReader::new(tiff)?;
    let (x, y, unit) = reader.resolution()?;
    Some((x.unwrap_or(0.0), y.unwrap_or(0.0), unit))
}

/// BMP: the pixels per meter of a `BITMAPINFOHEADER` or later header.
fn bmp_metadata(data: &[u8]) -> ImageMetadata {
    let header_size = le_i32(data, 14).unwrap_or(0);
    if header_size >= 40
        && let (Some(x), Some(y)) = (le_i32(data, 38), le_i32(data, 42))
        && x > 0
        && y > 0
    {
        return dpi(GraphicsBitmapFormat::Bmp, f64::from(x), f64::from(y), Units::PerMeter);
    }
    // ImageSharp's default, 96 per inch, stored as Math.Round(96 / 0.0254) = 3780 per meter.
    dpi(GraphicsBitmapFormat::Bmp, 3780.0, 3780.0, Units::PerMeter)
}

/// TIFF: the resolution tags of the first IFD; 96 for a missing value.
fn tiff_metadata(data: &[u8]) -> ImageMetadata {
    let Some((x, y, unit)) = TiffReader::new(data).and_then(|r| r.resolution()) else {
        return default_dpi(GraphicsBitmapFormat::Tiff);
    };
    let units = exif_units(unit);
    let convert = |value: Option<f64>| match value {
        Some(v) => to_dpi(v, units),
        None => 96.0,
    };
    ImageMetadata {
        format: GraphicsBitmapFormat::Tiff,
        horizontal_resolution: convert(x),
        vertical_resolution: convert(y),
    }
}

/// The decoders of the Skia build (PNG, JPEG, BMP, GIF, ICO, WBMP; no WebP).
pub fn decoders() -> Vec<sk::codecs::Decoder> {
    vec![
        sk::codec::png_decoder::decoder(),
        sk::codec::jpeg_decoder::decoder(),
        sk::codec::bmp_decoder::decoder(),
        sk::codec::gif_decoder::decoder(),
        sk::codec::ico_decoder::decoder(),
        sk::codec::wbmp_decoder::decoder(),
    ]
}

/// Decodes with a codec into a raster image of an image info; `Success` and `IncompleteInput` are accepted, as
/// in C#.
pub(crate) fn decode_with_codec(codec: &mut sk::Codec, info: &sk::ImageInfo) -> GraphicsResult<sk::Image> {
    let row_bytes = info.min_row_bytes();
    let mut pixels = vec![0u8; info.compute_byte_size(row_bytes)];
    let result = codec.get_pixels_with_options(info, &mut pixels, row_bytes, None);
    if result != sk::codec::Result::Success && result != sk::codec::Result::IncompleteInput {
        return Err(GraphicsError::InvalidOperation(format!("Failed to decode bitmap: {result:?}")));
    }
    sk::images::raster_from_data(info, sk::Data::new_copy(&pixels), row_bytes)
        .ok_or_else(|| GraphicsError::InvalidOperation("Cannot create the decoded image".to_string()))
}

/// `ReadBitmapFromStream`: the format and resolution of the file, and its pixels decoded as N32 premultiplied
/// (by Skia, or by the TIFF fallback of this module).
pub fn read_bitmap_from_stream(data: &[u8]) -> GraphicsResult<BitmapWithResolution> {
    let metadata = identify(data)?;
    let image = match sk::Codec::from_data_with_decoders(sk::Data::new_copy(data), &decoders()) {
        Some(mut codec) => {
            let size = codec.info().dimensions();
            let info = sk::ImageInfo::new(size, sk::ColorType::N32, sk::AlphaType::Premul, None);
            decode_with_codec(&mut codec, &info)?
        }
        None => decode_fallback(data, metadata.format)?,
    };
    Ok(BitmapWithResolution {
        bitmap: image,
        format: metadata.format,
        horizontal_resolution: metadata.horizontal_resolution,
        vertical_resolution: metadata.vertical_resolution,
    })
}

/// Crops an image file to a rectangle of its pixels (not in the C#: the crop of an image of the event): the file is
/// decoded, the rectangle (cut to the image) kept, and the result encoded again in the format of the file, with its
/// resolution (JPEG at quality 92; a format that cannot be written, as PNG). `None` when the file cannot be decoded
/// or the rectangle holds no pixel of it.
pub fn crop_image_file(data: &[u8], x: i32, y: i32, width: i32, height: i32) -> Option<Vec<u8>> {
    let source = read_bitmap_from_stream(data).ok()?;
    let image = &source.bitmap;
    let rect = sk::IRect::intersect(
        &sk::IRect::from_xywh(x, y, width, height),
        &sk::IRect::from_wh(image.width(), image.height()),
    )?;
    if rect.is_empty() {
        return None;
    }
    let info = sk::ImageInfo::new((rect.width(), rect.height()), sk::ColorType::N32, sk::AlphaType::Premul, None);
    let row_bytes = info.min_row_bytes();
    let mut pixels = vec![0u8; info.compute_byte_size(row_bytes)];
    if !image.read_pixels(&info, &mut pixels, row_bytes, (rect.left, rect.top), sk::image::CachingHint::Allow) {
        return None;
    }
    let cropped = sk::images::raster_from_data(&info, sk::Data::new_copy(&pixels), row_bytes)?;
    let format = match source.format {
        f @ (GraphicsBitmapFormat::Png
        | GraphicsBitmapFormat::Jpeg
        | GraphicsBitmapFormat::Bmp
        | GraphicsBitmapFormat::Gif
        | GraphicsBitmapFormat::Tiff
        | GraphicsBitmapFormat::WebP) => f,
        _ => GraphicsBitmapFormat::Png,
    };
    let dpi = |d: f64| if d > 0.0 { d } else { 96.0 };
    let mut out = Vec::new();
    write_pixels_to_stream(
        &cropped,
        format,
        dpi(source.horizontal_resolution),
        dpi(source.vertical_resolution),
        &mut out,
        92,
    )
    .ok()?;
    Some(out)
}

/// `ReadBitmapViaImageSharp`: the formats Skia cannot decode.
fn decode_fallback(data: &[u8], format: GraphicsBitmapFormat) -> GraphicsResult<sk::Image> {
    match format {
        GraphicsBitmapFormat::Tiff => {
            let (width, height, rgba, premultiplied) =
                read_tiff(data).or_else(|e| read_other_tiff(data).unwrap_or(Err(e)))?;
            let alpha = if premultiplied { sk::AlphaType::Premul } else { sk::AlphaType::Unpremul };
            let src_info = sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, alpha, None);
            let row_bytes = src_info.min_row_bytes();
            let src = sk::images::raster_from_data(&src_info, sk::Data::new_copy(&rgba), row_bytes)
                .ok_or_else(|| GraphicsError::InvalidOperation("Cannot create the TIFF image".to_string()))?;
            convert_image(&src, sk::ColorType::N32, sk::AlphaType::Premul)
        }
        GraphicsBitmapFormat::WebP => {
            // The SkiaSharp of the C# code decodes WebP; this Skia build has no WebP decoder, so the `image` crate
            // decodes it (decision D27): straight RGBA, converted to N32 premultiplied.
            let decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(data))
                .map_err(|e| GraphicsError::InvalidOperation(format!("Failed to decode bitmap: {e}")))?;
            let rgba = image::DynamicImage::from_decoder(decoder)
                .map_err(|e| GraphicsError::InvalidOperation(format!("Failed to decode bitmap: {e}")))?
                .into_rgba8();
            let (width, height) = (rgba.width() as i32, rgba.height() as i32);
            let src_info = sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
            let row_bytes = src_info.min_row_bytes();
            let src = sk::images::raster_from_data(&src_info, sk::Data::new_copy(rgba.as_raw()), row_bytes)
                .ok_or_else(|| GraphicsError::InvalidOperation("Cannot create the WebP image".to_string()))?;
            convert_image(&src, sk::ColorType::N32, sk::AlphaType::Premul)
        }
        other => Err(GraphicsError::NotSupported(format!(
            "Decoding {other:?} images is not supported by this Skia build (see pp_skia::bitmap_io)"
        ))),
    }
}

/// A raster copy of an image in another pixel format.
fn convert_image(src: &sk::Image, color_type: sk::ColorType, alpha_type: sk::AlphaType) -> GraphicsResult<sk::Image> {
    let info = sk::ImageInfo::new(src.dimensions(), color_type, alpha_type, None);
    let row_bytes = info.min_row_bytes();
    let mut pixels = vec![0u8; info.compute_byte_size(row_bytes)];
    if !src.read_pixels(&info, &mut pixels, row_bytes, (0, 0), sk::image::CachingHint::Allow) {
        return Err(GraphicsError::InvalidOperation("Failed to convert pixel data.".to_string()));
    }
    sk::images::raster_from_data(&info, sk::Data::new_copy(&pixels), row_bytes)
        .ok_or_else(|| GraphicsError::InvalidOperation("Cannot create the converted image".to_string()))
}

/// Reads an uncompressed, chunky, 8-bit TIFF: width, height, RGBA bytes and whether the alpha is associated
/// (premultiplied).
fn read_tiff(data: &[u8]) -> GraphicsResult<(i32, i32, Vec<u8>, bool)> {
    let unsupported = |what: &str| GraphicsError::NotSupported(format!("TIFF not supported: {what}"));
    let reader = TiffReader::new(data).ok_or_else(|| unsupported("bad header"))?;
    let entries = reader.ifd0().ok_or_else(|| unsupported("bad IFD"))?;
    let find = |tag: u16| entries.iter().find(|e| e.tag == tag);
    let int = |tag: u16, default: Option<u32>| -> GraphicsResult<u32> {
        match find(tag) {
            Some(e) => reader.int_value(e, 0).ok_or_else(|| unsupported("bad tag value")),
            None => default.ok_or_else(|| unsupported(&format!("missing tag {tag}"))),
        }
    };
    let width = int(256, None)?;
    let height = int(257, None)?;
    let compression = int(259, Some(1))?;
    let photometric = int(262, None)?;
    let samples = int(277, Some(1))?;
    let planar = int(284, Some(1))?;
    let rows_per_strip = int(278, Some(height))?.max(1);
    if compression != 1 {
        return Err(unsupported("compression"));
    }
    if planar != 1 || !(1..=4).contains(&samples) || photometric > 2 {
        return Err(unsupported("layout"));
    }
    if let Some(bits) = find(258) {
        for i in 0..samples as usize {
            if reader.int_value(bits, i.min(bits.count as usize - 1)) != Some(8) {
                return Err(unsupported("bits per sample other than 8"));
            }
        }
    }
    let extra = find(338).and_then(|e| reader.int_value(e, 0)).unwrap_or(0);
    let offsets = find(273).ok_or_else(|| unsupported("missing strip offsets"))?;
    let counts = find(279).ok_or_else(|| unsupported("missing strip byte counts"))?;
    let strips = height.div_ceil(rows_per_strip) as usize;
    let row_len = (width * samples) as usize;
    let mut raw = Vec::with_capacity(row_len * height as usize);
    for s in 0..strips {
        let offset = reader.int_value(offsets, s).ok_or_else(|| unsupported("strip offset"))? as usize;
        let count = reader.int_value(counts, s).ok_or_else(|| unsupported("strip byte count"))? as usize;
        raw.extend_from_slice(data.get(offset..offset + count).ok_or_else(|| unsupported("truncated strip"))?);
    }
    if raw.len() < row_len * height as usize {
        return Err(unsupported("truncated image data"));
    }
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for px in raw[..row_len * height as usize].chunks_exact(samples as usize) {
        let gray = |v: u8| if photometric == 0 { 255 - v } else { v };
        let (r, g, b, a) = match (photometric, samples) {
            (2, 3) => (px[0], px[1], px[2], 255),
            (2, 4) => (px[0], px[1], px[2], px[3]),
            (0 | 1, 1) => (gray(px[0]), gray(px[0]), gray(px[0]), 255),
            (0 | 1, 2) => (gray(px[0]), gray(px[0]), gray(px[0]), px[1]),
            _ => return Err(unsupported("photometric interpretation and samples")),
        };
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    let w = i32::try_from(width).map_err(|_| unsupported("width"))?;
    let h = i32::try_from(height).map_err(|_| unsupported("height"))?;
    Ok((w, h, rgba, extra == 1))
}

/// The largest decoded TIFF, in bytes: a scanned map of 30000 x 20000 pixels in RGB fits.
const MAX_TIFF_BYTES: u64 = 2 << 30;

/// The pixels read from a TIFF: the width, the height, the RGBA bytes, and whether they are premultiplied by the alpha.
type Pixels = (i32, i32, Vec<u8>, bool);

/// Reads a TIFF that [`read_tiff`] does not: with a palette ([`read_palette_tiff`]), else with the `image` crate.
/// `None` when the tags cannot be read (the error of [`read_tiff`] says why).
fn read_other_tiff(data: &[u8]) -> Option<GraphicsResult<Pixels>> {
    let reader = TiffReader::new(data)?;
    let entries = reader.ifd0()?;
    let find = |tag: u16| entries.iter().find(|e| e.tag == tag);
    let photometric = reader.int_value(find(262)?, 0)?;
    let associated = find(338).and_then(|e| reader.int_value(e, 0)) == Some(1);
    let failed = |e: &dyn std::fmt::Display| GraphicsError::NotSupported(format!("TIFF not supported: {e}"));
    if photometric == 3 {
        return Some(read_palette_tiff(data).map_err(|e| failed(&e)));
    }
    let decode = || -> image::ImageResult<(u32, u32, Vec<u8>)> {
        use image::ImageDecoder;
        let mut decoder = image::codecs::tiff::TiffDecoder::new(std::io::Cursor::new(data))?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(MAX_TIFF_BYTES);
        decoder.set_limits(limits)?;
        let rgba = image::DynamicImage::from_decoder(decoder)?.into_rgba8();
        Ok((rgba.width(), rgba.height(), rgba.into_raw()))
    };
    Some(decode().map_err(|e| failed(&e)).and_then(|(w, h, rgba)| {
        let size = |v: u32| i32::try_from(v).map_err(|e| failed(&e));
        Ok((size(w)?, size(h)?, rgba, associated))
    }))
}

/// Reads a TIFF with a palette (1, 2, 4 or 8 bits per pixel, any compression): the usual form of a scanned map with
/// few colours. The decoder of the `tiff` crate refuses palettes, so it is given the file as a gray one (the tag
/// `PhotometricInterpretation` changed to 1), which gives the indices, and the colours are looked up here.
fn read_palette_tiff(data: &[u8]) -> Result<Pixels, String> {
    use tiff::decoder::{Decoder, DecodingResult, Limits};
    use tiff::tags::Tag;
    let text = |e: tiff::TiffError| e.to_string();
    let reader = TiffReader::new(data).ok_or("bad header")?;
    let at = reader.value_position(262).ok_or("bad tag value")?;
    let mut gray = data.to_vec();
    let one = if reader.little { [1, 0] } else { [0, 1] };
    gray.get_mut(at..at + 2).ok_or("bad tag value")?.copy_from_slice(&one);

    let mut limits = Limits::default();
    limits.decoding_buffer_size = MAX_TIFF_BYTES as usize;
    let mut decoder = Decoder::new(std::io::Cursor::new(gray)).map_err(text)?.with_limits(limits);
    let (width, height) = decoder.dimensions().map_err(text)?;
    let tiff::ColorType::Gray(bits @ (1 | 2 | 4 | 8)) = decoder.colortype().map_err(text)? else {
        return Err("bits per sample of the palette".to_string());
    };
    let map = decoder.get_tag_u16_vec(Tag::ColorMap).map_err(text)?;
    let colors = 1usize << bits;
    if map.len() < 3 * colors {
        return Err("short palette".to_string());
    }
    let DecodingResult::U8(indices) = decoder.read_image().map_err(text)? else {
        return Err("palette samples".to_string());
    };
    // The palette holds 16-bit values; some programs write 8-bit ones.
    let shift = if map.iter().any(|v| *v > 255) { 8 } else { 0 };
    let color = |i: usize| [0, 1, 2].map(|c| (map[c * colors + i] >> shift) as u8);
    let (w, h, bits) = (width as usize, height as usize, usize::from(bits));
    let row_bytes = (w * bits).div_ceil(8);
    if indices.len() < row_bytes * h {
        return Err("truncated image data".to_string());
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in indices.chunks_exact(row_bytes.max(1)).take(h) {
        for x in 0..w {
            let bit = x * bits;
            let index = usize::from(row[bit / 8] >> (8 - bits - bit % 8)) & (colors - 1);
            let [r, g, b] = color(index);
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let size = |v: u32| i32::try_from(v).map_err(|e| e.to_string());
    Ok((size(width)?, size(height)?, rgba, false))
}

/// `WriteBitmapToStream`.
pub fn write_bitmap_to_stream(bitmap: &BitmapWithResolution, stream: &mut Vec<u8>, quality: i32) -> GraphicsResult<()> {
    write_pixels_to_stream(
        &bitmap.bitmap,
        bitmap.format,
        bitmap.horizontal_resolution,
        bitmap.vertical_resolution,
        stream,
        quality,
    )
}

/// `WritePixmapToStream`: the same as [`write_bitmap_to_stream`].
pub fn write_pixmap_to_stream(pixmap: &PixmapWithResolution, stream: &mut Vec<u8>, quality: i32) -> GraphicsResult<()> {
    write_bitmap_to_stream(pixmap, stream, quality)
}

/// `WritePixelsToStream`: converts the pixels to straight RGBA and encodes them with the resolution.
pub fn write_pixels_to_stream(
    image: &sk::Image,
    format: GraphicsBitmapFormat,
    horizontal_dpi: f64,
    vertical_dpi: f64,
    stream: &mut Vec<u8>,
    quality: i32,
) -> GraphicsResult<()> {
    let (width, height) = (image.width(), image.height());
    let info = sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    let row_bytes = info.min_row_bytes();
    let mut rgba = vec![0u8; info.compute_byte_size(row_bytes)];
    if !image.read_pixels(&info, &mut rgba, row_bytes, (0, 0), sk::image::CachingHint::Allow) {
        return Err(GraphicsError::InvalidOperation("Failed to convert pixel data for encoding.".to_string()));
    }
    let encode_failed = || GraphicsError::InvalidOperation(format!("Failed to encode the bitmap as {format:?}"));
    match format {
        GraphicsBitmapFormat::Png => {
            let pixmap = sk::Pixmap::new(&info, &mut rgba, row_bytes).ok_or_else(encode_failed)?;
            let mut png = Vec::new();
            if !sk::png_encoder::encode(&pixmap, &mut png, &sk::png_encoder::Options::default()) {
                return Err(encode_failed());
            }
            stream.extend_from_slice(&insert_png_phys(&png, horizontal_dpi, vertical_dpi)?);
        }
        GraphicsBitmapFormat::Jpeg => {
            // JPEG has no alpha: the straight colors are encoded as opaque, as ImageSharp does.
            let opaque = sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Opaque, None);
            let pixmap = sk::Pixmap::new(&opaque, &mut rgba, row_bytes).ok_or_else(encode_failed)?;
            let options = sk::jpeg_encoder::Options {
                quality: quality.clamp(0, 100) as u32,
                ..sk::jpeg_encoder::Options::default()
            };
            let mut jpeg = Vec::new();
            if !sk::jpeg_encoder::encode(&pixmap, &mut jpeg, &options) {
                return Err(encode_failed());
            }
            stream.extend_from_slice(&set_jpeg_density(&jpeg, horizontal_dpi, vertical_dpi));
        }
        GraphicsBitmapFormat::Bmp => write_bmp(stream, width, height, &rgba, horizontal_dpi, vertical_dpi),
        GraphicsBitmapFormat::Tiff => write_tiff(stream, width, height, &rgba, horizontal_dpi, vertical_dpi),
        GraphicsBitmapFormat::Gif => write_gif(stream, width, height, rgba)?,
        GraphicsBitmapFormat::WebP => write_webp(stream, width, height, &rgba)?,
        GraphicsBitmapFormat::None | GraphicsBitmapFormat::Other | GraphicsBitmapFormat::Unknown => {
            return Err(GraphicsError::Argument(format!("Unsupported bitmap format for writing: {format:?}")));
        }
    }
    Ok(())
}

/// `Math.Round(UnitConverter.InchToMeter(dpi))`: dots per inch as pixels per meter.
fn dpi_to_ppm(dpi: f64) -> u32 {
    (dpi / 0.0254).round_ties_even().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The CRC-32 of PNG chunks (polynomial 0xEDB88320).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Inserts (or replaces) the `pHYs` chunk of a PNG file, after `IHDR`, in pixels per meter.
fn insert_png_phys(png: &[u8], horizontal_dpi: f64, vertical_dpi: f64) -> GraphicsResult<Vec<u8>> {
    let bad = || GraphicsError::InvalidOperation("The PNG encoder wrote an unexpected file".to_string());
    let ihdr_length = be_u32(png, 8).ok_or_else(bad)? as usize;
    let after_ihdr = 8 + 12 + ihdr_length;
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&dpi_to_ppm(horizontal_dpi).to_be_bytes());
    chunk.extend_from_slice(&dpi_to_ppm(vertical_dpi).to_be_bytes());
    chunk.push(1);
    let crc = crc32(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());

    let mut out = Vec::with_capacity(png.len() + chunk.len());
    out.extend_from_slice(png.get(..after_ihdr).ok_or_else(bad)?);
    out.extend_from_slice(&chunk);
    // Copy the other chunks, without any pHYs the encoder may have written.
    let mut at = after_ihdr;
    while let (Some(length), Some(kind)) = (be_u32(png, at), png.get(at + 4..at + 8)) {
        let end = at + 12 + length as usize;
        let whole = png.get(at..end).ok_or_else(bad)?;
        if kind != b"pHYs" {
            out.extend_from_slice(whole);
        }
        at = end;
    }
    Ok(out)
}

/// Sets the densities of the `JFIF` APP0 segment of a JPEG file in dots per inch, inserting the segment when
/// the encoder wrote none.
fn set_jpeg_density(jpeg: &[u8], horizontal_dpi: f64, vertical_dpi: f64) -> Vec<u8> {
    let x = horizontal_dpi.round_ties_even().clamp(1.0, 65535.0) as u16;
    let y = vertical_dpi.round_ties_even().clamp(1.0, 65535.0) as u16;
    let mut out = jpeg.to_vec();
    if out.len() >= 20 && out[2..4] == [0xFF, 0xE0] && &out[6..11] == b"JFIF\0" {
        out[13] = 1;
        out[14..16].copy_from_slice(&x.to_be_bytes());
        out[16..18].copy_from_slice(&y.to_be_bytes());
        return out;
    }
    let mut app0 = vec![0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0, 1, 1, 1];
    app0.extend_from_slice(&x.to_be_bytes());
    app0.extend_from_slice(&y.to_be_bytes());
    app0.extend_from_slice(&[0, 0]);
    out.splice(2..2, app0);
    out
}

/// GIF as the C# code writes it (ImageSharp's `GifEncoder` with `OctreeQuantizer` and no dithering, decision D27):
/// the straight pixels quantized by the octree of ImageSharp 2.1 ([`crate::octree`]), then encoded by the `gif`
/// codec of the `image` crate, which keeps a palette of at most 256 colors exactly (fully transparent pixels stay
/// transparent). The encoded bytes are not those of ImageSharp (another LZW writer); the pixels read back are the
/// same. GIF has no resolution: it reads back as 96 dpi, as in C#.
fn write_gif(stream: &mut Vec<u8>, width: i32, height: i32, mut rgba: Vec<u8>) -> GraphicsResult<()> {
    crate::octree::quantize_octree(&mut rgba);
    let mut encoder = image::codecs::gif::GifEncoder::new(&mut *stream);
    encoder
        .encode(&rgba, width as u32, height as u32, image::ExtendedColorType::Rgba8)
        .map_err(|e| GraphicsError::InvalidOperation(format!("Failed to encode the bitmap as GIF: {e}")))
}

/// WebP (decision D27): the `image` crate writes only lossless WebP, so the file is lossless where ImageSharp's
/// `WebpEncoder { Quality = quality }` writes lossy WebP (deviation: the quality is not used; the pixels read back
/// are the written ones). No resolution, as in C# (reads back as 96 dpi).
fn write_webp(stream: &mut Vec<u8>, width: i32, height: i32, rgba: &[u8]) -> GraphicsResult<()> {
    let encoder = image::codecs::webp::WebPEncoder::new_lossless(&mut *stream);
    encoder
        .encode(rgba, width as u32, height as u32, image::ExtendedColorType::Rgba8)
        .map_err(|e| GraphicsError::InvalidOperation(format!("Failed to encode the bitmap as WebP: {e}")))
}

/// Writes a 24-bit BMP (`BITMAPINFOHEADER`, bottom-up rows) with the resolution in pixels per meter.
fn write_bmp(stream: &mut Vec<u8>, width: i32, height: i32, rgba: &[u8], horizontal_dpi: f64, vertical_dpi: f64) {
    let (w, h) = (width.max(0) as usize, height.max(0) as usize);
    let row = (w * 3).div_ceil(4) * 4;
    let image_size = row * h;
    let file_size = 54 + image_size;
    stream.extend_from_slice(b"BM");
    stream.extend_from_slice(&(file_size as u32).to_le_bytes());
    stream.extend_from_slice(&[0, 0, 0, 0]);
    stream.extend_from_slice(&54u32.to_le_bytes());
    stream.extend_from_slice(&40u32.to_le_bytes());
    stream.extend_from_slice(&width.to_le_bytes());
    stream.extend_from_slice(&height.to_le_bytes());
    stream.extend_from_slice(&1u16.to_le_bytes());
    stream.extend_from_slice(&24u16.to_le_bytes());
    stream.extend_from_slice(&0u32.to_le_bytes());
    stream.extend_from_slice(&(image_size as u32).to_le_bytes());
    stream.extend_from_slice(&dpi_to_ppm(horizontal_dpi).to_le_bytes());
    stream.extend_from_slice(&dpi_to_ppm(vertical_dpi).to_le_bytes());
    stream.extend_from_slice(&0u32.to_le_bytes());
    stream.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..h).rev() {
        let start = stream.len();
        for px in rgba[y * w * 4..(y + 1) * w * 4].as_chunks::<4>().0 {
            stream.extend_from_slice(&[px[2], px[1], px[0]]);
        }
        stream.resize(start + row, 0);
    }
}

/// A resolution as a TIFF rational (numerator, denominator).
fn rational(value: f64) -> (u32, u32) {
    let denominator = if value.fract() == 0.0 { 1 } else { 10_000 };
    let numerator = (value * f64::from(denominator)).round().clamp(0.0, f64::from(u32::MAX)) as u32;
    (numerator, denominator)
}

/// Writes an uncompressed 24-bit RGB TIFF (one strip, little-endian) with the resolution in dots per inch.
fn write_tiff(stream: &mut Vec<u8>, width: i32, height: i32, rgba: &[u8], horizontal_dpi: f64, vertical_dpi: f64) {
    let (w, h) = (width.max(0) as u32, height.max(0) as u32);
    let data_len = w * h * 3;
    let entry_count: u16 = 13;
    let ifd_offset = 8u32;
    let ifd_len = 2 + 12 * u32::from(entry_count) + 4;
    let bits_offset = ifd_offset + ifd_len;
    let xres_offset = bits_offset + 6;
    let yres_offset = xres_offset + 8;
    let data_offset = yres_offset + 8;

    let base = stream.len();
    stream.extend_from_slice(b"II*\0");
    stream.extend_from_slice(&ifd_offset.to_le_bytes());
    stream.extend_from_slice(&entry_count.to_le_bytes());
    let mut entry = |tag: u16, kind: u16, count: u32, value: u32| {
        stream.extend_from_slice(&tag.to_le_bytes());
        stream.extend_from_slice(&kind.to_le_bytes());
        stream.extend_from_slice(&count.to_le_bytes());
        stream.extend_from_slice(&value.to_le_bytes());
    };
    entry(256, 4, 1, w); // ImageWidth
    entry(257, 4, 1, h); // ImageLength
    entry(258, 3, 3, bits_offset); // BitsPerSample 8, 8, 8
    entry(259, 3, 1, 1); // Compression: none
    entry(262, 3, 1, 2); // PhotometricInterpretation: RGB
    entry(273, 4, 1, data_offset); // StripOffsets
    entry(277, 3, 1, 3); // SamplesPerPixel
    entry(278, 4, 1, h.max(1)); // RowsPerStrip
    entry(279, 4, 1, data_len); // StripByteCounts
    entry(282, 5, 1, xres_offset); // XResolution
    entry(283, 5, 1, yres_offset); // YResolution
    entry(284, 3, 1, 1); // PlanarConfiguration: chunky
    entry(296, 3, 1, 2); // ResolutionUnit: inch
    stream.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..3 {
        stream.extend_from_slice(&8u16.to_le_bytes());
    }
    for value in [horizontal_dpi, vertical_dpi] {
        let (n, d) = rational(value);
        stream.extend_from_slice(&n.to_le_bytes());
        stream.extend_from_slice(&d.to_le_bytes());
    }
    debug_assert_eq!(stream.len() - base, data_offset as usize);
    for px in rgba.as_chunks::<4>().0 {
        stream.extend_from_slice(&px[..3]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CRC of "IEND" is the well-known constant of every PNG file.
    #[test]
    fn crc_of_iend() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    /// .NET rounding to one decimal, ties to even.
    #[test]
    fn rounding() {
        assert_eq!(round1(299.9994), 300.0);
        assert_eq!(round1(96.012), 96.0);
        assert_eq!(to_dpi(3780.0, Units::PerMeter), 96.0);
        assert_eq!(to_dpi(11811.0, Units::PerMeter), 300.0);
    }

    /// A PNG cropped stays a PNG of the size of the rectangle, with the pixels of that part.
    #[test]
    fn crop_of_a_png() {
        // 4 x 2 pixels: the left half red, the right half blue.
        let (w, h) = (4, 2);
        let mut rgba = Vec::new();
        for _ in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(if x < 2 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
            }
        }
        let info = sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
        let image = sk::images::raster_from_data(&info, sk::Data::new_copy(&rgba), info.min_row_bytes()).unwrap();
        let mut png = Vec::new();
        write_pixels_to_stream(&image, GraphicsBitmapFormat::Png, 96.0, 96.0, &mut png, 92).unwrap();

        let cropped = crop_image_file(&png, 2, 0, 2, 2).unwrap();
        let back = read_bitmap_from_stream(&cropped).unwrap();
        assert_eq!(back.format, GraphicsBitmapFormat::Png);
        assert_eq!((back.bitmap.width(), back.bitmap.height()), (2, 2));
        let mut px = [0u8; 4];
        let one = sk::ImageInfo::new((1, 1), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
        assert!(back.bitmap.read_pixels(&one, &mut px, 4, (0, 0), sk::image::CachingHint::Allow));
        assert_eq!(px, [0, 0, 255, 255]);
        assert!(crop_image_file(&png, 10, 10, 2, 2).is_none());
    }

    /// A WebP picture (as added to the event) is read and can be cropped, staying a WebP.
    #[test]
    fn webp_is_read_and_cropped() {
        let (w, h) = (4, 2);
        let rgba = [0u8, 128, 255, 255].repeat((w * h) as usize);
        let info = sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
        let image = sk::images::raster_from_data(&info, sk::Data::new_copy(&rgba), info.min_row_bytes()).unwrap();
        let mut webp = Vec::new();
        write_pixels_to_stream(&image, GraphicsBitmapFormat::WebP, 96.0, 96.0, &mut webp, 92).unwrap();
        let back = read_bitmap_from_stream(&webp).unwrap();
        assert_eq!(back.format, GraphicsBitmapFormat::WebP);
        assert_eq!((back.bitmap.width(), back.bitmap.height()), (4, 2));
        let cropped = read_bitmap_from_stream(&crop_image_file(&webp, 1, 0, 2, 2).unwrap()).unwrap();
        assert_eq!(cropped.format, GraphicsBitmapFormat::WebP);
        assert_eq!((cropped.bitmap.width(), cropped.bitmap.height()), (2, 2));
        // The window of the crop shows the picture through `decode_bitmap`, which must read WebP too.
        let shown = crate::bitmap::decode_bitmap(&webp).expect("decode_bitmap reads WebP");
        assert_eq!((shown.width(), shown.height()), (4, 2));
    }
}
