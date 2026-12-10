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

//! `ExportXml.cs`: the IOF XML course data files, version 3.0 (`ExportXmlVersion3`) and 2.0.3
//! (`ExportXmlVersion2`), and the relay team assignments of version 3.0 (`ExportRelayVariations3`).
//!
//! The base class of C# (`ExportXmlBase`) becomes [`ExportXml`], which walks the event in the same order and calls
//! the writer of the version ([`Version`]) for each part.
//!
//! Deviations: the creation time is in UTC (`+00:00`; C# writes the local time with its offset), because the standard
//! library has no time zone; and the file is written in one go from the text ([`ExportXml::xml_text`]).

use std::collections::HashMap;

use pp_dotnet::xml_convert::{to_string_bool, to_string_f32, to_string_f64, to_string_i32};
use pp_map::map::MapProjectionType;

use crate::course_view::CourseView;
use crate::event_db::{ControlPoint, ControlPointKind, Course, CourseDesignator, CourseKind, EventDB, VariationInfo};
use crate::export_driver::{ExportError, export_err};
use crate::geometry::RectangleF;
use crate::gpx_file::{CoordinateMapper, pretty_version_string};
use crate::object_store::Id;
use crate::query_event;
use crate::relay_variations::RelayVariations;
use crate::xml_output::{Formatting, XmlTextWriter};

/// The namespace of IOF XML 3.0.
pub const IOF_3_NAMESPACE: &str = "http://www.orienteering.org/datastandard/3.0";

/// The version of IOF XML written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// IOF XML 2.0.3 (`ExportXmlVersion2`).
    V2,
    /// IOF XML 3.0 (`ExportXmlVersion3`).
    V3,
}

impl Version {
    /// The version of a number (2 or 3), `None` for another number.
    pub fn from_number(version: i32) -> Option<Version> {
        match version {
            2 => Some(Version::V2),
            3 => Some(Version::V3),
            _ => None,
        }
    }
}

/// The time written in the file (`modificationDate`): fixed in the tests, the current time otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreationTime {
    /// `XmlConvert.ToString(DateTimeOffset)`: `yyyy-MM-ddTHH:mm:ss.fffffff+00:00`.
    pub date_time: String,
    /// `yyyy-MM-dd` (the `Date` of version 2).
    pub date: String,
    /// `HH:mm` (the `Clock` of version 2).
    pub clock: String,
}

impl CreationTime {
    /// The current time, in UTC.
    pub fn now() -> CreationTime {
        let since_epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let secs = i64::try_from(since_epoch.as_secs()).unwrap_or(0);
        let ticks = since_epoch.subsec_nanos() / 100;
        let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
        // Civil date of a day number (Howard Hinnant's algorithm).
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        let (hour, minute, second) = (rem / 3600, rem % 3600 / 60, rem % 60);
        let date = format!("{year:04}-{month:02}-{day:02}");
        let clock = format!("{hour:02}:{minute:02}");
        let date_time = format!("{date}T{hour:02}:{minute:02}:{second:02}.{ticks:07}+00:00");
        CreationTime { date_time, date, clock }
    }
}

/// `Math.Round(float, 2)`: the float as a double, scaled by 100, rounded to even and scaled back.
fn round2(value: f32) -> f64 {
    (f64::from(value) * 100.0).round_ties_even() / 100.0
}

/// The code written for each control point.
type ControlCodes = HashMap<Id<ControlPoint>, String>;

/// The XML writer with the errors converted to [`ExportError`].
struct Out {
    w: XmlTextWriter,
}

