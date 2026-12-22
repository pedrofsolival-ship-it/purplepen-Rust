//! `PdfWriter.cs` of `Map_PDF` (phase 4, batch 4.3): `PdfWriter` ([`PdfWriter`], the factory of the
//! `IPdfWriter` boundary) and `PdfDocumentWriter` ([`PdfDocumentWriter`]), on `pdf-writer` instead of the vendored
//! PDFsharp.
//!
//! The document follows the C# settings: PDF 1.4, the title in the document information, compressed streams
//! (Flate), DeviceCMYK or DeviceRGB colors. Every page has its five boxes equal to the page size (inches times 72),
//! a transparency group in the color space of the document (PDFsharp adds it to every page), and its drawing in
//! hundredths of an inch from the top left corner (`BeginPage` pushes a scale of 72/100 on a target whose units are
//! points with y downwards, the coordinate system of `XGraphics`).
//!
//! Deviations from the C# code (each also on its item):
//! - the objects of a page (content stream, images) are written into the document when the page ends or when the
//!   image is drawn; the fonts when the document is saved, as subsets of the glyphs of all pages;
//! - the creation date is written in UTC; the producer is "Purple Pen" (PDFsharp writes its own name);
//! - copied pages (`BeginCopiedPage`, `BeginCopiedPartialPage`) read the imported file with the minimal object
//!   reader of `crate::importer` (PDFium cannot give its objects to `pdf-writer`). A copied page keeps the boxes,
//!   rotation, resources and content streams of the imported page and draws after them (the imported contents are
//!   wrapped in `q` and `Q`); a partial page draws the imported page as a form XObject whose bounding box is its
//!   media box, with the `/Matrix` of PDFsharp that turns a page with `/Rotate` upright. The resources of the
//!   drawing are named with the prefix `PP` so that they cannot collide with the names of the imported page. The
//!   reader reads classic cross-reference tables, cross-reference streams and object streams; encrypted files, and
//!   streams with filters other than Flate where they must be decoded, are not read (an error, and
//!   `CanReadPdfPage` answers false).

use crate::error::{PdfError, PdfResult};
use crate::graphics_target::{CopiedPage, PdfGraphicsTarget};
use crate::importer::{Copier, ImportedPage, PdfFile, Value, write_indirect};
use crate::subset_font::FontRegistry;
use pdf_writer::types::BlendMode as PdfBlendMode;
use pdf_writer::{Date, Finish, Pdf, Ref, TextStr};
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::{PointF, RectangleF, SizeF, create_rectangle_transform};
use pp_graphics::graphics_target::{
    GraphicsError, GraphicsPathPart, GraphicsPathPartKind, GraphicsResult, GraphicsTarget,
};
use pp_graphics::matrix::Matrix;
use pp_graphics::pdf_writer::{self as boundary, PdfPageTarget};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The key of a shared extended graphics state (`PdfExtGStateTable` of PDFsharp).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ExtGStateKey {
    /// `/CA`: the alpha of strokes, as the bits of an `f32`.
    StrokeAlpha(u32),
    /// `/ca`: the alpha of fills and text, as the bits of an `f32`.
    FillAlpha(u32),
    /// `/BM`: the blend mode (`true` for Darken, `false` for Normal).
    Blend(bool),
}

/// The state of a document shared by its writer and the targets of its pages.
pub(crate) struct DocumentState {
    /// The objects written so far.
    pub(crate) pdf: Pdf,
    /// The next free object id.
    next_id: i32,
    /// DeviceCMYK when true, DeviceRGB when false.
    pub(crate) cmyk_mode: bool,
    /// The catalog object.
    catalog: Ref,
    /// The page tree object.
    pub(crate) pages: Ref,
    /// The pages, in order.
    page_refs: Vec<Ref>,
    /// The fonts.
    pub(crate) fonts: FontRegistry,
    /// The extended graphics states written.
    ext_gstates: HashMap<ExtGStateKey, Ref>,
}

impl DocumentState {
    /// A new object id.
    pub(crate) fn allocate(&mut self) -> Ref {
        let r = Ref::new(self.next_id);
        self.next_id += 1;
        r
    }

