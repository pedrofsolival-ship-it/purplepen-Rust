//! `IPdfWriter.cs` of `Graphics2D` (phase 4, batch 4.3): the abstraction of PDF writing, so that the printing code
//! (`PdfPrintTarget`, `CoursePdf`) does not depend on the PDF back end (`pp-pdf`).
//!
//! Differences from the C# interfaces:
//! - the target of a page is a [`PdfPageTarget`]: a [`GraphicsTarget`] that [`PdfDocumentWriter::end_page`] takes
//!   back (C#: `EndPage(IGraphicsTarget)`, which disposes the target; disposing is finishing the page);
//! - the calls that can throw return a [`GraphicsResult`]; a failure to read or write a file is
//!   [`crate::graphics_target::GraphicsError::InvalidOperation`] with the message of the I/O error;
//! - the page numbers of the imported PDF files are 0-based, as in C#.

use crate::geometry::{PointF, RectangleF, SizeF};
use crate::graphics_target::{GraphicsResult, GraphicsTarget};

/// Creates the writers of PDF files (`IPdfWriter`).
pub trait PdfWriter: Send + Sync {
    /// A writer of one PDF file (`CreateDocument`): the file name, the title of the document information and
    /// the color model (`cmyk_mode` true for DeviceCMYK, false for DeviceRGB).
    fn create_document(
        &self,
        file_name: &str,
        title: &str,
        cmyk_mode: bool,
    ) -> GraphicsResult<Box<dyn PdfDocumentWriter>>;

    /// Whether a page (0-based) of a PDF file can be read (`CanReadPdfPage`).
    fn can_read_pdf_page(&self, pdf_import: &str, page_import: i32) -> bool;
}

/// The target of one page of a PDF file: a graphics target in hundredths of an inch from the top left corner of
/// the page, which the document writer finishes in [`PdfDocumentWriter::end_page`].
pub trait PdfPageTarget: GraphicsTarget + Send {
    /// Writes the page into its document (the `Dispose` of the C# target, done by `EndPage`).
    fn finish_page(self: Box<Self>) -> GraphicsResult<()>;
}

/// A writer of one PDF file, drawing each page through a graphics target (`IPdfDocumentWriter`).
pub trait PdfDocumentWriter: Send + Sync {
    /// Begins a blank page of a size in inches (`BeginPage`).
    fn begin_page(&mut self, page_size_in_inches: SizeF) -> GraphicsResult<Box<dyn PdfPageTarget>>;

    /// Begins a page that is a copy of a page (0-based) of an existing PDF file; the page size is the one of the
    /// imported page (`BeginCopiedPage`).
    fn begin_copied_page(&mut self, pdf_import: &str, page_import: i32) -> GraphicsResult<Box<dyn PdfPageTarget>>;

    /// Begins a page of a size in inches that shows a part of a page (0-based) of an existing PDF file:
    /// `partial_source_page_in_inches` of the imported page is mapped onto `destination_in_inches` of the new
    /// page, and clipped to it (`BeginCopiedPartialPage`). `clip_polygon_in_inches` (not in the C#: the crop of the
    /// map), when given, is a polygon of the new page that also clips the imported page, but not what is drawn over
    /// it afterwards.
    fn begin_copied_partial_page(
        &mut self,
        pdf_import: &str,
        page_import: i32,
        page_size_in_inches: SizeF,
        partial_source_page_in_inches: RectangleF,
        destination_in_inches: RectangleF,
        clip_polygon_in_inches: Option<&[PointF]>,
    ) -> GraphicsResult<Box<dyn PdfPageTarget>>;

    /// Finishes the current page (`EndPage`).
    fn end_page(&mut self, graphics_target: Box<dyn PdfPageTarget>) -> GraphicsResult<()>;

    /// Saves the document to the file given to [`PdfWriter::create_document`] (`Save`).
    fn save(&mut self) -> GraphicsResult<()>;
}
