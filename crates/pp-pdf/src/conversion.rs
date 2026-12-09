//! `PdfConversion.cs` of the C# `PdfConverter` (batch 4.4): converts PDF files into PNG bitmaps with PDFium, and
//! [`PdfConverterService`], the `PdfConverterService` of `AvPurplePen` that implements the `IPdfConverter`
//! boundary ([`pp_graphics::pdf_converter::PdfConverter`]) for `PdfMapFile`.
//!
//! As in C#:
//! - the resolution must be 1 to 100000 dots per inch, and the source file must exist (checked before PDFium);
//! - every conversion holds the process-wide PDFium lock of [`crate::raster`] from loading the document to writing
//!   the last PNG file (the `pdfiumLock`), so conversions on several threads are serialized;
//! - a page larger than [`MAX_PIXELS_PER_PAGE`] pixels at the resolution asked for is converted at the lower
//!   resolution `floor(sqrt(MAX_PIXELS_PER_PAGE / area in square inches))`, which is recorded in the PNG file;
//! - each page is rendered on opaque white (`FPDFBitmapFillRect`, then `FPDF_RenderPageBitmap` with flags 0) and
//!   written as an 8-bit RGB PNG file with its resolution (`pHYs` in pixels per meter, as ImageSharp writes it);
//! - a destination containing `%d` converts every page, with `%d` replaced by the page number from 1; otherwise only
//!   the first page is converted.
//!
//! The PNG bytes are not those of ImageSharp (another compressor); the pixels and the resolution read back are the
//! same.

use crate::error::PdfError;
use crate::raster::{render_page, with_pdfium};
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use std::fmt;
use std::path::Path;

/// The most pixels a rendered page may have (`MaxPixelsPerPage`): 150 million, which is 600 MB as 32-bit pixels.
/// An A1 page is rendered at about 440 dpi.
pub const MAX_PIXELS_PER_PAGE: f64 = 150_000_000.0;

/// The kind of a conversion error: the type of the exception that C# throws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionErrorKind {
    /// `ArgumentOutOfRangeException`: the resolution is not 1 to 100000.
    ArgumentOutOfRange,
    /// `FileNotFoundException`: the source PDF file does not exist.
    FileNotFound,
    /// `Exception`: PDFium could not load the document or a page, or could not render.
    Failure,
    /// An I/O error writing the PNG file (`IOException` and the like in C#).
    Io,
}

/// A failed conversion: the kind of the C# exception and its `Message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionError {
    /// The kind of error (the type of the C# exception).
    pub kind: ConversionErrorKind,
    /// The message (the `Message` of the C# exception).
    pub message: String,
}

impl ConversionError {
    /// An error of a kind with a message.
    fn new(kind: ConversionErrorKind, message: String) -> ConversionError {
        ConversionError { kind, message }
    }
}

impl fmt::Display for ConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConversionError {}

/// `PdfConversion.Convert`: converts a PDF file into a PNG file at `dpi` dots per inch (1 to 100000). When
/// `destination_png_file_name` contains `%d`, every page is converted, with `%d` replaced by the page number from
/// 1; otherwise only the first page is converted.
pub fn convert(dpi: f32, source_pdf_file_name: &str, destination_png_file_name: &str) -> Result<(), ConversionError> {
    if !(1.0..=100_000.0).contains(&dpi) {
        // The Message of ArgumentOutOfRangeException(paramName, actualValue, message) in .NET.
        let value = pp_dotnet::round_trip::format_f32(dpi);
        return Err(ConversionError::new(
            ConversionErrorKind::ArgumentOutOfRange,
            format!("Invalid value for dpi: {value} (Parameter 'dpi')\r\nActual value was {value}."),
        ));
    }

    if !Path::new(source_pdf_file_name).is_file() {
        return Err(ConversionError::new(
            ConversionErrorKind::FileNotFound,
            format!("Source PDF '{source_pdf_file_name}' does not exist."),
        ));
    }

    let result =
        with_pdfium(|pdfium| Ok(convert_document(pdfium, dpi, source_pdf_file_name, destination_png_file_name)));
    match result {
        Ok(converted) => converted,
        // The library could not be bound (C#: the DllNotFoundException of the first PDFium call).
        Err(e) => Err(ConversionError::new(ConversionErrorKind::Failure, e.to_string())),
    }
}

