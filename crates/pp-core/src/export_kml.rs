//! `ExportKml.cs` (phase 3, batch 16c): the KML export of the controls of courses, as placemarks in one folder
//! per course, in one file or one file per course ([`ExportKml`], [`ExportKmlSettings`]).
//!
//! Deviations from the C# code: errors are returned as [`ExportError`] where C# throws; the XML text is written
//! by [`XmlTextWriter`] (the indented form of the `XmlWriter` of the C#, `\r\n` line ends, UTF-8 without a byte
//! order mark); the numbers of the coordinates are the shortest round-trip text of .NET Core
//! (`double.ToString()` with the invariant culture). There is no C# test of this class: the tests of the port
//! check the structure of the file.

use crate::course_view::CourseView;
use crate::event_db::variation::VariationChoices;
use crate::event_db::{ControlPointKind, Course, CourseDesignator, CourseKind, EventDB};
use crate::export_driver::{ExportError, export_err};
use crate::gpx_file::CoordinateMapper;
use crate::object_store::Id;
use crate::query_event;
use crate::util;
use crate::xml_output::{Formatting, XmlTextWriter};
use pp_dotnet::round_trip;
use pp_map::map::MapProjectionType;
use std::collections::HashMap;
use std::path::Path;

/// How the KML files are created (`ExportKmlSettings.KmlFileCreation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KmlFileCreation {
    /// All courses in one file (`SingleFile`).
    SingleFile,
    /// One file per course (`FilePerCourse`).
    #[default]
    FilePerCourse,
}

/// The settings of the KML export (`ExportKmlSettings`).
#[derive(Debug, Clone, Default)]
pub struct ExportKmlSettings {
    /// The courses to export; the none id is all controls (`CourseIds`).
    pub course_ids: Vec<Id<Course>>,
    /// If true, overrides `course_ids` except for all controls (`AllCourses`; not read by the export).
    pub all_courses: bool,
    /// How the files are created (`FileCreation`).
    pub file_creation: KmlFileCreation,
    /// Put the files in the directory of the event file (`fileDirectory`).
    pub file_directory: bool,
    /// Put the files in the directory of the map file (`mapDirectory`).
    pub map_directory: bool,
    /// The output directory, when neither of the above (`outputDirectory`).
    pub output_directory: String,
    /// If not empty, this and "-" are put in front of the file names (`filePrefix`).
    pub file_prefix: Option<String>,
    /// The variation choices of the courses with variations (`VariationChoicesPerCourse`).
    pub variation_choices_per_course: HashMap<Id<Course>, VariationChoices>,
}

/// The KML export of an event (`ExportKml`).
pub struct ExportKml<'a> {
    /// The settings.
    settings: ExportKmlSettings,
    /// The event.
    event_db: &'a EventDB,
    /// Maps the paper coordinates to latitude and longitude.
    coordinate_mapper: &'a CoordinateMapper,
}

