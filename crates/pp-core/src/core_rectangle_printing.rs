//! `CoreRectanglePrinting.cs` (phase 4, batch 4.1): the printing of grids of boxes, descriptions and punch cards,
//! placed in columns on pages ([`CoreRectanglePrinting`], [`CoreRectanglePositioner`],
//! [`CorePrintingCountKind`]).
//!
//! Deviations from the C# code:
//! - the abstract class `CoreRectanglePrinting` (an `IPrintable` whose subclasses give the rectangles through the
//!   abstract `GetRectangleList`) is a struct with the shared state and the shared code; the description and
//!   punch card printings own one, give it their rectangles in [`CoreRectanglePrinting::layout_pages`] and
//!   implement [`crate::printing_abstractions::Printable`] by calling it;
//! - the rectangles are shared references ([`Arc`]) to [`PrintableRectangle`] trait objects, which are `Send +
//!   Sync` (decision D13: the types of `pp-core` can be sent to and shared between threads);
//! - `OnePage` and `DescriptionCount` cast each rectangle to `DescriptionRenderer` in C# (an invalid cast for any
//!   other rectangle); here any rectangle is accepted;
//! - the size in boxes of a rectangle is read once when it is given to the positioner and kept with it (the C#
//!   reads the `Boxes` property each time; the value does not change during a layout);
//! - `ApplicationException(MiscText.PageTooSmall)` is [`PrintingError::Application`]; the C# `Debug.Assert` of
//!   `PlaceInCurrentColumn` is a `debug_assert!`.

use crate::geometry::{PointF, Size, SizeF};
use crate::misc_text;
use crate::printable_rectangle::PrintableRectangle;
use crate::printing_abstractions::{PrintResult, PrintingError, PrintingPaperSize, PrintingPaperSizeWithMargins};
use pp_graphics::graphics_target::GraphicsTarget;
use std::sync::Arc;

/// How many descriptions or punch cards are printed (`CorePrintingCountKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CorePrintingCountKind {
    /// One of each course, on as few pages as possible (`OneDescription`).
    #[default]
    OneDescription,
    /// One page of each course, as many copies on that page as possible (`OnePage`).
    OnePage,
    /// A number of copies of each course, packed on pages (`DescriptionCount`).
    DescriptionCount,
    /// One of each course on as few pages as possible, the whole repeated a number of times (`CopyCount`).
    CopyCount,
}

/// The spacing of the rectangles, in hundredths of an inch (`SPACING`).
const SPACING: f32 = 25.0;

/// The shared part of the printing of rectangles (`CoreRectanglePrinting`).
pub struct CoreRectanglePrinting<'a> {
    /// The size of a box in mm (`boxSize`).
    box_size: f32,
    /// How many to print (`countKind`).
    count_kind: CorePrintingCountKind,
    /// The count of `count_kind` (`count`).
    count: i32,
    /// The positioner of the last layout (`positioner`).
    positioner: Option<CoreRectanglePositioner<'a>>,
    /// The paper size of the last layout (`paperSize`).
    paper_size: Option<PrintingPaperSize>,
}