    /// The font object and CID of a glyph (old id) of a typeface, recording the glyph as used with the text it
    /// stands for; `None` when the typeface cannot be embedded.
    pub(crate) fn use_glyph(
        &mut self,
        typeface: &pp_skia::skia_safe::Typeface,
        glyph: u16,
        text: char,
    ) -> Option<(Ref, u16)> {
        let next_id = &mut self.next_id;
        let index = self.fonts.font_of(typeface, || {
            let r = Ref::new(*next_id);
            *next_id += 1;
            r
        })?;
        let cid = self.fonts.use_glyph(index, glyph, Some(text))?;
        Some((self.fonts.reference(index)?, cid))
    }

    /// The object of an extended graphics state, written on first use.
    pub(crate) fn ext_gstate(&mut self, key: ExtGStateKey) -> Ref {
        if let Some(&r) = self.ext_gstates.get(&key) {
            return r;
        }
        let r = self.allocate();
        let mut gs = self.pdf.ext_graphics(r);
        match key {
            ExtGStateKey::StrokeAlpha(bits) => {
                gs.stroking_alpha(f32::from_bits(bits));
            }
            ExtGStateKey::FillAlpha(bits) => {
                gs.non_stroking_alpha(f32::from_bits(bits));
            }
            ExtGStateKey::Blend(darken) => {
                gs.blend_mode(if darken { PdfBlendMode::Darken } else { PdfBlendMode::Normal });
            }
        }
        gs.finish();
        self.ext_gstates.insert(key, r);
        r
    }
}

/// Locks the state of a document (a poisoned lock is still usable: the state is only appended to).
pub(crate) fn lock(state: &Mutex<DocumentState>) -> MutexGuard<'_, DocumentState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Converts an error of the back end to the error of the graphics boundary.
pub(crate) fn graphics_error(e: PdfError) -> GraphicsError {
    match &e {
        // Batch 5.6: a file error keeps its kind (for example a file locked by another program).
        PdfError::Io(io) => GraphicsError::Io(io.kind(), e.to_string()),
        _ => GraphicsError::InvalidOperation(e.to_string()),
    }
}

/// The writer of one PDF file (`PdfDocumentWriter`).
pub struct PdfDocumentWriter {
    /// The file written by [`boundary::PdfDocumentWriter::save`] (`fileName`).
    file_name: String,
    /// The title of the document information.
    title: String,
    /// The objects and the shared resources.
    state: Arc<Mutex<DocumentState>>,
}

impl std::fmt::Debug for PdfDocumentWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfDocumentWriter").field("file_name", &self.file_name).field("title", &self.title).finish()
    }
}

impl PdfDocumentWriter {
    /// A writer of `file_name` with a title, in DeviceCMYK (`cmyk_mode`) or DeviceRGB
    /// (`new PdfDocumentWriter(fileName, title, cmykMode)`).
    pub fn new(file_name: &str, title: &str, cmyk_mode: bool) -> PdfDocumentWriter {
        let mut pdf = Pdf::new();
        // PDF 1.4: transparency groups, blend modes and soft masks, but no object or cross-reference streams.
        pdf.set_version(1, 4);
        let state = DocumentState {
            pdf,
            next_id: 3,
            cmyk_mode,
            catalog: Ref::new(1),
            pages: Ref::new(2),
            page_refs: Vec::new(),
            fonts: FontRegistry::default(),
            ext_gstates: HashMap::new(),
        };
        PdfDocumentWriter {
            file_name: file_name.to_string(),
            title: title.to_string(),
            state: Arc::new(Mutex::new(state)),
        }
    }