impl Out {
    /// A writer of UTF-8 text, indented, with the XML declaration written.
    fn new() -> Result<Out, ExportError> {
        let mut w = XmlTextWriter::new("utf-8");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).map_err(export_err)?;
        Ok(Out { w })
    }

    /// `WriteStartElement`.
    fn start(&mut self, name: &str) -> Result<(), ExportError> {
        self.w.write_start_element(name).map_err(export_err)
    }

    /// `WriteAttributeString`.
    fn attr(&mut self, name: &str, value: &str) -> Result<(), ExportError> {
        self.w.write_attribute_string(name, value).map_err(export_err)
    }

    /// `WriteElementString`.
    fn elem(&mut self, name: &str, text: &str) -> Result<(), ExportError> {
        self.w.write_element_string(name, text).map_err(export_err)
    }

    /// `WriteString`.
    fn text(&mut self, text: &str) -> Result<(), ExportError> {
        self.w.write_string(text).map_err(export_err)
    }

    /// `WriteEndElement`.
    fn end(&mut self) -> Result<(), ExportError> {
        self.w.write_end_element().map_err(export_err)
    }

    /// Closes the writer and returns the text.
    fn finish(mut self) -> Result<String, ExportError> {
        self.w.close().map_err(export_err)?;
        Ok(self.w.into_string())
    }

    /// The root element `CourseData` of version 3, with its attributes (the first part of `WriteStart`).
    ///
    /// The namespace declaration comes first, as in the files of the C# (`WriteStartElement` with the namespace).
    fn start_course_data_v3(&mut self, creation_time: &CreationTime) -> Result<(), ExportError> {
        self.start("CourseData")?;
        self.attr("xmlns", IOF_3_NAMESPACE)?;
        self.attr("iofVersion", "3.0")?;
        self.attr("createTime", &creation_time.date_time)?;
        self.attr(
            "creator",
            &format!("Purple Pen version {}", pretty_version_string(pp_graphics::version_number::CURRENT)),
        )
    }

    /// The `Event` element with the title of the event (`WriteEventInfo`).
    fn event_info(&mut self, event_db: &EventDB) -> Result<(), ExportError> {
        self.start("Event")?;
        self.elem("Name", &event_db.get_event().title)?;
        self.end()
    }

    /// The teams of a relay course (`ExportRelayVariations3.WriteAllTeams`).
    fn all_teams(
        &mut self,
        relay_variations: &RelayVariations,
        event_db: &EventDB,
        course_id: Id<Course>,
    ) -> Result<(), ExportError> {
        let course_name = event_db.get_course(course_id).map_err(export_err)?.name.clone();
        for team_number in relay_variations.first_team_number()..=relay_variations.last_team_number() {
            self.start("TeamCourseAssignment")?;
            self.elem("BibNumber", &to_string_i32(team_number))?;
            self.elem("TeamName", &to_string_i32(team_number))?;

            for leg_number in 1..=relay_variations.number_of_legs() {
                self.start("TeamMemberCourseAssignment")?;
                let variation_string =
                    relay_variations.get_variation(team_number, leg_number).map_err(export_err)?.code_string;
                self.elem("Leg", &to_string_i32(leg_number))?;
                self.elem("CourseName", &format!("{course_name} {variation_string}"))?;
                self.elem("CourseFamily", &course_name)?;
                self.end()?;
            }
            self.end()?;
        }
        Ok(())
    }
}

/// A class assigned to a course, written after the courses in version 3 (`PendingClassAssignment`).
struct PendingClassAssignment {
    class_name: String,
    course_name: String,
    course_family: Option<String>,
}

/// Writes the IOF XML course data of an event (`ExportXmlBase` and its two subclasses).
pub struct ExportXml<'a> {
    event_db: &'a EventDB,
    /// The bounds of the map, in mm on paper (`mapBounds`).
    map_bounds: RectangleF,
    /// Converts paper coordinates to real world and WGS84 coordinates, when the map has them (`coordinateMapper`).
    coordinate_mapper: Option<&'a CoordinateMapper>,
    creation_time: CreationTime,
}

