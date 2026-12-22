//! The small part of `Controller.cs` that the exports of batch 16c and their tests use (phase 3, batch 16c): an
//! event loaded with its map ([`ExportController`]), the course appearance, the print area of a course, and the
//! creation of bitmap, OCAD, KML and GPX files with the error messages of `HandleExceptions`.
//!
//! The rest of the controller (the user interface, modes, selection, printing, undo commands of the editor) is
//! not ported here. Each method names the `Controller` member it mirrors.
//!
//! Deviations from the C# code:
//! - the controller is not tied to a user interface: an operation that C# reports with `PostDelayedErrorMessage`
//!   (and returns `false`) returns an [`ExportError`] whose message is the text of the C# message box
//!   (`string.Format(message, fillIns) + "\r\n\r\n" + e.Message`);
//! - loading does not ask the user for a missing map (`FindMissingMapFile`): a map file found under the same name
//!   in the directory of the event file is used (phase 4, batch 4.5), else the map is missing and gives no map, as
//!   `NewMapFileLoaded(false)`;
//! - loading does not update the stored rectangles of the automatic print areas (`UpdateAutomaticPrintAreas`,
//!   for backward compatibility of saved files): the exports compute the automatic print areas anyway;
//! - the user settings (last loaded file) are not ported;
//! - phase 4, batch 4.1: the printing of descriptions, punch cards and courses onto a printing target
//!   (`PrintDescriptions`, `PrintPunches`, `PrintCourses`) returns the message box of `HandleExceptions` as an
//!   [`ExportError`] (C#: `false` and the message box); printing to the printer of the platform
//!   (`PrintToPrinterAsync`) is phase 5;
//! - phase 4, batch 4.3: `CreateDescriptionsPdf` and `CreatePunchesPdf` take the PDF back end as an argument
//!   (C#: `Services.PdfWriter`);
//! - phase 4, batch 4.5: `CreateCoursePdfs`, `PrintCoursePdfPages` and `OverwritingPdfFiles` take the PDF back end
//!   as an argument too.

use crate::bitmap_creation::{BitmapCreation, BitmapCreationSettings};
use crate::change_event;
use crate::core_map_util::MapFileValidator;
use crate::course_formatter::{CourseFormatterContext, format_course_to_layout};
use crate::course_layout::CourseLayout;
use crate::course_obj::CourseLayer;
use crate::course_pdf::{CoursePdf, CoursePdfSettings};
use crate::course_printing::{CoursePrintSettings, CoursePrinting};
use crate::course_view::CourseView;
use crate::description_printing::{DescriptionPrintSettings, DescriptionPrinting};
use crate::description_renderer::SymbolDBDescriptionSource;
use crate::dialog_settings::LiveloxCreationSettings;
use crate::event_db::PunchcardFormat;
use crate::event_db::{CourseAppearance, CourseDesignator, EventDB, MapType, PrintArea, PurpleColorBlend};
use crate::export_kml::{ExportKml, ExportKmlSettings};
use crate::export_livelox::ExportLivelox;
use crate::geometry::{RectangleF, SizeF, rect_center, rectangle_from_center_size};
use crate::gpx_file::{CoordinateMapper, GpxCreationSettings, GpxFile};
use crate::map_display::{MapDisplay, MapServices};
use crate::misc_text;
use crate::ocad_creation::{OcadCreation, OcadCreationSettings};
use crate::pdf_print_target::PdfPrintTarget;
use crate::print_manager::PrintManager;
use crate::printing_abstractions::{
    PrintingMarginSize, PrintingPaperSizeWithMargins, PrintingTarget, printing_standards,
};
use crate::progress::ProgressSink;
use crate::punch_printing::{CorePunchPrintSettings, PunchPrinting};
use crate::query_event;
use crate::symbol_db::SymbolDB;
use crate::undo::UndoMgr;
use crate::util;
use pp_graphics::pdf_writer::PdfWriter;
use pp_map::map::{MapProjectionType, RealWorldCoords};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

/// What kind of error an [`ExportError`] is (batch 5.6, finding I6: the interface tells a cancelling from a
/// failure).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportErrorKind {
    /// Any failure (the C# exceptions without a kind of their own).
    Failed,
    /// The user cancelled the operation (`MiscText.CancelledByUser`).
    Cancelled,
    /// A file could not be read or written (`IOException`), with the kind of the system error: for example a file
    /// locked by another program.
    File(std::io::ErrorKind),
    /// The printer cannot be used (`InvalidPrinterException`), for example a printer that does not exist.
    InvalidPrinter,
}

/// The error of an export: its kind and the message of the C# exception, or of the message box of
/// `HandleExceptions` (whose wrapping keeps the kind).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportError {
    /// The kind of the error.
    pub kind: ExportErrorKind,
    /// The message.
    pub message: String,
}

impl ExportError {
    /// A failure with its message ([`ExportErrorKind::Failed`]).
    pub fn new(message: impl Into<String>) -> ExportError {
        ExportError { kind: ExportErrorKind::Failed, message: message.into() }
    }

    /// The error of a cancelled operation (`throw new Exception(MiscText.CancelledByUser)`).
    pub fn cancelled() -> ExportError {
        ExportError { kind: ExportErrorKind::Cancelled, message: misc_text::CANCELLED_BY_USER().to_string() }
    }

    /// The error of a file, with the kind of the system error.
    pub fn file(e: &std::io::Error) -> ExportError {
        ExportError { kind: ExportErrorKind::File(e.kind()), message: e.to_string() }
    }