/// `ConvertDocument`: converts one or all pages of a document. Called with the PDFium lock held.
fn convert_document(
    pdfium: &pdfium_render::prelude::Pdfium,
    dpi: f32,
    source_pdf_file_name: &str,
    destination_png_file_name: &str,
) -> Result<(), ConversionError> {
    let load_failed = || {
        ConversionError::new(
            ConversionErrorKind::Failure,
            format!("Failed to load PDF document: {source_pdf_file_name}"),
        )
    };
    // Deviation from C#: the file is read into memory and loaded from there (C#: FPDF_LoadDocument with the path);
    // PDFium parses the same bytes.
    let bytes = std::fs::read(source_pdf_file_name).map_err(|_| load_failed())?;
    let document = pdfium.load_pdf_from_byte_slice(&bytes, None).map_err(|_| load_failed())?;

    if destination_png_file_name.contains("%d") {
        // Multi-page convert.
        let num_pages = document.pages().len();
        for page_number in 0..num_pages {
            let dest_file_name = destination_png_file_name.replace("%d", &(page_number + 1).to_string());
            save_png(dpi, &document, page_number, &dest_file_name)?;
        }
        Ok(())
    } else {
        save_png(dpi, &document, 0, destination_png_file_name)
    }
}

/// `SavePng`: renders one page and saves it as a PNG file with the resolution recorded in it. Called with the
/// PDFium lock held.
fn save_png(
    dpi: f32,
    document: &pdfium_render::prelude::PdfDocument<'_>,
    page_number: i32,
    dest_file_name: &str,
) -> Result<(), ConversionError> {
    let load_page_failed =
        || ConversionError::new(ConversionErrorKind::Failure, format!("Failed to load page {page_number}"));
    // FPDF_GetPageSizeByIndex leaves the size at 0 for a page that does not exist; FPDF_LoadPage then fails.
    if page_number < 0 || page_number >= document.pages().len() {
        return Err(load_page_failed());
    }
    let page = document.pages().get(page_number).map_err(|_| load_page_failed())?;
    let (width_in_points, height_in_points) = (f64::from(page.width().value), f64::from(page.height().value));

    let dpi = effective_dpi(dpi, width_in_points, height_in_points);

    // Math.Round rounds half to even.
    let pixel_width = (width_in_points * f64::from(dpi) / 72.0).round_ties_even() as i32;
    let pixel_height = (height_in_points * f64::from(dpi) / 72.0).round_ties_even() as i32;
    if pixel_width <= 0 || pixel_height <= 0 {
        // C#: the Image<Bgra32> constructor throws ArgumentOutOfRangeException for an empty image.
        // Deviation from C#: the message is not the one of ImageSharp (not verified; no test reaches a page of
        // zero size).
        let (name, value) = if pixel_width <= 0 { ("width", pixel_width) } else { ("height", pixel_height) };
        return Err(ConversionError::new(
            ConversionErrorKind::ArgumentOutOfRange,
            format!("The page of {value} pixels is empty. (Parameter '{name}')"),
        ));
    }

    let rgb = render_page(&page, pixel_width, pixel_height, |raw, stride| {
        let (w, h) = (pixel_width as usize, pixel_height as usize);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for row in raw.chunks(stride).take(h) {
            for &[b, g, r, _] in row[..w * 4].as_chunks::<4>().0 {
                rgb.extend_from_slice(&[r, g, b]);
            }
        }
        rgb
    })
    .map_err(|e| match e {
        PdfError::Pdfium(_) => {
            ConversionError::new(ConversionErrorKind::Failure, "Failed to create bitmap".to_string())
        }
        other => ConversionError::new(ConversionErrorKind::Failure, other.to_string()),
    })?;

    let png = encode_png_rgb(pixel_width as u32, pixel_height as u32, &rgb, f64::from(dpi))
        .map_err(|e| ConversionError::new(ConversionErrorKind::Io, e))?;
    drop(rgb);
    // Deviation from C#: the message of a failure to write is the one of the Rust I/O error (C#: the message of
    // the .NET IOException, for example "Could not find a part of the path '...'.").
    std::fs::write(dest_file_name, png).map_err(|e| ConversionError::new(ConversionErrorKind::Io, e.to_string()))
}

