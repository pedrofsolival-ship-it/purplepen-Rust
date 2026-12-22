// Copyright (c) 2006-2008, Peter Golde
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
// 1. Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright
// notice, this list of conditions and the following disclaimer in the
// documentation and/or other materials provided with the distribution.
//
// 3. Neither the name of Peter Golde, nor "Purple Pen", nor the names
// of its contributors may be used to endorse or promote products
// derived from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
// CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
// WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
// NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
// USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
// OF SUCH DAMAGE.

//! Printing, PDF files, the exports and the relay variations of `Controller.cs` (phase 5, batch 5.2a). The work
//! is done by the [`crate::export_driver::ExportController`] of phases 3 and 4; these methods add what the
//! controller does around it (the output directory, the message boxes of `HandleExceptions`, printing through
//! the platform).
//!
//! Deviations: the PDF operations need the PDF writer of the services (`Services.PdfWriter`) and report an error
//! without it.

use super::{Controller, ControllerError, ControllerResult, VariationExportFileType, command_name_text};
use crate::bitmap_creation::BitmapCreationSettings;
use crate::course_pdf::CoursePdfSettings;
use crate::course_printing::CoursePrintSettings;
use crate::description_printing::DescriptionPrintSettings;
use crate::dialog_settings::{LiveloxCreationSettings, RouteGadgetCreationSettings};
use crate::event_db::FixedBranchAssignments;
use crate::event_db::variation::VariationReportData;
use crate::event_db::{PunchcardFormat, RelaySettings};
use crate::export_driver::ExportError;
use crate::export_kml::ExportKmlSettings;
use crate::export_route_gadget::ExportRouteGadget;
use crate::export_xml::{self, ExportXml, Version};
use crate::geometry::RectangleF;
use crate::gpx_file::GpxCreationSettings;
use crate::map_display::ColorModel;
use crate::misc_text;
use crate::ocad_creation::OcadCreationSettings;
use crate::pdf_print_target::PdfPrintTarget;
use crate::printing_abstractions::{DocumentPrinting, PrintingPaperSizeWithMargins, PrintingTarget};
use crate::progress::{ProgressPrintTarget, ProgressSink};
use crate::punch_printing::CorePunchPrintSettings;
use crate::query_event;
use crate::relay_variations::{CsvWriter, RelayVariations};
use crate::util;
use pp_graphics::pdf_writer::PdfWriter;
use pp_map::ocad::io::MapFileFormatKind;
use std::path::Path;
use std::sync::Arc;

/// The text of the progress window while the pages of a printing are drawn (batch 5.6; `{0}` the page, `{1}` the
/// number of pages).
#[allow(non_snake_case)]
pub fn PRINTING_PAGE() -> &'static str {
    crate::textos::misc("PrintingPage", "Printing page {0} (of {1})")
}

impl Controller {
    /// Posts the message box of an export error (already formatted by the export controller) and returns false.
    fn report_export(&mut self, result: Result<(), ExportError>) -> bool {
        match result {
            Ok(()) => true,
            Err(e) => {
                self.post_delayed_error_message(e.message());
                false
            }
        }
    }

    /// The PDF writer of the services, or the error of its absence.
    fn pdf_writer(&self) -> Result<Arc<dyn PdfWriter>, ExportError> {
        self.services
            .pdf_writer
            .clone()
            .ok_or_else(|| ExportError::new("No PDF writer is available (Services.PdfWriter).".to_string()))
    }

    // -----------------------------------------------------------------------------------------------------------
    // GPX, XML and RouteGadget
    // -----------------------------------------------------------------------------------------------------------

    /// GPX and KML can be exported: an OCAD map with real world coordinates in a supported coordinate system;
    /// otherwise the message says why (`CanExportGpxOrKml`).
    pub fn can_export_gpx_or_kml(&mut self) -> (bool, String) {
        self.check_map_display_file();
        match self.doc.can_export_gpx_or_kml() {
            Ok(_) => (true, String::new()),
            Err(e) => (false, e.message),
        }
    }

    /// Exports a GPX file (`ExportGpx`).
    pub fn export_gpx(&mut self, filename: &str, settings: &GpxCreationSettings) -> bool {
        let result = self.doc.export_gpx(filename, settings);
        self.report_export(result)
    }

