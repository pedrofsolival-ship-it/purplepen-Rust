//! The files of an event for Livelox (after `Livelox/PublishManager.cs` of the WinForms C#): the image of the map
//! without courses, the IOF XML 3 file of the courses and one PDF per course with the course alone, without the map.
//!
//! Deviations from the C# code:
//! - the files are written to a folder chosen by the user, who uploads them in the Livelox web site; the C# sent them
//!   itself through the API of Livelox, with an authorization given to that program (its menu item was removed from the
//!   C# in 2022);
//! - the position of the map goes in a world file (`.pgw`) beside the image, when the map has real world coordinates
//!   (C#: latitudes and longitudes of the corners, in the JSON of the API);
//! - the crop of the map of the active course (not in the C#) never shows, since the image serves all the courses.

use crate::course_pdf::{CoursePdf, CoursePdfSettings, PdfFileCreation};
use crate::dialog_settings::LiveloxCreationSettings;
use crate::event_db::MapType;
use crate::export_bitmap::ExportBitmap;
use crate::export_driver::{ExportController, ExportError, export_err};
use crate::export_xml::{ExportXml, Version};
use crate::gpx_file::CoordinateMapper;
use crate::graphics_target::GraphicsBitmapFormat;
use crate::map_display::{ColorModel, MapDisplay};
use crate::misc_text;
use crate::progress::{ProgressSink, fraction};
use pp_graphics::pdf_writer::PdfWriter;
use std::path::Path;
use std::sync::Arc;

/// The largest scale denominator of a map that takes the resolution of the sprint maps (`IsLargeScaleMap`).
const LARGE_SCALE_LIMIT: f32 = 5000.0;
/// The resolution of large scale maps, in pixels per metre of terrain (`largeScaleMapResolution`).
const LARGE_SCALE_RESOLUTION: f64 = 2.5;
/// The resolution of the other maps, in pixels per metre of terrain (`smallScaleMapResolution`).
const SMALL_SCALE_RESOLUTION: f64 = 0.75;

/// The steps of the progress: the image, the XML and the PDF files.
const STEPS: usize = 3;

/// The resolution recommended by Livelox for a map scale, in pixels per metre of terrain (`GetResolution`).
pub fn default_resolution(map_scale: f32) -> f64 {
    if map_scale <= LARGE_SCALE_LIMIT { LARGE_SCALE_RESOLUTION } else { SMALL_SCALE_RESOLUTION }
}

/// The dots per inch of the image of a map at a resolution in pixels per metre of terrain; a bitmap map is never drawn
/// above its own resolution (`CreateMapImage`).
fn image_dpi(map_display: &MapDisplay, resolution: f64) -> f32 {
    let dpi = (resolution * f64::from(map_display.map_scale()) * 0.0254) as f32;
    if map_display.map_type() == MapType::Bitmap { dpi.min(map_display.dpi()) } else { dpi }
}

/// Creates the files of an event for Livelox (`PublishManager`).
pub struct ExportLivelox<'c> {
    controller: &'c ExportController,
    /// The settings, with the output directory filled in.
    settings: LiveloxCreationSettings,
    /// A full intensity copy of the map, without course, print area, crop or route choices, in CMYK.
    map_display: MapDisplay,
    pdf_writer: Arc<dyn PdfWriter>,
}

