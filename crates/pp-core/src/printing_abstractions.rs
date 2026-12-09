//! `PrintingAbstractions.cs` (phase 4, batch 4.1): paper sizes and margins ([`PrintingPaperSize`],
//! [`PrintingMarginSize`], [`PrintingPaperSizeWithMargins`]), the targets that pages are printed on
//! ([`PrintingTarget`]), the things that can be printed ([`Printable`]), the boundary with the printer of the
//! operating system ([`DocumentPrinting`], only the trait: its implementations are user interface, phase 5) and the
//! standard sizes ([`printing_standards`]).
//!
//! All sizes are in hundredths of an inch unless the name says inches, as in C#.
//!
//! Deviations from the C# code:
//! - the C# interfaces throw; here every call that can fail returns a [`PrintResult`] with a [`PrintingError`]
//!   whose message is the message of the C# exception;
//! - `IPrintingTarget.PrintPage` takes the drawing as `&mut dyn FnMut` (the `Action<IGraphicsTarget>` of C#),
//!   which returns the error of the drawing;
//! - `IPrintable.DrawPage` takes `&mut self` (a course printing changes its map display while drawing);
//! - the asynchronous members of `IDocumentPrinting` (`ChangePrinterDialogAsync`, `PrintPdfAsync`) are
//!   synchronous here and run on a thread other than the one of the interface (batch 5.6);
//! - the traits are `Send + Sync` (decision D13: the types of `pp-core` can be sent to and shared between
//!   threads), so printing targets and printables can be moved to a printing thread;
//! - `PrintingStandards.StandardPaperSizes` is the function [`printing_standards::standard_paper_sizes`].

use crate::geometry::{RectangleF, SizeF};
use crate::map_display::ColorModel;
use pp_graphics::graphics_target::{GraphicsError, GraphicsTarget};
use std::fmt;

/// The resolution of PDF output, in dots per inch (`PdfPrintTarget.PdfDpi`): the default resolution of a
/// [`crate::recording_print_target::RecordingPrintTarget`]. `PdfPrintTarget` is [`crate::pdf_print_target`].
pub const PDF_DPI: f32 = 1200.0;

/// The error of a printing operation (the exceptions of the C# printing code).
#[derive(Debug, Clone, PartialEq)]
pub enum PrintingError {
    /// `ApplicationException`, for example the page too small for any description (`MiscText.PageTooSmall`).
    Application(String),
    /// `InvalidOperationException`, for example printing before the default paper size is set.
    InvalidOperation(String),
    /// `ObjectDisposedException`, with the name of the object.
    ObjectDisposed(String),
    /// `ArgumentOutOfRangeException`, for example a page number that was not laid out.
    ArgumentOutOfRange(String),
    /// An error of a graphics target.
    Graphics(GraphicsError),
    /// Any other error of the code called while printing (data, formatting, map display), with its message.
    Failed(String),
    /// `InvalidPrinterException` (batch 5.6): the printer cannot be used, for example because it does not exist;
    /// the message of .NET (`Settings to access printer '...' are not valid.`).
    InvalidPrinter(String),
    /// The user cancelled the printing (batch 5.6, `MiscText.CancelledByUser`).
    Cancelled,
}

impl fmt::Display for PrintingError {
    /// Writes the message of the exception.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrintingError::Application(m)
            | PrintingError::InvalidOperation(m)
            | PrintingError::ArgumentOutOfRange(m)
            | PrintingError::Failed(m)
            | PrintingError::InvalidPrinter(m) => f.write_str(m),
            PrintingError::Cancelled => f.write_str(crate::misc_text::CANCELLED_BY_USER()),
            PrintingError::ObjectDisposed(name) => write!(f, "Cannot access a disposed object: {name}"),
            PrintingError::Graphics(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PrintingError {}

impl From<GraphicsError> for PrintingError {
    fn from(e: GraphicsError) -> Self {
        PrintingError::Graphics(e)
    }
}

/// Converts any other error to a [`PrintingError::Failed`] with its message.
pub(crate) fn print_err<E: fmt::Display>(e: E) -> PrintingError {
    PrintingError::Failed(e.to_string())
}

/// The result of a printing operation.
pub type PrintResult<T> = Result<T, PrintingError>;

/// A paper size for printing (`PrintingPaperSize`). The name is "Custom" for a custom size, or a standard name such
/// as "Letter" or "A4". The size gives the orientation; [`PrintingPaperSize::landscape`] is only a convenience.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintingPaperSize {
    /// The name (`Name`).
    name: String,
    /// The size in inches (`SizeInInches`).
    size_in_inches: SizeF,
}

impl PrintingPaperSize {
    /// A named paper size (`new PrintingPaperSize(name, widthInHundreths, heightInHundreths)`).
    pub fn new(name: &str, width_in_hundredths: f32, height_in_hundredths: f32) -> PrintingPaperSize {
        PrintingPaperSize {
            name: name.to_string(),
            size_in_inches: SizeF::new(width_in_hundredths / 100.0, height_in_hundredths / 100.0),
        }
    }

