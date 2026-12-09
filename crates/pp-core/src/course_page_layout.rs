//! `CoursePageLayout.cs` (phase 4, batch 4.1): the layout of courses onto pages for printing and PDF creation
//! ([`CoursePageLayout`], [`CoursePage`]): the print area of each course, cropped to one page when asked, is
//! spread over as many pages as needed in each dimension, with an overlap between pages.
//!
//! Deviations from the C# code:
//! - the constructor takes the [`ExportController`] that gives the event, the symbol database (through the
//!   formatter context) and the print areas (C#: event, symbol database and controller, the same objects);
//! - errors are returned ([`PrintResult`]);
//! - [`CoursePageLayout::layout_page_dimension`] returns a vector (C# yields the layouts).

use crate::course_formatter::format_course_to_layout;
use crate::course_layout::CourseLayout;
use crate::course_obj::CourseLayer;
use crate::course_view::CourseView;
use crate::event_db::{CourseAppearance, CourseDesignator};
use crate::export_driver::ExportController;
use crate::geometry::{RectangleF, SizeF};
use crate::printing_abstractions::{PrintResult, PrintingPaperSize, print_err};

/// The layout of one printed page: all of a course or a part of it (`CoursePage`).
#[derive(Debug, Clone)]
pub struct CoursePage {
    /// The course printed (`courseDesignator`).
    pub course_designator: CourseDesignator,
    /// The description (full name) of the course (`description`).
    pub description: String,
    /// The rectangle printed, in map coordinates (`mapRectangle`).
    pub map_rectangle: RectangleF,
    /// The rectangle printed to on the page, in hundredths of an inch (`printRectangle`).
    pub print_rectangle: RectangleF,
    /// The page is printed in landscape orientation (`landscape`).
    pub landscape: bool,
    /// The paper size of the page (`paperSize`).
    pub paper_size: PrintingPaperSize,
    /// The last page of a course or a part of a course (used for pausing printing) (`lastPageOfCourseOrPart`).
    pub last_page_of_course_or_part: bool,
}

/// The layout of one dimension of a page (`CoursePageLayout.DimensionLayout`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DimensionLayout {
    /// The start in the map, in map coordinates (`startMap`).
    pub start_map: f32,
    /// The length in the map (`lengthMap`).
    pub length_map: f32,
    /// The start on the printed page, in hundredths of an inch (`startPage`).
    pub start_page: f32,
    /// The length on the printed page (`lengthPage`).
    pub length_page: f32,
}

impl DimensionLayout {
    /// A dimension layout (`new DimensionLayout(...)`).
    pub fn new(start_map: f32, length_map: f32, start_page: f32, length_page: f32) -> DimensionLayout {
        DimensionLayout { start_map, length_map, start_page, length_page }
    }
}

/// The area of a course to print with the page that it goes on (the `out` parameters of
/// `GetPrintAreaForCourse`).
struct CoursePrintArea {
    /// The area of the map to print, in map coordinates.
    map_area: RectangleF,
    /// The page is landscape.
    landscape: bool,
    /// The paper size.
    paper_size: PrintingPaperSize,
    /// The margins in hundredths of an inch.
    margins: i32,
    /// The ratio of print scale to map scale.
    scale_ratio: f32,
    /// The full name of the course.
    description: String,
}

/// Lays out courses onto pages (`CoursePageLayout`).
pub struct CoursePageLayout<'c> {
    /// The controller: event, symbol database, print areas (`eventDB`, `symbolDB`, `controller`).
    controller: &'c ExportController,
    /// The course appearance (`appearance`).
    appearance: CourseAppearance,
    /// Crop a print area larger than a page to one page (`cropLargePrintArea`).
    crop_large_print_area: bool,
}

