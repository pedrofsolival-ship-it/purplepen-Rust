//! `PdfPrintTarget.cs` (phase 4, batch 4.3): a printing target that prints to a PDF file.
//!
//! Deviations from the C# code:
//! - the PDF writer (`Services.PdfWriter`) is passed to [`PdfPrintTarget::new`]: `pp-core` does not depend on the
//!   PDF back end (`pp-pdf` implements [`PdfWriter`]);
//! - printing a page before `start_printing`, or ending without it, is a [`PrintingError::InvalidOperation`]
//!   (C#: a `NullReferenceException`);
//! - a page is finished with [`PdfDocumentWriter::end_page`] even when the drawing fails (C#: the `using` of the
//!   target disposes it); the error of the drawing is returned.

use crate::printing_abstractions::{DrawPage, PDF_DPI, PrintResult, PrintingError, PrintingPaperSize, PrintingTarget};
use pp_graphics::pdf_writer::{PdfDocumentWriter, PdfWriter};
use std::sync::Arc;

/// A printing target that prints to a PDF file (`PdfPrintTarget`).
pub struct PdfPrintTarget {
    /// The file written (`pathName`).
    path_name: String,
    /// DeviceCMYK when true, DeviceRGB when false (`cmykMode`).
    cmyk_mode: bool,
    /// The PDF back end (`Services.PdfWriter`).
    pdf_writer_factory: Arc<dyn PdfWriter>,
    /// The writer of the document, from `start_printing` on (`pdfWriter`).
    pdf_writer: Option<Box<dyn PdfDocumentWriter>>,
}

impl std::fmt::Debug for PdfPrintTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfPrintTarget")
            .field("path_name", &self.path_name)
            .field("cmyk_mode", &self.cmyk_mode)
            .field("started", &self.pdf_writer.is_some())
            .finish()
    }
}

impl PdfPrintTarget {
    /// The resolution reported for PDF files (`PdfDpi`): PDF files are inherently high resolution.
    pub const PDF_DPI: f32 = PDF_DPI;

    /// A target that writes `path_name` in the color model given (`new PdfPrintTarget(pathName, cmykMode)`),
    /// through the PDF back end `pdf_writer` (`Services.PdfWriter`).
    pub fn new(path_name: &str, cmyk_mode: bool, pdf_writer: Arc<dyn PdfWriter>) -> PdfPrintTarget {
        PdfPrintTarget { path_name: path_name.to_string(), cmyk_mode, pdf_writer_factory: pdf_writer, pdf_writer: None }
    }

    /// The writer of the document, or the error of a call before `start_printing`.
    fn writer(&mut self) -> PrintResult<&mut Box<dyn PdfDocumentWriter>> {
        self.pdf_writer
            .as_mut()
            .ok_or_else(|| PrintingError::InvalidOperation("PdfPrintTarget: printing has not started".to_string()))
    }
}

impl PrintingTarget for PdfPrintTarget {
    /// `StartPrinting`: creates the document, titled with the document title.
    fn start_printing(&mut self, document_title: &str, _page_count: i32) -> PrintResult<()> {
        self.pdf_writer =
            Some(self.pdf_writer_factory.create_document(&self.path_name, document_title, self.cmyk_mode)?);
        Ok(())
    }

    /// `GetPrinterDpi`: [`PDF_DPI`].
    fn get_printer_dpi(&self) -> f32 {
        PDF_DPI
    }

    /// `EndPrinting`: saves the document.
    fn end_printing(&mut self) -> PrintResult<()> {
        self.writer()?.save()?;
        Ok(())
    }

    /// `PrintPage`: a page of the paper size, drawn by `draw_page`.
    fn print_page(
        &mut self,
        _page_number: i32,
        paper_size: &PrintingPaperSize,
        draw_page: &mut DrawPage<'_>,
    ) -> PrintResult<()> {
        let writer = self.writer()?;
        let mut target = writer.begin_page(paper_size.size_in_inches())?;
        let drawn = draw_page(&mut *target);
        writer.end_page(target)?;
        drawn
    }
}