    /// A custom paper size, named "Custom" (`new PrintingPaperSize(widthInHundreths, heightInHundreths)`).
    pub fn custom(width_in_hundredths: f32, height_in_hundredths: f32) -> PrintingPaperSize {
        PrintingPaperSize::new("Custom", width_in_hundredths, height_in_hundredths)
    }

    /// The same paper size as `original`, with width and height swapped when the orientation differs from
    /// `landscape` (`new PrintingPaperSize(landscape, original)`).
    pub fn with_orientation(landscape: bool, original: &PrintingPaperSize) -> PrintingPaperSize {
        let size_in_inches = if landscape == original.landscape() {
            original.size_in_inches
        } else {
            SizeF::new(original.size_in_inches.height, original.size_in_inches.width)
        };
        PrintingPaperSize { name: original.name.clone(), size_in_inches }
    }

    /// The same paper size in the other orientation (`Flip`).
    pub fn flip(&self) -> PrintingPaperSize {
        PrintingPaperSize::with_orientation(!self.landscape(), self)
    }

    /// The name (`Name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The width is greater than the height (`Landscape`).
    pub fn landscape(&self) -> bool {
        self.size_in_inches.width > self.size_in_inches.height
    }

    /// The size in inches (`SizeInInches`).
    pub fn size_in_inches(&self) -> SizeF {
        self.size_in_inches
    }

    /// The size in hundredths of an inch (`SizeInHundreths`).
    pub fn size_in_hundredths(&self) -> SizeF {
        SizeF::new(self.size_in_inches.width * 100.0, self.size_in_inches.height * 100.0)
    }

    /// The smaller dimension in inches, whatever the orientation (`SmallerDimensionInInches`).
    pub fn smaller_dimension_in_inches(&self) -> f32 {
        self.size_in_inches.width.min(self.size_in_inches.height)
    }

    /// The larger dimension in inches, whatever the orientation (`LargerDimensionInInches`).
    pub fn larger_dimension_in_inches(&self) -> f32 {
        self.size_in_inches.width.max(self.size_in_inches.height)
    }

    /// The smaller dimension in hundredths of an inch (`SmallerDimensionInHundreths`).
    pub fn smaller_dimension_in_hundredths(&self) -> f32 {
        self.smaller_dimension_in_inches() * 100.0
    }

    /// The larger dimension in hundredths of an inch (`LargerDimensionInHundreths`).
    pub fn larger_dimension_in_hundredths(&self) -> f32 {
        self.larger_dimension_in_inches() * 100.0
    }
}

/// The margins for printing (`PrintingMarginSize`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintingMarginSize {
    /// The left margin in inches (`LeftInInches`).
    left_in_inches: f32,
    /// The top margin in inches (`TopInInches`).
    top_in_inches: f32,
    /// The right margin in inches (`RightInInches`).
    right_in_inches: f32,
    /// The bottom margin in inches (`BottomInInches`).
    bottom_in_inches: f32,
}

impl PrintingMarginSize {
    /// Margins in hundredths of an inch (`new PrintingMarginSize(left, top, right, bottom)`).
    pub fn new(
        left_in_hundredths: f32,
        top_in_hundredths: f32,
        right_in_hundredths: f32,
        bottom_in_hundredths: f32,
    ) -> PrintingMarginSize {
        PrintingMarginSize {
            left_in_inches: left_in_hundredths / 100.0,
            top_in_inches: top_in_hundredths / 100.0,
            right_in_inches: right_in_hundredths / 100.0,
            bottom_in_inches: bottom_in_hundredths / 100.0,
        }
    }