impl<'a> ExportKml<'a> {
    /// An export of an event; the map must be georeferenced with a known projection
    /// (`new ExportKml(eventDB, settings, coordinateMapper)`).
    pub fn new(
        event_db: &'a EventDB,
        settings: ExportKmlSettings,
        coordinate_mapper: Option<&'a CoordinateMapper>,
    ) -> Result<ExportKml<'a>, ExportError> {
        match coordinate_mapper {
            Some(mapper)
                if mapper.has_real_world_coords() && mapper.map_projection_type() == MapProjectionType::Known =>
            {
                Ok(ExportKml { settings, event_db, coordinate_mapper: mapper })
            }
            _ => Err(ExportError::new("The map file must be georeferenced.".to_string())),
        }
    }

    /// Creates all the KML files (`CreateKmlFiles`).
    pub fn create_kml_files(&self) -> Result<(), ExportError> {
        for (file_name, designators) in self.get_files_to_create()? {
            let text = self.kml_text(&designators)?;
            std::fs::write(&file_name, text.as_bytes()).map_err(|e| ExportError::new(format!("{file_name}: {e}")))?;
        }
        Ok(())
    }

    /// The files that already exist and would be overwritten (`OverwrittenFiles`).
    pub fn overwritten_files(&self) -> Result<Vec<String>, ExportError> {
        Ok(self.get_files_to_create()?.into_iter().map(|(f, _)| f).filter(|f| Path::new(f).exists()).collect())
    }

    /// The text of a KML file with some courses in it (`CreateKmlFile`, without the writing).
    pub fn kml_text(&self, course_designators: &[CourseDesignator]) -> Result<String, ExportError> {
        let mut w = XmlTextWriter::new("utf-8");
        w.set_formatting(Formatting::Indented);

        // Write the document start.
        w.write_start_document(None).map_err(export_err)?;
        w.write_start_element("kml").map_err(export_err)?;
        w.write_start_element("Document").map_err(export_err)?;

        // Write each course (which becomes a KML folder).
        for course_designator in course_designators {
            self.write_kml_course(&mut w, course_designator)?;
        }

        // Finish the document.
        w.write_end_element().map_err(export_err)?;
        w.write_end_element().map_err(export_err)?;
        w.close().map_err(export_err)?;
        Ok(w.into_string())
    }

    /// One course as a folder (`WriteKmlCourse`): score courses and all controls name the controls by code, the
    /// other courses by sequence number.
    fn write_kml_course(&self, w: &mut XmlTextWriter, course_designator: &CourseDesignator) -> Result<(), ExportError> {
        let use_codes = if course_designator.is_not_all_controls() {
            let course = self.event_db.get_course(course_designator.course_id()).map_err(export_err)?;
            course.kind == CourseKind::Score
        } else {
            true // All controls -- always use codes.
        };

        let course_view =
            CourseView::create_viewing_course_view(self.event_db, course_designator).map_err(export_err)?;
        // Number start and finish starting at 1.
        let (mut start_seq, mut finish_seq) = (1, 1);

        w.write_start_element("Folder").map_err(export_err)?;
        w.write_element_string("name", &course_view.course_full_name()).map_err(export_err)?;

        // Go through the control views.
        for control_view in course_view.control_views() {
            let control = self.event_db.get_control(control_view.control_id).map_err(export_err)?;
            let control_name = match control.kind {
                ControlPointKind::Normal => {
                    if use_codes {
                        control.code.clone().unwrap_or_default()
                    } else {
                        control_view.ordinal.to_string()
                    }
                }
                ControlPointKind::Start => {
                    let name = format!("S{start_seq}");
                    start_seq += 1;
                    name
                }
                ControlPointKind::Finish => {
                    let name = format!("F{finish_seq}");
                    finish_seq += 1;
                    name
                }
                _ => continue, // Do nothing for crossing points, issue points, map exchange, etc.
            };

            // A location that cannot be projected writes zeros, as the C# ignores the result of GetLatLong.
            let (lat, lng) = self.coordinate_mapper.get_lat_long(control.location).unwrap_or((0.0, 0.0));

            w.write_start_element("Placemark").map_err(export_err)?;
            w.write_element_string("name", &control_name).map_err(export_err)?;
            w.write_start_element("Point").map_err(export_err)?;
            w.write_element_string(
                "coordinates",
                &format!("{},{}", round_trip::format_f64(lng), round_trip::format_f64(lat)),
            )
            .map_err(export_err)?;
            w.write_end_element().map_err(export_err)?; // Point
            w.write_end_element().map_err(export_err)?; // Placemark
        }

        w.write_end_element().map_err(export_err) // Folder
    }

    /// The files to create, with the courses of each (`GetFilesToCreate`).
    pub fn get_files_to_create(&self) -> Result<Vec<(String, Vec<CourseDesignator>)>, ExportError> {
        let designators = query_event::enumerate_course_designators(
            self.event_db,
            &self.settings.course_ids,
            &self.settings.variation_choices_per_course,
            false,
        )
        .map_err(export_err)?;
        let mut file_list = Vec::new();
        match self.settings.file_creation {
            KmlFileCreation::SingleFile => {
                // All pages go into a single file.
                file_list.push((self.create_output_file_name(None)?, designators));
            }
            KmlFileCreation::FilePerCourse => {
                // Create a file for each course part or variation (or both).
                for designator in designators {
                    file_list.push((self.create_output_file_name(Some(&designator))?, vec![designator]));
                }
            }
        }
        Ok(file_list)
    }

    /// The full output file name of a course, or of the event for a single file (`CreateOutputFileName`).
    fn create_output_file_name(&self, course_designator: Option<&CourseDesignator>) -> Result<String, ExportError> {
        let basename = query_event::create_output_file_name(
            self.event_db,
            course_designator,
            self.settings.file_prefix.as_deref(),
            Some(""),
            ".kml",
        )
        .map_err(export_err)?;
        Ok(util::get_full_path(&Path::new(&self.settings.output_directory).join(basename).to_string_lossy()))
    }
}