impl<'a> ExportXml<'a> {
    /// An exporter of an event (the arguments of `WriteXml`), with the time of [`CreationTime::now`].
    pub fn new(
        event_db: &'a EventDB,
        map_bounds: RectangleF,
        coordinate_mapper: Option<&'a CoordinateMapper>,
    ) -> ExportXml<'a> {
        ExportXml { event_db, map_bounds, coordinate_mapper, creation_time: CreationTime::now() }
    }

    /// The same exporter with a fixed creation time (for the tests).
    pub fn with_creation_time(mut self, creation_time: CreationTime) -> ExportXml<'a> {
        self.creation_time = creation_time;
        self
    }

    /// Writes the file of a version (`WriteXml`): UTF-8 without a byte order mark, indented.
    pub fn write_xml(&self, file_name: &str, version: Version) -> Result<(), ExportError> {
        let text = self.xml_text(version)?;
        std::fs::write(file_name, text.as_bytes()).map_err(|e| ExportError::file(&e))
    }

    /// The text of the file of a version: the controls by kind (start and map exchange, normal, finish, crossing
    /// point, with the code prefixes STA, XCHG, CTL, FIN and CROSS for controls without a code), the courses in sorted
    /// order (hidden ones included) and, in version 3, the team assignments of the relay courses.
    pub fn xml_text(&self, version: Version) -> Result<String, ExportError> {
        let mut writer = XmlWriter {
            export: self,
            version,
            out: Out::new()?,
            control_codes: ControlCodes::new(),
            pending_class_assignments: Vec::new(),
        };

        writer.write_start()?;

        writer.write_controls(ControlPointKind::Start, "STA")?;
        writer.write_controls(ControlPointKind::MapExchange, "XCHG")?;
        writer.write_controls(ControlPointKind::Normal, "CTL")?;
        writer.write_controls(ControlPointKind::Finish, "FIN")?;
        writer.write_controls(ControlPointKind::CrossingPoint, "CROSS")?;

        writer.write_courses()?;
        writer.write_team_assignments()?;
        writer.write_end()?;

        writer.out.finish()
    }
}

/// The state of one run of `ExportXmlBase.WriteXml`, with the code of the version.
struct XmlWriter<'e, 'a> {
    export: &'e ExportXml<'a>,
    version: Version,
    out: Out,
    /// The code of each control point written (`controlCodeMap`).
    control_codes: ControlCodes,
    /// The class assignments to write after the courses (version 3).
    pending_class_assignments: Vec<PendingClassAssignment>,
}

impl XmlWriter<'_, '_> {
    /// The event database.
    fn db(&self) -> &EventDB {
        self.export.event_db
    }

    /// The code of a control point that has been written.
    fn code_of(&self, control_id: Id<ControlPoint>) -> Result<String, ExportError> {
        self.control_codes.get(&control_id).cloned().ok_or_else(|| ExportError::new("control without a code"))
    }

    /// The opening of the file (`WriteStart`).
    fn write_start(&mut self) -> Result<(), ExportError> {
        let map_bounds = self.export.map_bounds;
        let map_scale = self.db().get_event().map_scale;
        match self.version {
            Version::V3 => {
                self.out.start_course_data_v3(&self.export.creation_time)?;
                self.out.event_info(self.export.event_db)?;
                self.out.start("RaceCourseData")?;

                self.out.start("Map")?;
                self.out.elem("Scale", &to_string_f32(map_scale))?;

                self.out.start("MapPositionTopLeft")?;
                self.out.attr("x", &to_string_f64(round2(map_bounds.left())))?;
                self.out.attr("y", &to_string_f64(round2(map_bounds.bottom())))?;
                self.out.end()?;

                self.out.start("MapPositionBottomRight")?;
                self.out.attr("x", &to_string_f64(round2(map_bounds.right())))?;
                self.out.attr("y", &to_string_f64(round2(map_bounds.top())))?;
                self.out.end()?;

                self.out.end()
            }
            Version::V2 => {
                self.out.start("CourseData")?;

                self.out.start("IOFVersion")?;
                self.out.attr("version", "2.0.3")?;
                self.out.end()?;

                // The modification date.
                self.out.start("ModifyDate")?;
                self.out.start("Date")?;
                self.out.text(&self.export.creation_time.date)?;
                self.out.end()?;
                self.out.start("Clock")?;
                self.out.text(&self.export.creation_time.clock)?;
                self.out.end()?;
                self.out.end()?;

                self.out.start("Map")?;
                self.out.elem("Scale", &to_string_f32(map_scale))?;
                self.out.start("MapPosition")?;
                self.out.attr("x", &to_string_f64(round2(map_bounds.left())))?;
                self.out.attr("y", &to_string_f64(round2(map_bounds.bottom())))?;
                self.out.end()?;
                self.out.end()
            }
        }
    }

