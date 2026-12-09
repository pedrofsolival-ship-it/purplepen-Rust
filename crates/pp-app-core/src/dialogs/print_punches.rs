//! `PrintPunchesDialogViewModel`: the courses whose punch cards are printed, the paper and the layout of the cards.

use super::support::{
    CourseSelection, SharedDocumentPrinting, can_change_printer, change_printer, is_metric, margins_display,
    orientation_display, paper_size_display, printer_name_display,
};
use super::{PageSetupDialogViewModel, PrintPreviewDialogViewModel, PunchCardLayoutDialogViewModel, decimal_from_f32};
use crate::{SharedController, lock_controller};
use pp_core::event_db::{EventDB, PunchcardFormat};
use pp_core::printing_abstractions::PrintingPaperSizeWithMargins;
use pp_core::punch_printing::CorePunchPrintSettings;
use pp_core::recording_print_target::RecordingPrintTarget;
use pp_graphics::graphics_target::GraphicsBitmapLoader;
use std::sync::Arc;

/// `PrintPunchesDialogViewModel`. The `EventDB` of C# is passed to the `settings` methods, the only ones that
/// read it; the `decimal` properties are `f64`. The `PunchcardFormat` is a plain value (the clone of the C#
/// setter is the copy of a Rust value).
#[derive(Clone)]
pub struct PrintPunchesDialogViewModel {
    /// `Controller`, for the preview.
    pub controller: Option<SharedController>,
    /// `IsPdfCreation`.
    pub is_pdf_creation: bool,
    /// `DocumentPrinting`.
    pub document_printing: Option<SharedDocumentPrinting>,
    /// `PaperSizeWithMargins`.
    pub paper_size_with_margins: Option<PrintingPaperSizeWithMargins>,
    /// `PunchcardFormat`.
    pub punchcard_format: Option<PunchcardFormat>,
    /// The courses (`SelectedCourseDesignators`, `VariationChoicesPerCourse`).
    pub courses: CourseSelection,
    /// `Count`.
    pub count: f64,
    /// `BoxSize`.
    pub box_size: f64,
    /// The culture of the distances in the texts of the paper (`Util.GetDistanceText`); en-US by default.
    pub culture: String,
}

impl Default for PrintPunchesDialogViewModel {
    fn default() -> Self {
        PrintPunchesDialogViewModel {
            controller: None,
            is_pdf_creation: false,
            document_printing: None,
            paper_size_with_margins: None,
            punchcard_format: None,
            courses: CourseSelection::default(),
            count: 1.0,
            box_size: 18.0,
            culture: "en-US".to_string(),
        }
    }
}

impl PrintPunchesDialogViewModel {
    /// `IsPrinterVisible`.
    pub fn is_printer_visible(&self) -> bool {
        !self.is_pdf_creation && self.can_change_printer()
    }

    /// `HelpTopic`.
    pub fn help_topic(&self) -> &'static str {
        if self.is_pdf_creation { "FileCreatePdfPunchCards.htm" } else { "FilePrintPunchCards.htm" }
    }

    /// `IsPreviewVisible`.
    pub fn is_preview_visible(&self) -> bool {
        self.controller.is_some()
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
    pub fn settings(&self, event_db: &EventDB) -> CorePunchPrintSettings {
        CorePunchPrintSettings {
            course_ids: self.courses.course_ids(),
            all_courses: self.courses.all_courses(event_db),
            variation_choices_per_course: self.courses.variation_choices.clone(),
            count: self.count as i32,
            box_size: self.box_size as f32,
        }
    }

    /// `Settings` (setter).
    pub fn set_settings(&mut self, event_db: &EventDB, value: &CorePunchPrintSettings) {
        self.courses.set(event_db, value.all_courses, &value.course_ids, &value.variation_choices_per_course);
        self.count = f64::from(value.count);
        self.box_size = decimal_from_f32(value.box_size);
    }

    /// `ChangeMarginsCommand`, first half: the view model of the page setup dialog, set from the paper and the
    /// margins; `None` when there are none. The interface shows it.
    pub fn begin_change_margins(&self) -> Option<PageSetupDialogViewModel> {
        let paper = self.paper_size_with_margins.as_ref()?;
        let mut page_setup = PageSetupDialogViewModel::default();
        page_setup.set_paper_size_with_margins(paper);
        Some(page_setup)
    }

    /// `ChangeMarginsCommand`, second half.
    pub fn end_change_margins(&mut self, page_setup: &PageSetupDialogViewModel) {
        self.paper_size_with_margins = Some(page_setup.paper_size_with_margins());
    }

    /// `ShowPunchCardLayoutCommand`, first half: the view model of the layout dialog, set from the format.
    pub fn begin_show_punch_card_layout(&self) -> PunchCardLayoutDialogViewModel {
        let mut layout = PunchCardLayoutDialogViewModel::default();
        if let Some(format) = &self.punchcard_format {
            layout.set_punchcard_format(format);
        }
        layout
    }

    /// `ShowPunchCardLayoutCommand`, second half.
    pub fn end_show_punch_card_layout(&mut self, layout: &PunchCardLayoutDialogViewModel) {
        self.punchcard_format = Some(layout.punchcard_format());
    }

    /// `CanPreview`.
    pub fn can_preview(&self) -> bool {
        self.controller.is_some()
    }

    /// `PreviewCommand`, first half: prints the punch cards on a recording target and returns the view model of
    /// the preview dialog. It locks the controller, so it is run by an event of the interface and not inside
    /// `show_dialog` or `close`. `None` when there is no controller or paper, or the printing failed.
    pub fn begin_preview(&self, bitmap_loader: Arc<dyn GraphicsBitmapLoader>) -> Option<PrintPreviewDialogViewModel> {
        let shared = self.controller.as_ref()?;
        let paper = self.paper_size_with_margins.as_ref()?;
        let mut target = RecordingPrintTarget::with_pdf_dpi(bitmap_loader);
        {
            let mut controller = lock_controller(shared);
            let settings = self.settings(controller.event_db());
            if !controller.print_punches(&mut target, &settings, paper, self.punchcard_format.clone()) {
                return None;
            }
        }
        let mut preview = PrintPreviewDialogViewModel::new();
        preview.set_print_target(Some(target));
        Some(preview)
    }
}