/// The resolution at which `SavePng` renders a page of a size in points when `dpi` is asked for: a large page at a
/// high resolution would need an image bigger than the map display can handle, so the resolution is lowered to
/// `floor(sqrt(MAX_PIXELS_PER_PAGE / area in square inches))`; the resolution actually used is saved in the PNG,
/// and the map is read back with it, so its size on paper stays right.
pub fn effective_dpi(dpi: f32, width_in_points: f64, height_in_points: f64) -> f32 {
    let page_area = width_in_points * height_in_points / (72.0 * 72.0); // square inches
    if page_area * f64::from(dpi) * f64::from(dpi) > MAX_PIXELS_PER_PAGE {
        (MAX_PIXELS_PER_PAGE / page_area).sqrt().floor() as f32
    } else {
        dpi
    }
}

/// Encodes 8-bit RGB pixels as PNG with a `pHYs` chunk: `PngEncoder { ColorType = Rgb, BitDepth = Bit8 }` of
/// ImageSharp with the resolution in pixels per inch (written as pixels per meter, rounded).
pub(crate) fn encode_png_rgb(width: u32, height: u32, rgb: &[u8], dpi: f64) -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Default, FilterType::Adaptive)
        .write_image(rgb, width, height, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("Failed to encode the PNG file: {e}"))?;
    insert_phys(&png, dpi).ok_or_else(|| "Failed to encode the PNG file".to_string())
}

/// `Math.Round(UnitConverter.InchToMeter(dpi))` of ImageSharp: dots per inch as pixels per meter.
fn dpi_to_ppm(dpi: f64) -> u32 {
    (dpi / 0.0254).round_ties_even().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The PNG file with a `pHYs` chunk (unit 1, per meter) right after `IHDR`; `None` when the file has no `IHDR`.
fn insert_phys(png: &[u8], dpi: f64) -> Option<Vec<u8>> {
    let ihdr_length = u32::from_be_bytes(png.get(8..12)?.try_into().ok()?) as usize;
    let after_ihdr = 8 + 12 + ihdr_length;
    let head = png.get(..after_ihdr)?;
    let ppm = dpi_to_ppm(dpi).to_be_bytes();
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&ppm);
    chunk.extend_from_slice(&ppm);
    chunk.push(1);
    let mut crc = flate2::Crc::new();
    crc.update(&chunk[4..]);
    chunk.extend_from_slice(&crc.sum().to_be_bytes());
    let mut out = Vec::with_capacity(png.len() + chunk.len());
    out.extend_from_slice(head);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&png[after_ihdr..]);
    Some(out)
}

/// The `PdfConverterService` of `AvPurplePen`: the `IPdfConverter` of the services, which converts with
/// [`convert`] (`Services.PdfConverter`). The error is the message of the C# exception.
#[derive(Debug, Clone, Copy, Default)]
pub struct PdfConverterService;

impl pp_graphics::pdf_converter::PdfConverter for PdfConverterService {
    fn convert(&self, dpi: f32, source_pdf_file_name: &str, destination_png_file_name: &str) -> Result<(), String> {
        convert(dpi, source_pdf_file_name, destination_png_file_name).map_err(|e| e.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phys_chunk_follows_ihdr() {
        let png = encode_png_rgb(2, 1, &[255, 0, 0, 0, 0, 255], 600.0).unwrap();
        let at = 8 + 12 + 13;
        assert_eq!(&png[at + 4..at + 8], b"pHYs");
        // 600 / 0.0254 = 23622.05 pixels per meter.
        assert_eq!(u32::from_be_bytes(png[at + 8..at + 12].try_into().unwrap()), 23622);
        assert_eq!(png[at + 16], 1);
        let decoded = image::load_from_memory(&png).unwrap().to_rgb8();
        assert_eq!(decoded.as_raw(), &vec![255, 0, 0, 0, 0, 255]);
    }

    #[test]
    fn invalid_dpi_message() {
        let error = convert(0.0, "nothing.pdf", "nothing.png").unwrap_err();
        assert_eq!(error.kind, ConversionErrorKind::ArgumentOutOfRange);
        assert_eq!(error.message, "Invalid value for dpi: 0 (Parameter 'dpi')\r\nActual value was 0.");
        let error = convert(100_000.5, "nothing.pdf", "nothing.png").unwrap_err();
        assert_eq!(error.kind, ConversionErrorKind::ArgumentOutOfRange);
        assert!(convert(f32::NAN, "nothing.pdf", "nothing.png").is_err());
    }
}