    /// `BeginPage`: a blank page of a size in inches, drawn in hundredths of an inch.
    pub fn begin_page(&mut self, size_in_inches: SizeF) -> GraphicsResult<PdfGraphicsTarget> {
        let width = size_in_inches.width * 72.0;
        let height = size_in_inches.height * 72.0;
        if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
            return Err(GraphicsError::Argument(format!("invalid page size {size_in_inches:?}")));
        }
        let page = {
            let mut state = lock(&self.state);
            let page = state.allocate();
            state.page_refs.push(page);
            page
        };
        let mut target = PdfGraphicsTarget::new(Arc::clone(&self.state), page, SizeF::new(width, height));
        // Change units to hundredths of inch from points.
        let mut matrix = Matrix::new();
        matrix.scale(72.0 / 100.0, 72.0 / 100.0);
        target.push_transform(&matrix)?;
        Ok(target)
    }

    /// `BeginCopiedPage`: a page that is a copy of a page (0-based) of a PDF file, with the size, boxes and
    /// rotation of the imported page, drawn in hundredths of an inch from the top left corner of its crop box.
    pub fn begin_copied_page(
        &mut self,
        imported_pdf_path: &str,
        page_number: i32,
    ) -> GraphicsResult<PdfGraphicsTarget> {
        let file = PdfFile::open(Path::new(imported_pdf_path)).map_err(graphics_error)?;
        let page_to_copy = imported_page(&file, page_number)?;
        let (page, copied) = {
            let mut state = lock(&self.state);
            let page = state.allocate();
            state.page_refs.push(page);
            let copied = copy_page(&file, &page_to_copy, &mut state).map_err(graphics_error)?;
            (page, copied)
        };
        let (width, height) = page_to_copy.media_size();
        let mut target = PdfGraphicsTarget::new(Arc::clone(&self.state), page, SizeF::new(width, height));
        target.set_copied_page(copied);
        let crop_box_origin_in_points = crop_box_origin_in_points(&page_to_copy);
        // Change units to hundredths of inch from points.
        let mut matrix = Matrix::new();
        matrix.translate(crop_box_origin_in_points.x, crop_box_origin_in_points.y);
        matrix.scale(72.0 / 100.0, 72.0 / 100.0);
        target.push_transform(&matrix)?;
        Ok(target)
    }

    /// `BeginCopiedPartialPage`: a page of a size in inches that shows `partial_source_page_in_inches` of a page
    /// (0-based) of a PDF file mapped onto `destination_crop_in_inches` and clipped to it, and to
    /// `clip_polygon_in_inches` when given (a polygon of the new page of at least three corners; not in the C#).
    pub fn begin_copied_partial_page(
        &mut self,
        imported_pdf_path: &str,
        page_number: i32,
        size_in_inches: SizeF,
        partial_source_page_in_inches: RectangleF,
        destination_crop_in_inches: RectangleF,
        clip_polygon_in_inches: Option<&[PointF]>,
    ) -> GraphicsResult<PdfGraphicsTarget> {
        let file = PdfFile::open(Path::new(imported_pdf_path)).map_err(graphics_error)?;
        let page_to_copy = imported_page(&file, page_number)?;
        let form = {
            let mut state = lock(&self.state);
            write_page_form(&file, &page_to_copy, &mut state).map_err(graphics_error)?
        };
        let crop_box_origin_in_points = crop_box_origin_in_points(&page_to_copy);

        let mut target = self.begin_page(size_in_inches)?;

        // Initial target is entire page. Push a clip to restrict to destinationCropInInches.
        let dest = destination_crop_in_inches;
        let dest_rect = RectangleF::new(dest.x * 100.0, dest.y * 100.0, dest.width * 100.0, dest.height * 100.0);
        target.push_clip_rect(dest_rect)?;

        // Only the imported page is clipped to the polygon: the clip is removed before the target is returned.
        let polygon: Vec<PointF> =
            clip_polygon_in_inches.unwrap_or_default().iter().map(|p| PointF::new(p.x * 100.0, p.y * 100.0)).collect();
        let clipped = polygon.len() >= 3;
        if clipped {
            let parts = [
                GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![polygon[0]]),
                GraphicsPathPart::new(GraphicsPathPartKind::Lines, polygon[1..].to_vec()),
                GraphicsPathPart::new(GraphicsPathPartKind::Close, Vec::new()),
            ];
            target.push_clip_parts(&parts, AreaFillMode::Alternate)?;
        }

        // Create transform that maps the source page to the destination crop rect. Destination is in hundreths of
        // inches so must match that.
        let src = partial_source_page_in_inches;
        let mut src_rect = RectangleF::new(src.x * 100.0, src.y * 100.0, src.width * 100.0, src.height * 100.0);
        src_rect.x += crop_box_origin_in_points.x / 72.0 * 100.0;
        src_rect.y += crop_box_origin_in_points.y / 72.0 * 100.0;
        let transform = create_rectangle_transform(src_rect, dest_rect);

        target.push_transform(&transform)?;
        target.draw_form(form, page_to_copy.media_box);
        target.pop_transform()?;
        if clipped {
            target.pop_clip()?;
        }
        target.pop_clip()?;
        Ok(target)
    }

    /// `EndPage`: writes the page.
    pub fn end_page(&mut self, target: PdfGraphicsTarget) -> GraphicsResult<()> {
        target.finish().map_err(graphics_error)
    }

    /// The bytes of the document with the pages ended so far.
    pub fn to_bytes(&mut self) -> PdfResult<Vec<u8>> {
        let mut state = lock(&self.state);
        let pages = state.pages;
        let catalog = state.catalog;
        let page_refs = state.page_refs.clone();
        let info = state.allocate();
        let fonts = std::mem::take(&mut state.fonts);
        let mut pdf = std::mem::replace(&mut state.pdf, Pdf::new());
        let mut next = || state.allocate();
        fonts.write(&mut pdf, &mut next)?;
        state.fonts = fonts;

        pdf.catalog(catalog).pages(pages);
        let count = i32::try_from(page_refs.len()).map_err(|_| PdfError::InvalidArgument("pages".to_string()))?;
        pdf.pages(pages).kids(page_refs.iter().copied()).count(count);
        let now = now_utc();
        pdf.document_info(info)
            .title(TextStr(&self.title))
            .producer(TextStr("Purple Pen"))
            .creation_date(now)
            .modified_date(now);
        let id = file_id(&self.title, page_refs.len());
        pdf.set_file_id((id.clone(), id));
        Ok(pdf.finish())
    }

    /// `Save`: writes the document to its file. The writer cannot be used after saving.
    pub fn save(&mut self) -> PdfResult<()> {
        let bytes = self.to_bytes()?;
        std::fs::write(Path::new(&self.file_name), bytes)?;
        Ok(())
    }
}

