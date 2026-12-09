//! `RecordingPrintTarget.cs` (phase 4, batch 4.1): a printing target that records each page instead of printing
//! it ([`RecordingPrintTarget`]); each recorded page ([`RecordedPrintPage`]) can then be played back onto any
//! graphics target any number of times, also from several threads at once (print preview, tests).
//!
//! Releasing the recordings ([`RecordingPrintTarget::dispose`], also on drop) is deferred while a page is being
//! drawn; once released, drawing a page does nothing and returns `false`, as in C#.
//!
//! Deviations from the C# code:
//! - the bitmap loader of the recordings is required (C#: `null` means `Services.BitmapLoader`); the default
//!   resolution is [`PDF_DPI`], as `PdfPrintTarget.PdfDpi`;
//! - a recorded page holds a shared reference to the state of its target instead of the target itself, so a page
//!   can outlive the target (it then draws nothing); the recordings are released by dropping them (the
//!   `RecordingGraphicsTarget.Dispose` of C# releases the same data), and a playback in progress keeps its own
//!   reference until it ends;
//! - `IDisposable` is [`RecordingPrintTarget::dispose`] and `Drop`; drawing errors (cancellation included) are
//!   returned instead of thrown.

use crate::printing_abstractions::{DrawPage, PDF_DPI, PrintResult, PrintingError, PrintingPaperSize, PrintingTarget};
use pp_graphics::graphics_target::{GraphicsBitmapLoader, GraphicsTarget};
use pp_graphics::recording_graphics_target::{CancellationToken, RecordingGraphicsTarget};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The state shared by a recording print target and its pages (`syncLock` and the fields it guards).
#[derive(Default)]
struct SyncState {
    /// The number of page drawings in progress (`activeDrawCount`).
    active_draw_count: i32,
    /// `dispose` has been called (`disposeRequested`).
    dispose_requested: bool,
    /// The recordings have been released (`recordingsDisposed`).
    recordings_disposed: bool,
    /// The recordings of the pages, by index; `None` once released.
    recordings: Vec<Option<Arc<RecordingGraphicsTarget>>>,
}

/// The lock of the shared state (`syncLock`).
#[derive(Default)]
struct Shared {
    /// The guarded state.
    state: Mutex<SyncState>,
}

impl Shared {
    /// Locks the state.
    fn lock(&self) -> MutexGuard<'_, SyncState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Releases all the recordings; called with the lock held (`DisposeRecordings`).
    fn dispose_recordings(state: &mut SyncState) {
        if state.recordings_disposed {
            return;
        }
        state.recordings_disposed = true;
        for recording in &mut state.recordings {
            *recording = None;
        }
    }

    /// Plays a recording back onto a target, unless the owner has been disposed (`PlaybackPage`). True when the
    /// page was drawn, false when the owner has been disposed.
    fn playback_page(
        &self,
        index: usize,
        target: &mut dyn GraphicsTarget,
        cancellation_token: &CancellationToken,
    ) -> PrintResult<bool> {
        let recording = {
            let mut state = self.lock();
            if state.dispose_requested {
                return Ok(false);
            }
            state.active_draw_count += 1;
            state.recordings.get(index).cloned().flatten()
        };

        let result = match &recording {
            Some(recording) => recording.playback_with_cancellation(target, cancellation_token).map(|()| true),
            None => Ok(false),
        };
        drop(recording);

        let mut state = self.lock();
        state.active_draw_count -= 1;
        if state.active_draw_count == 0 && state.dispose_requested {
            Shared::dispose_recordings(&mut state);
        }
        Ok(result?)
    }
}

/// A printing target that records the pages (`RecordingPrintTarget`).
pub struct RecordingPrintTarget {
    /// The resolution reported to the printing code (`dpi`).
    dpi: f32,
    /// Loads the recorded bitmaps on playback (`bitmapLoader`).
    bitmap_loader: Arc<dyn GraphicsBitmapLoader>,
    /// The recorded pages, in the order printed (`pages`).
    pages: Vec<RecordedPrintPage>,
    /// The title given when printing started (`documentTitle`).
    document_title: String,
    /// The state shared with the pages.
    shared: Arc<Shared>,
}

impl RecordingPrintTarget {
    /// A recording target whose recordings decode their bitmaps with `bitmap_loader` (which must make bitmaps
    /// that the playback targets can draw) and that reports `dpi` to the printing code (some printing, such as
    /// maps, depends on the resolution) (`new RecordingPrintTarget(bitmapLoader, dpi)`).
    pub fn new(bitmap_loader: Arc<dyn GraphicsBitmapLoader>, dpi: f32) -> RecordingPrintTarget {
        RecordingPrintTarget {
            dpi,
            bitmap_loader,
            pages: Vec::new(),
            document_title: String::new(),
            shared: Arc::new(Shared::default()),
        }
    }

