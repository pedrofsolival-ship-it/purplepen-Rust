//! `PageSetupDialogViewModel`: the paper size, the margins and the orientation.

use pp_core::printing_abstractions::{
    PrintingMarginSize, PrintingPaperSize, PrintingPaperSizeWithMargins, printing_standards,
};

/// `PageSetupDialogViewModel`; the sizes are in hundredths of an inch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageSetupDialogViewModel {
    /// `PaperWidth` (portrait).
    pub paper_width: i32,
    /// `PaperHeight` (portrait).
    pub paper_height: i32,
    /// `PaperMarginTop`.
    pub paper_margin_top: i32,
    /// `PaperMarginBottom`.
    pub paper_margin_bottom: i32,
    /// `PaperMarginLeft`.
    pub paper_margin_left: i32,
    /// `PaperMarginRight`.
    pub paper_margin_right: i32,
    /// `Landscape`.
    pub landscape: bool,
}

/// `(int)Math.Round(value)`: rounds half to even.
fn round_int(value: f32) -> i32 {
    value.round_ties_even() as i32
}

/// `FindPaperSize`: the standard paper size of a size in portrait, or a custom one.
fn find_paper_size(width_in_hundredths: i32, height_in_hundredths: i32) -> PrintingPaperSize {
    for ps in printing_standards::standard_paper_sizes() {
        let size = ps.size_in_hundredths();
        if round_int(size.width) == width_in_hundredths && round_int(size.height) == height_in_hundredths {
            return ps.clone();
        }
    }
    PrintingPaperSize::custom(width_in_hundredths as f32, height_in_hundredths as f32)
}

impl PageSetupDialogViewModel {
    /// `PaperSizeWithMargins` (getter).
    pub fn paper_size_with_margins(&self) -> PrintingPaperSizeWithMargins {
        let portrait = find_paper_size(self.paper_width, self.paper_height);
        let paper_size = PrintingPaperSize::with_orientation(self.landscape, &portrait);
        let margin_size = PrintingMarginSize::new(
            self.paper_margin_left as f32,
            self.paper_margin_top as f32,
            self.paper_margin_right as f32,
            self.paper_margin_bottom as f32,
        );
        PrintingPaperSizeWithMargins::new(paper_size, margin_size)
    }

    /// `PaperSizeWithMargins` (setter).
    pub fn set_paper_size_with_margins(&mut self, value: &PrintingPaperSizeWithMargins) {
        let margins = &value.margin_size;
        self.landscape = value.paper_size.landscape();
        let portrait = PrintingPaperSize::with_orientation(false, &value.paper_size);
        let size = portrait.size_in_hundredths();
        self.paper_width = round_int(size.width);
        self.paper_height = round_int(size.height);
        self.paper_margin_left = round_int(margins.left_in_hundredths());
        self.paper_margin_top = round_int(margins.top_in_hundredths());
        self.paper_margin_right = round_int(margins.right_in_hundredths());
        self.paper_margin_bottom = round_int(margins.bottom_in_hundredths());
    }
}
