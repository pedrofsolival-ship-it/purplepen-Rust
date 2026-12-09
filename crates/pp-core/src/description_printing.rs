//! `DescriptionPrinting.cs` (phase 4, batch 4.1): the printing of control descriptions ([`DescriptionPrinting`],
//! [`DescriptionPrintSettings`]) through the rectangle printing of [`crate::core_rectangle_printing`].
//!
//! Deviations from the C# code:
//! - the subclass of the abstract `CoreRectanglePrinting` owns a [`CoreRectanglePrinting`] and implements
//!   [`Printable`] by giving it the renderers of [`DescriptionPrinting::get_rectangle_list`];
//! - the text metrics of the renderers (`Services.TextMetricsProvider`) are given to the constructor;
//! - errors are returned ([`PrintResult`]).

use crate::core_rectangle_printing::{CorePrintingCountKind, CoreRectanglePrinting};
use crate::course_view::CourseView;
use crate::description_formatter::{DescriptionFormatter, Purpose};
use crate::description_renderer::DescriptionRenderer;
use crate::event_db::variation::VariationChoices;
use crate::event_db::{Course, DescriptionKind, EventDB};
use crate::object_store::Id;
use crate::printable_rectangle::PrintableRectangle;
use crate::printing_abstractions::{
    PrintResult, Printable, PrintingPaperSize, PrintingPaperSizeWithMargins, print_err,
};
use crate::query_event;
use crate::symbol_db::SymbolDB;
use pp_graphics::graphics_target::{GraphicsTarget, TextMetrics};
use std::collections::HashMap;
use std::sync::Arc;

/// All the information needed to print the descriptions (`DescriptionPrintSettings`).
#[derive(Debug, Clone)]
pub struct DescriptionPrintSettings {
    /// The variation choices of the courses with variations (`VariationChoicesPerCourse`).
    pub variation_choices_per_course: HashMap<Id<Course>, VariationChoices>,
    /// The courses to print; the none id is all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the printing).
    pub all_courses: bool,
    /// How many to print (`CountKind`).
    pub count_kind: CorePrintingCountKind,
    /// The count of descriptions (`Count`).
    pub count: i32,
    /// The size of a box in mm (`BoxSize`).
    pub box_size: f32,
    /// Use the default description kind of each course (`UseCourseDefault`).
    pub use_course_default: bool,
    /// The description kind when `use_course_default` is false (`DescKind`).
    pub desc_kind: DescriptionKind,
}

impl Default for DescriptionPrintSettings {
    /// The defaults of the C# fields: one description of each course, one copy, 6 mm boxes, the course default.
    fn default() -> DescriptionPrintSettings {
        DescriptionPrintSettings {
            variation_choices_per_course: HashMap::new(),
            course_ids: Vec::new(),
            all_courses: true,
            count_kind: CorePrintingCountKind::OneDescription,
            count: 1,
            box_size: 6.0,
            use_course_default: true,
            desc_kind: DescriptionKind::Symbols,
        }
    }
}

/// Prints descriptions (`DescriptionPrinting`).
pub struct DescriptionPrinting<'a> {
    /// The shared printing of rectangles (the base class).
    core: CoreRectanglePrinting<'a>,
    /// The settings (`descPrintSettings`).
    desc_print_settings: DescriptionPrintSettings,
    /// The event (`eventDB`).
    event_db: &'a EventDB,
    /// The symbol database (`symbolDB`).
    symbol_db: &'a SymbolDB,
    /// Measures the texts of the renderers.
    text_metrics: Arc<dyn TextMetrics>,
}

impl<'a> DescriptionPrinting<'a> {
    /// A description printing (`new DescriptionPrinting(eventDB, symbolDB, descPrintSettings)`).
    pub fn new(
        event_db: &'a EventDB,
        symbol_db: &'a SymbolDB,
        text_metrics: Arc<dyn TextMetrics>,
        desc_print_settings: DescriptionPrintSettings,
    ) -> DescriptionPrinting<'a> {
        DescriptionPrinting {
            core: CoreRectanglePrinting::new(
                desc_print_settings.box_size,
                desc_print_settings.count_kind,
                desc_print_settings.count,
            ),
            desc_print_settings,
            event_db,
            symbol_db,
            text_metrics,
        }
    }

    /// The renderers of all the descriptions printed (`GetRectangleList`).
    pub fn get_rectangle_list(&self) -> PrintResult<Vec<Arc<dyn PrintableRectangle + 'a>>> {
        let mut renderer_list: Vec<Arc<dyn PrintableRectangle + 'a>> = Vec::new();

        // Get the list of renderers for the descriptions we're printing.
        for designator in query_event::enumerate_course_designators(
            self.event_db,
            &self.desc_print_settings.course_ids,
            &self.desc_print_settings.variation_choices_per_course,
            false,
        )
        .map_err(print_err)?
        {
            let course_view = CourseView::create_viewing_course_view(self.event_db, &designator).map_err(print_err)?;
            renderer_list.push(Arc::new(self.get_renderer(&course_view)?));
        }

        Ok(renderer_list)
    }

    /// The description kind of a course: its default, or the kind of the settings (`GetDescriptionKind`).
    fn get_description_kind(&self, course_view: &CourseView<'_>) -> PrintResult<DescriptionKind> {
        if self.desc_print_settings.use_course_default {
            query_event::get_default_desc_kind(self.event_db, course_view.base_course_id()).map_err(print_err)
        } else {
            Ok(self.desc_print_settings.desc_kind)
        }
    }

    /// The renderer of the description of a course view, for printing (`GetRenderer`).
    fn get_renderer(&self, course_view: &CourseView<'_>) -> PrintResult<DescriptionRenderer> {
        let desc_formatter = DescriptionFormatter::new(course_view, self.symbol_db, Purpose::ForPrinting);
        let desc_kind = self.get_description_kind(course_view)?;
        let description =
            desc_formatter.create_description(desc_kind == DescriptionKind::Symbols).map_err(print_err)?;
        let mut renderer = DescriptionRenderer::new(Arc::clone(&self.text_metrics));
        renderer.set_cell_size(self.desc_print_settings.box_size / 0.254);
        renderer.set_description(description);
        renderer.set_description_kind(desc_kind);
        renderer.set_column_h_score(desc_kind == DescriptionKind::Text && course_view.score_column() == 7);
        renderer.set_margin(0.0);
        Ok(renderer)
    }
}

impl Printable for DescriptionPrinting<'_> {
    /// Positions all the descriptions (`LayoutPages`).
    fn layout_pages(&mut self, default_paper_size_with_margins: &PrintingPaperSizeWithMargins) -> PrintResult<i32> {
        let renderer_list = self.get_rectangle_list()?;
        self.core.layout_pages(default_paper_size_with_margins, renderer_list)
    }

    /// The default paper size (`GetPagePaperSize`).
    fn get_page_paper_size(&self, page_number: i32) -> PrintResult<PrintingPaperSize> {
        self.core.get_page_paper_size(page_number)
    }

    /// Draws a page (`DrawPage`).
    fn draw_page(&mut self, gr_target: &mut dyn GraphicsTarget, page_number: i32, dpi: f32) -> PrintResult<()> {
        self.core.draw_page(gr_target, page_number, dpi)
    }

    /// Nothing to do (`PrintingComplete`).
    fn printing_complete(&mut self) {}
}