    /// The end of the file (`WriteEnd`).
    fn write_end(&mut self) -> Result<(), ExportError> {
        match self.version {
            Version::V3 => {
                self.out.end()?; // RaceCourseData
                self.out.end() // CourseData
            }
            Version::V2 => self.out.end(),
        }
    }

    /// Writes all the controls of a kind; a control without a code gets the prefix and a counter (`WriteControls`).
    fn write_controls(&mut self, control_kind: ControlPointKind, code_prefix: &str) -> Result<(), ExportError> {
        let mut empty_code_suffix = 1;
        let db = self.export.event_db;

        for control_id in db.all_control_point_ids() {
            let control = db.get_control(control_id).map_err(export_err)?;
            if control.kind == control_kind {
                let code = match control.code.as_deref() {
                    Some(code) if !code.is_empty() => code.to_string(),
                    _ => {
                        let code = format!("{code_prefix}{empty_code_suffix}");
                        empty_code_suffix += 1;
                        code
                    }
                };

                self.control_codes.insert(control_id, code.clone());
                self.write_control_point(control_kind, &control, &code)?;
            }
        }
        Ok(())
    }

    /// Writes a control point (`WriteControlPoint`).
    fn write_control_point(
        &mut self,
        control_kind: ControlPointKind,
        control: &ControlPoint,
        code: &str,
    ) -> Result<(), ExportError> {
        let mapper = self.export.coordinate_mapper;
        match self.version {
            Version::V3 => {
                let control_type = match control_kind {
                    ControlPointKind::Normal => "Control",
                    ControlPointKind::Start | ControlPointKind::MapExchange => "Start",
                    ControlPointKind::Finish => "Finish",
                    ControlPointKind::CrossingPoint => "CrossingPoint",
                    _ => return Ok(()),
                };

                self.out.start("Control")?;
                self.out.attr("type", control_type)?;
                self.out.elem("Id", code)?;

                if let Some(mapper) = mapper
                    && mapper.has_real_world_coords()
                    && mapper.map_projection_type() == MapProjectionType::Known
                    && let Some((lat, lng)) = mapper.get_lat_long(control.location)
                {
                    self.out.start("Position")?;
                    self.out.attr("lng", &to_string_f64(lng))?;
                    self.out.attr("lat", &to_string_f64(lat))?;
                    self.out.end()?;
                }

                self.out.start("MapPosition")?;
                self.out.attr("x", &to_string_f64(round2(control.location.x)))?;
                self.out.attr("y", &to_string_f64(round2(control.location.y)))?;
                self.out.end()?;

                self.out.end()
            }
            Version::V2 => {
                let element_name = match control_kind {
                    ControlPointKind::Start => "StartPoint",
                    ControlPointKind::Normal => "Control",
                    ControlPointKind::Finish => "FinishPoint",
                    _ => return Ok(()), // skips the map exchanges
                };

                self.out.start(element_name)?;
                self.out.elem(&format!("{element_name}Code"), code)?;

                if let Some(mapper) = mapper
                    && mapper.has_real_world_coords()
                    && let Some((real_x, real_y)) = mapper.get_real_world(control.location)
                {
                    self.out.start("ControlPosition")?;
                    self.out.attr("x", &to_string_f64(real_x.round_ties_even()))?;
                    self.out.attr("y", &to_string_f64(real_y.round_ties_even()))?;
                    self.out.end()?;
                }

                self.out.start("MapPosition")?;
                self.out.attr("x", &to_string_f64(round2(control.location.x)))?;
                self.out.attr("y", &to_string_f64(round2(control.location.y)))?;
                self.out.end()?;
                self.out.end()
            }
        }
    }

