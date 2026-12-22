//! `OcadCreation.cs` and `OcadCreationSettings` of `DialogSettings.cs` (phase 3, batch 16c): the courses written
//! as OCAD or OpenOrienteering Mapper files, one per course, part or variation, with the event map as template
//! ([`OcadCreation`], [`OcadCreationSettings`]).
//!
//! Deviations from the C# code:
//! - the C# constructor takes the symbol database, the event and the controller; here the [`ExportController`]
//!   gives all three (the same objects in C#: `Controller.CreateOcadFiles` passes its own);
//! - errors are returned as [`ExportError`] where C# throws;
//! - the images of image specials are decoded from their embedded bytes with the bitmap loader of the services
//!   before they are written (the C# special holds the decoded bitmap); GIF (images and bitmap maps for OCAD 8 to
//!   10) is written by the back end (decision D27).

use crate::course_formatter::format_course_to_layout;
use crate::course_layout::CourseLayout;
use crate::course_obj::{CourseLayer, MapRenderOptions};
use crate::course_view::CourseView;
use crate::event_db::variation::VariationChoices;
use crate::event_db::{Course, CourseAppearance, CourseDesignator, EmbeddedImage, MapType, SpecialKind};
use crate::export_driver::{ExportController, ExportError, export_err};
use crate::geometry::{PointF, rect_center};
use crate::graphics_target::GraphicsBitmapFormat;
use crate::misc_text;
use crate::object_store::Id;
use crate::query_event;
use crate::util;
use pp_map::map::{Map, TemplateInfo};
use pp_map::ocad::io::{MapFileFormat, MapFileFormatKind, OpenMapperSubKind, write_file};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// All the settings for creating OCAD files (`OcadCreationSettings`).
#[derive(Debug, Clone, Default)]
pub struct OcadCreationSettings {
    /// The courses to write; the none id is all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the creation).
    pub all_courses: bool,
    /// The OCAD version or OpenOrienteering Mapper format to use (`fileFormat`).
    pub file_format: MapFileFormat,
    /// Put the files in the directory of the map file (`mapDirectory`).
    pub map_directory: bool,
    /// Put the files in the directory of the event file (`fileDirectory`).
    pub file_directory: bool,
    /// The output directory, when neither of the above (`outputDirectory`).
    pub output_directory: String,
    /// If not empty, this and "-" are put in front of the file names (`filePrefix`).
    pub file_prefix: Option<String>,
    /// The OCAD id of the purple (`colorOcadId`; not read by the creation).
    pub color_ocad_id: i16,
    /// The cyan of the purple (`cyan`).
    pub cyan: f32,
    /// The magenta of the purple (`magenta`).
    pub magenta: f32,
    /// The yellow of the purple (`yellow`).
    pub yellow: f32,
    /// The black of the purple (`black`).
    pub black: f32,
    /// Whether the purple overprints (`purpleOverprint`).
    pub purple_overprint: bool,
    /// The variation choices of the courses with variations (`VariationChoicesPerCourse`).
    pub variation_choices_per_course: HashMap<Id<Course>, VariationChoices>,
}

/// A bitmap of an image special to write next to the OCAD files (`BitmapToWrite`).
#[derive(Debug, Clone)]
struct BitmapToWrite {
    /// The name of the image (`Name`).
    name: String,
    /// The full path of the file (`FullPath`).
    full_path: String,
    /// The embedded image (`Bitmap`).
    image: Arc<EmbeddedImage>,
    /// The format to write (`Format`).
    format: GraphicsBitmapFormat,
}

/// Creates OCAD files of courses (`OcadCreation`).
pub struct OcadCreation<'c> {
    /// The controller (event, symbol database, map, print areas).
    controller: &'c ExportController,
    /// The course appearance.
    course_appearance: CourseAppearance,
    /// The settings.
    creation_settings: OcadCreationSettings,
}