    /// The message (the text of the C# message box).
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The user cancelled the operation.
    pub fn is_cancelled(&self) -> bool {
        self.kind == ExportErrorKind::Cancelled
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ExportError {}

impl From<pp_graphics::graphics_target::GraphicsError> for ExportError {
    /// Keeps the kind of a cancelled drawing and of a file error.
    fn from(e: pp_graphics::graphics_target::GraphicsError) -> ExportError {
        use pp_graphics::graphics_target::GraphicsError;
        match &e {
            GraphicsError::Canceled => ExportError::cancelled(),
            GraphicsError::Io(kind, message) => {
                ExportError { kind: ExportErrorKind::File(*kind), message: message.clone() }
            }
            _ => ExportError::new(e.to_string()),
        }
    }
}

impl From<crate::printing_abstractions::PrintingError> for ExportError {
    /// Keeps the kind of a cancelled printing, of an invalid printer and of a file error.
    fn from(e: crate::printing_abstractions::PrintingError) -> ExportError {
        use crate::printing_abstractions::PrintingError;
        match e {
            PrintingError::Cancelled => ExportError::cancelled(),
            PrintingError::InvalidPrinter(message) => ExportError { kind: ExportErrorKind::InvalidPrinter, message },
            PrintingError::Graphics(g) => ExportError::from(g),
            other => ExportError::new(other.to_string()),
        }
    }
}

/// Converts any error to an [`ExportError`] with its message.
pub(crate) fn export_err<E: fmt::Display>(e: E) -> ExportError {
    ExportError::new(e.to_string())
}

/// The message of `HandleExceptions(operation, message, fillIns)`: the message with its fill-in, two line breaks
/// and the message of the error; the kind of the error is kept.
fn handle_exceptions(message: &str, fill_in: Option<&str>, e: &ExportError) -> ExportError {
    let message = match fill_in {
        Some(fill_in) => message.replace("{0}", fill_in),
        None => message.to_string(),
    };
    ExportError { kind: e.kind, message: format!("{message}\r\n\r\n{}", e.message) }
}

/// The directory of a path (`Path.GetDirectoryName`), empty when there is none.
fn directory_name(path: Option<&str>) -> String {
    path.and_then(|p| Path::new(p).parent()).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
}

/// An event with its map display and symbol database: the state of `Controller` that the exports read.
pub struct ExportController {
    /// The back end services of the map display and the formatter.
    services: MapServices,
    /// The culture of the default page sizes (the thread culture of C#).
    culture: String,
    /// The event (`eventDB`).
    event_db: EventDB,
    /// The description blocks of the symbol database of the event's standard (`symbolDB`).
    descriptions: SymbolDBDescriptionSource,
    /// The map display (`mapDisplay`).
    map_display: MapDisplay,
    /// The full path of the event file (`fileName`).
    file_name: Option<String>,
    /// The map file that could not be loaded (`mapCantLoad`).
    map_cant_load: Option<String>,
}

impl ExportController {
    /// A controller with no event loaded (`new Controller(ui)`): the symbol database of the embedded
    /// `symbols.xml` and an empty map display.
    pub fn new(services: MapServices, culture: &str) -> Result<ExportController, ExportError> {
        let symbol_db = SymbolDB::from_embedded("2004").map_err(export_err)?;
        let descriptions = SymbolDBDescriptionSource::new(
            Arc::new(symbol_db),
            services.text_metrics.clone(),
            Some(services.bitmap_graphics_target_provider.clone()),
        );
        Ok(ExportController {
            map_display: MapDisplay::new(services.clone()),
            services,
            culture: culture.to_string(),
            event_db: EventDB::new(UndoMgr::new(100)),
            descriptions,
            file_name: None,
            map_cant_load: None,
        })
    }

    /// The event (`GetEventDB`).
    pub fn event_db(&self) -> &EventDB {
        &self.event_db
    }

    /// The event, for changes.
    pub fn event_db_mut(&mut self) -> &mut EventDB {
        &mut self.event_db
    }

    /// The map display (`MapDisplay`).
    pub fn map_display(&self) -> &MapDisplay {
        &self.map_display
    }

    /// The map display, for changes (for example `MapDisplay.LowerPurpleMapLayer` set by the tests).
    pub fn map_display_mut(&mut self) -> &mut MapDisplay {
        &mut self.map_display
    }

    /// The symbol database (`symbolDB`).
    pub fn symbol_db(&self) -> &Arc<SymbolDB> {
        self.descriptions.symbol_db()
    }

    /// The full path of the event file (`FileName`).
    pub fn file_name(&self) -> Option<&str> {
        self.file_name.as_deref()
    }

    /// The services of the formatter: the text metrics and bitmap loader of the map services, and the description
    /// blocks of the symbol database (the `symbolDB` argument of `CourseFormatter.FormatCourseToLayout`).
    pub fn formatter_context(&self) -> CourseFormatterContext<'_> {
        CourseFormatterContext {
            text_metrics: self.services.text_metrics.clone(),
            bitmap_loader: Some(self.services.bitmap_loader.clone()),
            descriptions: Some(&self.descriptions),
        }
    }

    /// Loads an event file, then its map (`LoadInitialFile`). The error is the message box of C#.
    pub fn load_initial_file(&mut self, file_name: &str) -> Result<(), ExportError> {
        let validator = MapFileValidator::new(self.services.clone());
        self.event_db
            .load_and_validate(file_name, &self.culture, &validator)
            .map_err(|e| handle_exceptions(misc_text::CANNOT_LOAD_FILE(), Some(file_name), &export_err(e)))?;

        self.file_name = Some(util::get_full_path(file_name));
        self.event_db.undo_mgr_mut().mark_clean().map_err(export_err)?;
        self.set_symbol_db_standard()?;

        // NewMapFileLoadedWithMissingMapUI: if the map file can't be found, try to recover.
        if self.map_type() != MapType::None
            && let Some(map_file_name) = self.map_file_name()
            && !Path::new(&map_file_name).is_file()
            && self.find_missing_map_file(&map_file_name)?
        {
            return Ok(()); // find_missing_map_file loaded the map file found.
        }
        self.new_map_file_loaded()
    }

    /// The first, silent part of `FindMissingMapFile`: a map file that does not exist is looked for in the
    /// directory of the event file, under the same name; when it is there, the event uses it (`ChangeMapFile`,
    /// which loads the map). True when the map file was found. The rest of the C# method (telling the user and
    /// asking for the file) is user interface and is not ported: the map is then missing.
    fn find_missing_map_file(&mut self, missing_map_file: &str) -> Result<bool, ExportError> {
        // Try the file name in the same directory as the purple pen event file.
        let directory = Path::new(self.file_name.as_deref().unwrap_or("."))
            .parent()
            .map_or_else(|| Path::new(".").to_path_buf(), Path::to_path_buf);
        let Some(file_name) = Path::new(missing_map_file).file_name() else { return Ok(false) };
        let local_map_file = directory.join(file_name);

        if local_map_file.is_file() {
            // Success. Found the file in the local directory.
            let ev = self.event_db.get_event();
            let (map_type, map_scale) = (ev.map_type, ev.map_scale);
            let dpi = if map_type == MapType::Bitmap { self.map_dpi()? } else { 0.0 };
            self.change_map_file(map_type, &local_map_file.to_string_lossy(), map_scale, dpi)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Changes the map file of the event, as one undo command, then loads it (`ChangeMapFile`). Only OCAD maps
    /// support the upper and lower purple blending, which becomes plain blending for other maps.
    pub fn change_map_file(
        &mut self,
        map_type: MapType,
        map_file_name: &str,
        scale: f32,
        dpi: f32,
    ) -> Result<(), ExportError> {
        self.event_db.undo_mgr_mut().begin_command(792, "Change Map File").map_err(export_err)?;

        let mut ev = (*self.event_db.get_event()).clone();
        ev.map_file_name = Some(map_file_name.to_string());
        ev.map_type = map_type;
        ev.map_scale = scale;
        ev.map_dpi = dpi;
        ev.ignore_missing_fonts = false; // don't ignore missing fonts on first load of map.

        // Only OCAD/OOM maps support upper/lower purple blending style.
        if map_type != MapType::OCAD && ev.course_appearance.purple_color_blend == PurpleColorBlend::UpperLowerPurple {
            ev.course_appearance.purple_color_blend = PurpleColorBlend::Blend;
        }

        let result = self.event_db.change_event(&ev).map_err(export_err);
        self.event_db.undo_mgr_mut().end_command(792).map_err(export_err)?;
        result?;

        self.new_map_file_loaded()
    }
    /// `symbolDB.Standard = eventDB.GetEvent().descriptionStandard`: the description blocks use the symbols of the
    /// standard of the event.
    fn set_symbol_db_standard(&mut self) -> Result<(), ExportError> {
        let standard = self.event_db.get_event().description_standard.clone();
        if self.symbol_db().standard() != standard {
            let mut symbol_db = (**self.symbol_db()).clone();
            symbol_db.set_standard(&standard);
            self.descriptions = SymbolDBDescriptionSource::new(
                Arc::new(symbol_db),
                self.services.text_metrics.clone(),
                Some(self.services.bitmap_graphics_target_provider.clone()),
            );
        }
        Ok(())
    }

    /// The bookkeeping of a new map file (`NewMapFileLoaded(false)`): the map display reads the map (none when the
    /// file is missing or cannot be read; the error is returned after the display is cleared), the map scale of
    /// the event follows the map, the resolution of a bitmap map follows the event, and the overprint effect
    /// follows the course appearance.
    fn new_map_file_loaded(&mut self) -> Result<(), ExportError> {
        let map_type = self.map_type();
        let map_file_name = self.map_file_name();

        let result = match &map_file_name {
            Some(name) if Path::new(name).exists() => {
                if self.map_display.file_name() != Some(name.as_str()) || self.map_display.map_type() != map_type {
                    self.map_display.set_map_file(map_type, name).map_err(export_err)
                } else {
                    Ok(())
                }
            }
            _ => self.map_display.set_map_file(MapType::None, "").map_err(export_err),
        };

        let error = match result {
            Ok(()) => {
                self.map_cant_load = None;

                // Update the map scale from the scale of the map.
                self.set_map_scale(self.map_display.map_scale())?;

                // Update the map dpi from the event.
                if self.map_type() == MapType::Bitmap {
                    let dpi = self.map_dpi()?;
                    self.map_display.set_dpi(dpi);
                }
                None
            }
            Err(e) => {
                // Display no map.
                self.map_cant_load = map_file_name.clone();
                let _ = self.map_display.set_map_file(MapType::None, "");
                Some(handle_exceptions(misc_text::CANNOT_LOAD_MAP_FILE(), map_file_name.as_deref(), &e))
            }
        };

        self.map_display.set_ocad_overprint_effect(self.event_db.get_event().course_appearance.use_ocad_overprint);
        self.set_symbol_db_standard()?;
        error.map_or(Ok(()), Err)
    }

    /// The map type of the event (`MapType`).
    pub fn map_type(&self) -> MapType {
        self.event_db.get_event().map_type
    }

    /// The map file name of the event, `None` when the map type is none (`MapFileName`).
    pub fn map_file_name(&self) -> Option<String> {
        let ev = self.event_db.get_event();
        if ev.map_type == MapType::None { None } else { ev.map_file_name.clone() }
    }

    /// The real world coordinates of the map (`MapRealWorldCoords`).
    pub fn map_real_world_coords(&self) -> RealWorldCoords {
        self.map_display.real_world_coords()
    }

    /// The resolution of a bitmap map; an error for other maps (`MapDpi`).
    pub fn map_dpi(&self) -> Result<f32, ExportError> {
        let ev = self.event_db.get_event();
        if ev.map_type != MapType::Bitmap {
            return Err(ExportError::new("Dpi only valid for bitmap maps".to_string()));
        }
        Ok(ev.map_dpi)
    }

    /// Changes the map scale of the event when it differs and is not zero (`MapScale` setter).
    fn set_map_scale(&mut self, value: f32) -> Result<(), ExportError> {
        if value != 0.0 && self.event_db.get_event().map_scale != value {
            self.event_db.undo_mgr_mut().begin_command(123, "Change Scale").map_err(export_err)?;
            let result = change_event::change_map_scale(&mut self.event_db, value).map_err(export_err);
            self.event_db.undo_mgr_mut().end_command(123).map_err(export_err)?;
            result?;
        }
        Ok(())
    }

    /// A copy of the course appearance of the event (`GetCourseAppearance`).
    pub fn get_course_appearance(&self) -> CourseAppearance {
        self.event_db.get_event().course_appearance.clone()
    }

    /// Changes the course appearance, as one undo command (`SetCourseAppearance`).
    pub fn set_course_appearance(&mut self, course_appearance: &CourseAppearance) -> Result<(), ExportError> {
        self.event_db.undo_mgr_mut().begin_command(318, "Change Course Appearance").map_err(export_err)?;
        let result = change_event::change_course_appearance(&mut self.event_db, course_appearance).map_err(export_err);
        self.event_db.undo_mgr_mut().end_command(318).map_err(export_err)?;
        result
    }

    /// The map layer of the lower purple with the upper and lower purple blending, else `None`
    /// (`LowerPurpleMapLayer`).
    pub fn lower_purple_map_layer(&self) -> Option<i32> {
        let appearance = self.get_course_appearance();
        (appearance.purple_color_blend == PurpleColorBlend::UpperLowerPurple)
            .then_some(appearance.map_layer_for_lower_purple)
    }

    /// The print area rectangle of a course, the automatic or page-sized one computed (`GetCurrentPrintAreaRectangle`).
    pub fn get_current_print_area_rectangle(
        &self,
        course_designator: &CourseDesignator,
    ) -> Result<RectangleF, ExportError> {
        let print_area = query_event::get_print_area(&self.event_db, course_designator).map_err(export_err)?;
        self.get_print_area_rectangle(course_designator, &print_area)
    }

    /// The print area of a course, with its page size (`GetCurrentPrintArea(CourseDesignator)`, phase 4 batch 4.1).
    pub fn get_current_print_area(&self, course_designator: &CourseDesignator) -> Result<PrintArea, ExportError> {
        query_event::get_print_area(&self.event_db, course_designator).map_err(export_err)
    }

    /// Prints (or previews) descriptions onto a printing target (`PrintDescriptions`, phase 4 batch 4.1). The
    /// error is the message box of C#: `CannotPrint` with the event title, and the message of the error.
    pub fn print_descriptions(
        &self,
        printing_target: &mut dyn PrintingTarget,
        description_print_settings: &DescriptionPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
    ) -> Result<(), ExportError> {
        let document_title = query_event::get_event_title(&self.event_db, " ");
        let mut description_printer = DescriptionPrinting::new(
            &self.event_db,
            self.symbol_db(),
            self.services.text_metrics.clone(),
            description_print_settings.clone(),
        );
        let mut print_manager = PrintManager::new(&document_title, printing_target, &mut description_printer);
        print_manager.set_default_paper_size(paper_size_with_margins.clone());
        print_manager
            .do_printing()
            .map_err(|e| handle_exceptions(misc_text::CANNOT_PRINT(), Some(&document_title), &ExportError::from(e)))
    }

    /// Prints (or previews) punch cards onto a printing target; `punchcard_format` is the layout to use, `None` for
    /// the layout of the event (`PrintPunches`, phase 4 batch 4.1). The error is the message box of C#.
    pub fn print_punches(
        &self,
        printing_target: &mut dyn PrintingTarget,
        punch_print_settings: &CorePunchPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
        punchcard_format: Option<PunchcardFormat>,
    ) -> Result<(), ExportError> {
        let document_title = query_event::get_event_title(&self.event_db, " ");
        let mut punch_printer = PunchPrinting::new(
            &self.event_db,
            self.services.text_metrics.clone(),
            punch_print_settings.clone(),
            punchcard_format,
        );
        let mut print_manager = PrintManager::new(&document_title, printing_target, &mut punch_printer);
        print_manager.set_default_paper_size(paper_size_with_margins.clone());
        print_manager
            .do_printing()
            .map_err(|e| handle_exceptions(misc_text::CANNOT_PRINT(), Some(&document_title), &ExportError::from(e)))
    }

    /// Creates a PDF file of descriptions (`CreateDescriptionsPdf`, phase 4 batch 4.3): the descriptions printed
    /// onto a [`PdfPrintTarget`] in RGB (`cmykMode: false`), through the PDF back end `pdf_writer`
    /// (`Services.PdfWriter`). The error is the message box of C# (`MiscText.CannotCreatePdfs`).
    pub fn create_descriptions_pdf(
        &self,
        description_print_settings: &DescriptionPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
        path_name: &str,
        pdf_writer: Arc<dyn PdfWriter>,
    ) -> Result<(), ExportError> {
        let document_title = query_event::get_event_title(&self.event_db, " ");
        let mut description_printer = DescriptionPrinting::new(
            &self.event_db,
            self.symbol_db(),
            self.services.text_metrics.clone(),
            description_print_settings.clone(),
        );
        let mut pdf_print_target = PdfPrintTarget::new(path_name, false, pdf_writer);
        let mut print_manager = PrintManager::new(&document_title, &mut pdf_print_target, &mut description_printer);
        print_manager.set_default_paper_size(paper_size_with_margins.clone());
        print_manager
            .do_printing()
            .map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_PDFS(), None, &ExportError::from(e)))
    }

    /// Creates a PDF file of punch cards (`CreatePunchesPdf`, phase 4 batch 4.3): the punch cards of the event's
    /// layout printed onto a [`PdfPrintTarget`] in RGB, through the PDF back end `pdf_writer`. The error is the
    /// message box of C# (`MiscText.CannotCreatePdfs`).
    pub fn create_punches_pdf(
        &self,
        punch_print_settings: &CorePunchPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
        path_name: &str,
        pdf_writer: Arc<dyn PdfWriter>,
    ) -> Result<(), ExportError> {
        let document_title = query_event::get_event_title(&self.event_db, " ");
        let mut punch_printer =
            PunchPrinting::new(&self.event_db, self.services.text_metrics.clone(), punch_print_settings.clone(), None);
        let mut pdf_print_target = PdfPrintTarget::new(path_name, false, pdf_writer);
        let mut print_manager = PrintManager::new(&document_title, &mut pdf_print_target, &mut punch_printer);
        print_manager.set_default_paper_size(paper_size_with_margins.clone());
        print_manager
            .do_printing()
            .map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_PDFS(), None, &ExportError::from(e)))
    }

    /// Prints (or previews) courses onto a printing target (`PrintCourses`, phase 4 batch 4.1). Each course page
    /// gives its own paper size, so the default paper size (Letter) is never used, and the margins are zero
    /// because the print area of each page includes its margins. The error is the message box of C#.
    pub fn print_courses(
        &self,
        printing_target: &mut dyn PrintingTarget,
        course_print_settings: &CoursePrintSettings,
    ) -> Result<(), ExportError> {
        let document_title = query_event::get_event_title(&self.event_db, " ");
        let mut course_printer = CoursePrinting::new(
            self,
            self.map_display.clone_to_full_intensity(),
            course_print_settings.clone(),
            self.get_course_appearance(),
        );
        let mut print_manager = PrintManager::new(&document_title, printing_target, &mut course_printer);
        print_manager.set_default_paper_size(PrintingPaperSizeWithMargins::new(
            printing_standards::standard_paper_sizes()[printing_standards::DEFAULT_ENGLISH_PAPER_SIZE_INDEX].clone(),
            PrintingMarginSize::uniform(0.0),
        ));
        print_manager
            .do_printing()
            .map_err(|e| handle_exceptions(misc_text::CANNOT_PRINT(), Some(&document_title), &ExportError::from(e)))
    }

    /// The print area rectangle of a course in map units: an automatic print area covers the course objects
    /// (with 1 mm padding), then the map, centered as far as possible; an automatic or page-restricted print area
    /// is the size of the page (`GetPrintAreaRectangle`).
    pub fn get_print_area_rectangle(
        &self,
        course_designator: &CourseDesignator,
        print_area: &PrintArea,
    ) -> Result<RectangleF, ExportError> {
        let course_designator =
            query_event::add_default_variation_if_necessary(&self.event_db, course_designator).map_err(export_err)?;

        // Get the course view and course layout for this course.
        let course_view =
            CourseView::create_positioning_course_view(&self.event_db, &course_designator).map_err(export_err)?;
        let mut layout = CourseLayout::new();
        let context = self.formatter_context();
        format_course_to_layout(
            &context,
            &course_view,
            &self.get_course_appearance(),
            &mut layout,
            CourseLayer::MAIN_COURSE,
            None,
        )
        .map_err(export_err)?;

        // Determine the page size in map units, taking into account the scale ratio and portrait/landscape.
        let mm_per_page_unit = 0.254 * course_view.scale_ratio();
        let mut page_size_in_map_units = SizeF::new(
            0f32.max((print_area.page_width - 2 * print_area.page_margins) as f32 * mm_per_page_unit),
            0f32.max((print_area.page_height - 2 * print_area.page_margins) as f32 * mm_per_page_unit),
        );
        if print_area.page_landscape {
            page_size_in_map_units = SizeF::new(page_size_in_map_units.height, page_size_in_map_units.width);
        }

        let mut print_rectangle = if print_area.auto_print_area {
            // High priority: cover the bounding rect of the course objects with a 1mm padding.
            // Lower priority: cover the map rectangle.
            let mut course_objects_rectangle = layout.bounding_rect();
            if !course_objects_rectangle.is_empty() {
                course_objects_rectangle.inflate(1.0, 1.0);
            }
            let map_rectangle = self.map_display.map_bounds();

            let (l, r, t, b);
            if course_objects_rectangle.is_empty() {
                (l, r) = position_print_interval(
                    page_size_in_map_units.width,
                    map_rectangle.left(),
                    map_rectangle.right(),
                    map_rectangle.left(),
                    map_rectangle.right(),
                );
                (t, b) = position_print_interval(
                    page_size_in_map_units.height,
                    map_rectangle.top(),
                    map_rectangle.bottom(),
                    map_rectangle.top(),
                    map_rectangle.bottom(),
                );
            } else {
                (l, r) = position_print_interval(
                    page_size_in_map_units.width,
                    course_objects_rectangle.left(),
                    course_objects_rectangle.right(),
                    map_rectangle.left(),
                    map_rectangle.right(),
                );
                (t, b) = position_print_interval(
                    page_size_in_map_units.height,
                    course_objects_rectangle.top(),
                    course_objects_rectangle.bottom(),
                    map_rectangle.top(),
                    map_rectangle.bottom(),
                );
            }
            RectangleF::from_ltrb(l, t, r, b)
        } else {
            print_area.print_area_rectangle
        };

        if print_area.restrict_to_page_size || print_area.auto_print_area {
            // Make it a page-size rectangle centered at the same center.
            print_rectangle = rectangle_from_center_size(rect_center(print_rectangle), page_size_in_map_units);
        }

        Ok(print_rectangle)
    }

    /// The paper (width, height, landscape) whose printable area, inside the margins, is a rectangle of the map at
    /// the print scale of the course: the inverse of the page size of [`Self::get_print_area_rectangle`]. Sizes are
    /// in hundredths of an inch, the sides in portrait order.
    pub fn paper_size_for_rectangle(
        &self,
        course_designator: &CourseDesignator,
        rectangle: RectangleF,
        margins: i32,
    ) -> Result<(i32, i32, bool), ExportError> {
        let course_designator =
            query_event::add_default_variation_if_necessary(&self.event_db, course_designator).map_err(export_err)?;
        let course_view =
            CourseView::create_positioning_course_view(&self.event_db, &course_designator).map_err(export_err)?;
        let mm_per_page_unit = 0.254 * course_view.scale_ratio();
        let page = |length: f32| (length / mm_per_page_unit).round() as i32 + 2 * margins;
        let (width, height) = (page(rectangle.width), page(rectangle.height));
        Ok((width.min(height), width.max(height), width > height))
    }

    /// Sets the output directory to the directory of the event file or of the map file when asked
    /// (`SetOutputDirectory`).
    fn output_directory(&self, file_directory: bool, map_directory: bool, output_directory: &mut String) {
        if file_directory {
            *output_directory = directory_name(self.file_name.as_deref());
        } else if map_directory {
            *output_directory = directory_name(self.map_file_name().as_deref());
        }
    }

    /// Sets the output directory of OCAD settings (`SetOutputDirectory(OcadCreationSettings)`).
    pub fn set_output_directory_ocad(&self, settings: &mut OcadCreationSettings) {
        self.output_directory(settings.file_directory, settings.map_directory, &mut settings.output_directory);
    }

    /// Sets the output directory of bitmap settings (`SetOutputDirectory(BitmapCreationSettings)`).
    pub fn set_output_directory_bitmap(&self, settings: &mut BitmapCreationSettings) {
        self.output_directory(settings.file_directory, settings.map_directory, &mut settings.output_directory);
    }

    /// Sets the output directory of KML settings (`SetOutputDirectory(ExportKmlSettings)`).
    pub fn set_output_directory_kml(&self, settings: &mut ExportKmlSettings) {
        self.output_directory(settings.file_directory, settings.map_directory, &mut settings.output_directory);
    }

    /// Sets the output directory of course PDF settings (`SetOutputDirectory(CoursePdfSettings)`, phase 4 batch
    /// 4.5).
    pub fn set_output_directory_pdf(&self, settings: &mut CoursePdfSettings) {
        self.output_directory(settings.file_directory, settings.map_directory, &mut settings.output_directory);
    }

    /// Sets the output directory of the settings of the files for Livelox.
    pub fn set_output_directory_livelox(&self, settings: &mut LiveloxCreationSettings) {
        self.output_directory(settings.file_directory, settings.map_directory, &mut settings.output_directory);
    }

    /// Creates the files for Livelox ([`ExportLivelox`]).
    pub fn create_livelox_files(
        &self,
        settings: &LiveloxCreationSettings,
        pdf_writer: Arc<dyn PdfWriter>,
        progress: &mut dyn ProgressSink,
    ) -> Result<(), ExportError> {
        ExportLivelox::new(self, settings.clone(), pdf_writer)
            .and_then(|export| export.create_files(progress))
            .map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_FILE(), Some(&settings.file_base_name), &e))
    }

    /// The files that creating the files for Livelox would overwrite.
    pub fn overwriting_livelox_files(
        &self,
        settings: &LiveloxCreationSettings,
        pdf_writer: Arc<dyn PdfWriter>,
    ) -> Result<Vec<String>, ExportError> {
        let files = ExportLivelox::new(self, settings.clone(), pdf_writer)?.files_to_create()?;
        Ok(files.into_iter().filter(|f| Path::new(f).exists()).collect())
    }

    /// Creates the PDF files of courses (`CreateCoursePdfs`, phase 4 batch 4.5): the output directory of the
    /// settings is filled in first, then the courses are drawn over a full intensity clone of the map display,
    /// through the PDF back end `pdf_writer` (`Services.PdfWriter`). The error is the message box of C#
    /// (`MiscText.CannotCreatePdfs`), with the kind of the error kept; `progress` gets the pages (batch 5.6).
    pub fn create_course_pdfs(
        &self,
        course_pdf_settings: &mut CoursePdfSettings,
        pdf_writer: Arc<dyn PdfWriter>,
        progress: &mut dyn ProgressSink,
    ) -> Result<(), ExportError> {
        self.set_output_directory_pdf(course_pdf_settings);
        let cloned_map_display = self.map_display.clone_to_full_intensity();
        let course_appearance = self.get_course_appearance();
        let mut course_pdf =
            CoursePdf::new(self, cloned_map_display, course_pdf_settings.clone(), course_appearance, pdf_writer);
        course_pdf.create_pdfs(progress).map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_PDFS(), None, &e))
    }

    /// Draws the pages that [`ExportController::create_course_pdfs`] would put into the PDF files onto a printing
    /// target instead, to preview them; `printing`: draw the map as for printing, false for a print preview on
    /// screen (`PrintCoursePdfPages`, phase 4 batch 4.5). The error is the message box of C#
    /// (`MiscText.CannotCreatePdfs`).
    pub fn print_course_pdf_pages(
        &self,
        printing_target: &mut dyn PrintingTarget,
        course_pdf_settings: &mut CoursePdfSettings,
        printing: bool,
        pdf_writer: Arc<dyn PdfWriter>,
    ) -> Result<(), ExportError> {
        self.set_output_directory_pdf(course_pdf_settings);
        let cloned_map_display = self.map_display.clone_to_full_intensity();
        let course_appearance = self.get_course_appearance();
        let mut course_pdf =
            CoursePdf::new(self, cloned_map_display, course_pdf_settings.clone(), course_appearance, pdf_writer);
        course_pdf
            .print_pdf_pages(printing_target, printing)
            .map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_PDFS(), None, &ExportError::from(e)))
    }

    /// The files that creating the PDF files of courses would overwrite (`OverwritingPdfFiles`, phase 4 batch
    /// 4.5).
    pub fn overwriting_pdf_files(
        &self,
        course_pdf_settings: &mut CoursePdfSettings,
        pdf_writer: Arc<dyn PdfWriter>,
    ) -> Result<Vec<String>, ExportError> {
        self.set_output_directory_pdf(course_pdf_settings);
        CoursePdf::new(
            self,
            self.map_display.clone_to_full_intensity(),
            course_pdf_settings.clone(),
            self.get_course_appearance(),
            pdf_writer,
        )
        .overwritten_files()
    }

    /// Creates the OCAD files (`CreateOcadFiles`); the output directory of the settings is filled in first.
    pub fn create_ocad_files(&self, creation_settings: &mut OcadCreationSettings) -> Result<(), ExportError> {
        self.set_output_directory_ocad(creation_settings);
        OcadCreation::new(self, self.get_course_appearance(), creation_settings.clone())
            .create_ocad_files()
            .map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_OCAD_FILES(), None, &e))
    }

    /// The warnings of creating OCAD files, other than overwriting (`OcadFilesWarnings`).
    pub fn ocad_files_warnings(&self, creation_settings: &mut OcadCreationSettings) -> Vec<String> {
        self.set_output_directory_ocad(creation_settings);
        OcadCreation::new(self, self.get_course_appearance(), creation_settings.clone()).warning_messages()
    }

    /// The files that creating OCAD files would overwrite (`OverwritingOcadFiles`).
    pub fn overwriting_ocad_files(
        &self,
        creation_settings: &mut OcadCreationSettings,
    ) -> Result<Vec<String>, ExportError> {
        self.set_output_directory_ocad(creation_settings);
        OcadCreation::new(self, self.get_course_appearance(), creation_settings.clone()).overwritten_files()
    }

    /// Creates the image files (`CreateBitmapFiles`); the output directory of the settings is filled in first;
    /// `progress` gets the files (batch 5.6).
    pub fn create_bitmap_files(
        &self,
        creation_settings: &mut BitmapCreationSettings,
        progress: &mut dyn ProgressSink,
    ) -> Result<(), ExportError> {
        self.set_output_directory_bitmap(creation_settings);
        let map_display = self.map_display.clone_to_full_intensity();
        BitmapCreation::new(self, &map_display, creation_settings.clone(), self.get_course_appearance())
            .create_bitmaps(progress)
            .map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_IMAGE_FILES(), None, &e))
    }

    /// The files that creating image files would overwrite (`OverwritingBitmapFiles`).
    pub fn overwriting_bitmap_files(
        &self,
        creation_settings: &mut BitmapCreationSettings,
    ) -> Result<Vec<String>, ExportError> {
        self.set_output_directory_bitmap(creation_settings);
        let map_display = self.map_display.clone_to_full_intensity();
        BitmapCreation::new(self, &map_display, creation_settings.clone(), self.get_course_appearance())
            .overwritten_files()
    }

    /// Whether the image files can have a world file: the map has real world coordinates
    /// (`BitmapFilesCanCreateWorldFile`).
    pub fn bitmap_files_can_create_world_file(&self) -> bool {
        matches!(CoordinateMapper::of_map_display(&self.map_display), Ok(Some(m)) if m.has_real_world_coords())
    }

    /// Whether GPX or KML files can be exported; otherwise the message that says why (`CanExportGpxOrKml`).
    pub fn can_export_gpx_or_kml(&self) -> Result<CoordinateMapper, ExportError> {
        let coordinate_mapper = CoordinateMapper::of_map_display(&self.map_display)?
            .ok_or_else(|| ExportError::new(misc_text::GPX_MUST_BE_OCAD_MAP().to_string()))?;
        if !coordinate_mapper.has_real_world_coords() {
            Err(ExportError::new(misc_text::GPX_MUST_HAVE_REAL_WORLD_COORD().to_string()))
        } else if coordinate_mapper.map_projection_type() == MapProjectionType::None {
            Err(ExportError::new(misc_text::GPX_MUST_HAVE_COORD_SYSTEM().to_string()))
        } else if coordinate_mapper.map_projection_type() == MapProjectionType::Unknown {
            Err(ExportError::new(misc_text::GPX_UNSUPPORTED_COORD_SYSTEM().to_string()))
        } else {
            Ok(coordinate_mapper)
        }
    }

    /// Exports a GPX file (`ExportGpx`).
    pub fn export_gpx(&self, file_name: &str, settings: &GpxCreationSettings) -> Result<(), ExportError> {
        let result = self.can_export_gpx_or_kml().and_then(|mapper| {
            let mut gpx_file = GpxFile::new(&self.event_db, &mapper, settings.clone());
            gpx_file.write_gpx(file_name)
        });
        result.map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_FILE(), Some(file_name), &e))
    }

    /// Creates the KML files (`CreateKmlFiles`); the output directory of the settings is filled in first.
    pub fn create_kml_files(&self, creation_settings: &mut ExportKmlSettings) -> Result<(), ExportError> {
        self.set_output_directory_kml(creation_settings);
        let result = self.can_export_gpx_or_kml().and_then(|mapper| {
            ExportKml::new(&self.event_db, creation_settings.clone(), Some(&mapper))?.create_kml_files()
        });
        result.map_err(|e| handle_exceptions(misc_text::CANNOT_CREATE_OCAD_FILES(), None, &e))
    }

    /// The files that creating KML files would overwrite; none when KML cannot be exported
    /// (`OverwritingKmlFiles`).
    pub fn overwriting_kml_files(&self, creation_settings: &mut ExportKmlSettings) -> Result<Vec<String>, ExportError> {
        let Ok(mapper) = self.can_export_gpx_or_kml() else { return Ok(Vec::new()) };
        self.set_output_directory_kml(creation_settings);
        ExportKml::new(&self.event_db, creation_settings.clone(), Some(&mapper))?.overwritten_files()
    }

    // -----------------------------------------------------------------------------------------------------------
    // Phase 5, batch 5.2a: the hooks that the full controller (`crate::controller::Controller`) uses. The
    // controller keeps an `ExportController` as its document (event, map display, symbol database, file name).
    // -----------------------------------------------------------------------------------------------------------

    /// The back end services of the map display and the formatter.
    pub fn services(&self) -> &MapServices {
        &self.services
    }

    /// The culture of the default page sizes.
    pub fn culture(&self) -> &str {
        &self.culture
    }

    /// The source of the description blocks (the symbol database and the renderer services).
    pub(crate) fn description_source(&self) -> &SymbolDBDescriptionSource {
        &self.descriptions
    }

    /// Replaces the event with an empty one (the `ResetState` of the controller, which creates a new `EventDB`).
    pub(crate) fn reset_event(&mut self) {
        self.event_db = EventDB::new(UndoMgr::new(100));
    }

    /// Sets the full path of the event file (`fileName`).
    pub(crate) fn set_file_name(&mut self, file_name: Option<String>) {
        self.file_name = file_name;
    }

    /// The map file that could not be loaded last time (`mapCantLoad`).
    pub(crate) fn map_cant_load(&self) -> Option<&str> {
        self.map_cant_load.as_deref()
    }

    /// Loads an event file into the event database (`eventDB.Load` inside `HandleExceptions`); the error is the
    /// message box of C# (`CannotLoadFile`).
    pub(crate) fn load_event_file(&mut self, file_name: &str) -> Result<(), ExportError> {
        let validator = MapFileValidator::new(self.services.clone());
        self.event_db
            .load_and_validate(file_name, &self.culture, &validator)
            .map_err(|e| handle_exceptions(misc_text::CANNOT_LOAD_FILE(), Some(file_name), &export_err(e)))
    }

    /// The map file under the same name in the directory of the event file, when the map file is missing and that
    /// file exists (the first part of `FindMissingMapFile`).
    pub(crate) fn local_map_file(&self, missing_map_file: &str) -> Option<String> {
        let directory = Path::new(self.file_name.as_deref().unwrap_or("."))
            .parent()
            .map_or_else(|| Path::new(".").to_path_buf(), Path::to_path_buf);
        let file_name = Path::new(missing_map_file).file_name()?;
        let local_map_file = directory.join(file_name);
        local_map_file.is_file().then(|| local_map_file.to_string_lossy().into_owned())
    }

    /// `NewMapFileLoaded`: reads the map into the display (see the private method), with its error message box.
    pub(crate) fn reload_map(&mut self) -> Result<(), ExportError> {
        self.new_map_file_loaded()
    }

    /// Removes the map from the map display, so that [`ExportController::reload_map`] reads the map file again even
    /// when its name did not change (the `mapDisplay.SetMapFile(MapType.None, null)` of `CheckForChangedMapFile`).
    pub(crate) fn clear_map_display(&mut self) {
        // Setting no map cannot fail.
        let _ = self.map_display.set_map_file(MapType::None, "");
    }

    /// The map scale setter of the controller (`MapScale`): an undo command when the scale changes.
    pub(crate) fn change_map_scale(&mut self, value: f32) -> Result<(), ExportError> {
        self.set_map_scale(value)
    }

    /// Makes the description blocks use the symbols of a standard (`symbolDB.Standard = standard`).
    pub(crate) fn set_description_standard(&mut self, standard: &str) {
        if self.symbol_db().standard() != standard {
            let mut symbol_db = (**self.symbol_db()).clone();
            symbol_db.set_standard(standard);
            self.descriptions = SymbolDBDescriptionSource::new(
                Arc::new(symbol_db),
                self.services.text_metrics.clone(),
                Some(self.services.bitmap_graphics_target_provider.clone()),
            );
        }
    }

    /// Replaces the symbol database (the debug commands that change `symbols.xml`); the standard is kept.
    pub(crate) fn set_symbol_db(&mut self, symbol_db: SymbolDB) {
        self.descriptions = SymbolDBDescriptionSource::new(
            Arc::new(symbol_db),
            self.services.text_metrics.clone(),
            Some(self.services.bitmap_graphics_target_provider.clone()),
        );
    }
}