impl<'a> CoreRectanglePrinting<'a> {
    /// The printing of rectangles with boxes of `box_size` mm (`new CoreRectanglePrinting(boxSize, countKind,
    /// count)`).
    pub fn new(box_size: f32, count_kind: CorePrintingCountKind, count: i32) -> CoreRectanglePrinting<'a> {
        CoreRectanglePrinting { box_size, count_kind, count, positioner: None, paper_size: None }
    }

    /// Positions the rectangles of the subclass (`GetRectangleList`, given here as `renderer_list`) and returns
    /// the number of pages (`LayoutPages`).
    pub fn layout_pages(
        &mut self,
        default_paper_size_with_margins: &PrintingPaperSizeWithMargins,
        renderer_list: Vec<Arc<dyn PrintableRectangle + 'a>>,
    ) -> PrintResult<i32> {
        self.paper_size = Some(default_paper_size_with_margins.paper_size.clone());

        // The rectangle positioner works in hundreths of an inch, so convert the default printable area to that.
        let print_area_in_hundredths = default_paper_size_with_margins.area_inside_margins_in_hundredths().size();

        // Position them with the positioner.
        let mut positioner = CoreRectanglePositioner::new(print_area_in_hundredths, self.box_size / 0.254, SPACING);

        match self.count_kind {
            CorePrintingCountKind::OneDescription => {
                positioner.layout_multiple_descriptions(&renderer_list)?;
            }
            CorePrintingCountKind::OnePage => {
                for renderer in &renderer_list {
                    positioner.layout_one_description_page(Arc::clone(renderer))?;
                }
            }
            CorePrintingCountKind::DescriptionCount => {
                for renderer in &renderer_list {
                    // Render pages until we hit the number of selected controls.
                    let mut count_descriptions = 0;
                    while count_descriptions < self.count {
                        count_descriptions += positioner.layout_one_description_page(Arc::clone(renderer))?;
                    }
                }
            }
            CorePrintingCountKind::CopyCount => {
                for _ in 0..self.count {
                    positioner.layout_multiple_descriptions(&renderer_list)?;
                }
            }
        }

        let page_count = positioner.page_count();
        self.positioner = Some(positioner);
        Ok(page_count)
    }

    /// The paper size of every page: the default one of the layout (`GetPagePaperSize`).
    pub fn get_page_paper_size(&self, _page_number: i32) -> PrintResult<PrintingPaperSize> {
        self.paper_size
            .clone()
            .ok_or_else(|| PrintingError::InvalidOperation("the pages have not been laid out".to_string()))
    }

    /// Draws a page (`DrawPage`).
    pub fn draw_page(&self, gr_target: &mut dyn GraphicsTarget, page_number: i32, _dpi: f32) -> PrintResult<()> {
        match &self.positioner {
            Some(positioner) => positioner.draw_page(gr_target, page_number),
            None => Err(PrintingError::InvalidOperation("the pages have not been laid out".to_string())),
        }
    }
}

/// A rectangle placed on a page (`CoreRectanglePositioner.PositionedRectangle`).
#[derive(Clone)]
struct PositionedRectangle<'a> {
    /// The rectangle (`description`).
    description: Arc<dyn PrintableRectangle + 'a>,
    /// Its size in boxes.
    boxes: Size,
    /// The page, from 1 (`pageNumber`).
    page_number: i32,
    /// The upper left corner on the page (`location`).
    location: PointF,
    /// The first line placed (`startLine`).
    start_line: i32,
    /// The number of lines placed (`countLines`).
    count_lines: i32,
}

/// A rectangle with its size in boxes, read once.
struct SizedRect<'a> {
    /// The rectangle.
    rect: Arc<dyn PrintableRectangle + 'a>,
    /// Its size in boxes.
    boxes: Size,
}

impl<'a> SizedRect<'a> {
    /// Reads the size of a rectangle.
    fn of(rect: Arc<dyn PrintableRectangle + 'a>) -> PrintResult<SizedRect<'a>> {
        let boxes = rect.boxes()?;
        Ok(SizedRect { rect, boxes })
    }
}

/// Lays out rectangles on one or more pages and draws a page of them (`CoreRectanglePositioner`). It works only
/// through [`PrintableRectangle`], which allows simpler testing.
pub struct CoreRectanglePositioner<'a> {
    /// The size of the pages (`pageSize`).
    page_size: SizeF,
    /// The size of a box (`boxSize`).
    box_size: f32,
    /// The spacing between rectangles (`spacing`).
    spacing: f32,
    /// The rectangles already positioned (`positions`).
    positions: Vec<PositionedRectangle<'a>>,
    /// The current page, from 1 (`currentPage`).
    current_page: i32,
    /// The x of the left side of the current column (`currentX`).
    current_x: f32,
    /// The width of the current column, when `current_y` is not 0 (`columnWidth`).
    column_width: f32,
    /// The y of the top of where the next rectangle might go (`currentY`).
    current_y: f32,
}