    /// The class names of a course, separated by commas or bars (`GetClassNames`).
    fn class_names(&self, course_id: Id<Course>) -> Result<Vec<String>, ExportError> {
        let course = self.db().get_course(course_id).map_err(export_err)?;
        match course.secondary_title.as_deref() {
            Some(title) if !title.is_empty() => {
                Ok(title.split([',', '|']).filter(|s| !s.is_empty()).map(|s| s.trim().to_string()).collect())
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Writes all the courses and, in version 3, the class assignments (`WriteCourses`).
    fn write_courses(&mut self) -> Result<(), ExportError> {
        // Sport Software requires that the courses be numbers started at 0.
        let mut course_number = 0;
        for course_id in query_event::sorted_course_ids(self.export.event_db, true).map_err(export_err)? {
            if self.write_course(course_id, course_number)? {
                course_number += 1;
            }
        }

        if self.version == Version::V3 {
            let pending = std::mem::take(&mut self.pending_class_assignments);
            for assignment in &pending {
                self.out.start("ClassCourseAssignment")?;
                self.out.elem("ClassName", &assignment.class_name)?;
                self.out.elem("CourseName", &assignment.course_name)?;
                if let Some(family) = &assignment.course_family {
                    self.out.elem("CourseFamily", family)?;
                }
                self.out.end()?;
            }
        }
        Ok(())
    }

    /// Writes the team assignments of the relay courses (`WriteTeamAssignments`); version 2 has none.
    fn write_team_assignments(&mut self) -> Result<(), ExportError> {
        if self.version == Version::V2 {
            return Ok(());
        }
        let db = self.export.event_db;
        for course_id in query_event::sorted_course_ids(db, true).map_err(export_err)? {
            if query_event::has_variations(db, course_id).map_err(export_err)? {
                let course = db.get_course(course_id).map_err(export_err)?;
                if course.relay_settings.relay_teams > 0 {
                    let relay_variations =
                        RelayVariations::new(db, course_id, &course.relay_settings).map_err(export_err)?;
                    self.out.all_teams(&relay_variations, db, course_id)?;
                }
            }
        }
        Ok(())
    }

    /// Writes a course if it has a start and a finish (`WriteCourse`).
    fn write_course(&mut self, course_id: Id<Course>, course_number: i32) -> Result<bool, ExportError> {
        let db = self.export.event_db;
        // A course must have a start and a finish to be output.
        if !query_event::has_start_control(db, course_id).map_err(export_err)? {
            return Ok(false);
        }
        if !query_event::has_finish_control(db, course_id).map_err(export_err)? {
            return Ok(false);
        }

        let course = db.get_course(course_id).map_err(export_err)?;
        let is_score = course.kind == CourseKind::Score;
        let class_names = self.class_names(course_id)?;

        if self.version == Version::V2 {
            // WriteCourseGroupStart
            self.out.start("Course")?;
            self.out.elem("CourseName", &course.name)?;
            self.out.elem("CourseId", &to_string_i32(course_number))?;
            for class_name in &class_names {
                self.out.elem("ClassShortName", class_name)?;
            }
        }

        // WriteCourseVariations
        if query_event::has_variations(db, course_id).map_err(export_err)? {
            let variations = query_event::get_all_variations(db, course_id).map_err(export_err)?;
            for (variation_number, variation) in variations.iter().enumerate() {
                let designator = CourseDesignator::with_variation(course_id, Some(variation.clone()));
                let variation_number = i32::try_from(variation_number).unwrap_or(i32::MAX);
                self.write_single_course_variation(
                    &designator,
                    &course.name,
                    &class_names,
                    is_score,
                    variation_number,
                    Some(variation),
                )?;
            }
        } else {
            let designator = CourseDesignator::new(course_id);
            self.write_single_course_variation(&designator, &course.name, &class_names, is_score, 0, None)?;
        }

        if self.version == Version::V2 {
            self.out.end()?; // Course
        }
        Ok(true)
    }

    /// Writes one course or one variation of a course (`WriteSingleCourseVariation`).
    fn write_single_course_variation(
        &mut self,
        designator: &CourseDesignator,
        course_name: &str,
        class_names: &[String],
        is_score: bool,
        variation_number: i32,
        variation_info: Option<&VariationInfo>,
    ) -> Result<(), ExportError> {
        let db = self.export.event_db;
        let mut distance_this_leg = 0.0f32;
        let mut sequence_number = 1; // score courses need sequence numbers, even though there is no sequence

        let course_view = CourseView::create_viewing_course_view(db, designator).map_err(export_err)?;

        self.write_course_start(&course_view, course_name, class_names, is_score, variation_number, variation_info)?;

        let mut control_view_index: i32 = 0;
        let views = course_view.control_views();
        while control_view_index >= 0 && (control_view_index as usize) < views.len() {
            let index = control_view_index as usize;
            let control_view = &views[index];
            let kind = db.get_control(control_view.control_id).map_err(export_err)?.kind;

            self.write_course_control(kind, control_view, is_score, &mut sequence_number, &mut distance_this_leg)?;

            if let Some(first) = control_view.leg_length.as_ref().and_then(|l| l.first()) {
                distance_this_leg += *first;
            }

            if is_score {
                control_view_index += 1;
            } else {
                control_view_index = course_view.get_next_control(index);
            }
        }

        // WriteCourseEnd
        self.out.end()
    }

    /// The start of a course or a variation: names, length and climb (`WriteCourseStart`).
    fn write_course_start(
        &mut self,
        course_view: &CourseView,
        course_name: &str,
        class_names: &[String],
        is_score: bool,
        variation_number: i32,
        variation_info: Option<&VariationInfo>,
    ) -> Result<(), ExportError> {
        // Length rounded to the nearest 100 m, climb to the nearest 5 m.
        let length = (f64::from(course_view.max_total_length() / 100.0f32)).round_ties_even() * 100.0;
        let climb = course_view.total_climb();
        let rounded_climb = f64::from(climb / 5.0f32).round() * 5.0;

        match self.version {
            Version::V3 => {
                let (output_course_name, output_family_name) = match variation_info {
                    Some(info) => (format!("{course_name} {}", info.code_string), Some(course_name.to_string())),
                    None => (course_name.to_string(), None),
                };

                self.out.start("Course")?;
                self.out.elem("Name", &output_course_name)?;
                if let Some(family) = &output_family_name {
                    self.out.elem("CourseFamily", family)?;
                }

                if !is_score {
                    self.out.elem("Length", &to_string_f64(length))?;
                    if climb > 0.0 {
                        self.out.elem("Climb", &to_string_f64(rounded_climb))?;
                    }
                }

                // Save the class names for later output.
                for class_name in class_names {
                    self.pending_class_assignments.push(PendingClassAssignment {
                        class_name: class_name.clone(),
                        course_name: output_course_name.clone(),
                        course_family: output_family_name.clone(),
                    });
                }
                Ok(())
            }
            Version::V2 => {
                self.out.start("CourseVariation")?;
                self.out.elem("CourseVariationId", &to_string_i32(variation_number))?;

                if let Some(info) = variation_info {
                    self.out.elem("Name", &info.code_string)?;
                }

                if !is_score {
                    self.out.elem("CourseLength", &to_string_f64(length))?;
                    if climb > 0.0 {
                        self.out.elem("CourseClimb", &to_string_f64(rounded_climb))?;
                    }
                }
                Ok(())
            }
        }
    }

    /// The first symbol id of a control point, if it has one.
    fn first_symbol_id(&self, control_id: Id<ControlPoint>) -> Result<Option<String>, ExportError> {
        let control = self.db().get_control(control_id).map_err(export_err)?;
        Ok(control.symbol_ids.first().cloned().flatten())
    }

    /// The points of the first course control of a control view.
    fn points(&self, control_view: &crate::course_view::ControlView) -> Result<i32, ExportError> {
        let id =
            control_view.course_control_ids.first().copied().ok_or_else(|| ExportError::new("no course control"))?;
        Ok(self.db().get_course_control(id).map_err(export_err)?.points)
    }

    /// Writes a control of a course (`WriteCourseControl`).
    fn write_course_control(
        &mut self,
        kind: ControlPointKind,
        control_view: &crate::course_view::ControlView,
        is_score: bool,
        sequence_number: &mut i32,
        distance_this_leg: &mut f32,
    ) -> Result<(), ExportError> {
        match self.version {
            Version::V3 => {
                if kind == ControlPointKind::MapIssue {
                    return Ok(());
                }

                self.out.start("CourseControl")?;

                match kind {
                    ControlPointKind::Start | ControlPointKind::MapExchange => self.out.attr("type", "Start")?,
                    ControlPointKind::Finish => {
                        self.out.attr("type", "Finish")?;
                        match self.first_symbol_id(control_view.control_id)?.as_deref() {
                            Some("14.1") => self.out.attr("specialInstruction", "TapedRoute")?,
                            Some("14.2") => self.out.attr("specialInstruction", "FunnelTapedRoute")?,
                            _ => {}
                        }
                    }
                    ControlPointKind::Normal => {
                        self.out.attr("type", "Control")?;
                        if is_score {
                            self.out.attr("randomOrder", &to_string_bool(true))?;
                        }
                    }
                    ControlPointKind::CrossingPoint => {
                        self.out.attr("type", "CrossingPoint")?;
                        if self.first_symbol_id(control_view.control_id)?.as_deref() == Some("13.4") {
                            self.out.attr("specialInstruction", "MandatoryOutOfBoundsAreaPassage")?;
                        } else {
                            self.out.attr("specialInstruction", "MandatoryCrossingPoint")?;
                        }
                    }
                    _ => {}
                }

                let code = self.code_of(control_view.control_id)?;
                self.out.elem("Control", &code)?;

                if !is_score && control_view.ordinal > 0 {
                    self.out.elem("MapText", &to_string_i32(control_view.ordinal))?;
                }
                if !is_score && kind != ControlPointKind::Start {
                    self.out.elem("LegLength", &to_string_f64(f64::from(*distance_this_leg).round_ties_even()))?;
                    *distance_this_leg = 0.0;
                }
                if is_score && kind == ControlPointKind::Normal {
                    let points = self.points(control_view)?;
                    if points > 0 {
                        self.out.elem("Score", &to_string_i32(points))?;
                    }
                }

                self.out.end() // CourseControl
            }
            Version::V2 => match kind {
                ControlPointKind::Start => {
                    let code = self.code_of(control_view.control_id)?;
                    self.out.elem("StartPointCode", &code)
                }
                ControlPointKind::Finish => {
                    let code = self.code_of(control_view.control_id)?;
                    self.out.elem("FinishPointCode", &code)?;
                    if !is_score {
                        self.out.elem(
                            "DistanceToFinish",
                            &to_string_f64(f64::from(*distance_this_leg).round_ties_even()),
                        )?;
                        *distance_this_leg = 0.0;
                    }
                    Ok(())
                }
                ControlPointKind::Normal => {
                    self.out.start("CourseControl")?;

                    // With map exchanges, the sequence can be different than the ordinals. We always use the sequence.
                    self.out.elem("Sequence", &to_string_i32(*sequence_number))?;
                    *sequence_number += 1;

                    let code = self.code_of(control_view.control_id)?;
                    self.out.elem("ControlCode", &code)?;

                    if !is_score {
                        self.out.elem("LegLength", &to_string_f64(f64::from(*distance_this_leg).round_ties_even()))?;
                        *distance_this_leg = 0.0;
                    } else {
                        let points = self.points(control_view)?;
                        if points > 0 {
                            self.out.elem("ScoreOPoints", &to_string_i32(points))?;
                        }
                    }

                    self.out.end() // CourseControl
                }
                // Map exchanges and crossing points are intentionally skipped.
                _ => Ok(()),
            },
        }
    }
}

/// Writes the team assignments of a relay course as an IOF XML 3.0 file (`ExportRelayVariations3.WriteFullXml`).
pub fn write_relay_variations_xml(
    file_name: &str,
    relay_variations: &RelayVariations,
    event_db: &EventDB,
    course_id: Id<Course>,
) -> Result<(), ExportError> {
    let text = relay_variations_xml_text(relay_variations, event_db, course_id, &CreationTime::now())?;
    std::fs::write(file_name, text.as_bytes()).map_err(|e| ExportError::file(&e))
}

/// The text of [`write_relay_variations_xml`] with a given creation time.
pub fn relay_variations_xml_text(
    relay_variations: &RelayVariations,
    event_db: &EventDB,
    course_id: Id<Course>,
    creation_time: &CreationTime,
) -> Result<String, ExportError> {
    let mut out = Out::new()?;
    out.start_course_data_v3(creation_time)?;
    out.event_info(event_db)?;
    out.start("RaceCourseData")?;
    out.all_teams(relay_variations, event_db, course_id)?;
    out.end()?; // RaceCourseData
    out.end()?; // CourseData
    out.finish()
}