impl boundary::PdfDocumentWriter for PdfDocumentWriter {
    fn begin_page(&mut self, page_size_in_inches: SizeF) -> GraphicsResult<Box<dyn PdfPageTarget>> {
        Ok(Box::new(PdfDocumentWriter::begin_page(self, page_size_in_inches)?))
    }

    fn begin_copied_page(&mut self, pdf_import: &str, page_import: i32) -> GraphicsResult<Box<dyn PdfPageTarget>> {
        Ok(Box::new(PdfDocumentWriter::begin_copied_page(self, pdf_import, page_import)?))
    }

    fn begin_copied_partial_page(
        &mut self,
        pdf_import: &str,
        page_import: i32,
        page_size_in_inches: SizeF,
        partial_source_page_in_inches: RectangleF,
        destination_in_inches: RectangleF,
        clip_polygon_in_inches: Option<&[PointF]>,
    ) -> GraphicsResult<Box<dyn PdfPageTarget>> {
        Ok(Box::new(PdfDocumentWriter::begin_copied_partial_page(
            self,
            pdf_import,
            page_import,
            page_size_in_inches,
            partial_source_page_in_inches,
            destination_in_inches,
            clip_polygon_in_inches,
        )?))
    }

    fn end_page(&mut self, graphics_target: Box<dyn PdfPageTarget>) -> GraphicsResult<()> {
        graphics_target.finish_page()
    }

    fn save(&mut self) -> GraphicsResult<()> {
        PdfDocumentWriter::save(self).map_err(graphics_error)
    }
}

/// Creates the writers of PDF files (`PdfWriter`, the `IPdfWriter` of the C# services).
#[derive(Debug, Clone, Copy, Default)]
pub struct PdfWriter;

impl boundary::PdfWriter for PdfWriter {
    /// `CreateDocument`: a [`PdfDocumentWriter`].
    fn create_document(
        &self,
        file_name: &str,
        title: &str,
        cmyk_mode: bool,
    ) -> GraphicsResult<Box<dyn boundary::PdfDocumentWriter>> {
        Ok(Box::new(PdfDocumentWriter::new(file_name, title, cmyk_mode)))
    }

