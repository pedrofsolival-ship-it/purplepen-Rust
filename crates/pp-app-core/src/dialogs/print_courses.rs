//! `PrintCoursesDialogViewModel`: the courses to print and the options of the printing.

use super::PrintPreviewDialogViewModel;
use super::support::{CourseSelection, SharedDocumentPrinting};
use super::support::{can_change_printer, change_printer, printer_name_display};
use crate::{SharedController, lock_controller};
use pp_core::course_printing::CoursePrintSettings;
use pp_core::event_db::EventDB;
use pp_core::map_display::ColorModel;
use pp_core::recording_print_target::RecordingPrintTarget;
use pp_graphics::graphics_target::GraphicsBitmapLoader;
use std::sync::Arc;

/// `PrintCoursesDialogViewModel`. The `EventDB` of C# is passed to [`PrintCoursesDialogViewModel::settings`]
/// and [`PrintCoursesDialogViewModel::set_settings`], the only members that read it.
#[derive(Clone)]
pub struct PrintCoursesDialogViewModel {
    /// `Controller`, for the preview.
    pub controller: Option<SharedController>,
    /// `DocumentPrinting`.
    pub document_printing: Option<SharedDocumentPrinting>,
    /// `ShowMergeParts`.
    pub show_merge_parts: bool,
    /// The courses (`SelectedCourseDesignators`, `VariationChoicesPerCourse`).
    pub courses: CourseSelection,
    /// `Copies`.
    pub copies: i32,
    /// `PausePrinting`.
    pub pause_printing: bool,
    /// `MultiPageIndex`: 0 crop the large print area, 1 print several pages.
    pub multi_page_index: i32,
    /// `ColorModelIndex`.
    pub color_model_index: i32,
    /// `MergeParts`.
    pub merge_parts: bool,
}

impl Default for PrintCoursesDialogViewModel {
    fn default() -> Self {
        PrintCoursesDialogViewModel {
            controller: None,
            document_printing: None,
            show_merge_parts: false,
            courses: CourseSelection::default(),
            copies: 1,
            pause_printing: false,
            multi_page_index: 0,
            color_model_index: 0,
            merge_parts: false,
        }
    }
}

impl PrintCoursesDialogViewModel {
    /// `IsPrinterVisible`.
    pub fn is_printer_visible(&self) -> bool {
        self.can_change_printer()
    }

    /// `IsPreviewVisible`.
    pub fn is_preview_visible(&self) -> bool {
        self.controller.is_some()
    }

    /// `PrinterNameDisplay`.
    pub fn printer_name_display(&self) -> String {
        printer_name_display(self.document_printing.as_ref())
    }

    /// `CanChangePrinter`.
    pub fn can_change_printer(&self) -> bool {
        can_change_printer(self.document_printing.as_ref())
    }

    /// `ChangePrinterCommand`: true when the user changed the printer (`PrinterNameDisplay` changed).
    pub fn change_printer(&self) -> pp_core::printing_abstractions::PrintResult<bool> {
        change_printer(self.document_printing.as_ref())
    }

    /// `Settings` (getter).
    pub fn settings(&self, event_db: &EventDB) -> CoursePrintSettings {
        CoursePrintSettings {
            course_ids: self.courses.course_ids(),
            all_courses: self.courses.all_courses(event_db),
            variation_choices_per_course: self.courses.variation_choices.clone(),
            count: self.copies.max(1),
            pause_after_course_or_part: self.pause_printing,
            crop_large_print_area: self.multi_page_index == 0,
            print_map_exchanges_on_one_map: self.merge_parts,
            printing_color_model: if self.color_model_index == 0 { ColorModel::RGB } else { ColorModel::CMYK },
        }
    }

    /// `Settings` (setter).
    pub fn set_settings(&mut self, event_db: &EventDB, value: &CoursePrintSettings) {
        self.courses.set(event_db, value.all_courses, &value.course_ids, &value.variation_choices_per_course);
        self.copies = value.count.max(1);
        self.pause_printing = value.pause_after_course_or_part;
        self.multi_page_index = if value.crop_large_print_area { 0 } else { 1 };
        self.merge_parts = value.print_map_exchanges_on_one_map;
        self.color_model_index = i32::from(value.printing_color_model == ColorModel::CMYK);
    }

    /// `CanPreview`.
    pub fn can_preview(&self) -> bool {
        self.controller.is_some()
    }

    /// `PreviewCommand`, first half: prints one copy of the courses on a recording target and returns the view
    /// model of the preview dialog, which the interface shows (the second half, `ShowDialogAsync`). It locks the
    /// controller, so it is run by an event of the interface and not inside `show_dialog` or `close`. `None`
    /// when there is no controller or the printing failed.
    pub fn begin_preview(&self, bitmap_loader: Arc<dyn GraphicsBitmapLoader>) -> Option<PrintPreviewDialogViewModel> {
        let shared = self.controller.as_ref()?;
        let mut target = RecordingPrintTarget::with_pdf_dpi(bitmap_loader);
        {
            let mut controller = lock_controller(shared);
            let mut settings = self.settings(controller.event_db());
            settings.count = 1;
            if !controller.print_courses(&mut target, &settings) {
                return None;
            }
        }
        let mut preview = PrintPreviewDialogViewModel::new();
        preview.set_print_target(Some(target));
        Some(preview)
    }
}