    /// Exports an IOF XML file of version 2 or 3 (`ExportXml`), with the coordinates of the map when it has real world
    /// coordinates. A version other than 2 or 3 is an error, as in C#.
    pub fn export_xml(&mut self, filename: &str, map_bounds: RectangleF, version: i32) -> ControllerResult<bool> {
        let Some(version) = Version::from_number(version) else {
            return Err(ControllerError("Bad version".to_string()));
        };
        let mapper = crate::gpx_file::CoordinateMapper::of_map_display(self.doc.map_display()).ok().flatten();
        let result = ExportXml::new(self.doc.event_db(), map_bounds, mapper.as_ref()).write_xml(filename, version);
        Ok(self.handle_exceptions(result, misc_text::CANNOT_CREATE_FILE(), &[filename]))
    }

    /// Exports the files of RouteGadget: the XML file and the GIF of the map (`ExportRouteGadget`).
    pub fn export_route_gadget(&mut self, xml_file_name: &str, gif_file_name: &str, xml_version: i32) -> bool {
        let (xml_result, gif_result) = match ExportRouteGadget::new(&self.doc, self.doc.map_display()) {
            Ok(exporter) => (exporter.export_xml(xml_file_name, xml_version), exporter.export_gif(gif_file_name)),
            Err(e) => (Err(e.clone()), Err(e)),
        };
        let success_xml = self.handle_exceptions(xml_result, misc_text::CANNOT_CREATE_FILE(), &[xml_file_name]);
        let success_gif = self.handle_exceptions(gif_result, misc_text::CANNOT_CREATE_FILE(), &[gif_file_name]);
        success_xml && success_gif
    }