    /// `CanReadPdfPage`: whether `PdfDocumentWriter.TestReadingPage` reads the page without an error, so whether
    /// [`PdfDocumentWriter::begin_copied_page`] and [`PdfDocumentWriter::begin_copied_partial_page`] can copy it
    /// (`CoursePdf` falls back to drawing the map when they cannot). As C#, which catches every exception, a
    /// malformed or hostile file answers false: the importer never panics on the data of a file.
    // Deviation from C#: the page is read by the importer of this crate (`crate::importer`), which does not read
    // encrypted files, nor streams with filters other than Flate where it must decode them (cross-reference and
    // object streams, several content streams joined into a form); PDFsharp reads them. Such files answer false
    // here, so that `CoursePdf` takes the fallback of C# instead of failing in `BeginCopiedPage`.
    fn can_read_pdf_page(&self, pdf_import: &str, page_import: i32) -> bool {
        test_reading_page(Path::new(pdf_import), page_import).is_ok()
    }
}

/// `PdfDocumentWriter.TestReadingPage`: imports a page (0-based) and what its copy needs (resources and content
/// streams, and every object they reach); an error when the page cannot be read.
///
/// PDFsharp reads every indirect object of the file when it opens it (`PdfReader.Open`, `ReadAllIndirectObjects`),
/// so an object it cannot read makes `CanReadPdfPage` false and `CoursePdf` draws the map instead. Here every
/// object that [`copy_page`] and [`write_page_form`] read is read in the same way (deviation from C#: objects that
/// no page copy reaches are not read, so a damaged object that the copy does not need does not prevent the copy).
fn test_reading_page(path: &Path, page_number: i32) -> PdfResult<()> {
    test_reading_file_page(&PdfFile::open(path)?, page_number)
}

/// [`test_reading_page`] of a file already read.
fn test_reading_file_page(file: &PdfFile, page_number: i32) -> PdfResult<()> {
    let index = usize::try_from(page_number).map_err(|_| PdfError::InvalidArgument(format!("page {page_number}")))?;
    let page = file.page(index)?;
    let resources = page_resources(file, &page)?;
    // The form of a page with several content streams joins them decoded (`write_page_form`).
    let several = page.contents.len() > 1;
    for content in &page.contents {
        if several {
            file.decoded_stream(content)?;
        } else if !matches!(file.resolve(content)?, Value::Stream(..)) {
            return Err(PdfError::InvalidArgument("the page content is not a stream".to_string()));
        }
    }
    // The objects that the copy reaches, read as `Copier::write_queued` reads them (the ids are not used).
    let mut next_id = 1i32;
    let mut allocate = || {
        let r = Ref::new(next_id);
        next_id = next_id.saturating_add(1);
        r
    };
    let mut copier = Copier::new(file);
    copier.map(&resources, &mut allocate);
    for content in &page.contents {
        copier.map(content, &mut allocate);
    }
    for (_, value) in &page.other_boxes {
        copier.map(value, &mut allocate);
    }
    copier.read_queued(&mut allocate)
}

/// The page (0-based) of an imported file.
fn imported_page(file: &PdfFile, page_number: i32) -> GraphicsResult<ImportedPage> {
    let index = usize::try_from(page_number).map_err(|_| GraphicsError::Argument(format!("page {page_number}")))?;
    file.page(index).map_err(graphics_error)
}

/// `CropboxOriginInPoints`: the top left corner of the crop box from the top left corner of the page, y
/// downwards (0, 0 without a crop box); the page height is the height of the media box (`PdfPage.Height`).
fn crop_box_origin_in_points(page: &ImportedPage) -> PointF {
    match page.crop_box {
        Some(crop) if crop != [0.0; 4] => {
            let (_, page_height) = page.media_size();
            PointF::new(crop[0], page_height - crop[3])
        }
        _ => PointF::new(0.0, 0.0),
    }
}

/// The resources of an imported page as a dictionary, with the font, XObject and extended graphics state
/// categories as direct dictionaries (so that the resources of the drawing can be added to them).
fn page_resources(file: &PdfFile, page: &ImportedPage) -> PdfResult<Value> {
    let resources = match &page.resources {
        Some(r) => file.resolve(r)?,
        None => Value::Dict(Vec::new()),
    };
    let Value::Dict(mut entries) = resources else {
        return Ok(Value::Dict(Vec::new()));
    };
    for (key, value) in entries.iter_mut() {
        if matches!(key.as_slice(), b"Font" | b"XObject" | b"ExtGState") && matches!(value, Value::Ref(..)) {
            *value = file.resolve(value)?;
        }
    }
    Ok(Value::Dict(entries))
}

