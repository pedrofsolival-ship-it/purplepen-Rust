//! `SetPrintAreaDialogViewModel`: the window that sets the print area while the controller is in the mode that
//! drags the rectangle.
//!
//! The view model is shared with the controller (the main window keeps it in an `Arc<Mutex<..>>` while the window
//! is open). The interface only writes the fields of the view model (the `_with` setters with `None`, which do not
//! touch the controller); what the controller must do in answer (the `*_changed_with` reactions, `Confirm`,
//! `HandleClosing` and `CheckRectangleMoved`) runs on the worker thread of the main window, which locks the
//! controller and then the view model. The controller, which holds its own lock when it ends the mode, never locks
//! the view model: it only calls the function made by [`SetPrintAreaDialogViewModel::make_dispose`], which uses the
//! two flags `finished` and `window_closing` (atomics shared with the view model) and closes the window. The methods
//! with the suffix `_with` receive the controller whose lock the caller already holds (`None` when there is no
//! controller, or to write only the field); the others lock the controller of the field `controller` (the command
//! that opens the window, on the same worker thread). None of them runs inside `show_dialog` or `close`.

use crate::{SharedController, lock_controller};
use pp_core::controller::{Controller, PrintAreaKind};
use pp_core::event_db::PrintArea;
use pp_graphics::geometry::RectangleF;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// `SetPrintAreaDialogViewModel`.
#[derive(Clone, Default)]
pub struct SetPrintAreaDialogViewModel {
    /// `Controller`.
    pub controller: Option<SharedController>,
    /// `PrintAreaKind`.
    pub print_area_kind: Option<PrintAreaKind>,
    update_in_progress: bool,
    finished: Arc<AtomicBool>,
    window_closing: Arc<AtomicBool>,
    automatic: bool,
    fix_size_to_paper: bool,
    paper_width: i32,
    paper_height: i32,
    paper_margin: i32,
    landscape: bool,
}

impl SetPrintAreaDialogViewModel {
    fn kind(&self) -> PrintAreaKind {
        self.print_area_kind.unwrap_or(PrintAreaKind::AllCourses)
    }

    /// Runs a function with the locked controller of the view model (`None` without a controller).
    fn locked<R>(&mut self, f: impl FnOnce(&mut Self, Option<&mut Controller>) -> R) -> R {
        match self.controller.clone() {
            Some(shared) => {
                let mut guard = lock_controller(&shared);
                f(self, Some(&mut guard))
            }
            None => f(self, None),
        }
    }

    /// `Automatic`.
    pub fn automatic(&self) -> bool {
        self.automatic
    }

    /// `FixSizeToPaper`.
    pub fn fix_size_to_paper(&self) -> bool {
        self.fix_size_to_paper
    }

    /// `PaperWidth`.
    pub fn paper_width(&self) -> i32 {
        self.paper_width
    }

    /// `PaperHeight`.
    pub fn paper_height(&self) -> i32 {
        self.paper_height
    }

    /// `PaperMargin`.
    pub fn paper_margin(&self) -> i32 {
        self.paper_margin
    }

    /// `Landscape`.
    pub fn landscape(&self) -> bool {
        self.landscape
    }

