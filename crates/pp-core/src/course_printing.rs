//! `CoursePrinting.cs` and `CoursePrintSettings` of `DialogSettings.cs` (phase 4, batch 4.1): the printing of
//! courses over the map ([`CoursePrinting`], a [`Printable`]), laid out by [`CoursePageLayout`].
//!
//! Deviations from the C# code:
//! - the constructor takes the [`ExportController`] that gives the event, the symbol database (through the
//!   formatter context) and the print areas (C#: event, symbol database and controller, the same objects), and
//!   owns the map display it is given (C#: a clone made by the caller);
//! - the pause after each course or part (`PausePrintingAfterPage`, inside `#if !PORTING` in C#) is not ported:
//!   the C# code itself does not use it; `pause_after_course_or_part` is kept in the settings;
//! - `GC.Collect()` before each page has no equivalent;
//! - errors are returned ([`PrintResult`]); the transform and clip are popped even when drawing fails.

use crate::appearance::normal_course_appearance as nca;
use crate::course_formatter::format_course_to_layout;
use crate::course_layout::CourseLayout;
use crate::course_obj::CourseLayer;
use crate::course_page_layout::{CoursePage, CoursePageLayout};
use crate::course_view::CourseView;
use crate::event_db::variation::VariationChoices;
use crate::event_db::{Course, CourseAppearance};
use crate::export_driver::ExportController;
use crate::geometry::{create_inverted_rectangle_transform, transform_distance};
use crate::map_display::{ColorModel, MapDisplay};
use crate::map_util::find_purple;
use crate::object_store::Id;
use crate::printing_abstractions::{
    PrintResult, Printable, PrintingError, PrintingPaperSize, PrintingPaperSizeWithMargins, print_err,
};
use crate::query_event;
use pp_graphics::graphics_target::GraphicsTarget;
use std::collections::HashMap;
use std::sync::Arc;

/// All the information needed to print courses (`CoursePrintSettings`).
#[derive(Debug, Clone)]
pub struct CoursePrintSettings {
    /// The courses to print; the none id is all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the printing).
    pub all_courses: bool,
    /// The variation choices of the courses with variations (`VariationChoicesPerCourse`).
    pub variation_choices_per_course: HashMap<Id<Course>, VariationChoices>,
    /// The number of copies to print (`Count`).
    pub count: i32,
    /// Crop a large print area instead of printing multiple pages (`CropLargePrintArea`).
    pub crop_large_print_area: bool,
    /// Print map exchanges on one map (`PrintMapExchangesOnOneMap`).
    pub print_map_exchanges_on_one_map: bool,
    /// Pause after each course or part (`PauseAfterCourseOrPart`; not used, see the module documentation).
    pub pause_after_course_or_part: bool,
    /// The color model of the printing (`PrintingColorModel`).
    pub printing_color_model: ColorModel,
}

impl Default for CoursePrintSettings {
    /// The defaults of the C# fields: all courses, one copy, cropping, CMYK.
    fn default() -> CoursePrintSettings {
        CoursePrintSettings {
            course_ids: Vec::new(),
            all_courses: true,
            variation_choices_per_course: HashMap::new(),
            count: 1,
            crop_large_print_area: true,
            print_map_exchanges_on_one_map: false,
            pause_after_course_or_part: false,
            printing_color_model: ColorModel::CMYK,
        }
    }
}

/// Prints courses (`CoursePrinting`).
pub struct CoursePrinting<'c> {
    /// All the pages, made by the layout; copies are repeated pages (`pages`).
    pages: Vec<CoursePage>,
    /// The controller: event, symbol database, print areas (`eventDB`, `symbolDB`, `controller`).
    controller: &'c ExportController,
    /// The settings (`coursePrintSettings`).
    course_print_settings: CoursePrintSettings,
    /// The map display with the correct map; its other features are set here (`mapDisplay`).
    map_display: MapDisplay,
    /// The course appearance (`appearance`).
    appearance: CourseAppearance,
}

impl<'c> CoursePrinting<'c> {
    /// A course printing over a map display that contains the correct map, set for printing: full intensity, no
    /// anti-aliasing, printing, the color model of the settings (`new CoursePrinting(...)`).
    pub fn new(
        controller: &'c ExportController,
        mut map_display: MapDisplay,
        course_print_settings: CoursePrintSettings,
        appearance: CourseAppearance,
    ) -> CoursePrinting<'c> {
        // Set default features for printing.
        map_display.set_map_intensity(1.0);
        map_display.set_anti_alias(false);
        map_display.set_printing(true);
        map_display.set_color_model(course_print_settings.printing_color_model);
        CoursePrinting { pages: Vec::new(), controller, course_print_settings, map_display, appearance }
    }

    /// The pages laid out by [`Printable::layout_pages`], copies included.
    pub fn pages(&self) -> &[CoursePage] {
        &self.pages
    }

    /// The laid out page of a page number from 1.
    fn page(&self, page_number: i32) -> PrintResult<&CoursePage> {
        usize::try_from(page_number - 1)
            .ok()
            .and_then(|i| self.pages.get(i))
            .ok_or_else(|| PrintingError::ArgumentOutOfRange(format!("page number {page_number} was not laid out")))
    }
}

