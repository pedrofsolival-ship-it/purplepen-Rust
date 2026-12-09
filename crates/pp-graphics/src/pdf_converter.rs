//! `IPdfConverter.cs` of `PurplePenCore` (phase 4, batch 4.4): the abstraction for rasterizing a PDF file into PNG
//! files, so that `PdfMapFile` (`pp-core`) does not depend on PDFium (`pp-pdf`).
//!
//! Deviation from C#: the trait lives here, next to the `IPdfWriter` boundary ([`crate::pdf_writer`]), rather than
//! in `pp-core`, so that the PDF back end implements it without depending on `pp-core`; `pp-core` re-exports it
//! (`pp_core::pdf_map_file::PdfConverter`). The exception of C# is the message of the `Err`.

/// Service for converting a PDF file into a PNG file (`IPdfConverter`, `Services.PdfConverter`).
pub trait PdfConverter: Send + Sync {
    /// Converts a PDF file into a PNG file at `dpi` dots per inch, recording the resolution in the PNG (`Convert`).
    /// If `destination_png_file_name` contains `%d`, every page is converted, with `%d` replaced by the page
    /// number from 1; otherwise only the first page is converted. The error is the message describing the problem
    /// (the `Message` of the C# exception). May be called on any thread.
    fn convert(&self, dpi: f32, source_pdf_file_name: &str, destination_png_file_name: &str) -> Result<(), String>;
}
