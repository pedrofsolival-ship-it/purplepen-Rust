//! `BitmapCreation.cs` and `BitmapCreationSettings` of `DialogSettings.cs` (phase 3, batch 16c): the courses
//! drawn over the map as image files, one per course, part or variation, in the print area of each course
//! ([`BitmapCreation`], [`BitmapCreationSettings`]).
//!
//! Deviations from the C# code:
//! - the C# constructor takes the event, the symbol database and the controller; here the [`ExportController`]
//!   gives all three (the same objects in C#: `Controller.CreateBitmapFiles` passes its own);
//! - errors are returned as [`ExportError`] where C# throws;
//! - removing the base map (`DontPrintBaseMap`) sets the map file of the clone to none with an empty name (C#:
//!   `null`).

use crate::course_formatter::format_course_to_layout;
use crate::course_layout::CourseLayout;
use crate::course_obj::CourseLayer;
use crate::course_view::CourseView;
use crate::event_db::variation::VariationChoices;
use crate::event_db::{Course, CourseAppearance, CourseDesignator, MapType};
use crate::export_bitmap::ExportBitmap;
use crate::export_driver::{ExportController, ExportError, export_err};
use crate::gpx_file::CoordinateMapper;
use crate::graphics_target::GraphicsBitmapFormat;
use crate::map_display::{ColorModel, MapDisplay};
use crate::map_util::find_purple;
use crate::misc_text;
use crate::object_store::Id;
use crate::progress::{ProgressSink, fraction};
use crate::query_event;
use crate::util;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// The kind of image file created (`BitmapCreationSettings.BitmapKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BitmapKind {
    /// GIF (`Gif`), written by the Skia back end with the octree quantizer of the C# code (decision D27).
    Gif,
    /// PNG (`Png`).
    #[default]
    Png,
    /// JPEG (`Jpeg`).
    Jpeg,
}

/// All the information needed to create bitmaps (`BitmapCreationSettings`).
#[derive(Debug, Clone)]
pub struct BitmapCreationSettings {
    /// The courses to draw; the none id is all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the creation).
    pub all_courses: bool,
    /// If true, the base map is not drawn, just the course (`DontPrintBaseMap`).
    pub dont_print_base_map: bool,
    /// If true, map exchanges are printed on one map (`PrintMapExchangesOnOneMap`).
    pub print_map_exchanges_on_one_map: bool,
    /// The kind of file (`ExportedBitmapKind`).
    pub exported_bitmap_kind: BitmapKind,
    /// The resolution in dots per inch (`Dpi`).
    pub dpi: f32,
    /// Create a world file? (`WorldFile`).
    pub world_file: bool,
    /// The color model (`ColorModel`).
    pub color_model: ColorModel,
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

impl Default for BitmapCreationSettings {
    /// The defaults of the C# fields: all courses, the base map drawn, PNG, CMYK, no world file.
    fn default() -> BitmapCreationSettings {
        BitmapCreationSettings {
            course_ids: Vec::new(),
            all_courses: true,
            dont_print_base_map: false,
            print_map_exchanges_on_one_map: false,
            exported_bitmap_kind: BitmapKind::Png,
            dpi: 0.0,
            world_file: false,
            color_model: ColorModel::CMYK,
            map_directory: false,
            file_directory: false,
            output_directory: String::new(),
            file_prefix: None,
            variation_choices_per_course: HashMap::new(),
        }
    }
}

/// Creates the image files of courses (`BitmapCreation`).
pub struct BitmapCreation<'c> {
    /// The settings.
    settings: BitmapCreationSettings,
    /// The controller (event, symbol database, print areas).
    controller: &'c ExportController,
    /// The map display with the correct map; the other features are set here.
    map_display: MapDisplay,
    /// The course appearance.
    appearance: CourseAppearance,
}