    /// Has the mode ended (`finished`)?
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }

    /// `Dispose` for the controller: the function that the main window gives to `begin_set_print_area`. It marks
    /// the view model as finished and, unless the window is already closing, calls `close` (`RequestClose`). It
    /// never locks the view model.
    pub fn make_dispose(&self, close: impl FnOnce() + Send + 'static) -> Box<dyn FnOnce() + Send> {
        let finished = Arc::clone(&self.finished);
        let window_closing = Arc::clone(&self.window_closing);
        Box::new(move || {
            finished.store(true, Ordering::SeqCst);
            if !window_closing.load(Ordering::SeqCst) {
                close();
            }
        })
    }

    /// `BuildPrintArea`.
    fn build_print_area(&self, controller: Option<&mut Controller>) -> PrintArea {
        PrintArea {
            auto_print_area: self.automatic,
            restrict_to_page_size: self.fix_size_to_paper,
            page_width: self.paper_width,
            page_height: self.paper_height,
            page_margins: self.paper_margin,
            page_landscape: self.landscape,
            print_area_rectangle: controller.map_or_else(RectangleF::default, |c| c.set_print_area_current_rectangle()),
        }
    }

    /// `SendPrintAreaUpdate`.
    fn send_print_area_update(&mut self, controller: Option<&mut Controller>) {
        if self.update_in_progress {
            return;
        }
        let Some(c) = controller else {
            return;
        };
        let print_area = self.build_print_area(Some(&mut *c));
        let _ = c.set_print_area_update(self.kind(), &print_area);
    }

    /// `SendPrintAreaUpdate` with the locked controller: the answer to a change of `FixSizeToPaper`, `PaperWidth`,
    /// `PaperHeight`, `PaperMargin` or `Landscape` whose field was written before without the controller (the
    /// interface writes the field; the worker thread sends the update with the fields as they are then).
    pub fn print_area_changed_with(&mut self, controller: Option<&mut Controller>) {
        self.send_print_area_update(controller);
    }

    /// `PrintArea` (getter) with the locked controller.
    pub fn print_area_with(&self, controller: Option<&mut Controller>) -> PrintArea {
        self.build_print_area(controller)
    }

    /// `PrintArea` (getter): the rectangle is the one of the mode in the controller.
    pub fn print_area(&mut self) -> PrintArea {
        self.locked(|s, c| s.print_area_with(c))
    }

    /// `PrintArea` (setter) with the locked controller: the fields are set without sending an update for each,
    /// then one update is sent.
    pub fn set_print_area_with(&mut self, value: &PrintArea, controller: Option<&mut Controller>) {
        self.update_in_progress = true;
        self.automatic = value.auto_print_area;
        self.fix_size_to_paper = value.restrict_to_page_size;
        if value.page_width > 0 && value.page_height > 0 {
            self.paper_width = value.page_width;
            self.paper_height = value.page_height;
            self.paper_margin = value.page_margins;
            self.landscape = value.page_landscape;
        }
        self.update_in_progress = false;
        self.send_print_area_update(controller);
    }

    /// `PrintArea` (setter).
    pub fn set_print_area(&mut self, value: &PrintArea) {
        self.locked(|s, c| s.set_print_area_with(value, c));
    }

    /// Sets `FixSizeToPaper` (`OnFixSizeToPaperChanged`), with the locked controller.
    pub fn set_fix_size_to_paper_with(&mut self, value: bool, controller: Option<&mut Controller>) {
        if self.fix_size_to_paper != value {
            self.fix_size_to_paper = value;
            self.send_print_area_update(controller);
        }
    }

    /// Sets `FixSizeToPaper`.
    pub fn set_fix_size_to_paper(&mut self, value: bool) {
        self.locked(|s, c| s.set_fix_size_to_paper_with(value, c));
    }

    /// Sets `PaperWidth` (`OnPaperWidthChanged`), with the locked controller.
    pub fn set_paper_width_with(&mut self, value: i32, controller: Option<&mut Controller>) {
        if self.paper_width != value {
            self.paper_width = value;
            self.send_print_area_update(controller);
        }
    }

    /// Sets `PaperWidth`.
    pub fn set_paper_width(&mut self, value: i32) {
        self.locked(|s, c| s.set_paper_width_with(value, c));
    }

    /// Sets `PaperHeight` (`OnPaperHeightChanged`), with the locked controller.
    pub fn set_paper_height_with(&mut self, value: i32, controller: Option<&mut Controller>) {
        if self.paper_height != value {
            self.paper_height = value;
            self.send_print_area_update(controller);
        }
    }

    /// Sets `PaperHeight`.
    pub fn set_paper_height(&mut self, value: i32) {
        self.locked(|s, c| s.set_paper_height_with(value, c));
    }

    /// Sets `PaperMargin` (`OnPaperMarginChanged`), with the locked controller.
    pub fn set_paper_margin_with(&mut self, value: i32, controller: Option<&mut Controller>) {
        if self.paper_margin != value {
            self.paper_margin = value;
            self.send_print_area_update(controller);
        }
    }

    /// Sets `PaperMargin`.
    pub fn set_paper_margin(&mut self, value: i32) {
        self.locked(|s, c| s.set_paper_margin_with(value, c));
    }

    /// Sets `Landscape` (`OnLandscapeChanged`), with the locked controller.
    pub fn set_landscape_with(&mut self, value: bool, controller: Option<&mut Controller>) {
        if self.landscape != value {
            self.landscape = value;
            self.send_print_area_update(controller);
        }
    }

    /// Sets `Landscape`.
    pub fn set_landscape(&mut self, value: bool) {
        self.locked(|s, c| s.set_landscape_with(value, c));
    }

    /// Sets `Automatic` (`OnAutomaticChanged`), with the locked controller. Turning it off keeps the rectangle
    /// that the automatic print area had.
    pub fn set_automatic_with(&mut self, value: bool, controller: Option<&mut Controller>) {
        if self.automatic == value {
            return;
        }
        self.automatic = value;
        self.automatic_changed_with(controller);
    }

    /// `OnAutomaticChanged` with the locked controller: the answer to a change of `Automatic` whose field is already
    /// written (by [`SetPrintAreaDialogViewModel::set_automatic_with`], or before without the controller).
    pub fn automatic_changed_with(&mut self, controller: Option<&mut Controller>) {
        if self.update_in_progress {
            return;
        }
        let Some(c) = controller else {
            return;
        };
        let mut print_area = self.build_print_area(Some(&mut *c));
        if !print_area.auto_print_area {
            print_area.auto_print_area = true;
            if let Ok(rectangle) = c.get_print_area_rectangle_of_kind(self.kind(), &print_area) {
                print_area.print_area_rectangle = rectangle;
            }
            print_area.auto_print_area = false;
        }
        let _ = c.set_print_area_update(self.kind(), &print_area);
    }

    /// Sets `Automatic`.
    pub fn set_automatic(&mut self, value: bool) {
        self.locked(|s, c| s.set_automatic_with(value, c));
    }

    /// `CheckRectangleMoved` with the locked controller: when the rectangle is moved by hand, `Automatic` turns
    /// off without sending an update.
    pub fn check_rectangle_moved_with(&mut self, controller: Option<&mut Controller>) {
        let Some(c) = controller else {
            return;
        };
        if !self.automatic {
            return;
        }
        let mut default_print_area = self.build_print_area(Some(&mut *c));
        default_print_area.auto_print_area = true;
        let Ok(default_rectangle) = c.get_print_area_rectangle_of_kind(self.kind(), &default_print_area) else {
            return;
        };
        if c.set_print_area_current_rectangle() != default_rectangle {
            self.update_in_progress = true;
            self.set_automatic_with(false, None);
            self.update_in_progress = false;
        }
    }

    /// `CheckRectangleMoved`.
    pub fn check_rectangle_moved(&mut self) {
        self.locked(|s, c| s.check_rectangle_moved_with(c));
    }

    /// The rectangle was drawn or resized with the mouse: the paper takes its size, `Automatic` turns off and the
    /// update is sent. True when there was such a change.
    pub fn apply_mouse_resize_with(&mut self, controller: Option<&mut Controller>) -> bool {
        let Some(c) = controller else {
            return false;
        };
        let Some(rectangle) = c.take_print_area_resized() else {
            return false;
        };
        let Ok((width, height, landscape)) = c.paper_size_for_rectangle(self.kind(), rectangle, self.paper_margin)
        else {
            return false;
        };
        self.paper_width = width;
        self.paper_height = height;
        self.landscape = landscape;
        self.automatic = false;
        self.send_print_area_update(Some(c));
        true
    }

    /// `Confirm` with the locked controller: ends the mode and sets the print area.
    pub fn confirm_with(&mut self, controller: Option<&mut Controller>) {
        let Some(c) = controller else {
            return;
        };
        if self.finished.load(Ordering::SeqCst) {
            return;
        }
        // A resize that the window has not seen yet.
        self.apply_mouse_resize_with(Some(&mut *c));
        self.finished.store(true, Ordering::SeqCst);
        let print_area = self.build_print_area(Some(&mut *c));
        let _ = c.end_set_print_area(self.kind(), &print_area);
    }

    /// `Confirm`. Without the controller lock when the mode has already ended.
    pub fn confirm(&mut self) {
        if self.is_finished() {
            return;
        }
        self.locked(|s, c| s.confirm_with(c));
    }

    /// `HandleClosing` with the locked controller: the window is closing without having been confirmed, so the
    /// mode is cancelled.
    pub fn handle_closing_with(&mut self, controller: Option<&mut Controller>) {
        if self.finished.load(Ordering::SeqCst) {
            return;
        }
        self.window_closing.store(true, Ordering::SeqCst);
        self.finished.store(true, Ordering::SeqCst);
        if let Some(c) = controller {
            c.cancel_mode();
        }
    }

    /// `HandleClosing`. It returns before locking the controller when the mode has already ended: the window
    /// closing that the controller itself caused (it calls `dispose` while holding its lock) reaches this
    /// method, and locking the controller there would be a deadlock.
    pub fn handle_closing(&mut self) {
        if self.is_finished() {
            return;
        }
        self.locked(|s, c| s.handle_closing_with(c));
    }
}