    /// The same margin on all four sides (`new PrintingMarginSize(marginInHundreths)`).
    pub fn uniform(margin_in_hundredths: f32) -> PrintingMarginSize {
        PrintingMarginSize::new(margin_in_hundredths, margin_in_hundredths, margin_in_hundredths, margin_in_hundredths)
    }

    /// The left margin in inches (`LeftInInches`).
    pub fn left_in_inches(&self) -> f32 {
        self.left_in_inches
    }

    /// The top margin in inches (`TopInInches`).
    pub fn top_in_inches(&self) -> f32 {
        self.top_in_inches
    }

    /// The right margin in inches (`RightInInches`).
    pub fn right_in_inches(&self) -> f32 {
        self.right_in_inches
    }

    /// The bottom margin in inches (`BottomInInches`).
    pub fn bottom_in_inches(&self) -> f32 {
        self.bottom_in_inches
    }

    /// The left margin in hundredths of an inch (`LeftInHundreths`).
    pub fn left_in_hundredths(&self) -> f32 {
        self.left_in_inches * 100.0
    }

    /// The top margin in hundredths of an inch (`TopInHundreths`).
    pub fn top_in_hundredths(&self) -> f32 {
        self.top_in_inches * 100.0
    }

    /// The right margin in hundredths of an inch (`RightInHundreths`).
    pub fn right_in_hundredths(&self) -> f32 {
        self.right_in_inches * 100.0
    }

    /// The bottom margin in hundredths of an inch (`BottomInHundreths`).
    pub fn bottom_in_hundredths(&self) -> f32 {
        self.bottom_in_inches * 100.0
    }

    /// The margins of the page turned a quarter to the left (`RotateLeft`).
    pub fn rotate_left(&self) -> PrintingMarginSize {
        PrintingMarginSize::new(
            self.top_in_hundredths(),
            self.right_in_hundredths(),
            self.bottom_in_hundredths(),
            self.left_in_hundredths(),
        )
    }

    /// The margins of the page turned a quarter to the right (`RotateRight`).
    pub fn rotate_right(&self) -> PrintingMarginSize {
        PrintingMarginSize::new(
            self.bottom_in_hundredths(),
            self.left_in_hundredths(),
            self.top_in_hundredths(),
            self.right_in_hundredths(),
        )
    }
}

/// A paper size with margins (`PrintingPaperSizeWithMargins`).
#[derive(Debug, Clone, PartialEq)]
pub struct PrintingPaperSizeWithMargins {
    /// The paper size (`PaperSize`).
    pub paper_size: PrintingPaperSize,
    /// The margins (`MarginSize`).
    pub margin_size: PrintingMarginSize,
}

impl PrintingPaperSizeWithMargins {
    /// A paper size with margins (`new PrintingPaperSizeWithMargins(paperSize, marginSize)`).
    pub fn new(paper_size: PrintingPaperSize, margin_size: PrintingMarginSize) -> PrintingPaperSizeWithMargins {
        PrintingPaperSizeWithMargins { paper_size, margin_size }
    }

    /// The area inside the margins, in inches (`AreaInsideMarginsInInches`).
    pub fn area_inside_margins_in_inches(&self) -> RectangleF {
        let (paper, margin) = (self.paper_size.size_in_inches(), &self.margin_size);
        RectangleF::new(
            margin.left_in_inches(),
            margin.top_in_inches(),
            paper.width - margin.left_in_inches() - margin.right_in_inches(),
            paper.height - margin.top_in_inches() - margin.bottom_in_inches(),
        )
    }

    /// The area inside the margins, in hundredths of an inch (`AreaInsideMarginsInHundreths`).
    pub fn area_inside_margins_in_hundredths(&self) -> RectangleF {
        let (paper, margin) = (self.paper_size.size_in_hundredths(), &self.margin_size);
        RectangleF::new(
            margin.left_in_hundredths(),
            margin.top_in_hundredths(),
            paper.width - margin.left_in_hundredths() - margin.right_in_hundredths(),
            paper.height - margin.top_in_hundredths() - margin.bottom_in_hundredths(),
        )
    }
}

/// The drawing of one page, given to [`PrintingTarget::print_page`] (the `Action<IGraphicsTarget>` of C#).
pub type DrawPage<'d> = dyn FnMut(&mut dyn GraphicsTarget) -> PrintResult<()> + 'd;

