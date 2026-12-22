//! `CoursePdf.cs` and `CoursePdfSettings` of `DialogSettings.cs` (phase 4, batch 4.5): the courses drawn over the
//! map into PDF files ([`CoursePdf`], [`CoursePdfSettings`]): one file for all courses, one per course, or one per
//! course part or variation, laid out on pages by [`CoursePageLayout`]. A PDF base map that the PDF back end can
//! read is not drawn as a bitmap: its page is copied (all of it, or the part that the page shows) into each page,
//! and the course is drawn over it as vectors.
//!
//! Deviations from the C# code:
//! - the constructor takes the [`ExportController`] that gives the event, the symbol database (through the
//!   formatter context) and the print areas (C#: event, symbol database and controller, the same objects), owns
//!   the map display it is given (C#: a clone made by the caller), and takes the PDF back end (C#:
//!   `Services.PdfWriter`);
//! - the progress dialog (`ShowProgressDialog`, `UpdateProgressDialog`, cancelling with `MiscText.CancelledByUser`)
//!   goes to the [`ProgressSink`] given to [`CoursePdf::create_pdfs`] (batch 5.6); cancelling is an error of kind
//!   [`crate::export_driver::ExportErrorKind::Cancelled`];
//! - removing the base map sets the map file of the display to none with an empty name (C#: `null`);
//! - the page of a PDF map is clipped to the crop of the map (not in the C#) of the course, so a course with a crop
//!   never copies the page directly;
//! - errors are returned as [`ExportError`] where C# throws; a page is finished with `end_page` even when its
//!   drawing fails (C#: the exception leaves the page unfinished), and the error of the drawing is returned.

use crate::appearance::normal_course_appearance as nca;
use crate::course_formatter::{CourseFormatterOptions, format_course_to_layout};
use crate::course_layout::CourseLayout;
use crate::course_obj::CourseLayer;
use crate::course_page_layout::{CoursePage, CoursePageLayout};
use crate::course_view::CourseView;
use crate::event_db::variation::VariationChoices;
use crate::event_db::{Course, CourseAppearance, CourseDesignator, MapType};
use crate::export_driver::{ExportController, ExportError, export_err};
use crate::geometry::{
    PointF, RectangleF, SizeF, create_inverted_rectangle_transform, inches_from_mm, similar_rectangles,
    transform_distance, transform_points,
};
use crate::map_display::{ColorModel, MapDisplay};
use crate::map_util::find_purple;
use crate::misc_text;
use crate::object_store::Id;
use crate::printing_abstractions::{PrintResult, PrintingPaperSize, PrintingTarget, print_err};
use crate::progress::{self, ProgressSink};
use crate::query_event;
use crate::util;
use pp_graphics::graphics_target::GraphicsTarget;
use pp_graphics::pdf_writer::PdfWriter;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// How the pages are spread over files (`CoursePdfSettings.PdfFileCreation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PdfFileCreation {
    /// All pages go into a single file named after the event (`SingleFile`).
    SingleFile,
    /// A file for each course (`FilePerCourse`).
    #[default]
    FilePerCourse,
    /// A file for each course part or variation, or both (`FilePerCoursePart`).
    FilePerCoursePart,
}

/// All the information needed to create PDF files of courses (`CoursePdfSettings`).
#[derive(Debug, Clone)]
pub struct CoursePdfSettings {
    /// The courses to print; the none id is all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the creation).
    pub all_courses: bool,
    /// If true, the base map is not drawn, just the course (`DontPrintBaseMap`).
    pub dont_print_base_map: bool,
    /// Crop a large print area instead of printing multiple pages (`CropLargePrintArea`).
    pub crop_large_print_area: bool,
    /// Print map exchanges on one map (`PrintMapExchangesOnOneMap`).
    pub print_map_exchanges_on_one_map: bool,
    /// How the pages are spread over files (`FileCreation`).
    pub file_creation: PdfFileCreation,
    /// The color model of the files: DeviceCMYK or DeviceRGB (`ColorModel`).
    pub color_model: ColorModel,
    /// Draw the description blocks placed on the map (`RenderControlDescriptions`).
    pub render_control_descriptions: bool,
    /// Show the progress dialog (`ShowProgressDialog`; user interface, not read: see the module documentation).
    pub show_progress_dialog: bool,
    /// Put the files in the directory of the map file (`mapDirectory`).
    pub map_directory: bool,
    /// Put the files in the directory of the event file (`fileDirectory`).
    pub file_directory: bool,
    /// The output directory, when neither of the above (`outputDirectory`).
    pub output_directory: String,
    /// If not empty, this and "-" are put in front of the file names (`filePrefix`).
    pub file_prefix: Option<String>,
    /// The variation choices of the courses with variations (`VariationChoicesPerCourse`).
    pub variation_choices_per_course: HashMap<Id<Course>, VariationChoices>,
}