impl<'a> CoreRectanglePositioner<'a> {
    /// A positioner for pages of a size, boxes of a size and a spacing between rectangles, all in the same units
    /// (`new CoreRectanglePositioner(pageSize, boxSize, spacing)`).
    pub fn new(page_size: SizeF, box_size: f32, spacing: f32) -> CoreRectanglePositioner<'a> {
        CoreRectanglePositioner {
            page_size,
            box_size,
            spacing,
            positions: Vec::new(),
            current_page: 1,
            current_x: 0.0,
            column_width: 0.0,
            current_y: 0.0,
        }
    }

    /// The number of pages used by the positioned rectangles (`PageCount`).
    pub fn page_count(&self) -> i32 {
        self.positions.last().map_or(0, |p| p.page_number)
    }

    /// Lays out one rectangle as many times as fits on one page, and returns how many were laid out. A rectangle
    /// too large for one page is laid out once over several pages (1 is returned; check
    /// [`CoreRectanglePositioner::page_count`]) (`LayoutOneDescriptionPage`).
    pub fn layout_one_description_page(&mut self, rectangle: Arc<dyn PrintableRectangle + 'a>) -> PrintResult<i32> {
        let rectangle = SizedRect::of(rectangle)?;
        let mut count_rectangles = 0;
        let mut start_line = 0;

        if !self.page_size_big_enough(std::slice::from_ref(&rectangle)) {
            return Err(PrintingError::Application(misc_text::PAGE_TOO_SMALL().to_string()));
        }

        self.start_new_page();
        let start_page = self.current_page;

        // Loop until we go the next page. Finish off a description that's in progress.
        while self.current_page == start_page || start_line != 0 {
            let (fits, count_lines) = self.fits_in_current_column(&rectangle, start_line);
            if fits {
                self.place_in_current_column(&rectangle, start_line, count_lines);
                start_line = 0;
                count_rectangles += 1;
            } else if self.current_column_empty() {
                // It doesn't fit in the current column.
                if count_lines == 0 {
                    // The description is too wide for the remaining area.
                    self.start_new_page();
                } else {
                    // The description is too large for one column. Put as much as will fit in one column.
                    self.place_in_current_column(&rectangle, start_line, count_lines);
                    start_line += count_lines;
                }
            } else {
                // The description won't fit in the rest of this column. Start a new one.
                self.start_new_column();
            }
        }

        // If the current page isn't empty and we placed more than one description, remove the last description,
        // because it shouldn't have been placed.
        if !self.current_page_empty() && count_rectangles > 1 {
            self.remove_last_rectangle();
            count_rectangles -= 1;
        }

        Ok(count_rectangles)
    }

    /// Lays out one copy of each of several rectangles on one or more pages: the largest that fits first
    /// (`LayoutMultipleDescriptions`).
    pub fn layout_multiple_descriptions(&mut self, rectangles: &[Arc<dyn PrintableRectangle + 'a>]) -> PrintResult<()> {
        if rectangles.is_empty() {
            return Ok(());
        }

        let mut rect_list = rectangles.iter().map(|r| SizedRect::of(Arc::clone(r))).collect::<PrintResult<Vec<_>>>()?;

        if !self.page_size_big_enough(&rect_list) {
            return Err(PrintingError::Application(misc_text::PAGE_TOO_SMALL().to_string()));
        }

        // Sort by largest width first, then by largest height, then by the original order.
        rect_list.sort_by(|d1, d2| d2.boxes.width.cmp(&d1.boxes.width).then(d2.boxes.height.cmp(&d1.boxes.height)));

        self.start_new_page();

        // At each step, we place the largest one that will fit. At a column start, we place the largest one,
        // period.
        while !rect_list.is_empty() {
            // Select a description to place.
            let index = if self.current_column_empty() {
                0
            } else {
                match rect_list.iter().position(|rect| self.fits_in_current_column(rect, 0).0) {
                    Some(index) => index,
                    None => {
                        // Nothing fits. Start a new column.
                        self.start_new_column();
                        continue;
                    }
                }
            };

            // Remove it from the list so we only place it once.
            let rect_to_place = rect_list.remove(index);

            // Place it, in multiple pieces if needed.
            let mut start_line = 0;
            loop {
                let (fits, count_lines) = self.fits_in_current_column(&rect_to_place, start_line);
                if fits {
                    self.place_in_current_column(&rect_to_place, start_line, count_lines);
                    break;
                }
                if count_lines == 0 {
                    self.start_new_page();
                } else {
                    self.place_in_current_column(&rect_to_place, start_line, count_lines);
                    start_line += count_lines;
                }
            }
        }
        Ok(())
    }

    /// Draws the rectangles of a page (`DrawPage`).
    pub fn draw_page(&self, gr_target: &mut dyn GraphicsTarget, page_number: i32) -> PrintResult<()> {
        for positioned_rectangle in &self.positions {
            if positioned_rectangle.page_number == page_number {
                positioned_rectangle.description.draw(
                    gr_target,
                    positioned_rectangle.location.x,
                    positioned_rectangle.location.y,
                    positioned_rectangle.start_line,
                    positioned_rectangle.count_lines,
                )?;
            }
        }
        Ok(())
    }

    /// Whether the page can hold any of the rectangles at all (`PageSizeBigEnough`).
    fn page_size_big_enough(&self, rectangles: &[SizedRect<'a>]) -> bool {
        if self.page_size.width < self.box_size || self.page_size.height < self.box_size {
            return false;
        }
        rectangles.iter().all(|desc| desc.boxes.width as f32 * self.box_size <= self.page_size.width)
    }

    /// Whether the rectangle, from a line on, fits fully in the current column, and the number of lines that fit
    /// (`FitsInCurrentColumn`, the `out` parameter as the second value).
    fn fits_in_current_column(&self, rectangle: &SizedRect<'a>, start_line: i32) -> (bool, i32) {
        let size_in_boxes = rectangle.boxes;
        let size = SizeF::new(
            size_in_boxes.width as f32 * self.box_size,
            (size_in_boxes.height - start_line) as f32 * self.box_size,
        );

        // Will width fit?
        if self.current_column_empty() {
            // A column has not been started. Check that width the description <= remaining space on page.
            if size.width > self.page_size.width - self.current_x {
                return (false, 0);
            }
        } else if size.width > self.column_width {
            // A column has been started. Check that the width of this description is <= column width
            return (false, 0);
        }

        // Will height fit?
        let remaining_height = self.page_size.height - self.current_y;
        if size.height <= remaining_height {
            // Fully fits.
            (true, rectangle.boxes.height)
        } else {
            // Doesn't fully fit. How much does fit?
            (false, (remaining_height / self.box_size) as i32)
        }
    }

    /// Places a rectangle in the current column; the caller makes sure it fits (`PlaceInCurrentColumn`).
    fn place_in_current_column(&mut self, rectangle: &SizedRect<'a>, start_line: i32, count_lines: i32) {
        // If countLines is too big, reduce it.
        let count_lines = count_lines.min(rectangle.boxes.height - start_line);
        #[cfg(debug_assertions)]
        {
            let (fits, number_lines_fit) = self.fits_in_current_column(rectangle, start_line);
            debug_assert!(fits || count_lines <= number_lines_fit);
        }

        // Add the description to the list of positioned rectangles.
        self.positions.push(PositionedRectangle {
            description: Arc::clone(&rectangle.rect),
            boxes: rectangle.boxes,
            page_number: self.current_page,
            location: PointF::new(self.current_x, self.current_y),
            start_line,
            count_lines,
        });

        // Update the variables.
        if self.current_column_empty() {
            self.column_width = rectangle.boxes.width as f32 * self.box_size;
        }
        self.current_y += count_lines as f32 * self.box_size + self.spacing;
        if self.current_y >= self.page_size.height {
            self.start_new_column();
        }
    }

    /// Removes the last rectangle placed, with all its parts when it was split (`RemoveLastRectangle`).
    fn remove_last_rectangle(&mut self) {
        while let Some(removed) = self.positions.pop() {
            if removed.start_line == 0 {
                break;
            }
        }

        match self.positions.last() {
            None => {
                self.current_page = 1;
                self.current_x = 0.0;
                self.current_y = 0.0;
            }
            Some(last_position) => {
                self.current_page = last_position.page_number;
                self.column_width = last_position.boxes.width as f32 * self.box_size;
                self.current_x = last_position.location.x;
                self.current_y =
                    last_position.location.y + last_position.count_lines as f32 * self.box_size + self.spacing;
                if self.current_y >= self.page_size.height {
                    self.start_new_column();
                }
            }
        }
    }

    /// Is the current column empty? (`CurrentColumnEmpty`).
    fn current_column_empty(&self) -> bool {
        self.current_y == 0.0
    }

    /// Is the current page empty? (`CurrentPageEmpty`).
    fn current_page_empty(&self) -> bool {
        self.current_x == 0.0 && self.current_y == 0.0
    }

    /// Starts a new column, perhaps on a new page; does nothing in an empty column (`StartNewColumn`).
    fn start_new_column(&mut self) {
        if self.current_column_empty() {
            return; // already at the start of a column!
        }

        self.current_y = 0.0;
        self.current_x += self.column_width + self.spacing;
        if self.current_x >= self.page_size.width {
            self.start_new_page();
        }
    }

    /// Starts a new page; does nothing on an empty page (`StartNewPage`).
    fn start_new_page(&mut self) {
        if self.current_page_empty() {
            return; // already have an empty page!
        }

        self.current_page += 1;
        self.current_x = 0.0;
        self.current_y = 0.0;
        self.column_width = 0.0;
    }
}
