//! `PrintManager.cs` (phase 4, batch 4.1): connects a [`Printable`] to a [`PrintingTarget`]: lays out the pages
//! with the default paper size and margins, gives each page its own paper size, and translates by the margins so
//! that the printable draws relative to the area inside the margins ([`PrintManager`]).
//!
//! Deviations from the C# code: errors are returned ([`PrintResult`]); as in the C# `finally` blocks, the
//! translation is popped even when the drawing fails, and `end_printing` and `printing_complete` are called even
//! when a page fails (the first error is returned).

use crate::matrix::Matrix;
use crate::printing_abstractions::{
    PrintResult, Printable, PrintingError, PrintingPaperSizeWithMargins, PrintingTarget,
};

/// Prints a printable onto a printing target (`PrintManager`).
pub struct PrintManager<'p> {
    /// The target (`printingTarget`).
    printing_target: &'p mut dyn PrintingTarget,
    /// What is printed (`printable`).
    printable: &'p mut dyn Printable,
    /// The title of the document (`documentTitle`).
    document_title: String,
    /// The default paper size and margins (`defaultPaperSizeWithMargins`).
    default_paper_size_with_margins: Option<PrintingPaperSizeWithMargins>,
}

impl<'p> PrintManager<'p> {
    /// A print manager that prints `printable` onto `printing_target` (`new PrintManager(title, target, printable)`).
    pub fn new(
        document_title: &str,
        printing_target: &'p mut dyn PrintingTarget,
        printable: &'p mut dyn Printable,
    ) -> PrintManager<'p> {
        PrintManager {
            printing_target,
            printable,
            document_title: document_title.to_string(),
            default_paper_size_with_margins: None,
        }
    }

    /// Sets the default paper size and margins used for the layout and the printing (`SetDefaultPaperSize`).
    pub fn set_default_paper_size(&mut self, paper_size_with_margins: PrintingPaperSizeWithMargins) {
        self.default_paper_size_with_margins = Some(paper_size_with_margins);
    }

    /// Prints (`DoPrinting`): lays out the pages, then prints each one with the coordinates translated by the
    /// left and top margins, so that the printable draws at (0, 0) of the area inside the margins.
    pub fn do_printing(&mut self) -> PrintResult<()> {
        let Some(default_paper_size_with_margins) = self.default_paper_size_with_margins.clone() else {
            return Err(PrintingError::InvalidOperation(
                "Default paper size and margin size must be set before printing.".to_string(),
            ));
        };

        let page_count = self.printable.layout_pages(&default_paper_size_with_margins)?;

        self.printing_target.start_printing(&self.document_title, page_count)?;
        let dpi = self.printing_target.get_printer_dpi();

        let margins = default_paper_size_with_margins.margin_size;
        let printable = &mut *self.printable;
        let printing_target = &mut *self.printing_target;
        let mut print_pages = || -> PrintResult<()> {
            for page_number in 1..=page_count {
                let page_paper_size = printable.get_page_paper_size(page_number)?;

                printing_target.print_page(page_number, &page_paper_size, &mut |gr_target| {
                    // Translate so (0,0) is at the top-left of the printable area (inside the margins).
                    let mut translate_transform = Matrix::new();
                    translate_transform.translate(margins.left_in_hundredths(), margins.top_in_hundredths());
                    gr_target.push_transform(&translate_transform)?;
                    let result = printable.draw_page(gr_target, page_number, dpi);
                    let popped = gr_target.pop_transform();
                    result?;
                    popped?;
                    Ok(())
                })?;
            }
            Ok(())
        };
        let result = print_pages();

        let ended = printing_target.end_printing();
        printable.printing_complete();
        result?;
        ended
    }
}