/// The best interval of a width: it covers the high priority interval first, then as much of the low priority
/// interval as possible, centered as far as possible (`PositionPrintInterval`, with the `out` parameters as the
/// result `(left, right)`).
pub fn position_print_interval(
    width: f32,
    high_pri_l: f32,
    high_pri_r: f32,
    low_pri_l: f32,
    low_pri_r: f32,
) -> (f32, f32) {
    let (min_l, max_r) = (low_pri_l.min(high_pri_l), low_pri_r.max(high_pri_r));

    // Case 1: the given width can cover both intervals. Center it over both.
    if max_r - min_l <= width {
        let mid = (min_l + max_r) / 2.0;
        return (mid - width / 2.0, mid + width / 2.0);
    }

    // Center on the high priority interval.
    let mid = (high_pri_l + high_pri_r) / 2.0;
    let (result_l, result_r) = (mid - width / 2.0, mid + width / 2.0);

    // Case 2: the given width is smaller than the high priority interval. Centering on it is correct.
    if high_pri_r - high_pri_l > width {
        return (result_l, result_r);
    }

    // Case 3: centering on the high priority interval is fully within the low priority interval.
    if result_l >= low_pri_l && result_r <= low_pri_r {
        return (result_l, result_r);
    }

    // Case 4: the given width can cover the high priority interval, but not both intervals. Find the one that
    // covers the most of the high priority interval.
    let margin_l = 0f32.max(high_pri_l - low_pri_l);
    let margin_r = 0f32.max(low_pri_r - high_pri_r);
    if margin_l < margin_r {
        let result_l = high_pri_l - margin_l;
        (result_l, result_l + width)
    } else {
        let result_r = high_pri_r + margin_r;
        (result_r - width, result_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four cases of the print interval.
    #[test]
    fn print_interval() {
        // Both intervals fit: centered over both.
        assert_eq!(position_print_interval(10.0, 2.0, 4.0, 0.0, 6.0), (-2.0, 8.0));
        // Smaller than the high priority interval: centered on it.
        assert_eq!(position_print_interval(2.0, 0.0, 4.0, -10.0, 10.0), (1.0, 3.0));
        // Centered on the high priority interval and within the low priority one.
        assert_eq!(position_print_interval(4.0, 4.0, 6.0, 0.0, 10.0), (3.0, 7.0));
        // Near the left edge of the low priority interval.
        assert_eq!(position_print_interval(4.0, 1.0, 2.0, 0.0, 10.0), (0.0, 4.0));
        // Near the right edge.
        assert_eq!(position_print_interval(4.0, 8.0, 9.0, 0.0, 10.0), (6.0, 10.0));
    }
}