impl Default for CoursePdfSettings {
    /// The defaults of the C# fields: all courses, the base map drawn, cropping, a file per course, CMYK, the
    /// description blocks drawn, the progress dialog shown.
    fn default() -> CoursePdfSettings {
        CoursePdfSettings {
            course_ids: Vec::new(),
            all_courses: true,
            dont_print_base_map: false,
            crop_large_print_area: true,
            print_map_exchanges_on_one_map: false,
            file_creation: PdfFileCreation::FilePerCourse,
            color_model: ColorModel::CMYK,
            render_control_descriptions: true,
            show_progress_dialog: true,
            map_directory: false,
            file_directory: false,
            output_directory: String::new(),
            file_prefix: None,
            variation_choices_per_course: HashMap::new(),
        }
    }
}

/// Outputs courses to PDF files (`CoursePdf`).
pub struct CoursePdf<'c> {
    /// The settings (`coursePdfSettings`).
    settings: CoursePdfSettings,
    /// The controller: event, symbol database, print areas (`eventDB`, `symbolDB`, `controller`).
    controller: &'c ExportController,
    /// The map display with the correct map; its other features are set here (`mapDisplay`).
    map_display: MapDisplay,
    /// The course appearance (`appearance`).
    appearance: CourseAppearance,
    /// The bounds of the map, in map coordinates (`mapBounds`).
    map_bounds: RectangleF,
    /// The PDF file of a PDF map, whose page is copied instead of drawing the map (`sourcePdfMapFileName`).
    source_pdf_map_file_name: Option<String>,
    /// The PDF back end (`Services.PdfWriter`).
    pdf_writer: Arc<dyn PdfWriter>,
}

impl<'c> CoursePdf<'c> {
    /// A PDF creation over a map display that contains the correct map, set for printing: full intensity, no
    /// anti-aliasing, printing, the color model of the settings (`new CoursePdf(...)`). For a PDF map, the file of
    /// the map is kept to copy its page.
    pub fn new(
        controller: &'c ExportController,
        mut map_display: MapDisplay,
        settings: CoursePdfSettings,
        appearance: CourseAppearance,
        pdf_writer: Arc<dyn PdfWriter>,
    ) -> CoursePdf<'c> {
        // Set default features for printing.
        map_display.set_map_intensity(1.0);
        map_display.set_anti_alias(false);
        map_display.set_printing(true);
        map_display.set_color_model(settings.color_model);

        let map_bounds = map_display.map_bounds();

        // For PDF maps, we remove the PDF map from the MapDisplay and add it in separately.
        let source_pdf_map_file_name =
            if map_display.map_type() == MapType::PDF { map_display.file_name().map(str::to_string) } else { None };