/// Something that prints pages onto "paper": a printer, a print preview, a PDF file (`IPrintingTarget`).
pub trait PrintingTarget: Send + Sync {
    /// Called at the beginning of printing with the number of pages (`StartPrinting`).
    fn start_printing(&mut self, document_title: &str, page_count: i32) -> PrintResult<()>;

    /// The printer resolution in dots per inch (`GetPrinterDpi`).
    fn get_printer_dpi(&self) -> f32;

    /// Called at the end of printing (`EndPrinting`).
    fn end_printing(&mut self) -> PrintResult<()>;

    /// Prints a page; page numbers start at 1 (`PrintPage`). `draw_page` draws the page on a target whose (0, 0)
    /// is the top left corner of the paper (not of the printable area or of the margins), in hundredths of an
    /// inch, already cleared to white if needed.
    fn print_page(
        &mut self,
        page_number: i32,
        paper_size: &PrintingPaperSize,
        draw_page: &mut DrawPage<'_>,
    ) -> PrintResult<()>;
}

/// Direct printing to a printer of the platform (`IDocumentPrinting`). Only the trait: the implementations are
/// user interface (phase 5, decision D6). The implementation keeps the current printer and its settings; the paper
/// size and margins are passed to the printing code separately.
///
/// Batch 5.6: the methods take `&self` (the implementation guards its own state), so that the interface can read
/// the printer name while another thread prints or shows the dialog that changes the printer; the printing of a
/// PDF file reports its progress and can be cancelled.
pub trait DocumentPrinting: Send + Sync {
    /// The printer can be chosen through this trait (`CanChangePrinter`).
    fn can_change_printer(&self) -> bool;

    /// The name of the current printer; only meaningful when [`DocumentPrinting::can_change_printer`] is true
    /// (`CurrentPrinterName`).
    fn current_printer_name(&self) -> String;

    /// Shows the dialog that changes the printer; true when the user changed the settings
    /// (`ChangePrinterDialogAsync`, synchronous here: never called on the thread of the interface).
    fn change_printer_dialog(&self) -> PrintResult<bool>;

    /// Printing makes a PDF file printed by [`DocumentPrinting::print_pdf`] instead of drawing on the target of
    /// [`DocumentPrinting::get_printing_target`] (`PrintUsingPdf`).
    fn print_using_pdf(&self) -> bool;

    /// A printing target that prints to the current printer, rendering in a color model (`GetPrintingTarget`).
    fn get_printing_target(&self, color_model: ColorModel) -> PrintResult<Box<dyn PrintingTarget>>;

    /// Prints a PDF file to the current printer (`PrintPdfAsync`, synchronous here); `title` names the print job.
    /// The progress goes to `progress`, which may cancel ([`PrintingError::Cancelled`]).
    fn print_pdf(
        &self,
        path_name: &str,
        title: &str,
        progress: &mut dyn crate::progress::ProgressSink,
    ) -> PrintResult<()>;
}

/// Something that can be printed: courses, control descriptions, punch cards (`IPrintable`).
pub trait Printable: Send + Sync {
    /// Lays out the pages and returns their number (`LayoutPages`); usually only the size of the area inside the
    /// margins matters.
    fn layout_pages(&mut self, default_paper_size_with_margins: &PrintingPaperSizeWithMargins) -> PrintResult<i32>;

    /// The paper size of a page, numbered from 1, usually to choose landscape or portrait (`GetPagePaperSize`).
    fn get_page_paper_size(&self, page_number: i32) -> PrintResult<PrintingPaperSize>;

    /// Draws a page on a target whose (0, 0) is the top left corner of the area inside the margins, in hundredths
    /// of an inch, already cleared to white if needed (`DrawPage`).
    fn draw_page(&mut self, gr_target: &mut dyn GraphicsTarget, page_number: i32, dpi: f32) -> PrintResult<()>;

    /// Called after printing is complete or cancelled (`PrintingComplete`).
    fn printing_complete(&mut self);
}

/// The standard sizes (`PrintingStandards`).
pub mod printing_standards {
    use super::PrintingPaperSize;
    use std::sync::OnceLock;