/// Copies an imported page into the document (`PdfDocument.AddPage(PdfPage)`): its resources and its content
/// streams with every object they reach, renumbered; the contents are wrapped in `q` and `Q` so that the drawing
/// starts from the default graphics state.
fn copy_page(file: &PdfFile, page: &ImportedPage, state: &mut DocumentState) -> PdfResult<CopiedPage> {
    let resources = page_resources(file, page)?;
    let DocumentState { pdf, next_id, .. } = state;
    let mut allocate = || {
        let r = Ref::new(*next_id);
        *next_id += 1;
        r
    };
    let mut copier = Copier::new(file);
    let resources = copier.map(&resources, &mut allocate);
    let open = allocate();
    pdf.stream(open, b"q\n");
    let mut contents = vec![open];
    for content in &page.contents {
        if let Value::Ref(n, _) = copier.map(content, &mut allocate) {
            contents.push(Ref::new(n as i32));
        }
    }
    let close = allocate();
    pdf.stream(close, b"\nQ\n");
    contents.push(close);
    let other_boxes = page.other_boxes.iter().map(|(k, v)| (*k, copier.map(v, &mut allocate))).collect();
    copier.write_queued(pdf, &mut allocate)?;
    Ok(CopiedPage {
        media_box: page.media_box,
        crop_box: page.crop_box,
        other_boxes,
        rotate: page.rotate,
        resources,
        contents,
    })
}

/// Writes an imported page as a form XObject (the `XPdfForm` of PDFsharp): its content streams as one stream (the
/// single stream copied with its filters, or several joined after decoding), its media box as bounding box and its
/// resources. As PDFsharp, the form has no transparency group (the C# file has none).
fn write_page_form(file: &PdfFile, page: &ImportedPage, state: &mut DocumentState) -> PdfResult<Ref> {
    let resources = page_resources(file, page)?;
    let (mut dict, data) = match page.contents.as_slice() {
        [single] => match file.resolve(single)? {
            Value::Stream(d, data) => {
                (d.into_iter().filter(|(k, _)| k == b"Filter" || k == b"DecodeParms").collect::<Vec<_>>(), data)
            }
            _ => (Vec::new(), Vec::new()),
        },
        many => {
            let mut joined = Vec::new();
            for content in many {
                joined.extend(file.decoded_stream(content)?);
                joined.push(b'\n');
            }
            (vec![(b"Filter".to_vec(), Value::Name(b"FlateDecode".to_vec()))], crate::deflate(&joined)?)
        }
    };
    dict.push((b"Type".to_vec(), Value::Name(b"XObject".to_vec())));
    dict.push((b"Subtype".to_vec(), Value::Name(b"Form".to_vec())));
    dict.push((b"BBox".to_vec(), Value::Array(page.media_box.iter().map(|&v| Value::Real(f64::from(v))).collect())));
    if let Some(matrix) = rotation_matrix(page) {
        dict.push((b"Matrix".to_vec(), Value::Array(matrix.iter().map(|&v| Value::Real(v)).collect())));
    }
    dict.push((b"Resources".to_vec(), resources));
    let DocumentState { pdf, next_id, .. } = state;
    let mut allocate = || {
        let r = Ref::new(*next_id);
        *next_id += 1;
        r
    };
    let form = allocate();
    let mut copier = Copier::new(file);
    let mapped = copier.map(&Value::Stream(dict, data), &mut allocate);
    write_indirect(pdf, form, &mapped);
    copier.write_queued(pdf, &mut allocate)?;
    Ok(form)
}