impl<'c> OcadCreation<'c> {
    /// A creation (`new OcadCreation(symbolDB, eventDB, controller, courseAppearance, creationSettings)`).
    pub fn new(
        controller: &'c ExportController,
        course_appearance: CourseAppearance,
        creation_settings: OcadCreationSettings,
    ) -> OcadCreation<'c> {
        OcadCreation { controller, course_appearance, creation_settings }
    }

    /// Whether the format is OCAD of a version at most `version`.
    fn ocad_at_most(&self, version: i32) -> bool {
        let format = &self.creation_settings.file_format;
        format.kind == MapFileFormatKind::Ocad && format.version <= version
    }

    /// Writes the map of a course view to a file (`ExportMap`).
    fn export_map(&self, course_view: &CourseView<'_>, output_filename: &str) -> Result<(), ExportError> {
        // Create the CourseLayout.
        let course_layout = self.create_course_layout(course_view)?;

        // OCAD 6-10 cannot handle images in the layout layer, and OOM doesn't have a layout layer.
        let map_render_options = MapRenderOptions {
            render_images_as_templates: self.ocad_at_most(10)
                || self.creation_settings.file_format.kind == MapFileFormatKind::OpenMapper,
            ..MapRenderOptions::default()
        };

        // Create the map and write it out.
        let services = self.controller.map_display().services();
        let mut map = course_layout
            .render_to_map(&map_render_options, services.text_metrics.clone(), Some(services.bitmap_loader.clone()))
            .map_err(export_err)?;

        {
            let mut w = map.write();
            w.set_map_scale(course_view.map_scale());
            w.set_print_scale(course_view.print_scale());
            w.set_print_area(self.controller.get_current_print_area_rectangle(course_view.course_designator())?);

            match self.controller.map_type() {
                MapType::OCAD => {
                    // Set OCAD map as template. OCAD 6 doesn't support another OCAD file as a template.
                    if !self.ocad_at_most(6) {
                        let template =
                            TemplateInfo::new(self.controller.map_file_name(), PointF::new(0.0, 0.0), 0.0, 0.0, true);
                        self.add_template_to_map(&mut w, template);
                    }

                    // Use same real world coordinates as underlying map (nicer, but also works around bug in OCAD 11
                    // where background maps with real world coordinates aren't displayed if the map map doesn't have
                    // same real world coordinates).
                    w.set_real_world_coords(self.controller.map_real_world_coords());
                }
                MapType::Bitmap | MapType::PDF => {
                    // Set bitmap as template.
                    let center_point = rect_center(self.controller.map_display().map_bounds());

                    let (map_file_name, dpi) = if self.create_bitmap_file() {
                        // Write a copy of the bitmap map.
                        let (map_file_name, image_format) = self.create_bitmap_file_name();
                        let dpi = self
                            .controller
                            .map_display()
                            .write_bitmap_map(&map_file_name, image_format)
                            .map_err(export_err)?;
                        (map_file_name, dpi)
                    } else {
                        // Use existing map file.
                        (self.controller.map_file_name().unwrap_or_default(), self.controller.map_dpi()?)
                    };

                    self.add_template_to_map(
                        &mut w,
                        TemplateInfo::new(Some(map_file_name), center_point, dpi, 0.0, true),
                    );
                }
                MapType::None => {}
            }
        }

        self.write_image_bitmaps(&mut map)?;

        write_file(output_filename, &map, self.creation_settings.file_format)
            .map_err(|e| ExportError::new(e.message.clone()))
    }

    /// Adds a template to a map: OCAD 7 and earlier support one template, so it replaces the templates; otherwise
    /// it is added at the end (`AddTemplateToMap`).
    fn add_template_to_map(&self, map: &mut Map, template: TemplateInfo) {
        if self.ocad_at_most(7) {
            map.set_templates(Some(vec![template]));
        } else {
            let mut templates = map.templates();
            templates.push(template);
            map.set_templates(Some(templates));
        }
    }

    /// The course layout of a course view: descriptions in black, the course in the purple of the settings
    /// (`CreateCourseLayout`).
    fn create_course_layout(&self, course_view: &CourseView<'_>) -> Result<CourseLayout, ExportError> {
        use crate::appearance::normal_course_appearance as nca;
        let s = &self.creation_settings;

        let mut course_layout = CourseLayout::new();
        course_layout.set_layer_color(
            CourseLayer::DESCRIPTIONS,
            nca::BLACK_COLOR_OCAD_ID,
            nca::BLACK_COLOR_NAME,
            nca::BLACK_COLOR_C,
            nca::BLACK_COLOR_M,
            nca::BLACK_COLOR_Y,
            nca::BLACK_COLOR_K,
            false,
        );
        course_layout.set_layer_color(
            CourseLayer::MAIN_COURSE,
            nca::COURSE_OCAD_ID,
            nca::COURSE_COLOR_NAME,
            s.cyan,
            s.magenta,
            s.yellow,
            s.black,
            s.purple_overprint,
        );
        course_layout.set_lower_layer_color(
            CourseLayer::MAIN_COURSE,
            nca::LOWER_PURPLE_OCAD_ID,
            nca::LOWER_PURPLE_COLOR_NAME,
            s.cyan,
            s.magenta,
            s.yellow,
            s.black,
            s.purple_overprint,
        );

        let context = self.controller.formatter_context();
        format_course_to_layout(
            &context,
            course_view,
            &self.course_appearance,
            &mut course_layout,
            CourseLayer::MAIN_COURSE,
            None,
        )
        .map_err(export_err)?;
        Ok(course_layout)
    }

    /// The full output file name of a course: its name without bad characters, in the output directory, with the
    /// extension of the format (`CreateOutputFileName`).
    pub fn create_output_file_name(&self, course_designator: &CourseDesignator) -> Result<String, ExportError> {
        let format = &self.creation_settings.file_format;
        let extension = if format.kind == MapFileFormatKind::OpenMapper {
            if format.sub_kind == OpenMapperSubKind::XMap { ".xmap" } else { ".omap" }
        } else {
            ".ocd"
        };
        let basename = query_event::create_output_file_name(
            self.controller.event_db(),
            Some(course_designator),
            self.creation_settings.file_prefix.as_deref(),
            Some(""),
            extension,
        )
        .map_err(export_err)?;
        Ok(full_path(&self.creation_settings.output_directory, &basename))
    }

    /// Whether a bitmap copy of the map file is needed: always for a PDF map, and for a bitmap map whose format
    /// the target OCAD version cannot use (`CreateBitmapFile`).
    fn create_bitmap_file(&self) -> bool {
        let display = self.controller.map_display();
        if display.map_type() == MapType::PDF {
            true
        } else if display.map_type() == MapType::Bitmap {
            use GraphicsBitmapFormat as F;
            let image_format = display.bitmap_image_format();
            if self.ocad_at_most(7) {
                image_format != F::Bmp
            } else if self.ocad_at_most(10) {
                !matches!(image_format, F::Bmp | F::Tiff | F::Jpeg | F::Gif)
            } else {
                !matches!(image_format, F::Bmp | F::Tiff | F::Jpeg | F::Gif | F::Png)
            }
        } else {
            false
        }
    }

    /// The file name and format of the bitmap copy of the map, by the target OCAD version: BMP for OCAD 7 and
    /// earlier, GIF up to OCAD 10, PNG otherwise (`CreateBitmapFileName`).
    fn create_bitmap_file_name(&self) -> (String, GraphicsBitmapFormat) {
        let (extension, image_format) = if self.ocad_at_most(7) {
            ("bmp", GraphicsBitmapFormat::Bmp)
        } else if self.ocad_at_most(10) {
            ("gif", GraphicsBitmapFormat::Gif)
        } else {
            ("png", GraphicsBitmapFormat::Png)
        };

        let map_file_name = self.controller.map_file_name().unwrap_or_default();
        let base_pdf_name = Path::new(&map_file_name).file_name().map(|n| n.to_string_lossy().into_owned());
        let base = Path::new(base_pdf_name.as_deref().unwrap_or("")).with_extension(extension);
        (full_path(&self.creation_settings.output_directory, &base.to_string_lossy()), image_format)
    }

    /// Creates the file of one course (`CreateFile`).
    fn create_file(&self, course_designator: &CourseDesignator) -> Result<(), ExportError> {
        // Get the file name of the output.
        let output_filename = self.create_output_file_name(course_designator)?;

        // Create the course view.
        let course_view = CourseView::create_printing_course_view(self.controller.event_db(), course_designator)
            .map_err(export_err)?;

        // Write the OCAD file.
        self.export_map(&course_view, &output_filename)
    }

    /// The course designators to create, parts separately (`EnumerateCourseDesignators`).
    fn enumerate_course_designators(&self) -> Result<Vec<CourseDesignator>, ExportError> {
        query_event::enumerate_course_designators(
            self.controller.event_db(),
            &self.creation_settings.course_ids,
            &self.creation_settings.variation_choices_per_course,
            true,
        )
        .map_err(export_err)
    }

    /// Creates all the OCAD files (`CreateOcadFiles`). The output directory must be set: `map_directory` and
    /// `file_directory` are not read here.
    pub fn create_ocad_files(&self) -> Result<(), ExportError> {
        for course_designator in self.enumerate_course_designators()? {
            self.create_file(&course_designator)?;
        }
        Ok(())
    }

    /// The files that already exist and would be overwritten: the course files, the bitmap copy of the map and
    /// the image files (`OverwrittenFiles`).
    pub fn overwritten_files(&self) -> Result<Vec<String>, ExportError> {
        let exists = |f: &str| Path::new(f).exists();
        let mut overwritten_files = Vec::new();

        for course_designator in self.enumerate_course_designators()? {
            let output_filename = self.create_output_file_name(&course_designator)?;
            if exists(&output_filename) {
                overwritten_files.push(output_filename);
            }
        }

        if self.create_bitmap_file() {
            let (pdf_bitmap, _) = self.create_bitmap_file_name();
            if exists(&pdf_bitmap) {
                overwritten_files.push(pdf_bitmap);
            }
        }

        for bitmap_to_write in self.bitmaps_to_write() {
            if exists(&bitmap_to_write.full_path) {
                overwritten_files.push(bitmap_to_write.full_path);
            }
        }

        Ok(overwritten_files)
    }

    /// The warnings to give, other than overwriting (`WarningMessages`).
    pub fn warning_messages(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        // In OCAD 6-10, but not OOM, exporting images has them appear below other purple pen objects.
        if self.ocad_at_most(10) && query_event::has_any_images(self.controller.event_db()) {
            warnings.push(misc_text::IMAGES_MAY_APPEAR_BADLY_LAYERED_IN_OCAD10_BELOW().to_string());
        }

        // In OCAD 6-8, but not OOM, templates in the underlying map might not appear.
        if self.ocad_at_most(8) && self.controller.map_display().get_map_templates().iter().any(|t| t.visible) {
            warnings.push(misc_text::BASE_MAP_HAS_VISIBLE_TEMPLATES_THAT_MAY_NOT_APPEAR().to_string());
        }

        warnings
    }

    /// The bitmaps of the image specials to write, by name: PNG for an unknown format, GIF instead of PNG for OCAD
    /// 10 and earlier (`BitmapsToWrite`). All images are written, not only those of the courses created.
    fn bitmaps_to_write(&self) -> Vec<BitmapToWrite> {
        let mut bitmaps_to_write: Vec<BitmapToWrite> = Vec::new();

        for special in self.controller.event_db().all_specials() {
            if special.kind != SpecialKind::Image {
                continue;
            }
            let Some(image) = special.image_bitmap.clone() else { continue };
            let name = special.text.clone().unwrap_or_default();
            let mut path = full_path(&self.creation_settings.output_directory, &name);

            let mut image_format = image.format;
            if matches!(
                image_format,
                GraphicsBitmapFormat::None | GraphicsBitmapFormat::Unknown | GraphicsBitmapFormat::Other
            ) {
                image_format = GraphicsBitmapFormat::Png;
            }

            if self.ocad_at_most(10) && image_format == GraphicsBitmapFormat::Png {
                // Versions prior to 10 don't handle PNG. Use gif instead.
                image_format = GraphicsBitmapFormat::Gif;
                path = Path::new(&path).with_extension("gif").to_string_lossy().into_owned();
            }

            if !bitmaps_to_write.iter().any(|b| b.name == name) {
                bitmaps_to_write.push(BitmapToWrite { name, full_path: path, image, format: image_format });
            }
        }

        bitmaps_to_write
    }

    /// Writes the bitmaps of the image specials (JPEG quality 100 when converted) and puts their full paths in the templates
    /// that name them (`WriteImageBitmaps`).
    fn write_image_bitmaps(&self, map: &mut Map) -> Result<(), ExportError> {
        let mut w = map.write();
        let mut templates = w.templates();
        let loader = &self.controller.map_display().services().bitmap_loader;

        for bitmap_to_write in self.bitmaps_to_write() {
            let image = &bitmap_to_write.image;
            // The original bytes can be written unchanged only if no format conversion is needed.
            let written = if bitmap_to_write.format == image.format {
                std::fs::write(&bitmap_to_write.full_path, &image.bytes)
            } else {
                // The bitmap that the course shows: the placeholder for an image that cannot be decoded.
                let bitmap = image.decoded(loader.as_ref()).map_err(export_err)?;
                let mut stream = Vec::new();
                bitmap.write_to_stream(bitmap_to_write.format, &mut stream, 100).map_err(export_err)?;
                std::fs::write(&bitmap_to_write.full_path, stream)
            };
            written.map_err(|e| ExportError::new(format!("{}: {e}", bitmap_to_write.full_path)))?;

            for template in templates.iter_mut() {
                if template.absolute_file_name.as_deref() == Some(bitmap_to_write.name.as_str()) {
                    *template = template.update_file_name(Some(bitmap_to_write.full_path.clone()));
                }
            }
        }

        w.set_templates(Some(templates));
        Ok(())
    }
}

/// `Path.GetFullPath(Path.Combine(directory, name))`.
fn full_path(directory: &str, name: &str) -> String {
    util::get_full_path(&Path::new(directory).join(name).to_string_lossy())
}