impl<'c> BitmapCreation<'c> {
    /// A creation from a map display that contains the correct map (cloned at full intensity, anti-aliased, in
    /// the color model of the settings) (`new BitmapCreation(...)`).
    pub fn new(
        controller: &'c ExportController,
        map_display: &MapDisplay,
        settings: BitmapCreationSettings,
        appearance: CourseAppearance,
    ) -> BitmapCreation<'c> {
        let mut map_display = map_display.clone_to_full_intensity();
        // Set default features for creating bitmaps.
        map_display.set_map_intensity(1.0);
        map_display.set_anti_alias(true);
        map_display.set_color_model(settings.color_model);
        BitmapCreation { settings, controller, map_display, appearance }
    }

    /// The files that already exist and would be overwritten (`OverwrittenFiles`).
    pub fn overwritten_files(&self) -> Result<Vec<String>, ExportError> {
        Ok(self.get_files_to_create()?.into_iter().map(|(f, _)| f).filter(|f| Path::new(f).exists()).collect())
    }

    /// Creates all the image files (`CreateBitmaps`). Batch 5.6 (the C# shows no progress here): `progress` is
    /// shown with a known duration and updated before each file with the name of the file and the fraction of the
    /// files done; when it cancels, the file not yet begun is not written, the files already made stay, and the
    /// error is [`crate::export_driver::ExportErrorKind::Cancelled`].
    pub fn create_bitmaps(&self, progress: &mut dyn ProgressSink) -> Result<(), ExportError> {
        let files = self.get_files_to_create()?;
        progress.show(true);
        let mut result = Ok(());
        for (done, (file_name, designator)) in files.iter().enumerate() {
            let short_name =
                Path::new(file_name).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if progress.update(&misc_text::CREATING_FILE().replace("{0}", &short_name), fraction(done, files.len())) {
                result = Err(ExportError::cancelled());
                break;
            }
            result = self.create_one_bitmap(file_name, designator);
            if result.is_err() {
                break;
            }
        }
        progress.end();
        result
    }

    /// The files to create, with the course of each: one per course part or variation (or both)
    /// (`GetFilesToCreate`).
    pub fn get_files_to_create(&self) -> Result<Vec<(String, CourseDesignator)>, ExportError> {
        let event_db = self.controller.event_db();
        let designators = query_event::enumerate_course_designators(
            event_db,
            &self.settings.course_ids,
            &self.settings.variation_choices_per_course,
            !self.settings.print_map_exchanges_on_one_map,
        )
        .map_err(export_err)?;
        designators.into_iter().map(|d| Ok((self.create_output_file_name(&d)?, d))).collect()
    }

    /// The full output file name of a course: its name without bad characters, in the output directory
    /// (`CreateOutputFileName`).
    fn create_output_file_name(&self, course_designator: &CourseDesignator) -> Result<String, ExportError> {
        let basename = query_event::create_output_file_name(
            self.controller.event_db(),
            Some(course_designator),
            self.settings.file_prefix.as_deref(),
            Some(""),
            self.get_file_extension(),
        )
        .map_err(export_err)?;
        Ok(util::get_full_path(&Path::new(&self.settings.output_directory).join(basename).to_string_lossy()))
    }

    /// The file extension of the kind of file (`GetFileExtension`).
    fn get_file_extension(&self) -> &'static str {
        match self.settings.exported_bitmap_kind {
            BitmapKind::Gif => ".gif",
            BitmapKind::Png => ".png",
            BitmapKind::Jpeg => ".jpg",
        }
    }

    /// The image format of the kind of file (`GetImageFormat`).
    fn get_image_format(&self) -> GraphicsBitmapFormat {
        match self.settings.exported_bitmap_kind {
            BitmapKind::Gif => GraphicsBitmapFormat::Gif,
            BitmapKind::Png => GraphicsBitmapFormat::Png,
            BitmapKind::Jpeg => GraphicsBitmapFormat::Jpeg,
        }
    }

    /// The map display that draws one course: a clone with the course layout (descriptions in black, the course
    /// in the purple of the map or appearance) and no print area outline, without the base map when asked, and
    /// the print area of the course (the preparation part of `CreateOneBitmap`).
    pub fn prepare_course_display(&self, course_designator: &CourseDesignator) -> Result<PreparedCourse, ExportError> {
        use crate::appearance::normal_course_appearance as nca;

        let event_db = self.controller.event_db();
        let mut current_map_display = self.map_display.clone_display();

        let map_rectangle = self.controller.get_current_print_area_rectangle(course_designator)?;

        // Get the course view for the course we are printing.
        let course_view = CourseView::create_printing_course_view(event_db, course_designator).map_err(export_err)?;

        // Get the correct purple color to print the course in.
        let purple = find_purple::get_purple_color(Some(&current_map_display), Some(&self.appearance));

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
            .map_err(export_err)?;

        // Set the course layout into the map display.
        current_map_display.set_course(Some(Arc::new(layout))).map_err(export_err)?;
        current_map_display.set_print_area(None);
        let crop = query_event::get_map_crop(self.controller.event_db(), course_designator).map_err(export_err)?;
        current_map_display.set_map_crop(crop.and_then(|c| c.clip_polygon().map(<[_]>::to_vec)));
        current_map_display.set_map_crop_veiled(false);

        let coordinate_mapper =
            if self.settings.world_file { CoordinateMapper::of_map_display(&current_map_display)? } else { None };

        if self.settings.dont_print_base_map {
            // Remove the base map.
            current_map_display.set_map_file(MapType::None, "").map_err(export_err)?;
        }

        Ok(PreparedCourse { map_display: current_map_display, print_area: map_rectangle, coordinate_mapper })
    }

    /// Creates the image file of one course (`CreateOneBitmap`).
    fn create_one_bitmap(&self, file_name: &str, course_designator: &CourseDesignator) -> Result<(), ExportError> {
        let PreparedCourse { map_display, print_area, coordinate_mapper } =
            self.prepare_course_display(course_designator)?;
        let export_bitmap = ExportBitmap::new(map_display);
        export_bitmap.create_bitmap(
            file_name,
            print_area,
            self.get_image_format(),
            self.settings.dpi,
            coordinate_mapper.as_ref(),
        )
    }
}

/// What [`BitmapCreation::prepare_course_display`] gives for one course.
pub struct PreparedCourse {
    /// The map display that draws the course.
    pub map_display: MapDisplay,
    /// The print area of the course, in map mm (`mapRectangle`).
    pub print_area: crate::geometry::RectangleF,
    /// The coordinate mapper of the world file, when one is asked for and the map is an OCAD map.
    pub coordinate_mapper: Option<CoordinateMapper>,
}