impl<'c> ExportLivelox<'c> {
    /// An exporter of the event of a controller, with its map.
    pub fn new(
        controller: &'c ExportController,
        mut settings: LiveloxCreationSettings,
        pdf_writer: Arc<dyn PdfWriter>,
    ) -> Result<ExportLivelox<'c>, ExportError> {
        controller.set_output_directory_livelox(&mut settings);
        let mut map_display = controller.map_display().clone_to_full_intensity();
        map_display.set_course(None).map_err(export_err)?;
        map_display.set_print_area(None);
        map_display.set_map_crop(None);
        map_display.set_map_crop_veiled(false);
        map_display.set_route_overlay(None);
        map_display.set_color_model(ColorModel::CMYK);
        Ok(ExportLivelox { controller, settings, map_display, pdf_writer })
    }

    /// The full path of the file with the base name and an extension.
    fn file(&self, extension: &str) -> String {
        let name = format!("{}.{extension}", self.settings.file_base_name);
        Path::new(&self.settings.output_directory).join(name).to_string_lossy().into_owned()
    }

    /// The PDF files of the courses, over no map (`CreateCourseImages`).
    fn course_pdf(&self) -> Result<CoursePdf<'c>, ExportError> {
        let settings = CoursePdfSettings {
            course_ids: self.controller.event_db().all_course_ids(),
            file_creation: PdfFileCreation::FilePerCourse,
            crop_large_print_area: true,
            print_map_exchanges_on_one_map: true,
            render_control_descriptions: false,
            show_progress_dialog: true,
            output_directory: self.settings.output_directory.clone(),
            file_prefix: Some(self.settings.file_base_name.clone()),
            ..CoursePdfSettings::default()
        };
        let mut map_display = self.map_display.clone_display();
        map_display.set_map_file(MapType::None, "").map_err(export_err)?;
        let appearance = self.controller.event_db().get_event().course_appearance.clone();
        Ok(CoursePdf::new(self.controller, map_display, settings, appearance, Arc::clone(&self.pdf_writer)))
    }

    /// All the files that [`ExportLivelox::create_files`] writes: the image, its world file when the map has real world
    /// coordinates, the XML and the PDF files.
    pub fn files_to_create(&self) -> Result<Vec<String>, ExportError> {
        let mut files = vec![self.file("png")];
        if CoordinateMapper::of_map_display(&self.map_display)?.is_some_and(|m| m.has_real_world_coords()) {
            files.push(self.file("pgw"));
        }
        files.push(self.file("xml"));
        files.extend(self.course_pdf()?.get_files_to_create()?.into_iter().map(|(file, _)| file));
        Ok(files)
    }

    /// Creates the files. `progress` is updated before the image, the XML and the PDF files; when it cancels, the files
    /// already made stay and the error is [`crate::export_driver::ExportErrorKind::Cancelled`].
    pub fn create_files(&self, progress: &mut dyn ProgressSink) -> Result<(), ExportError> {
        progress.show(true);
        let result = self.create_files_with_progress(progress);
        progress.end();
        result
    }

    fn create_files_with_progress(&self, progress: &mut dyn ProgressSink) -> Result<(), ExportError> {
        if self.map_display.map_type() == MapType::None || self.map_display.map_bounds().is_empty() {
            return Err(ExportError::new(misc_text::LIVELOX_NEEDS_MAP().to_string()));
        }
        let mut step = |file: &str, done: usize| {
            let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let cancelled = progress.update(&misc_text::CREATING_FILE().replace("{0}", &name), fraction(done, STEPS));
            if cancelled { Err(ExportError::cancelled()) } else { Ok(()) }
        };
        let mapper = CoordinateMapper::of_map_display(&self.map_display)?;

        let image = self.file("png");
        step(&image, 0)?;
        ExportBitmap::new(self.map_display.clone_display()).create_bitmap(
            &image,
            self.map_display.map_bounds(),
            GraphicsBitmapFormat::Png,
            image_dpi(&self.map_display, self.settings.resolution),
            mapper.as_ref(),
        )?;

        let xml = self.file("xml");
        step(&xml, 1)?;
        ExportXml::new(self.controller.event_db(), self.map_display.map_bounds(), mapper.as_ref())
            .write_xml(&xml, Version::V3)?;

        self.course_pdf()?.create_pdfs(&mut LastStep(progress))
    }
}

/// The progress of the PDF files as the last of the [`STEPS`] of the export, in the window already shown.
struct LastStep<'p>(&'p mut dyn ProgressSink);

impl ProgressSink for LastStep<'_> {
    fn show(&mut self, _known_duration: bool) {}

    fn update(&mut self, info: &str, fraction_done: f64) -> bool {
        let steps = STEPS as f64;
        self.0.update(info, (steps - 1.0 + fraction_done) / steps)
    }

    fn cancelled(&mut self) -> bool {
        self.0.cancelled()
    }

    fn end(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resolution_follows_the_scale() {
        assert_eq!(default_resolution(4000.0), 2.5);
        assert_eq!(default_resolution(5000.0), 2.5);
        assert_eq!(default_resolution(7500.0), 0.75);
        assert_eq!(default_resolution(15000.0), 0.75);
    }
}