    /// A recording target at the resolution of PDF output, [`PDF_DPI`] (`new RecordingPrintTarget()`).
    pub fn with_pdf_dpi(bitmap_loader: Arc<dyn GraphicsBitmapLoader>) -> RecordingPrintTarget {
        RecordingPrintTarget::new(bitmap_loader, PDF_DPI)
    }

    /// The title given when printing started (`DocumentTitle`).
    pub fn document_title(&self) -> &str {
        &self.document_title
    }

    /// The recorded pages, in the order printed (`Pages`).
    pub fn pages(&self) -> &[RecordedPrintPage] {
        &self.pages
    }

    /// Releases the recordings; if a page is being drawn, when that drawing ends (`Dispose`). Calling it again
    /// does nothing.
    pub fn dispose(&self) {
        let mut state = self.shared.lock();
        if state.dispose_requested {
            return;
        }
        state.dispose_requested = true;
        if state.active_draw_count == 0 {
            Shared::dispose_recordings(&mut state);
        }
    }

    /// An error once [`RecordingPrintTarget::dispose`] has been called (`CheckNotDisposed`).
    fn check_not_disposed(&self) -> PrintResult<()> {
        if self.shared.lock().dispose_requested {
            Err(PrintingError::ObjectDisposed("RecordingPrintTarget".to_string()))
        } else {
            Ok(())
        }
    }
}

impl Drop for RecordingPrintTarget {
    /// Releases the recordings (the `using` of the C# callers).
    fn drop(&mut self) {
        self.dispose();
    }
}

impl PrintingTarget for RecordingPrintTarget {
    /// Remembers the title (`StartPrinting`).
    fn start_printing(&mut self, document_title: &str, _page_count: i32) -> PrintResult<()> {
        self.check_not_disposed()?;
        self.document_title = document_title.to_string();
        Ok(())
    }

    /// The resolution given to the constructor (`GetPrinterDpi`).
    fn get_printer_dpi(&self) -> f32 {
        self.dpi
    }

    /// Nothing to do (`EndPrinting`).
    fn end_printing(&mut self) -> PrintResult<()> {
        Ok(())
    }

    /// Records a page (`PrintPage`).
    fn print_page(
        &mut self,
        page_number: i32,
        paper_size: &PrintingPaperSize,
        draw_page: &mut DrawPage<'_>,
    ) -> PrintResult<()> {
        self.check_not_disposed()?;

        let mut recording = RecordingGraphicsTarget::new(Arc::clone(&self.bitmap_loader));
        let recorded = draw_page(&mut recording).and_then(|()| Ok(recording.end_recording()?));
        if let Err(e) = recorded {
            recording.dispose();
            return Err(e);
        }

        let index = {
            let mut state = self.shared.lock();
            state.recordings.push(Some(Arc::new(recording)));
            state.recordings.len() - 1
        };
        self.pages.push(RecordedPrintPage {
            shared: Arc::clone(&self.shared),
            index,
            page_number,
            paper_size: paper_size.clone(),
        });
        Ok(())
    }
}

/// One page recorded by a [`RecordingPrintTarget`] (`RecordedPrintPage`).
#[derive(Clone)]
pub struct RecordedPrintPage {
    /// The state of the owning target, which controls the lifetime of the recording (`owner`).
    shared: Arc<Shared>,
    /// The index of the recording in the shared state (`recording`).
    index: usize,
    /// The page number, from 1 (`PageNumber`).
    page_number: i32,
    /// The paper size, and so the orientation, of the page (`PaperSize`).
    paper_size: PrintingPaperSize,
}

impl std::fmt::Debug for RecordedPrintPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordedPrintPage")
            .field("page_number", &self.page_number)
            .field("paper_size", &self.paper_size)
            .finish_non_exhaustive()
    }
}

impl RecordedPrintPage {
    /// The page number, from 1 (`PageNumber`).
    pub fn page_number(&self) -> i32 {
        self.page_number
    }

    /// The paper size of the page (`PaperSize`).
    pub fn paper_size(&self) -> &PrintingPaperSize {
        &self.paper_size
    }

    /// Draws the page onto a target, in the coordinates of the printing: hundredths of an inch from the top left
    /// corner of the paper; the paper itself is not drawn (`Draw`). True when the page was drawn, false when the
    /// owning target has been disposed. May be called from several threads onto different targets.
    pub fn draw(&self, target: &mut dyn GraphicsTarget) -> PrintResult<bool> {
        self.draw_with_cancellation(target, &CancellationToken::new())
    }

    /// [`RecordedPrintPage::draw`] that a cancellation token can stop (with `GraphicsError::Canceled`)
    /// (`Draw(target, cancellationToken)`).
    pub fn draw_with_cancellation(
        &self,
        target: &mut dyn GraphicsTarget,
        cancellation_token: &CancellationToken,
    ) -> PrintResult<bool> {
        self.shared.playback_page(self.index, target, cancellation_token)
    }
}