    /// The XML and GIF file names of RouteGadget (`GetRouteGadgetFileNames`).
    pub fn get_route_gadget_file_names(&self, settings: &RouteGadgetCreationSettings) -> (String, String) {
        let directory = |p: Option<String>| {
            p.as_deref()
                .and_then(|p| Path::new(p).parent())
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let output_directory = if settings.file_directory {
            directory(self.file_name().map(str::to_string))
        } else if settings.map_directory {
            directory(self.map_file_name())
        } else {
            settings.output_directory.clone()
        };
        let dir = Path::new(&output_directory);
        (
            dir.join(format!("{}.xml", settings.file_base_name)).to_string_lossy().into_owned(),
            dir.join(format!("{}.gif", settings.file_base_name)).to_string_lossy().into_owned(),
        )
    }

    /// The RouteGadget files that would be overwritten (`OverwritingRouteGadgetFiles`).
    pub fn overwriting_route_gadget_files(&self, settings: &RouteGadgetCreationSettings) -> Vec<String> {
        let (xml_file_name, gif_file_name) = self.get_route_gadget_file_names(settings);
        [xml_file_name, gif_file_name].into_iter().filter(|f| Path::new(f).exists()).collect()
    }

    /// Creates the RouteGadget files of the settings (`CreateRouteGadgetFiles`).
    pub fn create_route_gadget_files(&mut self, settings: &RouteGadgetCreationSettings) -> bool {
        let (xml_file_name, gif_file_name) = self.get_route_gadget_file_names(settings);
        self.export_route_gadget(&xml_file_name, &gif_file_name, settings.xml_version)
    }

    /// Creates the files for Livelox: the map, the courses and the PDF files of the courses.
    pub fn create_livelox_files(&mut self, settings: &LiveloxCreationSettings) -> bool {
        let mut progress = self.ui.progress_sink();
        let result = self.pdf_writer().and_then(|w| self.doc.create_livelox_files(settings, w, progress.as_mut()));
        self.report_export(result)
    }

    /// The files for Livelox that would be overwritten.
    pub fn overwriting_livelox_files(&self, settings: &LiveloxCreationSettings) -> ControllerResult<Vec<String>> {
        Ok(self.pdf_writer().and_then(|w| self.doc.overwriting_livelox_files(settings, w))?)
    }

    // -----------------------------------------------------------------------------------------------------------
    // Printing and PDF
    // -----------------------------------------------------------------------------------------------------------

    /// Prints through the printing of the platform: `print` draws the document onto the printing target it is
    /// given. When the platform prints PDF files, the document is drawn into a temporary PDF file named after the
    /// event, which is printed and deleted. Errors are posted (`PrintToPrinterAsync`, synchronous here).
    ///
    /// Batch 5.6 (C# has no progress window when printing): a progress window is shown while the pages are drawn
    /// and while they are sent to the printer; cancelling it stops the printing with the message of a cancelled
    /// operation (`MiscText.CancelledByUser`, as the PDF files of the courses do), and the temporary folder is
    /// removed.
    pub fn print_to_printer(
        &mut self,
        document_printing: &dyn DocumentPrinting,
        color_model: ColorModel,
        print: impl FnOnce(&mut Controller, &mut dyn PrintingTarget) -> bool,
    ) -> bool {
        let mut progress = self.ui.progress_sink();
        progress.show(true);
        let result = self.print_to_printer_with_progress(document_printing, color_model, print, progress.as_mut());
        progress.end();
        result
    }

    /// [`Controller::print_to_printer`] with its progress already shown.
    fn print_to_printer_with_progress(
        &mut self,
        document_printing: &dyn DocumentPrinting,
        color_model: ColorModel,
        print: impl FnOnce(&mut Controller, &mut dyn PrintingTarget) -> bool,
        progress: &mut dyn ProgressSink,
    ) -> bool {
        if !document_printing.print_using_pdf() {
            return match document_printing.get_printing_target(color_model) {
                Ok(mut target) => {
                    let mut target = ProgressPrintTarget::new(target.as_mut(), progress, PRINTING_PAGE());
                    print(self, &mut target)
                }
                Err(e) => {
                    let title = query_event::get_event_title(self.event_db(), " ");
                    self.handle_error(&e, misc_text::CANNOT_PRINT(), &[&title]);
                    false
                }
            };
        }

        let document_title = query_event::get_event_title(self.event_db(), " ");
        // The PDF goes into its own temporary directory, so it can be named after the document; the name of the
        // file may be shown as the name of the print job.
        let mut unique = [0u8; 16];
        let _ = getrandom::getrandom(&mut unique);
        let unique: String = unique.iter().map(|b| format!("{b:02x}")).collect();
        let temp_directory = std::env::temp_dir().join(format!("PurplePen-{unique}"));
        let mut file_name = util::filter_invalid_path_chars(&document_title).trim().to_string();
        if file_name.is_empty() {
            file_name = "PurplePen".to_string();
        }
        let pdf_path = temp_directory.join(format!("{file_name}.pdf")).to_string_lossy().into_owned();

        let result = (|| {
            let created = std::fs::create_dir_all(&temp_directory);
            if !self.handle_exceptions(created, misc_text::CANNOT_PRINT(), &[&document_title]) {
                return false;
            }
            let pdf_writer = match self.pdf_writer() {
                Ok(w) => w,
                Err(e) => {
                    self.handle_error(&e, misc_text::CANNOT_PRINT(), &[&document_title]);
                    return false;
                }
            };
            let mut target = PdfPrintTarget::new(&pdf_path, color_model == ColorModel::CMYK, pdf_writer);
            let mut target = ProgressPrintTarget::new(&mut target, &mut *progress, PRINTING_PAGE());
            if !print(self, &mut target) {
                return false;
            }
            match document_printing.print_pdf(&pdf_path, &document_title, progress) {
                Ok(()) => true,
                Err(e) => {
                    let message = misc_text::CANNOT_PRINT().replace("{0}", &document_title);
                    self.ui.error_message(&format!("{message}\r\n\r\n{e}"));
                    false
                }
            }
        })();
        // Leaving a temporary file behind is harmless.
        let _ = std::fs::remove_dir_all(&temp_directory);
        result
    }

    /// Prints or previews the descriptions (`PrintDescriptions`).
    pub fn print_descriptions(
        &mut self,
        printing_target: &mut dyn PrintingTarget,
        settings: &DescriptionPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
    ) -> bool {
        let result = self.doc.print_descriptions(printing_target, settings, paper_size_with_margins);
        self.report_export(result)
    }

    /// Creates a PDF of the descriptions (`CreateDescriptionsPdf`).
    pub fn create_descriptions_pdf(
        &mut self,
        settings: &DescriptionPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
        path_name: &str,
    ) -> bool {
        let result = self
            .pdf_writer()
            .and_then(|w| self.doc.create_descriptions_pdf(settings, paper_size_with_margins, path_name, w));
        self.report_export(result)
    }

    /// Prints or previews punch cards; `punchcard_format` `None` uses the event's layout (`PrintPunches`).
    pub fn print_punches(
        &mut self,
        printing_target: &mut dyn PrintingTarget,
        settings: &CorePunchPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
        punchcard_format: Option<PunchcardFormat>,
    ) -> bool {
        let result = self.doc.print_punches(printing_target, settings, paper_size_with_margins, punchcard_format);
        self.report_export(result)
    }

    /// Creates a PDF of the punch cards (`CreatePunchesPdf`).
    pub fn create_punches_pdf(
        &mut self,
        settings: &CorePunchPrintSettings,
        paper_size_with_margins: &PrintingPaperSizeWithMargins,
        path_name: &str,
    ) -> bool {
        let result = self
            .pdf_writer()
            .and_then(|w| self.doc.create_punches_pdf(settings, paper_size_with_margins, path_name, w));
        self.report_export(result)
    }

    /// Printing is always rasterized now (`MustRasterizePrinting`).
    pub fn must_rasterize_printing(&self) -> bool {
        true
    }

    /// Prints or previews the courses (`PrintCourses`).
    pub fn print_courses(&mut self, printing_target: &mut dyn PrintingTarget, settings: &CoursePrintSettings) -> bool {
        let result = self.doc.print_courses(printing_target, settings);
        self.report_export(result)
    }

    /// Creates the PDF files of the courses; the output directory of the settings is filled in (`CreateCoursePdfs`).
    pub fn create_course_pdfs(&mut self, settings: &mut CoursePdfSettings) -> bool {
        let mut progress = self.ui.progress_sink();
        let result = self.pdf_writer().and_then(|w| self.doc.create_course_pdfs(settings, w, progress.as_mut()));
        self.report_export(result)
    }

    /// Draws the pages of the course PDF files onto a printing target, to preview them; `printing` draws the map
    /// as for printing (`PrintCoursePdfPages`).
    pub fn print_course_pdf_pages(
        &mut self,
        printing_target: &mut dyn PrintingTarget,
        settings: &mut CoursePdfSettings,
        printing: bool,
    ) -> bool {
        let result =
            self.pdf_writer().and_then(|w| self.doc.print_course_pdf_pages(printing_target, settings, printing, w));
        self.report_export(result)
    }

    /// The files that creating the course PDF files would overwrite (`OverwritingPdfFiles`).
    pub fn overwriting_pdf_files(&mut self, settings: &mut CoursePdfSettings) -> ControllerResult<Vec<String>> {
        let writer = self.pdf_writer()?;
        Ok(self.doc.overwriting_pdf_files(settings, writer)?)
    }

    // -----------------------------------------------------------------------------------------------------------
    // OCAD, KML and bitmaps
    // -----------------------------------------------------------------------------------------------------------

    /// The name of the command that creates OCAD or OOM files, without the "..." (`CreateOcadFilesText`).
    pub fn create_ocad_files_text(&self, include_shortcut_key: bool) -> String {
        let mut format = command_name_text::CREATE_MAP_FILES().to_string();
        if !include_shortcut_key {
            format = format.replace('&', "");
        }
        let insert_text = match self.doc.map_display().map_version().kind {
            MapFileFormatKind::Ocad => misc_text::OCAD().to_string(),
            MapFileFormatKind::OpenMapper => misc_text::OPEN_ORIENTEERING_MAPPER().to_string(),
            _ => format!("{}/{}", misc_text::OCAD(), misc_text::OPEN_ORIENTEERING_MAPPER()),
        };
        format.replace("{0}", &insert_text)
    }

    /// Creates the OCAD files; the output directory of the settings is filled in (`CreateOcadFiles`).
    pub fn create_ocad_files(&mut self, settings: &mut OcadCreationSettings) -> bool {
        let result = self.doc.create_ocad_files(settings);
        self.report_export(result)
    }

    /// The warnings, other than overwriting, of creating OCAD files (`OcadFilesWarnings`).
    pub fn ocad_files_warnings(&self, settings: &mut OcadCreationSettings) -> Vec<String> {
        self.doc.ocad_files_warnings(settings)
    }

    /// The files that creating OCAD files would overwrite (`OverwritingOcadFiles`).
    pub fn overwriting_ocad_files(&self, settings: &mut OcadCreationSettings) -> ControllerResult<Vec<String>> {
        Ok(self.doc.overwriting_ocad_files(settings)?)
    }

    /// The Roboto fonts of the created OCAD files should be installed on the system: one of the families is not
    /// (`ShouldInstallRobotoFonts`). False when the fonts of the system are not known.
    pub fn should_install_roboto_fonts(&self) -> bool {
        self.services.system_has_font.is_some_and(|has| !(has("Roboto") && has("Roboto Condensed")))
    }

    /// Installs the Roboto fonts: not ported, nothing is installed (`InstallRobotoFonts`).
    pub fn install_roboto_fonts(&self) -> bool {
        false
    }

    /// Creates the KML files (`CreateKmlFiles`).
    pub fn create_kml_files(&mut self, settings: &mut ExportKmlSettings) -> bool {
        let result = self.doc.create_kml_files(settings);
        self.report_export(result)
    }

    /// The files that creating KML files would overwrite (`OverwritingKmlFiles`).
    pub fn overwriting_kml_files(&self, settings: &mut ExportKmlSettings) -> ControllerResult<Vec<String>> {
        Ok(self.doc.overwriting_kml_files(settings)?)
    }

    /// Creates the image files (`CreateBitmapFiles`).
    pub fn create_bitmap_files(&mut self, settings: &mut BitmapCreationSettings) -> bool {
        let mut progress = self.ui.progress_sink();
        let result = self.doc.create_bitmap_files(settings, progress.as_mut());
        self.report_export(result)
    }

    /// The files that creating image files would overwrite (`OverwritingBitmapFiles`).
    pub fn overwriting_bitmap_files(&self, settings: &mut BitmapCreationSettings) -> ControllerResult<Vec<String>> {
        Ok(self.doc.overwriting_bitmap_files(settings)?)
    }

    /// Image files can have a world file: the map has real world coordinates (`BitmapFilesCanCreateWorldFile`).
    pub fn bitmap_files_can_create_world_file(&self) -> bool {
        self.doc.bitmap_files_can_create_world_file()
    }

    // -----------------------------------------------------------------------------------------------------------
    // Relay variations
    // -----------------------------------------------------------------------------------------------------------

    /// The variation report is available for a course with variations (`CanGetVariationReport`).
    pub fn can_get_variation_report(&mut self) -> ControllerResult<super::CommandStatus> {
        let designator = self.selection()?.active_course_designator;
        if designator.is_all_controls() || !query_event::has_variations(self.event_db(), designator.course_id())? {
            return Ok(super::CommandStatus::Disabled);
        }
        Ok(super::CommandStatus::Enabled)
    }

    /// The data of the variation report of the active course (`GetVariationReportData`).
    pub fn get_variation_report_data(
        &mut self,
        relay_settings: &RelaySettings,
    ) -> ControllerResult<VariationReportData> {
        let course_id = self.selection()?.active_course_designator.course_id();
        let course_name = self.event_db().get_course(course_id)?.name.clone();
        let relay_variations = RelayVariations::new(self.event_db(), course_id, relay_settings)?;
        Ok(VariationReportData::new(&course_name, relay_variations))
    }

    /// The relay parameters of the active course, with the fixed branch assignments validated
    /// (`GetRelayParameters`).
    pub fn get_relay_parameters(&mut self) -> ControllerResult<Option<RelaySettings>> {
        let course_id = self.selection()?.active_course_designator.course_id();
        if course_id.is_none() {
            return Ok(None);
        }
        let mut settings = self.event_db().get_course(course_id)?.relay_settings.clone();
        // Validate the fixed branch assignments.
        let relay_variations = RelayVariations::new(
            self.event_db(),
            course_id,
            &RelaySettings::with_first_team(settings.first_team_number, settings.relay_teams, settings.relay_legs),
        )?;
        settings.relay_branch_assignments =
            relay_variations.validate_fixed_branches(&settings.relay_branch_assignments);
        Ok(Some(settings))
    }

    /// The variations of the active course are hidden on the map (`GetHideVariationsOnMap`).
    pub fn get_hide_variations_on_map(&mut self) -> ControllerResult<bool> {
        let course_id = self.selection()?.active_course_designator.course_id();
        if course_id.is_none() {
            return Ok(false);
        }
        Ok(self.event_db().get_course(course_id)?.hide_variations_on_map)
    }

    /// The branch codes available for leg assignments (`GetLegAssignmentCodes`).
    pub fn get_leg_assignment_codes(&mut self) -> ControllerResult<Vec<Vec<char>>> {
        let course_id = self.selection()?.active_course_designator.course_id();
        if course_id.is_none() {
            return Ok(Vec::new());
        }
        // The parameters are irrelevant.
        let relay_variations =
            RelayVariations::new(self.event_db(), course_id, &RelaySettings::with_teams_and_legs(1, 20))?;
        Ok(relay_variations.get_possible_fixed_branches())
    }

    /// The first error of fixed branch assignments, `None` when they are valid (`ValidateFixedBranchAssignments`).
    pub fn validate_fixed_branch_assignments(
        &mut self,
        number_of_legs: i32,
        fixed_branch_assignments: &FixedBranchAssignments,
    ) -> ControllerResult<Option<String>> {
        let course_id = self.selection()?.active_course_designator.course_id();
        if course_id.is_none() {
            return Ok(None);
        }
        // The parameters are irrelevant.
        let relay_variations =
            RelayVariations::new(self.event_db(), course_id, &RelaySettings::with_teams_and_legs(1, number_of_legs))?;
        let (_, errors) = relay_variations.validate_fixed_branches_with_errors(fixed_branch_assignments);
        Ok(errors.into_iter().next())
    }

    /// Sets the relay parameters of the active course (`SetRelayParameters`).
    pub fn set_relay_parameters(
        &mut self,
        relay_settings: &RelaySettings,
        hide_variations_on_map: bool,
    ) -> ControllerResult<()> {
        let course_id = self.selection()?.active_course_designator.course_id();
        if course_id.is_none() {
            return Ok(());
        }
        self.command(9812, command_name_text::RELAY_TEAM_VARIATIONS(), |db| {
            crate::change_event::set_relay_parameters(db, course_id, relay_settings)?;
            crate::change_event::set_hide_variations_on_map(db, course_id, hide_variations_on_map)
        })
    }

    /// The default file name of the export of the variations (`GetDefaultVariationExportFileName`).
    pub fn get_default_variation_export_file_name(&mut self) -> ControllerResult<String> {
        let designator = self.selection()?.active_course_designator.with_all_parts();
        Ok(query_event::create_output_file_name(self.event_db(), Some(&designator), Some(""), Some("_Relay"), ".xml")?)
    }

    /// Exports the relay variations as CSV or IOF XML 3.0 (`ExportRelayVariationsReport`).
    pub fn export_relay_variations_report(
        &mut self,
        relay_settings: &RelaySettings,
        export_file_type: VariationExportFileType,
        export_file_name: &str,
    ) -> bool {
        let result = self.get_variation_report_data(relay_settings).and_then(|data| match export_file_type {
            VariationExportFileType::Csv => Ok(CsvWriter::new().write_csv(export_file_name, &data.relay_variations)?),
            VariationExportFileType::Xml => {
                let course_id = self.selection()?.active_course_designator.course_id();
                let db = self.event_db();
                export_xml::write_relay_variations_xml(export_file_name, &data.relay_variations, db, course_id)
                    .map_err(|e| ControllerError(e.message().to_string()))
            }
        });
        self.handle_exceptions(result, misc_text::CANNOT_CREATE_FILE(), &[export_file_name])
    }
}