impl<'c> CoursePageLayout<'c> {
    /// A page layout (`new CoursePageLayout(eventDB, symbolDB, controller, appearance, cropLargePrintArea)`).
    pub fn new(
        controller: &'c ExportController,
        appearance: CourseAppearance,
        crop_large_print_area: bool,
    ) -> CoursePageLayout<'c> {
        CoursePageLayout { controller, appearance, crop_large_print_area }
    }

    /// Lays out all the courses; the last page of each course is marked (`LayoutPages`).
    pub fn layout_pages(&self, course_designators: &[CourseDesignator]) -> PrintResult<Vec<CoursePage>> {
        let mut pages = Vec::new();

        // Go through each course and lay it out, then add to the page list.
        for course_designator in course_designators {
            pages.extend(self.layout_optimized_course(course_designator)?);
            if let Some(last) = pages.last_mut() {
                last.last_page_of_course_or_part = true;
            }
        }

        Ok(pages)
    }

    /// Lays out one course onto one or more pages; it used to choose landscape or portrait, but no longer
    /// (`LayoutOptimizedCourse`).
    fn layout_optimized_course(&self, course_designator: &CourseDesignator) -> PrintResult<Vec<CoursePage>> {
        self.layout_course(course_designator)
    }

    /// The printable area of the page in hundredths of an inch, given the paper size, margins and orientation
    /// (`GetPrintablePageArea`).
    fn get_printable_page_area(landscape: bool, paper_size: &PrintingPaperSize, margins: i32) -> RectangleF {
        let size = paper_size.size_in_hundredths();
        let m = margins as f32;
        if landscape {
            RectangleF::new(m, m, size.height - 2.0 * m, size.width - 2.0 * m)
        } else {
            RectangleF::new(m, m, size.width - 2.0 * m, size.height - 2.0 * m)
        }
    }

    /// Lays out a course onto one or more pages (`LayoutCourse`).
    fn layout_course(&self, course_designator: &CourseDesignator) -> PrintResult<Vec<CoursePage>> {
        let mut page_list = Vec::new();

        // Get the area of the map we want to print, in map coordinates, and the ratio between print scale and map
        // scale.
        let area = self.get_print_area_for_course(course_designator)?;
        let map_area = area.map_area;

        // Get the available page size on the page.
        let printable_area = Self::get_printable_page_area(area.landscape, &area.paper_size, area.margins);

        // Layout both page dimensions, iterate through them to get all the pages we have.
        for vertical_layout in Self::layout_page_dimension(
            map_area.top(),
            map_area.height,
            printable_area.top(),
            printable_area.height,
            area.scale_ratio,
        ) {
            for horizontal_layout in Self::layout_page_dimension(
                map_area.left(),
                map_area.width,
                printable_area.left(),
                printable_area.width,
                area.scale_ratio,
            ) {
                page_list.push(CoursePage {
                    course_designator: course_designator.clone(),
                    description: area.description.clone(),
                    landscape: area.landscape,
                    paper_size: area.paper_size.clone(),
                    map_rectangle: RectangleF::new(
                        horizontal_layout.start_map,
                        vertical_layout.start_map,
                        horizontal_layout.length_map,
                        vertical_layout.length_map,
                    ),
                    print_rectangle: RectangleF::new(
                        horizontal_layout.start_page,
                        vertical_layout.start_page,
                        horizontal_layout.length_page,
                        vertical_layout.length_page,
                    ),
                    last_page_of_course_or_part: false,
                });
            }
        }

        Ok(page_list)
    }

    /// Lays out one dimension: one page when the map part fits (centered), else several pages with an overlap of
    /// at least one inch or a sixth of the printable length (`LayoutPageDimension`).
    pub fn layout_page_dimension(
        map_start: f32,
        map_length: f32,
        printable_area_start: f32,
        printable_area_length: f32,
        scale_ratio: f32,
    ) -> Vec<DimensionLayout> {
        // Map coordinates are in mm, so there are 0.254 map units per page unit.
        let mm_per_page_unit = 0.254 * scale_ratio;

        // Figure out the length this map part will need on the page, in 1/100 of an inch, given the scale ratio.
        let page_length_needed = map_length / mm_per_page_unit;

        // If it fits in the printable area, just center it and a single page suffices. 1/1000 of an inch slop
        // allowed for roundoff issues.
        if page_length_needed <= printable_area_length + 0.1 {
            let border_amount = (printable_area_length - page_length_needed) / 2.0;
            vec![DimensionLayout::new(map_start, map_length, printable_area_start + border_amount, page_length_needed)]
        } else {
            // Doesn't fit on one page. The minimum amount of overlap is either 1 inch, or 1/6th of the printable
            // area.
            let min_overlap = 100f32.min(printable_area_length / 6.0);

            // How many pages?
            let number_of_pages =
                f64::from((page_length_needed - min_overlap) / (printable_area_length - min_overlap)).ceil() as i32;
            debug_assert!(number_of_pages >= 2);

            // How much overlap will there be between pages (in page units)?
            let overlap_page =
                (number_of_pages as f32 * printable_area_length - page_length_needed) / (number_of_pages - 1) as f32;

            // And create the pages.
            let map_advance = (printable_area_length - overlap_page) * mm_per_page_unit;
            (0..number_of_pages)
                .map(|i| {
                    DimensionLayout::new(
                        map_start + i as f32 * map_advance,
                        printable_area_length * mm_per_page_unit,
                        printable_area_start,
                        printable_area_length,
                    )
                })
                .collect()
        }
    }

    /// The printable size in map units (mm), with the scale ratio; reduced by 0.001 mm in each direction against
    /// round-off problems (`GetScaledPrintableSizeInMapUnits`).
    fn get_scaled_printable_size_in_map_units(printable_area: RectangleF, scale_ratio: f32) -> SizeF {
        let mm_per_page_unit = 0.254 * scale_ratio;
        SizeF::new(printable_area.width * mm_per_page_unit - 0.001, printable_area.height * mm_per_page_unit - 0.001)
    }

    /// The area of the map to print for a course, its page and print scale; cropped to a single page when asked
    /// (`GetPrintAreaForCourse`).
    fn get_print_area_for_course(&self, course_designator: &CourseDesignator) -> PrintResult<CoursePrintArea> {
        let event_db = self.controller.event_db();

        // Get the course view to get the scale ratio.
        let course_view = CourseView::create_positioning_course_view(event_db, course_designator).map_err(print_err)?;
        let scale_ratio = course_view.scale_ratio();
        let description = course_view.course_full_name();

        let print_rectangle = self.controller.get_current_print_area_rectangle(course_designator).map_err(print_err)?;
        let print_area = self.controller.get_current_print_area(course_designator).map_err(print_err)?;
        let landscape = print_area.page_landscape;
        let paper_size = PrintingPaperSize::new("Custom", print_area.page_width as f32, print_area.page_height as f32);
        let margins = print_area.page_margins;

        let map_area = if self.crop_large_print_area {
            // Crop the print area to a single page, portrait or landscape. Try to keep CourseObjects in view as
            // much as possible.
            let mut layout = CourseLayout::new();
            let context = self.controller.formatter_context();
            format_course_to_layout(&context, &course_view, &self.appearance, &mut layout, CourseLayer(0), None)
                .map_err(print_err)?;
            let course_objects_area = RectangleF::intersect(layout.bounding_rect(), print_rectangle);

            // We may need to crop the print area to fit.
            let printable_area = Self::get_printable_page_area(landscape, &paper_size, margins);
            let (cropped_rectangle, _area_covered) = Self::crop_print_area(
                print_rectangle,
                course_objects_area,
                Self::get_scaled_printable_size_in_map_units(printable_area, scale_ratio),
            );
            cropped_rectangle
        } else {
            print_rectangle
        };

        Ok(CoursePrintArea { map_area, landscape, paper_size, margins, scale_ratio, description })
    }

    /// A crop of `print_area` of the printable size that covers as much of `course_objects_area` as possible, with
    /// the area of `course_objects_area` covered (`CropPrintArea`, the `out` parameter as the second value).
    pub fn crop_print_area(
        print_area: RectangleF,
        course_objects_area: RectangleF,
        printable_size: SizeF,
    ) -> (RectangleF, f32) {
        let (left, right, top, bottom);

        if printable_size.width >= print_area.width {
            (left, right) = (print_area.left(), print_area.right());
        } else {
            // Center on courseObjectsArea as much as possible, while staying fully inside printArea.
            let mut l = (course_objects_area.left() + course_objects_area.right()) / 2.0 - printable_size.width / 2.0;
            let mut r = (course_objects_area.left() + course_objects_area.right()) / 2.0 + printable_size.width / 2.0;
            if l < print_area.left() {
                r += print_area.left() - l;
                l = print_area.left();
            } else if r > print_area.right() {
                l -= r - print_area.right();
                r = print_area.right();
            }
            (left, right) = (l, r);
        }

        if printable_size.height >= print_area.height {
            (top, bottom) = (print_area.top(), print_area.bottom());
        } else {
            // Center on courseObjectsArea as much as possible, while staying fully inside printArea.
            let mut t = (course_objects_area.top() + course_objects_area.bottom()) / 2.0 - printable_size.height / 2.0;
            let mut b = (course_objects_area.top() + course_objects_area.bottom()) / 2.0 + printable_size.height / 2.0;
            if t < print_area.top() {
                b += print_area.top() - t;
                t = print_area.top();
            } else if b > print_area.bottom() {
                t -= b - print_area.bottom();
                b = print_area.bottom();
            }
            (top, bottom) = (t, b);
        }

        // Create the rectangle.
        let result = RectangleF::from_ltrb(left, top, right, bottom);

        // Calculate the intersected area.
        let intersect = RectangleF::intersect(result, course_objects_area);
        let area_covered = intersect.height * intersect.width;

        (result, area_covered)
    }
}
