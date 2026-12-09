//! The PDF back end of Purple Pen (`Map_PDF` and `PdfConverter` of the C# code), phase 4.
//!
//! - [`writer`] and [`graphics_target`] (batch 4.3): `PdfWriter`, `PdfDocumentWriter` and `Pdf_GraphicsTarget`,
//!   the PDF files written by Purple Pen, on `pdf-writer` (decision D22) instead of the vendored PDFsharp, with
//!   fonts embedded as subsets made by `subsetter` (decision D29, `subset_font`). They implement the
//!   `IPdfWriter` boundary of `pp_graphics::pdf_writer`. The copied pages (`BeginCopiedPage`,
//!   `BeginCopiedPartialPage`, `PdfImporter`) read the imported file with a minimal object reader of its own
//!   (`importer`: classic tables and cross-reference streams, object streams; no encryption, batch 4.4).
//! - [`raster`]: page sizes and rasterization of PDF pages with PDFium through `pdfium-render`, bound at run time
//!   to the `pdfium.dll` of the C# build (decision D23). It is also the oracle of the phase: the C# tests compare
//!   PDF pages rasterized by the same PDFium.
//! - [`conversion`] (batch 4.4): `PdfConversion.Convert` of the C# `PdfConverter` (PDF pages into PNG files with
//!   PDFium) and [`PdfConverterService`], the `IPdfConverter` of the services that `PdfMapFile` uses.
//! - [`system_printing`] (phase 5, batch 5.6): the printing on a printer of the system (`WindowsDocumentPrinting`): a
//!   PDF file whose pages are rendered by PDFium and sent to the printer chosen in Windows.
//! - [`pilot`] (step 4.0): a one-page PDF with a filled path, a stroked path and text in an embedded TrueType font,
//!   in DeviceCMYK or DeviceRGB.
//!
//! The code of this crate is safe Rust (`unsafe_code = "forbid"`); the binding to the native library is inside
//! `pdfium-render`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod conversion;
pub mod error;
mod font;
pub mod graphics_target;
mod importer;
pub mod pilot;
pub mod raster;
mod subset_font;
pub mod system_printing;
pub mod writer;

pub use conversion::{ConversionError, ConversionErrorKind, PdfConverterService};
pub use error::{PdfError, PdfResult};
pub use graphics_target::PdfGraphicsTarget;
pub use pilot::{ColorModel, PilotItem, PilotPage, write_pilot_pdf};
pub use raster::{
    RgbaBitmap, can_read_page_of_file, page_sizes, page_sizes_of_file, pdfium_library_path, rasterize_page,
    rasterize_page_of_file,
};
pub use writer::{PdfDocumentWriter, PdfWriter};

pub(crate) use pilot::deflate;