impl Printable for CoursePrinting<'_> {
    /// Lays out all the pages; the copies are made here, uncollated: all the copies of one page, then of the next
    /// (`LayoutPages`).
    fn layout_pages(&mut self, _default_paper_size_with_margins: &PrintingPaperSizeWithMargins) -> PrintResult<i32> {
        let page_layout = CoursePageLayout::new(
            self.controller,
            self.appearance.clone(),
            self.course_print_settings.crop_large_print_area,
        );
        let course_designators = query_event::enumerate_course_designators(
            self.controller.event_db(),
            &self.course_print_settings.course_ids,
            &self.course_print_settings.variation_choices_per_course,
            !self.course_print_settings.print_map_exchanges_on_one_map,
        )
        .map_err(print_err)?;
        let layout_pages = page_layout.layout_pages(&course_designators)?;

        let copies = self.course_print_settings.count.max(1);
        self.pages = Vec::new();
        for page in layout_pages {
            for _ in 0..copies {
                self.pages.push(page.clone());
            }
        }

        i32::try_from(self.pages.len()).map_err(print_err)
    }

    /// The paper size of a page, in the orientation of the page (`GetPagePaperSize`).
    fn get_page_paper_size(&self, page_number: i32) -> PrintResult<PrintingPaperSize> {
        let page = self.page(page_number)?;
        Ok(PrintingPaperSize::with_orientation(page.landscape, &page.paper_size))
    }

    /// Draws a page; the origin is the upper left of the margins, in hundredths of an inch (`DrawPage`). The
    /// purple blends correctly only if the target supports blending: targets that do not should render the page
    /// into bitmap bands first.
    fn draw_page(&mut self, gr_target: &mut dyn GraphicsTarget, page_number: i32, dpi: f32) -> PrintResult<()> {
        let page = self.page(page_number)?.clone();
        let event_db = self.controller.event_db();

        // Get the course view for the course we are printing.
        let course_view =
            CourseView::create_printing_course_view(event_db, &page.course_designator).map_err(print_err)?;

        // Get the correct purple color to print the course in.
        let purple = find_purple::get_purple_color(Some(&self.map_display), Some(&self.appearance));

        // Create a course layout from the view.
        let mut layout = CourseLayout::new();
        layout.set_layer_color(
            CourseLayer::DESCRIPTIONS,
            nca::BLACK_COLOR_OCAD_ID,
            nca::BLACK_COLOR_NAME,
            nca::BLACK_COLOR_C,
            nca::BLACK_COLOR_M,
            nca::BLACK_COLOR_Y,
            nca::BLACK_COLOR_K,
            false,
        );
        layout.set_layer_color(
            CourseLayer::MAIN_COURSE,
            purple.ocad_id,
            nca::COURSE_COLOR_NAME,
            purple.cyan,
            purple.magenta,
            purple.yellow,
            purple.black,
            purple.overprint,
        );
        layout.set_lower_layer_color(
            CourseLayer::MAIN_COURSE,
            nca::LOWER_PURPLE_OCAD_ID,
            nca::LOWER_PURPLE_COLOR_NAME,
            purple.cyan,
            purple.magenta,
            purple.yellow,
            purple.black,
            purple.overprint,
        );

        let context = self.controller.formatter_context();
        format_course_to_layout(&context, &course_view, &self.appearance, &mut layout, CourseLayer::MAIN_COURSE, None)
            .map_err(print_err)?;

        // Set the course layout into the map display.
        self.map_display.set_course(Some(Arc::new(layout))).map_err(print_err)?;
        self.map_display.set_print_area(None);
        let crop = query_event::get_map_crop(self.controller.event_db(), &page.course_designator).map_err(print_err)?;
        self.map_display.set_map_crop(crop.and_then(|c| c.clip_polygon().map(<[_]>::to_vec)));
        self.map_display.set_map_crop_veiled(false);

        // Set the transform, and the clip.
        let transform = create_inverted_rectangle_transform(page.map_rectangle, page.print_rectangle);
        gr_target.push_clip_rect(page.print_rectangle)?;
        gr_target.push_transform(&transform)?;

        // Determine the resolution in map coordinates: one printer dot.
        let mut inverse_transform = transform;
        let drawn = inverse_transform.invert().map_err(print_err).and_then(|()| {
            let min_resolution_page = 100.0 / dpi;
            let min_resolution_map = transform_distance(min_resolution_page, &inverse_transform);

            // And draw.
            Ok(self.map_display.draw(gr_target, page.map_rectangle, min_resolution_map, None)?)
        });

        let popped_transform = gr_target.pop_transform();
        let popped_clip = gr_target.pop_clip();
        drawn?;
        popped_transform?;
        popped_clip?;
        Ok(())
    }

    /// Nothing to do (`PrintingComplete`).
    fn printing_complete(&mut self) {}
}