    /// The standard paper sizes, in hundredths of an inch: the first five are metric, the last three English; the
    /// names match the names of the Windows Forms `PaperKind` enumeration (`StandardPaperSizes`).
    pub fn standard_paper_sizes() -> &'static [PrintingPaperSize] {
        static SIZES: OnceLock<Vec<PrintingPaperSize>> = OnceLock::new();
        SIZES.get_or_init(|| {
            vec![
                PrintingPaperSize::new("A2", 1654.0, 2339.0),
                PrintingPaperSize::new("A3", 1169.0, 1654.0),
                PrintingPaperSize::new("A4", 827.0, 1169.0),
                PrintingPaperSize::new("A5", 583.0, 827.0),
                PrintingPaperSize::new("A6", 413.0, 583.0),
                PrintingPaperSize::new("Letter", 850.0, 1100.0),
                PrintingPaperSize::new("Legal", 850.0, 1400.0),
                PrintingPaperSize::new("Tabloid", 1100.0, 1700.0),
            ]
        })
    }

    /// The index of the first metric size (`FirstMetricPaperSizeIndex`).
    pub const FIRST_METRIC_PAPER_SIZE_INDEX: usize = 0;
    /// The index of the first English size (`FirstEnglishPaperSizeIndex`).
    pub const FIRST_ENGLISH_PAPER_SIZE_INDEX: usize = 5;
    /// The index of the default English size, Letter (`DefaultEnglishPaperSizeIndex`).
    pub const DEFAULT_ENGLISH_PAPER_SIZE_INDEX: usize = 5;
    /// The index of the default metric size, A4 (`DefaultMetricPaperSizeindex`).
    pub const DEFAULT_METRIC_PAPER_SIZE_INDEX: usize = 2;

    /// The default map margin in English regions: 1/4 inch (`DefaultMapEnglishMarginInHundreths`).
    pub const DEFAULT_MAP_ENGLISH_MARGIN_IN_HUNDREDTHS: i32 = 25;
    /// The default map margin in metric regions: 7 mm (`DefaultMapMetricMarginInHundreths`).
    pub const DEFAULT_MAP_METRIC_MARGIN_IN_HUNDREDTHS: i32 = 28;
    /// The default description margin in English regions: 1/2 inch
    /// (`DefaultDescriptionsEnglishMarginInHundreths`).
    pub const DEFAULT_DESCRIPTIONS_ENGLISH_MARGIN_IN_HUNDREDTHS: i32 = 50;
    /// The default description margin in metric regions: 12 mm (`DefaultDescriptionsMetricMarginInHundreths`).
    pub const DEFAULT_DESCRIPTIONS_METRIC_MARGIN_IN_HUNDREDTHS: i32 = 47;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Orientation, flipping and the area inside the margins.
    #[test]
    fn paper_and_margins() {
        let letter = &printing_standards::standard_paper_sizes()[printing_standards::DEFAULT_ENGLISH_PAPER_SIZE_INDEX];
        assert_eq!(letter.name(), "Letter");
        assert!(!letter.landscape());
        let landscape = letter.flip();
        assert!(landscape.landscape());
        assert_eq!(landscape.size_in_hundredths(), SizeF::new(1100.0, 850.0));
        assert_eq!(PrintingPaperSize::with_orientation(true, &landscape), landscape);

        let margins = PrintingMarginSize::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(margins.rotate_left(), PrintingMarginSize::new(20.0, 30.0, 40.0, 10.0));
        assert_eq!(margins.rotate_right(), PrintingMarginSize::new(40.0, 10.0, 20.0, 30.0));
        let with_margins = PrintingPaperSizeWithMargins::new(letter.clone(), margins);
        assert_eq!(with_margins.area_inside_margins_in_hundredths(), RectangleF::new(10.0, 20.0, 810.0, 1040.0));
    }

    /// `Util.GetPaperSizeText` in an English and a metric culture.
    #[test]
    fn paper_size_text() {
        let sizes = printing_standards::standard_paper_sizes();
        assert_eq!(crate::util::get_paper_size_text(&sizes[5], false), "Letter (8.5\" x 11\")");
        assert_eq!(crate::util::get_paper_size_text(&sizes[2], true), "A4 (210mm x 297mm)");
        assert_eq!(
            crate::util::get_paper_size_text(&PrintingPaperSize::custom(1100.0, 850.0), false),
            "Custom (11\" x 8.5\")"
        );
    }
}
