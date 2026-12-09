//! The pilot writer of step 4.0: a one-page PDF with filled paths, stroked paths and lines of text, in either of
//! the two color models of the C# writer.
//!
//! It follows the conventions of `PdfDocumentWriter` and `Pdf_GraphicsTarget` that batch 4.3 will port in full:
//! PDF 1.4; the page size in inches times 72 points, with `MediaBox`, `CropBox`, `BleedBox`, `TrimBox` and `ArtBox`
//! equal; drawing in hundredths of an inch from the top-left corner (a `72/100` scale with the y axis flipped);
//! Flate-compressed streams; in CMYK the color components go straight to the `k`/`K` operators, in RGB the CMYK
//! color is first converted with the OCAD algorithm of `ColorConverter` (`to_color`) and written with `rg`/`RG`.
//! Alpha is not written yet (the C# writer uses an `ExtGState` for it).

use crate::error::{PdfError, PdfResult};
use crate::font::EmbeddedFont;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use pp_graphics::cmyk_color::{CmykColor, to_color};
use pp_graphics::geometry::{PointF, SizeF};

/// The color model of a PDF (`ColorModel` of `MapDisplay.cs`; the `cmykMode` of `IPdfWriter.CreateDocument`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorModel {
    /// DeviceCMYK: the CMYK components of the map colors are written unchanged (`k`, `K`).
    Cmyk,
    /// DeviceRGB: the colors are converted to RGB (`rg`, `RG`).
    Rgb,
}

/// One drawing of a pilot page. Coordinates are in hundredths of an inch from the top-left corner of the page.
#[derive(Debug, Clone, PartialEq)]
pub enum PilotItem {
    /// A closed polygon filled with the nonzero rule.
    Fill {
        /// The corners of the polygon.
        points: Vec<PointF>,
        /// The fill color.
        color: CmykColor,
    },
    /// An open polyline stroked with a pen.
    Stroke {
        /// The points of the polyline.
        points: Vec<PointF>,
        /// The pen width, in hundredths of an inch.
        width: f32,
        /// The pen color.
        color: CmykColor,
    },
    /// A line of text in the embedded font, one glyph per character (no shaping yet).
    Text {
        /// The text.
        text: String,
        /// The left end of the baseline.
        origin: PointF,
        /// The em size, in hundredths of an inch.
        em_size: f32,
        /// The text color.
        color: CmykColor,
    },
}

/// A one-page document for the pilot writer.
#[derive(Debug, Clone, PartialEq)]
pub struct PilotPage {
    /// The page size in inches (`BeginPage(SizeF sizeInInches)`).
    pub size_inches: SizeF,
    /// What is drawn, in order.
    pub items: Vec<PilotItem>,
}

/// The resource name of the embedded font.
const FONT_NAME: Name<'static> = Name(b"F0");

/// Sets the fill or stroke color in the color model of the document.
fn set_color(content: &mut Content, model: ColorModel, color: CmykColor, fill: bool) {
    match model {
        ColorModel::Cmyk => {
            let (c, m, y, k) = (color.cyan, color.magenta, color.yellow, color.black);
            if fill {
                content.set_fill_cmyk(c, m, y, k)
            } else {
                content.set_stroke_cmyk(c, m, y, k)
            };
        }
        ColorModel::Rgb => {
            let rgb = to_color(&color);
            let (r, g, b) = (f32::from(rgb.r) / 255.0, f32::from(rgb.g) / 255.0, f32::from(rgb.b) / 255.0);
            if fill {
                content.set_fill_rgb(r, g, b)
            } else {
                content.set_stroke_rgb(r, g, b)
            };
        }
    }
}

/// Appends a polyline (and closes it when `close`) to the current path.
fn path(content: &mut Content, points: &[PointF], close: bool) {
    let mut iter = points.iter();
    if let Some(first) = iter.next() {
        content.move_to(first.x, first.y);
        for p in iter {
            content.line_to(p.x, p.y);
        }
        if close {
            content.close_path();
        }
    }
}

/// Writes `page` as a one-page PDF in `model`, with `font_data` (a TrueType file) embedded whole for the text,
/// and `title` in the document information.
pub fn write_pilot_pdf(page: &PilotPage, model: ColorModel, font_data: &[u8], title: &str) -> PdfResult<Vec<u8>> {
    let (width_pt, height_pt) = (page.size_inches.width * 72.0, page.size_inches.height * 72.0);
    if !(width_pt > 0.0 && height_pt > 0.0 && width_pt.is_finite() && height_pt.is_finite()) {
        return Err(PdfError::InvalidArgument(format!("page size {:?}", page.size_inches)));
    }
    let mut font = EmbeddedFont::parse(font_data)?;

    let mut content = Content::new();
    content.save_state();
    // Hundredths of an inch, origin at the top-left corner, y downwards.
    content.transform([0.72, 0.0, 0.0, -0.72, 0.0, height_pt]);
    for item in &page.items {
        match item {
            PilotItem::Fill { points, color } => {
                set_color(&mut content, model, *color, true);
                path(&mut content, points, true);
                content.fill_nonzero();
            }
            PilotItem::Stroke { points, width, color } => {
                set_color(&mut content, model, *color, false);
                content.set_line_width(*width);
                path(&mut content, points, false);
                content.stroke();
            }
            PilotItem::Text { text, origin, em_size, color } => {
                let glyphs = font.encode(text);
                set_color(&mut content, model, *color, true);
                content.begin_text();
                content.set_font(FONT_NAME, *em_size);
                // Unflip the glyphs in the y-down page space.
                content.set_text_matrix([1.0, 0.0, 0.0, -1.0, origin.x, origin.y]);
                content.show(Str(&glyphs));
                content.end_text();
            }
        }
    }
    content.restore_state();
    let content = deflate(&content.finish())?;

    let catalog = Ref::new(1);
    let pages = Ref::new(2);
    let page_id = Ref::new(3);
    let content_id = Ref::new(4);
    let info = Ref::new(5);
    let font_id = Ref::new(6);

    let mut pdf = Pdf::new();
    pdf.set_version(1, 4);
    pdf.catalog(catalog).pages(pages);
    pdf.pages(pages).kids([page_id]).count(1);
    let rect = Rect::new(0.0, 0.0, width_pt, height_pt);
    let mut page_writer = pdf.page(page_id);
    page_writer
        .parent(pages)
        .media_box(rect)
        .crop_box(rect)
        .bleed_box(rect)
        .trim_box(rect)
        .art_box(rect)
        .contents(content_id);
    page_writer.resources().fonts().pair(FONT_NAME, font_id);
    page_writer.finish();
    pdf.stream(content_id, &content).filter(Filter::FlateDecode);
    pdf.document_info(info).title(TextStr(title)).producer(TextStr("Purple Pen (pp-pdf pilot)"));
    font.write(&mut pdf, font_id)?;
    Ok(pdf.finish())
}

/// Compresses a stream with zlib (`/FlateDecode`).
pub(crate) fn deflate(data: &[u8]) -> PdfResult<Vec<u8>> {
    use std::io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}
