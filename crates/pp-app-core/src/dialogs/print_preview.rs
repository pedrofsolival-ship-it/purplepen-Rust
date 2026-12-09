//! `PrintPreviewDialogViewModel`: the pages recorded by a `RecordingPrintTarget`, shown one at a time.

use super::support::PropertyChanges;
use pp_core::recording_print_target::{RecordedPrintPage, RecordingPrintTarget};

/// `PrintPreviewDialogViewModel`. The `IColorConverter` property of C# is a concern of the interface (the color
/// conversion of the bitmap that shows a page) and is not part of the state.
pub struct PrintPreviewDialogViewModel {
    print_target: Option<RecordingPrintTarget>,
    current_page_index: i32,
    changes: PropertyChanges,
}

impl Default for PrintPreviewDialogViewModel {
    fn default() -> Self {
        PrintPreviewDialogViewModel::new()
    }
}

impl PrintPreviewDialogViewModel {
    /// A view model without print target (`CurrentPageIndex` is -1).
    pub fn new() -> PrintPreviewDialogViewModel {
        PrintPreviewDialogViewModel { print_target: None, current_page_index: -1, changes: PropertyChanges::default() }
    }

    /// `PrintTarget` (the view model owns it, as `using` in C# ends when the dialog is closed).
    pub fn print_target(&self) -> Option<&RecordingPrintTarget> {
        self.print_target.as_ref()
    }

    /// Sets `PrintTarget`; `OnPrintTargetChanged` goes to the first page, or to -1 when there are no pages.
    pub fn set_print_target(&mut self, print_target: Option<RecordingPrintTarget>) {
        self.print_target = print_target;
        for name in ["PrintTarget", "Pages", "PageCount", "HasPages", "DocumentTitle"] {
            self.changes.raise(name);
        }
        let index = if self.has_pages() { 0 } else { -1 };
        self.set_current_page_index(index);
    }

    /// `Pages`.
    pub fn pages(&self) -> &[RecordedPrintPage] {
        self.print_target.as_ref().map_or(&[], RecordingPrintTarget::pages)
    }

    /// `PageCount`.
    pub fn page_count(&self) -> i32 {
        self.pages().len() as i32
    }

    /// `HasPages`.
    pub fn has_pages(&self) -> bool {
        self.page_count() > 0
    }

    /// `DocumentTitle`.
    pub fn document_title(&self) -> &str {
        self.print_target.as_ref().map_or("", RecordingPrintTarget::document_title)
    }

    /// `CurrentPageIndex`.
    pub fn current_page_index(&self) -> i32 {
        self.current_page_index
    }

    /// Sets `CurrentPageIndex`; the notifications are raised only when the value changes.
    pub fn set_current_page_index(&mut self, index: i32) {
        if index != self.current_page_index {
            self.current_page_index = index;
            for name in ["CurrentPageIndex", "CurrentPage", "CurrentPageNumber"] {
                self.changes.raise(name);
            }
        }
    }

    /// `CurrentPage`.
    pub fn current_page(&self) -> Option<&RecordedPrintPage> {
        let index = self.current_page_index;
        if index >= 0 && index < self.page_count() { self.pages().get(index as usize) } else { None }
    }

    /// `CurrentPageNumber`: the index plus 1.
    pub fn current_page_number(&self) -> i32 {
        self.current_page_index + 1
    }

    /// Sets `CurrentPageNumber`, clamped to the pages (nothing happens without pages).
    pub fn set_current_page_number(&mut self, number: i32) {
        if self.has_pages() {
            self.set_current_page_index(number.clamp(1, self.page_count()) - 1);
        }
    }

    /// `FirstPageCommand`.
    pub fn first_page(&mut self) {
        self.set_current_page_index(0);
    }

    /// `PreviousPageCommand`.
    pub fn previous_page(&mut self) {
        self.set_current_page_index(self.current_page_index - 1);
    }

    /// `NextPageCommand`.
    pub fn next_page(&mut self) {
        self.set_current_page_index(self.current_page_index + 1);
    }

    /// `LastPageCommand`.
    pub fn last_page(&mut self) {
        self.set_current_page_index(self.page_count() - 1);
    }

    /// `CanGoBack`: `CanExecute` of the first and previous page commands.
    pub fn can_go_back(&self) -> bool {
        self.has_pages() && self.current_page_index > 0
    }

    /// `CanGoForward`: `CanExecute` of the next and last page commands.
    pub fn can_go_forward(&self) -> bool {
        self.has_pages() && self.current_page_index < self.page_count() - 1
    }

    /// The names of the properties raised since the last call (`PropertyChanged`).
    pub fn take_property_changes(&mut self) -> Vec<&'static str> {
        self.changes.take()
    }
}
