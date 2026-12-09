//! The progress of long operations and their cancelling (batch 5.6, finding I6 of the review of gate G4).
//!
//! In C# the long operations call the progress dialog of the controller (`Controller.ShowProgressDialog`,
//! `UpdateProgressDialog`, `EndProgressDialog`) and stop by throwing `MiscText.CancelledByUser` when the user has
//! cancelled. Here the operations of the core receive a [`ProgressSink`]: the controller gives one that goes to its
//! user interface ([`crate::controller::Controller`]), the tests give their own, and [`NoProgress`] shows nothing.
//! Cancelling is reported as an error with a kind (for example [`crate::export_driver::ExportErrorKind::Cancelled`]).
//!
//! Deviation from the C# code: C# shows the progress dialog only for the PDF files of the courses (`CoursePdf`); the
//! image files and the printing also report their progress here (the request of batch 5.6).

use crate::printing_abstractions::{DrawPage, PrintResult, PrintingError, PrintingPaperSize, PrintingTarget};
use std::sync::{Mutex, PoisonError};

/// Where a long operation reports its progress (the progress dialog of `IUserInterface`).
pub trait ProgressSink: Send {
    /// Shows the progress; `known_duration` false makes the bar a marquee (`ShowProgressDialog`).
    fn show(&mut self, known_duration: bool);

    /// Reports the operation and the fraction done (0 to 1); true when the user has cancelled
    /// (`UpdateProgressDialog`).
    fn update(&mut self, info: &str, fraction_done: f64) -> bool;

    /// True when the user has cancelled, without changing what is shown: for an operation that waits for something
    /// else between its updates (the printing script of the system, batch 5.7-2b, finding I3 of the review of gate
    /// G5). The default never cancels.
    fn cancelled(&mut self) -> bool {
        false
    }

    /// Hides the progress (`EndProgressDialog`).
    fn end(&mut self);
}

/// A progress that is not shown and never cancels.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProgress;

impl ProgressSink for NoProgress {
    fn show(&mut self, _known_duration: bool) {}

    fn update(&mut self, _info: &str, _fraction_done: f64) -> bool {
        false
    }

    fn end(&mut self) {}
}

/// The fraction of `done` steps out of `total` (`(double) currentPage / (double) totalPages`); 0 when there is no
/// step.
pub fn fraction(done: usize, total: usize) -> f64 {
    if total == 0 { 0.0 } else { done as f64 / total as f64 }
}

/// A printing target that reports the progress of the printing before each page and stops with
/// [`PrintingError::Cancelled`] when the progress cancels (batch 5.6: the progress window of the printing; C# has
/// none).
pub struct ProgressPrintTarget<'a> {
    /// The target that prints.
    inner: &'a mut dyn PrintingTarget,
    /// The progress (in a mutex: the printing targets are `Sync`).
    progress: Mutex<&'a mut dyn ProgressSink>,
    /// The text shown for each page; `{0}` is the page number and `{1}` the number of pages.
    info: String,
    /// The number of pages, given by `start_printing`.
    page_count: i32,
}

impl<'a> ProgressPrintTarget<'a> {
    /// A target that prints on `inner` and reports to `progress` with the text `info` (`{0}` the page, `{1}` the
    /// number of pages).
    pub fn new(
        inner: &'a mut dyn PrintingTarget,
        progress: &'a mut dyn ProgressSink,
        info: &str,
    ) -> ProgressPrintTarget<'a> {
        ProgressPrintTarget { inner, progress: Mutex::new(progress), info: info.to_string(), page_count: 0 }
    }
}

impl PrintingTarget for ProgressPrintTarget<'_> {
    fn start_printing(&mut self, document_title: &str, page_count: i32) -> PrintResult<()> {
        self.page_count = page_count;
        self.inner.start_printing(document_title, page_count)
    }

    fn get_printer_dpi(&self) -> f32 {
        self.inner.get_printer_dpi()
    }

    fn end_printing(&mut self) -> PrintResult<()> {
        self.inner.end_printing()
    }

    fn print_page(
        &mut self,
        page_number: i32,
        paper_size: &PrintingPaperSize,
        draw_page: &mut DrawPage<'_>,
    ) -> PrintResult<()> {
        let info = self.info.replace("{0}", &page_number.to_string()).replace("{1}", &self.page_count.to_string());
        let done = usize::try_from(page_number - 1).unwrap_or(0);
        let total = usize::try_from(self.page_count).unwrap_or(0);
        let cancelled =
            self.progress.get_mut().unwrap_or_else(PoisonError::into_inner).update(&info, fraction(done, total));
        if cancelled {
            return Err(PrintingError::Cancelled);
        }
        self.inner.print_page(page_number, paper_size, draw_page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_progress_never_cancels() {
        let mut p = NoProgress;
        p.show(true);
        assert!(!p.update("Creating a.pdf...", 0.5));
        p.end();
    }

    /// A printing target that counts the pages it prints.
    #[derive(Default)]
    struct Pages(Vec<i32>);

    impl PrintingTarget for Pages {
        fn start_printing(&mut self, _document_title: &str, _page_count: i32) -> PrintResult<()> {
            Ok(())
        }
        fn get_printer_dpi(&self) -> f32 {
            600.0
        }
        fn end_printing(&mut self) -> PrintResult<()> {
            Ok(())
        }
        fn print_page(&mut self, page: i32, _size: &PrintingPaperSize, _draw: &mut DrawPage<'_>) -> PrintResult<()> {
            self.0.push(page);
            Ok(())
        }
    }

    /// Records the updates and cancels at the update number `cancel_at` (from 1).
    struct Recorder(Vec<String>, usize);

    impl ProgressSink for Recorder {
        fn show(&mut self, _known_duration: bool) {}
        fn update(&mut self, info: &str, fraction_done: f64) -> bool {
            self.0.push(format!("{info} {fraction_done}"));
            self.0.len() == self.1
        }
        fn end(&mut self) {}
    }

    #[test]
    fn the_printing_reports_each_page_and_stops_when_cancelled() {
        let mut pages = Pages::default();
        let mut recorder = Recorder(Vec::new(), 2);
        let size = PrintingPaperSize::new("Letter", 850.0, 1100.0);
        {
            let mut target = ProgressPrintTarget::new(&mut pages, &mut recorder, "Printing page {0} of {1}...");
            target.start_printing("t", 3).unwrap();
            target.print_page(1, &size, &mut |_| Ok(())).unwrap();
            assert_eq!(Err(PrintingError::Cancelled), target.print_page(2, &size, &mut |_| Ok(())));
        }
        assert_eq!(vec![1], pages.0, "the cancelled page is not printed");
        assert_eq!(
            vec!["Printing page 1 of 3... 0".to_string(), "Printing page 2 of 3... 0.3333333333333333".to_string()],
            recorder.0
        );
    }

    #[test]
    fn fraction_of_no_steps_is_zero() {
        assert_eq!(0.0, fraction(0, 0));
        assert_eq!(0.25, fraction(1, 4));
    }
}
