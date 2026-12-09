//! `PrintDescriptionsDialogViewModel`: the courses whose descriptions are printed, the paper and the kind of
//! description.

use super::support::{
    CourseSelection, SharedDocumentPrinting, can_change_printer, change_printer, is_metric, margins_display,
    orientation_display, paper_size_display, printer_name_display,
};
use super::{PageSetupDialogViewModel, PrintPreviewDialogViewModel, decimal_from_f32};
use crate::{SharedController, lock_controller};
use pp_core::core_rectangle_printing::CorePrintingCountKind;
use pp_core::description_printing::DescriptionPrintSettings;
use pp_core::event_db::DescriptionKind;
use pp_core::event_db::EventDB;
use pp_core::printing_abstractions::PrintingPaperSizeWithMargins;
use pp_core::recording_print_target::RecordingPrintTarget;
use pp_graphics::graphics_target::GraphicsBitmapLoader;
use std::sync::Arc;

/// `PrintDescriptionsDialogViewModel`. The `EventDB` of C# is passed to the `settings` methods, the only ones
/// that read it; the `decimal` properties are `f64`.
#[derive(Clone)]
pub struct PrintDescriptionsDialogViewModel {
    /// `Controller`, for the preview.
    pub controller: Option<SharedController>,
    /// `IsPdfCreation`.
    pub is_pdf_creation: bool,
    /// `DocumentPrinting`.
    pub document_printing: Option<SharedDocumentPrinting>,
    /// `PaperSizeWithMargins`.
    pub paper_size_with_margins: Option<PrintingPaperSizeWithMargins>,
    /// The courses (`SelectedCourseDesignators`, `VariationChoicesPerCourse`).
    pub courses: CourseSelection,
    /// `CopiesIndex`: 0 one description, 1 one page, 2 a number of descriptions.
    pub copies_index: i32,
    /// `DescriptionCount`.
    pub description_count: f64,
    /// `BoxSize`.
    pub box_size: f64,
    /// `DescriptionKindIndex`: 0 the default of the course, 1 symbols, 2 text, 3 symbols and text.
    pub description_kind_index: i32,
    /// The culture of the distances in the texts of the paper (`Util.GetDistanceText`); en-US by default.
    pub culture: String,
}

impl Default for PrintDescriptionsDialogViewModel {
    fn default() -> Self {
        PrintDescriptionsDialogViewModel {
            controller: None,
            is_pdf_creation: false,
            document_printing: None,
            paper_size_with_margins: None,
            courses: CourseSelection::default(),
            copies_index: 0,
            description_count: 1.0,
            box_size: 6.0,
            description_kind_index: 0,
            culture: "en-US".to_string(),
        }
    }
}

impl PrintDescriptionsDialogViewModel {
    /// `IsPrinterVisible`.
    pub fn is_printer_visible(&self) -> bool {
        !self.is_pdf_creation && self.can_change_printer()
    }