/// The `/Matrix` of the form XObject of a page with `/Rotate` (`PdfFormXObject` of PDFsharp, the constructor from
/// an imported page), `None` for an unrotated page: the rotation reduced to 0, 90, 180 or 270, then
/// `RotateAtPrepend(-rotate, center of the media box size)` and, for 90 and 270, `TranslatePrepend` by plus or minus
/// `(height - width) / 2` in both directions, so that the form is upright. As PDFsharp
/// (`Config.SignificantDecimalPlaces4`), the elements are written with at most four decimals.
fn rotation_matrix(page: &ImportedPage) -> Option<[f64; 6]> {
    let rotate = (page.rotate.unwrap_or(0) % 360 + 360) % 360;
    if rotate == 0 {
        return None;
    }
    // PdfRectangle.Width and Height of the media box.
    let width = f64::from(page.media_box[2]) - f64::from(page.media_box[0]);
    let height = f64::from(page.media_box[3]) - f64::from(page.media_box[1]);
    // XMatrix.CreateRotationRadians(-rotate, width / 2, height / 2) (prepended to the identity).
    let angle = (-(rotate as f64) % 360.0).to_radians();
    let (sin, cos) = angle.sin_cos();
    let (center_x, center_y) = (width / 2.0, height / 2.0);
    let rotation =
        [cos, sin, -sin, cos, center_x * (1.0 - cos) + center_y * sin, center_y * (1.0 - cos) - center_x * sin];
    let offset = (height - width) / 2.0;
    let translation = match rotate {
        90 => offset,
        270 => -offset,
        _ => 0.0,
    };
    // TranslatePrepend: this = CreateTranslation(t, t) * this (the translation is applied first).
    let [m11, m12, m21, m22, dx, dy] = rotation;
    let matrix =
        [m11, m12, m21, m22, translation * m11 + translation * m21 + dx, translation * m12 + translation * m22 + dy];
    // "0.####": four decimals at most (and no negative zero).
    Some(matrix.map(|v| {
        let rounded = (v * 10_000.0).round() / 10_000.0;
        if rounded == 0.0 { 0.0 } else { rounded }
    }))
}
/// The current time in UTC as a PDF date.
fn now_utc() -> Date {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Date::new(u16::try_from(year).unwrap_or(1970))
        .month(month as u8)
        .day(day as u8)
        .hour((rem / 3600) as u8)
        .minute((rem % 3600 / 60) as u8)
        .second((rem % 60) as u8)
        .utc_offset_hour(0)
}

