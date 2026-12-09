//! `CreatePdfCoursesDialogViewModel`: the courses and the files of the PDF export.

use super::PrintPreviewDialogViewModel;
use super::support::{CourseSelection, OutputChoice};
use crate::{SharedController, lock_controller};
use pp_core::course_pdf::{CoursePdfSettings, PdfFileCreation};
use pp_core::event_db::EventDB;
use pp_core::map_display::ColorModel;
use pp_core::recording_print_target::RecordingPrintTarget;
use pp_graphics::graphics_target::GraphicsBitmapLoader;
use std::sync::Arc;

/// `CreatePdfCoursesDialogViewModel`. The `EventDB` of C# is passed to the `settings` methods, the only ones
/// that read it.
#[derive(Clone)]
pub struct CreatePdfCoursesDialogViewModel {
    /// `Controller`, for the preview.
    pub controller: Option<SharedController>,
    /// `ShowMergeParts`.
    pub show_merge_parts: bool,
    /// `EnableChangeCropping`, true by default.
    pub enable_change_cropping: bool,
    /// The courses (`SelectedCourseDesignators`, `VariationChoicesPerCourse`).
    pub courses: CourseSelection,
    /// `MultiPageIndex`: 0 crop the large print area, 1 several pages.
    pub multi_page_index: i32,
    /// `PrintBaseMapIndex`.
    pub print_base_map_index: i32,
    /// `ColorModelIndex`.
    pub color_model_index: i32,
    /// `MergeParts`.
    pub merge_parts: bool,
    /// `FileFormatIndex`: the number of `PdfFileCreation`.
    pub file_format_index: i32,
    /// `FilePrefix`.
    pub file_prefix: String,
    /// The folder (`UseFileDirectory` and the others).
    pub output: OutputChoice,
    /// `RenderControlDescriptions`, true by default.
    pub render_control_descriptions: bool,
    /// `ShowProgressDialog`, true by default.
    pub show_progress_dialog: bool,
}

impl Default for CreatePdfCoursesDialogViewModel {
    fn default() -> Self {
        CreatePdfCoursesDialogViewModel {
            controller: None,
            show_merge_parts: false,
            enable_change_cropping: true,
            courses: CourseSelection::default(),
            multi_page_index: 0,
            print_base_map_index: 0,
            color_model_index: 0,
            merge_parts: false,
            file_format_index: 0,
            file_prefix: String::new(),
            output: OutputChoice::default(),
            render_control_descriptions: true,
            show_progress_dialog: true,
        }
    }
}

/// `(PdfFileCreation)index`: the enumeration is `SingleFile`, `FilePerCourse`, `FilePerCoursePart`; a number
/// outside it (an undefined value in C#) is taken as the default, one file per course.
fn file_creation_of(index: i32) -> PdfFileCreation {
    match index {
        0 => PdfFileCreation::SingleFile,
        2 => PdfFileCreation::FilePerCoursePart,
        _ => PdfFileCreation::FilePerCourse,
    }
}

impl CreatePdfCoursesDialogViewModel {
    /// `IsOtherDirectoryVisible`.
    pub fn is_other_directory_visible(&self) -> bool {
        self.output.is_other_directory_visible()
    }

    /// `IsPreviewVisible`.
    pub fn is_preview_visible(&self) -> bool {
        self.controller.is_some()
    }

    /// `Settings` (getter). As in C#, the index of the color model is cast directly to `ColorModel` (0 is RGB).
    pub fn settings(&self, event_db: &EventDB) -> CoursePdfSettings {
        CoursePdfSettings {
            course_ids: self.courses.course_ids(),
            all_courses: self.courses.all_courses(event_db),
            dont_print_base_map: self.print_base_map_index == 1,
            crop_large_print_area: self.multi_page_index == 0,
            print_map_exchanges_on_one_map: self.merge_parts,
            color_model: if self.color_model_index == 0 { ColorModel::RGB } else { ColorModel::CMYK },
            file_creation: file_creation_of(self.file_format_index),
            render_control_descriptions: self.render_control_descriptions,
            show_progress_dialog: self.show_progress_dialog,
            map_directory: self.output.use_map_directory,
            file_directory: self.output.use_file_directory,
            output_directory: self.output.output_directory.clone(),
            file_prefix: Some(self.file_prefix.clone()),
            variation_choices_per_course: self.courses.variation_choices.clone(),
        }
    }

    /// `Settings` (setter). As in C#, the index of the color model is the number of the model minus 1, limited to
    /// 0 and 1 (so CMYK gives 0, which the getter reads as RGB).
    pub fn set_settings(&mut self, event_db: &EventDB, value: &CoursePdfSettings) {
        self.courses.set(event_db, value.all_courses, &value.course_ids, &value.variation_choices_per_course);
        self.print_base_map_index = i32::from(value.dont_print_base_map);
        self.multi_page_index = if value.crop_large_print_area { 0 } else { 1 };
        self.merge_parts = value.print_map_exchanges_on_one_map;
        let model_number = i32::from(value.color_model == ColorModel::CMYK);
        self.color_model_index = (model_number - 1).clamp(0, 1);
        self.file_format_index = match value.file_creation {
            PdfFileCreation::SingleFile => 0,
            PdfFileCreation::FilePerCourse => 1,
            PdfFileCreation::FilePerCoursePart => 2,
        };
        self.render_control_descriptions = value.render_control_descriptions;
        self.show_progress_dialog = value.show_progress_dialog;
        self.output.set(value.map_directory, value.file_directory, &value.output_directory);
        self.file_prefix = value.file_prefix.clone().unwrap_or_default();
    }

    /// `CanPreview`.
    pub fn can_preview(&self) -> bool {
        self.controller.is_some()
    }

    /// `PreviewCommand`, first half: draws the pages of the PDF files on a recording target and returns the view
    /// model of the preview dialog. It locks the controller, so it is run by an event of the interface and not
    /// inside `show_dialog` or `close`. `None` when there is no controller or the printing failed.
    pub fn begin_preview(&self, bitmap_loader: Arc<dyn GraphicsBitmapLoader>) -> Option<PrintPreviewDialogViewModel> {
        let shared = self.controller.as_ref()?;
        let mut target = RecordingPrintTarget::with_pdf_dpi(bitmap_loader);
        {
            let mut controller = lock_controller(shared);
            let mut settings = self.settings(controller.event_db());
            if !controller.print_course_pdf_pages(&mut target, &mut settings, false) {
                return None;
            }
        }
        let mut preview = PrintPreviewDialogViewModel::new();
        preview.set_print_target(Some(target));
        Some(preview)
    }
}