    /// `HelpTopic`.
    pub fn help_topic(&self) -> &'static str {
        if self.is_pdf_creation { "FileCreatePdfDescriptions.htm" } else { "FilePrintDescriptions.htm" }
    }

    /// `IsPreviewVisible`.
    pub fn is_preview_visible(&self) -> bool {
        self.controller.is_some()
    }

    /// `IsDescriptionCountEnabled`.
    pub fn is_description_count_enabled(&self) -> bool {
        self.copies_index == 2
    }

    /// `PrinterNameDisplay`.
    pub fn printer_name_display(&self) -> String {
        printer_name_display(self.document_printing.as_ref())
    }

    /// `PaperSizeDisplay`.
    pub fn paper_size_display(&self) -> String {
        paper_size_display(self.paper_size_with_margins.as_ref(), is_metric(&self.culture))
    }

    /// `OrientationDisplay`.
    pub fn orientation_display(&self) -> String {
        orientation_display(self.paper_size_with_margins.as_ref())
    }

    /// `MarginsDisplay`.
    pub fn margins_display(&self) -> String {
        margins_display(self.paper_size_with_margins.as_ref(), is_metric(&self.culture))
    }

    /// `CanChangePrinter`.
    pub fn can_change_printer(&self) -> bool {
        can_change_printer(self.document_printing.as_ref())
    }

    /// `ChangePrinterCommand`: true when the user changed the printer.
    pub fn change_printer(&self) -> pp_core::printing_abstractions::PrintResult<bool> {
        change_printer(self.document_printing.as_ref())
    }

    /// `Settings` (getter).
    pub fn settings(&self, event_db: &EventDB) -> DescriptionPrintSettings {
        let count_kind = match self.copies_index {
            1 => CorePrintingCountKind::OnePage,
            2 => CorePrintingCountKind::DescriptionCount,
            _ => CorePrintingCountKind::OneDescription,
        };
        let desc_kind = match self.description_kind_index {
            2 => DescriptionKind::Text,
            3 => DescriptionKind::SymbolsAndText,
            _ => DescriptionKind::Symbols,
        };
        DescriptionPrintSettings {
            course_ids: self.courses.course_ids(),
            all_courses: self.courses.all_courses(event_db),
            variation_choices_per_course: self.courses.variation_choices.clone(),
            count_kind,
            count: self.description_count as i32,
            box_size: self.box_size as f32,
            use_course_default: self.description_kind_index == 0,
            desc_kind,
        }
    }

    /// `Settings` (setter).
    pub fn set_settings(&mut self, event_db: &EventDB, value: &DescriptionPrintSettings) {
        self.courses.set(event_db, value.all_courses, &value.course_ids, &value.variation_choices_per_course);
        self.copies_index = match value.count_kind {
            CorePrintingCountKind::OnePage => 1,
            CorePrintingCountKind::DescriptionCount => 2,
            _ => 0,
        };
        self.description_count = f64::from(value.count);
        self.box_size = decimal_from_f32(value.box_size);
        self.description_kind_index = if value.use_course_default {
            0
        } else {
            match value.desc_kind {
                DescriptionKind::Text => 2,
                DescriptionKind::SymbolsAndText => 3,
                _ => 1, // Symbols
            }
        };
    }

    /// `ChangeMarginsCommand`, first half: the view model of the page setup dialog, set from the paper and the
    /// margins; `None` when there are none. The interface shows it.
    pub fn begin_change_margins(&self) -> Option<PageSetupDialogViewModel> {
        let paper = self.paper_size_with_margins.as_ref()?;
        let mut page_setup = PageSetupDialogViewModel::default();
        page_setup.set_paper_size_with_margins(paper);
        Some(page_setup)
    }

    /// `ChangeMarginsCommand`, second half: takes the paper and the margins of the page setup dialog that the
    /// user accepted.
    pub fn end_change_margins(&mut self, page_setup: &PageSetupDialogViewModel) {
        self.paper_size_with_margins = Some(page_setup.paper_size_with_margins());
    }

    /// `CanPreview`.
    pub fn can_preview(&self) -> bool {
        self.controller.is_some()
    }

    /// `PreviewCommand`, first half: prints the descriptions on a recording target and returns the view model of
    /// the preview dialog. It locks the controller, so it is run by an event of the interface and not inside
    /// `show_dialog` or `close`. `None` when there is no controller or paper, or the printing failed.
    pub fn begin_preview(&self, bitmap_loader: Arc<dyn GraphicsBitmapLoader>) -> Option<PrintPreviewDialogViewModel> {
        let shared = self.controller.as_ref()?;
        let paper = self.paper_size_with_margins.as_ref()?;
        let mut target = RecordingPrintTarget::with_pdf_dpi(bitmap_loader);
        {
            let mut controller = lock_controller(shared);
            let settings = self.settings(controller.event_db());
            if !controller.print_descriptions(&mut target, &settings, paper) {
                return None;
            }
        }
        let mut preview = PrintPreviewDialogViewModel::new();
        preview.set_print_target(Some(target));
        Some(preview)
    }
}