/// The file identifier: 16 bytes from the title, the number of pages and the time.
fn file_id(title: &str, pages: usize) -> Vec<u8> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for b in title.bytes().chain(pages.to_le_bytes()).chain(nanos.to_le_bytes()) {
        hash ^= u128::from(b);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    hash.to_be_bytes().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::importer::tests::{file_with_xref_table, one_page};

    /// An imported page of a media box and a rotation.
    fn rotated_page(media_box: [f32; 4], rotate: Option<i64>) -> ImportedPage {
        ImportedPage {
            media_box,
            crop_box: None,
            other_boxes: Vec::new(),
            rotate,
            resources: None,
            contents: Vec::new(),
        }
    }

    #[test]
    fn rotation_matrix_as_pdfsharp() {
        let page = |rotate| rotated_page([0.0, 0.0, 200.0, 100.0], rotate);
        assert_eq!(rotation_matrix(&page(None)), None);
        assert_eq!(rotation_matrix(&page(Some(0))), None);
        assert_eq!(rotation_matrix(&page(Some(360))), None);
        // (x, y) to (y, width - x): the page turned clockwise, as a viewer shows it.
        assert_eq!(rotation_matrix(&page(Some(90))), Some([0.0, -1.0, 1.0, 0.0, 0.0, 200.0]));
        assert_eq!(rotation_matrix(&page(Some(450))), Some([0.0, -1.0, 1.0, 0.0, 0.0, 200.0]));
        // (x, y) to (width - x, height - y).
        assert_eq!(rotation_matrix(&page(Some(180))), Some([-1.0, 0.0, 0.0, -1.0, 200.0, 100.0]));
        // (x, y) to (height - y, x); -90 reduces to 270.
        assert_eq!(rotation_matrix(&page(Some(270))), Some([0.0, 1.0, -1.0, 0.0, 100.0, 0.0]));
        assert_eq!(rotation_matrix(&page(Some(-90))), Some([0.0, 1.0, -1.0, 0.0, 100.0, 0.0]));
        // The center is half the size of the media box, wherever the box starts (as PDFsharp).
        let shifted = rotated_page([10.0, 20.0, 110.0, 70.0], Some(90));
        assert_eq!(rotation_matrix(&shifted), Some([0.0, -1.0, 1.0, 0.0, 0.0, 100.0]));
    }

    #[test]
    fn partial_page_form_of_a_rotated_page_has_the_matrix() {
        let dir = std::env::temp_dir().join(format!("pp-pdf-writer-unit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut objects = one_page("/Contents 4 0 R /Rotate 90");
        objects.push((4, b"<< /Length 15 >>\nstream\n0 0 10 10 re f\nendstream".to_vec()));
        let source = dir.join("rotated.pdf");
        std::fs::write(&source, file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
        let mut writer = PdfDocumentWriter::new("", "rotated", false);
        let whole = RectangleF::new(0.0, 0.0, 200.0 / 72.0, 100.0 / 72.0);
        let target = writer
            .begin_copied_partial_page(
                &source.to_string_lossy(),
                0,
                SizeF::new(whole.width, whole.height),
                whole,
                whole,
                None,
            )
            .unwrap();
        writer.end_page(target).unwrap();
        let bytes = writer.to_bytes().unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Matrix [0 -1 1 0 0 200]"), "{text}");
        assert!(text.contains("/BBox [0 0 200 100]"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_reading_page_reads_every_object_that_the_copy_reads() {
        // The font of the page is reached only through the resources: a damaged font object passed the old test
        // and made the copy fail; PDFsharp reads every object when it opens the file, so C# answers false.
        let mut objects = one_page("/Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X 6 0 R >> >>");
        objects.push((4, b"<< /Length 15 >>\nstream\n0 0 10 10 re f\nendstream".to_vec()));
        objects.push((5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FontDescriptor 7 0 R >>".to_vec()));
        objects
            .push((6, b"<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream".to_vec()));
        objects.push((7, b"<< /Type /FontDescriptor /FontName /Helvetica >>".to_vec()));
        let good = file_with_xref_table(&objects, "/Root 1 0 R");
        assert!(test_reading_file_page(&PdfFile::parse(good.clone()).unwrap(), 0).is_ok());

        let dir = std::env::temp_dir().join(format!("pp-pdf-writer-reading-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // The font object, the form XObject, and the font descriptor that only the font reaches, each damaged.
        for (damaged, replacement) in
            [(&b"5 0 obj"[..], &b"5 0 obk"[..]), (b"6 0 obj", b"6 0 obk"), (b"7 0 obj", b"7 x obj")]
        {
            let mut bytes = good.clone();
            let at = bytes.windows(damaged.len()).position(|w| w == damaged).unwrap();
            bytes[at..at + damaged.len()].copy_from_slice(replacement);
            let file = PdfFile::parse(bytes.clone()).unwrap();
            // The page itself, its resources and its content stream are still read.
            assert!(file.page(0).is_ok());
            assert!(test_reading_file_page(&file, 0).is_err());

            let path = dir.join("damaged.pdf");
            std::fs::write(&path, &bytes).unwrap();
            let path = path.to_string_lossy().into_owned();
            assert!(!boundary::PdfWriter::can_read_pdf_page(&PdfWriter, &path, 0));
            // The copy fails on the same object, so CoursePdf must draw the map instead (as C#).
            let mut writer = PdfDocumentWriter::new("", "damaged", false);
            assert!(writer.begin_copied_page(&path, 0).is_err());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn can_read_pdf_page_answers_false_for_hostile_files() {
        let dir = std::env::temp_dir().join(format!("pp-pdf-writer-hostile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut self_length = one_page("/Contents 4 0 R");
        self_length.push((4, b"<< /Length 4 0 R >>\nstream\nabc\nendstream".to_vec()));
        let mut nested = one_page("/Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >>");
        nested.push((4, b"<< /Length 3 >>\nstream\nabc\nendstream".to_vec()));
        nested.push((5, b"[".repeat(200_000)));
        let mut cyclic = one_page("");
        cyclic[1] = (2, b"<< /Type /Pages /Kids [3 0 R 2 0 R] /Count 1 >>".to_vec());
        for (name, objects) in [("self_length", self_length), ("nested", nested), ("cyclic", cyclic)] {
            let path = dir.join(format!("{name}.pdf"));
            std::fs::write(&path, file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
            assert!(!boundary::PdfWriter::can_read_pdf_page(&PdfWriter, &path.to_string_lossy(), 0), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
