//! `PunchPrinting.cs` (phase 4, batch 4.1): the printing of punch cards ([`PunchPrinting`],
//! [`CorePunchPrintSettings`]) through the rectangle printing of [`crate::core_rectangle_printing`], always with
//! [`CorePrintingCountKind::CopyCount`].
//!
//! Deviations from the C# code:
//! - the subclass of the abstract `CoreRectanglePrinting` owns a [`CoreRectanglePrinting`] and implements
//!   [`Printable`] by giving it the renderers of [`PunchPrinting::get_rectangle_list`];
//! - the text metrics of the renderers (`Services.TextMetricsProvider`) are given to the constructor;
//! - errors are returned ([`PrintResult`]).

use crate::core_rectangle_printing::{CorePrintingCountKind, CoreRectanglePrinting};
use crate::course_view::CourseView;
use crate::event_db::variation::VariationChoices;
use crate::event_db::{Course, EventDB, PunchcardFormat};
use crate::object_store::Id;
use crate::printable_rectangle::PrintableRectangle;
use crate::printing_abstractions::{
    PrintResult, Printable, PrintingPaperSize, PrintingPaperSizeWithMargins, print_err,
};
use crate::punches_renderer::PunchesRenderer;
use crate::query_event;
use pp_graphics::graphics_target::{GraphicsTarget, TextMetrics};
use std::collections::HashMap;
use std::sync::Arc;

/// All the information needed to print punch cards (`CorePunchPrintSettings`).
#[derive(Debug, Clone)]
pub struct CorePunchPrintSettings {
    /// The variation choices of the courses with variations (`VariationChoicesPerCourse`).
    pub variation_choices_per_course: HashMap<Id<Course>, VariationChoices>,
    /// The courses to print; the none id is all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the printing).
    pub all_courses: bool,
    /// The number of copies to print (`Count`).
    pub count: i32,
    /// The size of a box in mm (`BoxSize`).
    pub box_size: f32,
}

impl Default for CorePunchPrintSettings {
    /// The defaults of the C# fields: all courses, one copy, 18 mm boxes.
    fn default() -> CorePunchPrintSettings {
        CorePunchPrintSettings {
            variation_choices_per_course: HashMap::new(),
            course_ids: Vec::new(),
            all_courses: true,
            count: 1,
            box_size: 18.0,
        }
    }
}

/// Prints punch cards (`PunchPrinting`).
pub struct PunchPrinting<'a> {
    /// The shared printing of rectangles (the base class).
    core: CoreRectanglePrinting<'a>,
    /// The settings: courses, copies, box size (`punchPrintSettings`).
    punch_print_settings: CorePunchPrintSettings,
    /// The event (`eventDB`).
    event_db: &'a EventDB,
    /// The punch card layout; `None` for the layout of the event (`punchcardFormat`).
    punchcard_format: Option<PunchcardFormat>,
    /// Measures the texts of the renderers.
    text_metrics: Arc<dyn TextMetrics>,
}

impl<'a> PunchPrinting<'a> {
    /// A punch card printing; `punchcard_format` is the layout to use, `None` for the layout of the event (for
    /// example to preview a layout not applied yet) (`new PunchPrinting(eventDB, punchPrintSettings,
    /// punchcardFormat)`).
    pub fn new(
        event_db: &'a EventDB,
        text_metrics: Arc<dyn TextMetrics>,
        punch_print_settings: CorePunchPrintSettings,
        punchcard_format: Option<PunchcardFormat>,
    ) -> PunchPrinting<'a> {
        PunchPrinting {
            core: CoreRectanglePrinting::new(
                punch_print_settings.box_size,
                CorePrintingCountKind::CopyCount,
                punch_print_settings.count,
            ),
            punch_print_settings,
            event_db,
            punchcard_format,
            text_metrics,
        }
    }

    /// The renderers of all the punch cards printed (`GetRectangleList`).
    pub fn get_rectangle_list(&self) -> PrintResult<Vec<Arc<dyn PrintableRectangle + 'a>>> {
        let mut renderer_list: Vec<Arc<dyn PrintableRectangle + 'a>> = Vec::new();

        // Get the list of renderers for the punch cards we're printing.
        for designator in query_event::enumerate_course_designators(
            self.event_db,
            &self.punch_print_settings.course_ids,
            &self.punch_print_settings.variation_choices_per_course,
            false,
        )
        .map_err(print_err)?
        {
            let course_view = CourseView::create_viewing_course_view(self.event_db, &designator).map_err(print_err)?;
            renderer_list.push(Arc::new(self.get_renderer(course_view)));
        }

        Ok(renderer_list)
    }

    /// The renderer of the punch card of a course view (`GetRenderer`).
    fn get_renderer(&self, course_view: CourseView<'a>) -> PunchesRenderer<'a> {
        let mut renderer = PunchesRenderer::new(self.event_db, Arc::clone(&self.text_metrics));
        renderer.set_cell_size(self.punch_print_settings.box_size / 0.254);
        renderer.set_course_view(course_view);
        renderer.set_punchcard_format(
            self.punchcard_format.clone().unwrap_or_else(|| self.event_db.get_event().punchcard_format.clone()),
        );
        renderer.set_margin(0.0);
        renderer
    }
}

impl Printable for PunchPrinting<'_> {
    /// Positions all the punch cards (`LayoutPages`).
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