        CoursePdf { settings, controller, map_display, appearance, map_bounds, source_pdf_map_file_name, pdf_writer }
    }

    /// Is the map a PDF map whose page is copied? (`IsPdfMap`).
    pub fn is_pdf_map(&self) -> bool {
        self.source_pdf_map_file_name.is_some()
    }

    /// The files that already exist and would be overwritten (`OverwrittenFiles`).
    pub fn overwritten_files(&self) -> Result<Vec<String>, ExportError> {
        Ok(self.get_files_to_create()?.into_iter().map(|(f, _)| f).filter(|f| Path::new(f).exists()).collect())
    }

    /// Creates all the PDF files (`CreatePdfs`). When the page of a PDF map cannot be read, the map is drawn the
    /// normal way instead of being copied. When the settings show the progress dialog, `progress` gets the file and
    /// the fraction of the pages done before each page; when it cancels, the file being made is not written (its
    /// writer is dropped before saving, as the exception of C# leaves it unsaved), the files already made stay and
    /// the error is [`crate::export_driver::ExportErrorKind::Cancelled`].
    pub fn create_pdfs(&mut self, progress: &mut dyn ProgressSink) -> Result<(), ExportError> {
        let file_list = self.get_files_to_create()?;

        // Test that we can read the page.
        if let Some(source) = &self.source_pdf_map_file_name
            && !self.pdf_writer.can_read_pdf_page(source, 0)
        {
            // We couldn't read the page. Fall back to normal map rendering methods.
            self.source_pdf_map_file_name = None; // is_pdf_map is now false.
        }

        let mut total_pages = 0;
        for (_, course_designators) in &file_list {
            total_pages += self.layout_pages(course_designators)?.len();
        }

        let show_progress = self.settings.show_progress_dialog;
        if show_progress {
            progress.show(true);
        }

        let mut current_page = 0;
        let mut result = Ok(());
        for (file_name, course_designators) in file_list {
            result = self.create_one_pdf_file(
                &file_name,
                &course_designators,
                show_progress.then_some(&mut *progress),
                &mut current_page,
                total_pages,
            );
            if result.is_err() {
                break;
            }
        }

        if show_progress {
            progress.end();
        }
        result
    }

    /// Draws the pages that [`CoursePdf::create_pdfs`] would create onto a printing target instead of into PDF
    /// files (for example to preview them): the pages of all the files in order, at the same paper sizes. The base
    /// map of a PDF map is drawn the normal way, rather than being copied from the PDF map file. `printing`: draw
    /// the map as for printing (no anti-aliasing); false for a print preview on screen, which also anti-aliases
    /// the base map (`PrintPdfPages`).
    pub fn print_pdf_pages(&mut self, printing_target: &mut dyn PrintingTarget, printing: bool) -> PrintResult<()> {
        self.map_display.set_printing(printing);
        self.map_display.set_anti_alias(!printing);

        let mut pages = Vec::new();
        for (_, course_designators) in self.get_files_to_create().map_err(print_err)? {
            pages.extend(self.layout_pages(&course_designators).map_err(print_err)?);
        }

        if self.settings.dont_print_base_map {
            // Don't print the base map, just the course.
            self.map_display.set_map_file(MapType::None, "").map_err(print_err)?;
        }

        let page_count = i32::try_from(pages.len()).map_err(print_err)?;
        printing_target.start_printing(&query_event::get_event_title(self.controller.event_db(), " "), page_count)?;

        for (i, page) in pages.iter().enumerate() {
            // Same paper size as create_one_pdf_file uses for the page.
            let paper_size = page_size_in_inches(page);
            let paper_size =
                PrintingPaperSize::new(page.paper_size.name(), paper_size.width * 100.0, paper_size.height * 100.0);

            let page_number = i32::try_from(i + 1).map_err(print_err)?;
            printing_target.print_page(page_number, &paper_size, &mut |gr_target| {
                self.draw_page(gr_target, page).map_err(print_err)
            })?;
        }

        printing_target.end_printing()
    }

    /// The files to create, with the courses of each (`GetFilesToCreate`).
    pub fn get_files_to_create(&self) -> Result<Vec<(String, Vec<CourseDesignator>)>, ExportError> {
        let event_db = self.controller.event_db();
        let choices = &self.settings.variation_choices_per_course;
        let separately = !self.settings.print_map_exchanges_on_one_map;
        let mut file_list = Vec::new();

        match self.settings.file_creation {
            PdfFileCreation::SingleFile => {
                // All pages go into a single file.
                let designators =
                    query_event::enumerate_course_designators(event_db, &self.settings.course_ids, choices, separately)
                        .map_err(export_err)?;
                file_list.push((self.create_output_file_name(None)?, designators));
            }

            PdfFileCreation::FilePerCourse => {
                // Create a file for each course.
                for &course_id in &self.settings.course_ids {
                    let designators =
                        query_event::enumerate_course_designators(event_db, &[course_id], choices, separately)
                            .map_err(export_err)?;
                    file_list
                        .push((self.create_output_file_name(Some(&CourseDesignator::new(course_id)))?, designators));
                }
            }

            PdfFileCreation::FilePerCoursePart => {
                // Create a file for each course part or variation (or both).
                for designator in
                    query_event::enumerate_course_designators(event_db, &self.settings.course_ids, choices, separately)
                        .map_err(export_err)?
                {
                    file_list.push((self.create_output_file_name(Some(&designator))?, vec![designator]));
                }
            }
        }

        Ok(file_list)
    }

    /// The full output file name: the name of the course (the event title for `None`), without bad characters, in
    /// the output directory of the settings (`CreateOutputFileName`).
    fn create_output_file_name(&self, course_designator: Option<&CourseDesignator>) -> Result<String, ExportError> {
        let basename = query_event::create_output_file_name(
            self.controller.event_db(),
            course_designator,
            self.settings.file_prefix.as_deref(),
            Some(""),
            ".pdf",
        )
        .map_err(export_err)?;
        Ok(util::get_full_path(&Path::new(&self.settings.output_directory).join(basename).to_string_lossy()))
    }

    /// Creates a single PDF file (`CreateOnePdfFile`); `progress` (when shown) is updated before each page, with
    /// `current_page` of `total_pages` done.
    fn create_one_pdf_file(
        &mut self,
        file_name: &str,
        course_designators: &[CourseDesignator],
        mut progress: Option<&mut (dyn ProgressSink + '_)>,
        current_page: &mut usize,
        total_pages: usize,
    ) -> Result<(), ExportError> {
        let pages = self.layout_pages(course_designators)?;
        let title = Path::new(file_name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut pdf_document_writer = self
            .pdf_writer
            .create_document(file_name, &title, self.settings.color_model == ColorModel::CMYK)
            .map_err(export_err)?;
        let short_name = Path::new(file_name).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();

        for page in &pages {
            let paper_size = page_size_in_inches(page);

            if let Some(progress) = progress.as_deref_mut()
                && progress.update(
                    &misc_text::CREATING_FILE().replace("{0}", &short_name),
                    progress::fraction(*current_page, total_pages),
                )
            {
                return Err(ExportError::cancelled());
            }

            let mut gr_target = if self.settings.dont_print_base_map {
                // Don't print the base map, just the course.
                self.map_display.set_map_file(MapType::None, "").map_err(export_err)?;
                pdf_document_writer.begin_page(paper_size).map_err(export_err)?
            } else if let Some(source) = self.source_pdf_map_file_name.clone() {
                // Import the base map from the PDF map file, so that it is vector, not raster.
                let scale_ratio =
                    CourseView::create_printing_course_view(self.controller.event_db(), &page.course_designator)
                        .map_err(export_err)?
                        .scale_ratio();
                let source_portion_in_inches = RectangleF::new(
                    inches_from_mm(page.map_rectangle.left()),
                    inches_from_mm(self.map_bounds.height - page.map_rectangle.bottom()),
                    inches_from_mm(page.map_rectangle.width),
                    inches_from_mm(page.map_rectangle.height),
                );
                let crop_rectangle_in_inches = RectangleF::new(
                    page.print_rectangle.left() / 100.0,
                    page.print_rectangle.top() / 100.0,
                    page.print_rectangle.width / 100.0,
                    page.print_rectangle.height / 100.0,
                );

                let clip_polygon = self.map_crop_in_inches(page)?;

                let target = if clip_polygon.is_none()
                    && scale_ratio == 1.0
                    && similar_rectangles(
                        crop_rectangle_in_inches,
                        RectangleF::new(0.0, 0.0, paper_size.width, paper_size.height),
                        0.01,
                    )
                    && similar_rectangles(page.map_rectangle, self.map_bounds, 0.01)
                {
                    // If we're doing a PDF at scale 1, no cropping (of the page or of the map), and the print area is
                    // the same as the page size, we just copy the page directly.
                    pdf_document_writer.begin_copied_page(&source, 0).map_err(export_err)?
                } else {
                    pdf_document_writer
                        .begin_copied_partial_page(
                            &source,
                            0,
                            paper_size,
                            source_portion_in_inches,
                            crop_rectangle_in_inches,
                            clip_polygon.as_deref(),
                        )
                        .map_err(export_err)?
                };

                // Don't draw the map normally, which would cause the rasterized map to be drawn over the PDF map.
                self.map_display.set_map_file(MapType::None, "").map_err(export_err)?;
                target
            } else {
                pdf_document_writer.begin_page(paper_size).map_err(export_err)?
            };

            let drawn = self.draw_page(&mut *gr_target, page);
            pdf_document_writer.end_page(gr_target).map_err(export_err)?;
            drawn?;

            *current_page += 1;
        }

        // A file error keeps its kind (for example a file locked by another program).
        pdf_document_writer.save().map_err(ExportError::from)
    }

    /// The polygon of the crop of the map that applies to the course of a page (not in the C#), in inches from the top
    /// left corner of the page; `None` without a crop.
    fn map_crop_in_inches(&self, page: &CoursePage) -> Result<Option<Vec<PointF>>, ExportError> {
        let crop =
            query_event::get_map_crop(self.controller.event_db(), &page.course_designator).map_err(export_err)?;
        // The same transform as draw_page uses, which gives hundredths of an inch.
        let transform = create_inverted_rectangle_transform(page.map_rectangle, page.print_rectangle);
        Ok(crop.as_ref().and_then(|c| c.clip_polygon()).map(|polygon| {
            let points = transform_points(polygon, &transform);
            points.into_iter().map(|p| PointF::new(p.x / 100.0, p.y / 100.0)).collect()
        }))
    }

    /// Lays out the pages of a set of courses (`LayoutPages`).
    fn layout_pages(&self, course_designators: &[CourseDesignator]) -> Result<Vec<CoursePage>, ExportError> {
        let page_layout =
            CoursePageLayout::new(self.controller, self.appearance.clone(), self.settings.crop_large_print_area);
        page_layout.layout_pages(course_designators).map_err(export_err)
    }

    /// The core printing routine: the course over the map, in the print rectangle of the page (`DrawPage`).
    fn draw_page(&mut self, graphics_target: &mut dyn GraphicsTarget, page: &CoursePage) -> Result<(), ExportError> {
        let event_db = self.controller.event_db();

        // Get the course view for the course we are printing.
        let course_view =
            CourseView::create_printing_course_view(event_db, &page.course_designator).map_err(export_err)?;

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

        let formatter_options = CourseFormatterOptions {
            show_descriptions: self.settings.render_control_descriptions,
            ..CourseFormatterOptions::default()
        };
        let context = self.controller.formatter_context();
        format_course_to_layout(
            &context,
            &course_view,
            &self.appearance,
            &mut layout,
            CourseLayer::MAIN_COURSE,
            Some(&formatter_options),
        )
        .map_err(export_err)?;

        // Set the course layout into the map display.
        self.map_display.set_course(Some(Arc::new(layout))).map_err(export_err)?;
        self.map_display.set_print_area(None);
        let crop =
            query_event::get_map_crop(self.controller.event_db(), &page.course_designator).map_err(export_err)?;
        self.map_display.set_map_crop(crop.and_then(|c| c.clip_polygon().map(<[_]>::to_vec)));
        self.map_display.set_map_crop_veiled(false);

        // Set the transform, and the clip.
        let transform = create_inverted_rectangle_transform(page.map_rectangle, page.print_rectangle);
        graphics_target.push_clip_rect(page.print_rectangle).map_err(export_err)?;
        graphics_target.push_transform(&transform).map_err(export_err)?;

        // Determine the resolution in map coordinates.
        let mut inverse_transform = transform;
        let drawn = inverse_transform.invert().map_err(export_err).and_then(|()| {
            // Assume 2400 DPI as the base resolution, to get very accurate print.
            let min_resolution_page = 100.0 / 2400.0;
            let min_resolution_map = transform_distance(min_resolution_page, &inverse_transform);

            // And draw.
            self.map_display.draw(graphics_target, page.map_rectangle, min_resolution_map, None).map_err(export_err)
        });

        let popped_transform = graphics_target.pop_transform().map_err(export_err);
        let popped_clip = graphics_target.pop_clip().map_err(export_err);
        drawn?;
        popped_transform?;
        popped_clip?;
        Ok(())
    }
}

/// The paper size of a page in inches, turned when the page is landscape.
fn page_size_in_inches(page: &CoursePage) -> SizeF {
    let size = page.paper_size.size_in_inches();
    if page.landscape { SizeF::new(size.height, size.width) } else { size }
}
