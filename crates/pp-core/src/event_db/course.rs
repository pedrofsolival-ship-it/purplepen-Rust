//! `Course`: a course (normal or score) with its print areas, options and relay settings.

use super::course_control::CourseControl;
use super::kinds::{ControlLabelKind, CourseKind, DescriptionKind};
use super::map_crop::MapCrop;
use super::print_area::PrintArea;
use super::relay::{PartOptions, RelaySettings};
use super::util;
use super::validate::ValidateInfo;
use crate::errors::ApplicationException;
use crate::geometry::RectangleF;
use crate::object_store::{Id, StorableObject};
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::dictionary::Dictionary;
use pp_dotnet::error::DotNetError;
use pp_dotnet::xml_convert;

/// A course (`Course`).
#[derive(Debug, Clone)]
pub struct Course {
    /// The kind of course (`kind`).
    pub kind: CourseKind,
    /// Name of the course (`name`; never null here, C# allows null only in a default-constructed course).
    pub name: String,
    /// Hide variation codes from the description on the map (`hideVariationsOnMap`).
    pub hide_variations_on_map: bool,
    /// Kind of label for controls on the map (`labelKind`).
    pub label_kind: ControlLabelKind,
    /// Order this course is sorted in; must be greater than 0 and unique among all courses (`sortOrder`).
    pub sort_order: i32,
    /// Secondary title line, or `None` if none (`secondaryTitle`).
    pub secondary_title: Option<String>,
    /// Print scale of the course (`printScale`).
    pub print_scale: f32,
    /// Climb in meters, or negative for no climb (`climb`).
    pub climb: f32,
    /// Course length, or `None` for automatic measurement (`overrideCourseLength`).
    pub override_course_length: Option<f32>,
    /// True if the measured length of the course follows the best route choice of each leg that has route choice
    /// lines, instead of the straight leg line (`route-choice-length` in the file).
    pub route_choice_length: bool,
    /// Competitor load, or negative for no load set (`load`).
    pub load: i32,
    /// Ordinal number of the first control, usually 1 for a normal course (`firstControlOrdinal`).
    pub first_control_ordinal: i32,
    /// Column for the score, or -1 for none; must be -1 for a non-score course (`scoreColumn`).
    pub score_column: i32,
    /// True for "provisional" courses that should not be included in reports (`hideFromReports`).
    pub hide_from_reports: bool,
    /// Kind of description to print (`descKind`).
    pub desc_kind: DescriptionKind,
    /// The print area (`printArea`; never null here).
    pub print_area: PrintArea,
    /// Print area of the parts, by part number (`partPrintAreas`).
    pub part_print_areas: Dictionary<i32, PrintArea>,
    /// The crop of the map for this course, instead of the one of the event (not in the C#).
    pub map_crop: Option<MapCrop>,
    /// The crops of the map of the parts, by part number (not in the C#).
    pub part_map_crops: Dictionary<i32, MapCrop>,
    /// Options of the parts, by part number (`partOptions`).
    pub part_options: Dictionary<i32, PartOptions>,
    /// The relay settings (`relaySettings`).
    pub relay_settings: RelaySettings,
    /// Id of the first course control; none if the course has no controls (`firstCourseControl`).
    pub first_course_control: Id<CourseControl>,
}

impl Default for Course {
    /// A course as made by the C# default constructor: empty dictionaries and default relay settings, every
    /// other value zero.
    fn default() -> Self {
        Course {
            kind: CourseKind::default(),
            name: String::new(),
            hide_variations_on_map: false,
            label_kind: ControlLabelKind::default(),
            sort_order: 0,
            secondary_title: None,
            print_scale: 0.0,
            climb: 0.0,
            override_course_length: None,
            route_choice_length: false,
            load: 0,
            first_control_ordinal: 0,
            score_column: 0,
            hide_from_reports: false,
            desc_kind: DescriptionKind::default(),
            print_area: PrintArea::default(),
            part_print_areas: Dictionary::new(),
            map_crop: None,
            part_map_crops: Dictionary::new(),
            part_options: Dictionary::new(),
            relay_settings: RelaySettings::default(),
            first_course_control: Id::none(),
        }
    }
}

impl Course {
    /// Creates a course (`new Course(kind, name, printScale, sortOrder)`).
    pub fn new(kind: CourseKind, name: &str, print_scale: f32, sort_order: i32) -> Course {
        Course {
            kind,
            name: name.to_string(),
            print_scale,
            sort_order,
            label_kind: if kind == CourseKind::Score { ControlLabelKind::Code } else { ControlLabelKind::Sequence },
            climb: -1.0,
            load: -1,
            first_control_ordinal: 1,
            score_column: -1,
            print_area: PrintArea::default_print_area(),
            ..Course::default()
        }
    }

    /// Checks the course and records its sort order and course controls (`Validate`): the first rule that is
    /// broken is returned as an `ApplicationException`.
    pub fn validate(&self, id: Id<Course>, validate_info: &mut ValidateInfo) -> Result<(), ApplicationException> {
        if self.sort_order <= 0 {
            return Err(ApplicationException::new(format!("Course '{id}' has invalid sort order {}", self.sort_order)));
        }
        if self.first_control_ordinal <= 0 {
            return Err(ApplicationException::new(format!(
                "Course '{id}' has invalid first control number {}",
                self.first_control_ordinal
            )));
        }
        if self.kind != CourseKind::Score
            && matches!(
                self.label_kind,
                ControlLabelKind::CodeAndScore | ControlLabelKind::SequenceAndScore | ControlLabelKind::Score
            )
        {
            return Err(ApplicationException::new(format!(
                "Course '{id}' has invalid label kind {:?} for non-score course",
                self.label_kind
            )));
        }
        if self.kind == CourseKind::Normal && self.score_column != -1 {
            return Err(ApplicationException::new(format!(
                "Course '{id}' has invalid score column {}",
                self.score_column
            )));
        }

        // Check that no sort order is used more than once.
        if let Some(other) = validate_info.sort_orders.get(&self.sort_order) {
            return Err(ApplicationException::new(format!(
                "Courses '{id}' and '{other}' both have sort order {}",
                self.sort_order
            )));
        }
        validate_info.sort_orders.insert(self.sort_order, id);

        // Traverse the course control links, to make sure every course control is used once and only once.
        self.validate_course_controls_to_join(self.first_course_control, Id::none(), id, validate_info)
    }

    /// Validates a string of course controls until a join control (or the end of the course when `id_join` is
    /// none) is reached.
    fn validate_course_controls_to_join(
        &self,
        mut next_course_control: Id<CourseControl>,
        id_join: Id<CourseControl>,
        id_course: Id<Course>,
        validate_info: &mut ValidateInfo,
    ) -> Result<(), ApplicationException> {
        let db = validate_info.db()?;
        while next_course_control.is_not_none() && next_course_control != id_join {
            let course_ctl = db.get_course_control(next_course_control)?;

            if course_ctl.split {
                if self.kind == CourseKind::Score {
                    return Err(ApplicationException::new("Score courses cannot have split variations"));
                }
                let Some(split_course_controls) = &course_ctl.split_course_controls else {
                    return Err(ApplicationException::new("no variations listed for variation start control"));
                };

                // Validate all other branches but this one.
                for &branch in split_course_controls {
                    if branch != next_course_control {
                        self.validate_course_control(branch, id_course, validate_info)?;
                        let branch_next = db.get_course_control(branch)?.next_course_control;
                        self.validate_course_controls_to_join(
                            branch_next,
                            course_ctl.split_end,
                            id_course,
                            validate_info,
                        )?;
                    }
                }
            }

            self.validate_course_control(next_course_control, id_course, validate_info)?;
            next_course_control = course_ctl.next_course_control;
        }

        if next_course_control != id_join {
            return Err(ApplicationException::new("join control not reached"));
        }
        Ok(())
    }

    /// Checks that a course control exists and is used by only one course, and records its use.
    fn validate_course_control(
        &self,
        course_control: Id<CourseControl>,
        id_course: Id<Course>,
        validate_info: &mut ValidateInfo,
    ) -> Result<(), ApplicationException> {
        validate_info.db()?.check_course_control_id(course_control)?;
        if let Some(used_by) = validate_info.used_course_controls.get(&course_control) {
            return Err(ApplicationException::new(format!(
                "Course control {course_control} already used by course {used_by}"
            )));
        }
        validate_info.used_course_controls.insert(course_control, id_course);
        Ok(())
    }

    /// Updates the unknown page sizes after reading, based on the map scale (`UpdateUnknownPageSizes`). The
    /// culture chooses between metric and English paper and is only consulted when a page size is unknown.
    pub fn update_unknown_page_sizes(
        &mut self,
        map_bounds: RectangleF,
        map_scale: f32,
        culture_name: &str,
    ) -> Result<(), DotNetError> {
        let scale_ratio = if map_scale > 0.0 && self.print_scale > 0.0 { self.print_scale / map_scale } else { 1.0 };
        self.print_area.update_unknown_page_size(map_bounds, scale_ratio, culture_name)?;
        let parts: Vec<i32> = self.part_print_areas.keys().copied().collect();
        for part in parts {
            if let Some(mut area) = self.part_print_areas.get(&part).copied() {
                area.update_unknown_page_size(map_bounds, scale_ratio, culture_name)?;
                self.part_print_areas.insert(part, area);
            }
        }
        Ok(())
    }
}

impl PartialEq for Course {
    /// Field by field (`Equals`); the part print areas and part options are compared by part number.
    fn eq(&self, other: &Self) -> bool {
        if other.kind != self.kind
            || other.label_kind != self.label_kind
            || other.name != self.name
            || other.hide_variations_on_map != self.hide_variations_on_map
            || other.sort_order != self.sort_order
            || other.climb != self.climb
            || other.override_course_length != self.override_course_length
            || other.route_choice_length != self.route_choice_length
            || other.load != self.load
            || other.print_scale != self.print_scale
            || other.desc_kind != self.desc_kind
            || other.secondary_title != self.secondary_title
            || other.first_course_control != self.first_course_control
            || other.print_area != self.print_area
            || other.first_control_ordinal != self.first_control_ordinal
            || other.score_column != self.score_column
            || other.part_print_areas.len() != self.part_print_areas.len()
            || other.hide_from_reports != self.hide_from_reports
            || other.map_crop != self.map_crop
            || other.part_map_crops.len() != self.part_map_crops.len()
        {
            return false;
        }
        for (part, area) in self.part_print_areas.iter() {
            if other.part_print_areas.get(part) != Some(area) {
                return false;
            }
        }
        for (part, crop) in self.part_map_crops.iter() {
            if other.part_map_crops.get(part) != Some(crop) {
                return false;
            }
        }
        if other.part_options.len() != self.part_options.len() || other.relay_settings != self.relay_settings {
            return false;
        }
        for (part, options) in self.part_options.iter() {
            if other.part_options.get(part) != Some(options) {
                return false;
            }
        }
        true
    }
}

impl StorableObject for Course {
    /// The element name, `course`.
    fn element_name(&self) -> &str {
        "course"
    }

    /// Reads the attributes and the sub-elements of a `course` element (`ReadAttributesAndContent`).
    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        let kind_text = xmlinput.get_attribute_string("kind")?;
        self.kind = match kind_text.as_str() {
            "normal" => CourseKind::Normal,
            "score" => CourseKind::Score,
            _ => return Err(xmlinput.bad_xml(&format!("Invalid course kind '{kind_text}'"))),
        };

        // 0 sort orders are fixed up later in EventDB.FixCourseSortOrders().
        self.sort_order = xmlinput.get_attribute_int_or("order", 0)?;

        self.name = String::new();
        self.print_scale = 15000.0;
        self.desc_kind = DescriptionKind::Symbols;
        self.first_course_control = Id::none();
        self.first_control_ordinal = 1;
        self.label_kind =
            if self.kind == CourseKind::Score { ControlLabelKind::Code } else { ControlLabelKind::Sequence };
        self.score_column = if self.kind == CourseKind::Score { 0 } else { -1 };

        let mut print_area: Option<PrintArea> = None;
        let names = [
            "name",
            "secondary-title",
            "first",
            "print-area",
            "map-crop",
            "options",
            "labels",
            "part-options",
            "relay",
            "relay-branch",
        ];
        let mut first = true;
        while xmlinput.find_sub_element(first, &names)? {
            let element = xmlinput.name().to_string();
            match element.as_str() {
                "name" => {
                    self.hide_variations_on_map = xmlinput.get_attribute_bool_or("hide-variations-on-map", false)?;
                    self.name = xmlinput.get_content_string()?;
                }

                "secondary-title" => {
                    self.secondary_title = Some(xmlinput.get_content_string()?);
                }

                "first" => {
                    self.first_course_control = Id::new(xmlinput.get_attribute_int("course-control")?);
                    self.first_control_ordinal = xmlinput.get_attribute_int_or("control-number", 1)?;
                    xmlinput.skip()?;
                }

                "print-area" => {
                    let mut area = PrintArea::default();
                    let part = xmlinput.get_attribute_int_or("part", -1)?;
                    area.read_attributes_and_content(xmlinput)?;
                    if part == -1 {
                        print_area = Some(area);
                    } else {
                        self.part_print_areas.insert(part, area);
                    }
                }

                "map-crop" => {
                    let part = xmlinput.get_attribute_int_or("part", -1)?;
                    if let Some(crop) = MapCrop::read_xml(xmlinput)? {
                        if part == -1 {
                            self.map_crop = Some(crop);
                        } else {
                            self.part_map_crops.insert(part, crop);
                        }
                    }
                }

                "options" => {
                    self.print_scale = xmlinput.get_attribute_float("print-scale")?;
                    self.climb = xmlinput.get_attribute_float_or("climb", -1.0)?;
                    self.load = xmlinput.get_attribute_int_or("load", -1)?;
                    if self.kind == CourseKind::Score {
                        self.score_column = util::read_score_column_attribute(xmlinput);
                    }
                    self.desc_kind = util::read_description_kind_attribute(xmlinput)?;
                    self.hide_from_reports = xmlinput.get_attribute_bool_or("hide-from-reports", false)?;

                    let len = xmlinput.get_attribute_float_or("course-length", -1.0)?;
                    self.override_course_length = if len > 0.0 { Some(len) } else { None };
                    self.route_choice_length = xmlinput.get_attribute_bool_or("route-choice-length", false)?;

                    xmlinput.skip()?;
                }

                "part-options" => {
                    let part = xmlinput.get_attribute_int_or("part", -1)?;
                    let show_finish = xmlinput.get_attribute_bool("show-finish")?;
                    if part != -1 {
                        self.part_options.insert(part, PartOptions { show_finish });
                    }
                    xmlinput.skip()?;
                }

                "labels" => {
                    let label_kind_text = xmlinput.get_attribute_string("label-kind")?;
                    self.label_kind = match label_kind_text.as_str() {
                        "sequence" => ControlLabelKind::Sequence,
                        "code" => ControlLabelKind::Code,
                        "sequence-and-code" => ControlLabelKind::SequenceAndCode,
                        "sequence-and-score" => ControlLabelKind::SequenceAndScore,
                        "code-and-score" => ControlLabelKind::CodeAndScore,
                        "score" => ControlLabelKind::Score,
                        _ => ControlLabelKind::Sequence,
                    };
                    xmlinput.skip()?;
                }

                "relay" => {
                    self.relay_settings.first_team_number = xmlinput.get_attribute_int_or("first-team", 1)?;
                    self.relay_settings.relay_teams = xmlinput.get_attribute_int_or("teams", 0)?;
                    self.relay_settings.relay_legs = xmlinput.get_attribute_int_or("legs", 1)?;
                    xmlinput.skip()?;
                }

                "relay-branch" => {
                    let code = xmlinput.get_attribute_string("branch")?;
                    let leg = xmlinput.get_attribute_int_or("leg", -1)?;
                    let mut chars = code.chars();
                    if let (Some(c), None) = (chars.next(), chars.next())
                        && c.len_utf16() == 1
                        && leg >= 1
                    {
                        self.relay_settings.relay_branch_assignments.add_branch_assignment(c, leg - 1);
                    }
                    xmlinput.skip()?;
                }

                _ => {}
            }

            first = false;
        }

        self.print_area = print_area.unwrap_or_else(PrintArea::default_print_area);
        Ok(())
    }

    /// Writes the attributes and the sub-elements of a `course` element (`WriteAttributesAndContent`).
    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        let kind_text = match self.kind {
            CourseKind::Normal => "normal",
            CourseKind::Score => "score",
        };
        xmloutput.write_attribute_string("kind", kind_text)?;
        xmloutput.write_attribute_string("order", &xml_convert::to_string_i32(self.sort_order))?;

        xmloutput.write_start_element("name")?;
        if self.hide_variations_on_map {
            xmloutput.write_attribute_string(
                "hide-variations-on-map",
                &xml_convert::to_string_bool(self.hide_variations_on_map),
            )?;
        }
        xmloutput.write_string(&self.name)?;
        xmloutput.write_end_element()?;

        if let Some(title) = &self.secondary_title {
            xmloutput.write_element_string("secondary-title", title)?;
        }

        let label_kind_text = match self.label_kind {
            ControlLabelKind::Sequence => "sequence",
            ControlLabelKind::Code => "code",
            ControlLabelKind::SequenceAndCode => "sequence-and-code",
            ControlLabelKind::SequenceAndScore => "sequence-and-score",
            ControlLabelKind::CodeAndScore => "code-and-score",
            ControlLabelKind::Score => "score",
        };
        xmloutput.write_start_element("labels")?;
        xmloutput.write_attribute_string("label-kind", label_kind_text)?;
        xmloutput.write_end_element()?;

        if self.first_course_control.is_not_none() {
            xmloutput.write_start_element("first")?;
            xmloutput
                .write_attribute_string("course-control", &xml_convert::to_string_i32(self.first_course_control.id))?;
            if self.first_control_ordinal != 1 {
                xmloutput.write_attribute_string(
                    "control-number",
                    &xml_convert::to_string_i32(self.first_control_ordinal),
                )?;
            }
            xmloutput.write_end_element()?;
        }

        self.print_area.write_attributes_and_content(xmloutput, -1)?;

        for (part, area) in self.part_print_areas.iter() {
            area.write_attributes_and_content(xmloutput, *part)?;
        }

        if let Some(crop) = &self.map_crop {
            crop.write_xml(xmloutput, -1)?;
        }
        for (part, crop) in self.part_map_crops.iter() {
            crop.write_xml(xmloutput, *part)?;
        }

        xmloutput.write_start_element("options")?;
        xmloutput.write_attribute_string("print-scale", &xml_convert::to_string_f32(self.print_scale))?;
        if self.climb >= 0.0 {
            xmloutput.write_attribute_string("climb", &xml_convert::to_string_f32(self.climb))?;
        }
        if self.load >= 0 {
            xmloutput.write_attribute_string("load", &xml_convert::to_string_i32(self.load))?;
        }
        if let Some(length) = self.override_course_length {
            xmloutput.write_attribute_string("course-length", &xml_convert::to_string_f32(length))?;
        }
        if self.route_choice_length {
            xmloutput.write_attribute_string("route-choice-length", &xml_convert::to_string_bool(true))?;
        }
        xmloutput.write_attribute_string("hide-from-reports", &xml_convert::to_string_bool(self.hide_from_reports))?;

        if self.kind == CourseKind::Score {
            util::write_score_column_attribute(xmloutput, self.score_column)?;
        }
        util::write_description_kind_attribute(xmloutput, self.desc_kind)?;
        xmloutput.write_end_element()?;

        let relay = &self.relay_settings;
        if relay.relay_teams > 0 || relay.relay_legs > 1 {
            xmloutput.write_start_element("relay")?;
            xmloutput.write_attribute_string("first-team", &xml_convert::to_string_i32(relay.first_team_number))?;
            xmloutput.write_attribute_string("teams", &xml_convert::to_string_i32(relay.relay_teams))?;
            xmloutput.write_attribute_string("legs", &xml_convert::to_string_i32(relay.relay_legs))?;
            xmloutput.write_end_element()?;
        }

        for (code, leg) in relay.relay_branch_assignments.all_assignments() {
            xmloutput.write_start_element("relay-branch")?;
            xmloutput.write_attribute_string("branch", &code.to_string())?;
            xmloutput.write_attribute_string("leg", &xml_convert::to_string_i32(leg + 1))?;
            xmloutput.write_end_element()?;
        }

        for (part, options) in self.part_options.iter() {
            xmloutput.write_start_element("part-options")?;
            xmloutput.write_attribute_string("part", &xml_convert::to_string_i32(*part))?;
            xmloutput.write_attribute_string("show-finish", &xml_convert::to_string_bool(options.show_finish))?;
            xmloutput.write_end_element()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_output::Formatting;

    /// Writes a course as a `course` element and reads it back (`RoundTripCourses`, one object).
    fn round_trip(course: &Course) -> (String, Course) {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).unwrap();
        w.write_start_element("courses").unwrap();
        w.write_start_element(course.element_name()).unwrap();
        w.write_attribute_string("id", "1").unwrap();
        course.write_attributes_and_content(&mut w).unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        let text = w.into_string();

        let mut input = XmlInput::from_text(&text, "test.xml").unwrap();
        input.move_to_content().unwrap();
        input.read().unwrap();
        input.move_to_content().unwrap();
        assert_eq!(input.name(), "course");
        let mut read = Course::default();
        read.read_attributes_and_content(&mut input).unwrap();
        (text, read)
    }

    /// Gives a print area a fixed page size, independent of the default page of the culture.
    fn with_page(mut area: PrintArea) -> PrintArea {
        area.page_width = 827;
        area.page_height = 1169;
        area.page_margins = 20;
        area.page_landscape = true;
        area
    }

    /// A rectangle used by the tests.
    fn rect(x: f32, y: f32, w: f32, h: f32) -> RectangleF {
        RectangleF::new(x, y, w, h)
    }

    /// Courses with every optional field survive write and read.
    #[test]
    fn round_trip_courses() {
        let mut course1 = Course::new(CourseKind::Normal, "White", 15000.0, 1);
        course1.desc_kind = DescriptionKind::Symbols;
        course1.secondary_title = Some("White is right".to_string());
        course1.load = 0;
        course1.first_course_control = Id::new(1);
        course1.print_area = with_page(PrintArea::new(true, true, rect(0.0, 0.0, 200.0, 300.0), 1.0, "en-GB").unwrap());

        let mut course2 = Course::new(CourseKind::Normal, "Yellow", 15000.0, 2);
        course2.hide_variations_on_map = true;
        course2.desc_kind = DescriptionKind::SymbolsAndText;
        course2.climb = 95.0;
        course2.label_kind = ControlLabelKind::Code;
        course2.print_area =
            with_page(PrintArea::new(false, true, rect(50.0, 70.0, 200.0, 100.0), 1.0, "en-GB").unwrap());
        course2
            .part_print_areas
            .insert(1, with_page(PrintArea::new(false, false, rect(10.0, 20.0, 30.0, 40.0), 1.1, "en-GB").unwrap()));
        course2
            .part_print_areas
            .insert(0, with_page(PrintArea::new(true, false, rect(70.0, 10.0, 130.0, 140.0), 1.0, "en-GB").unwrap()));
        course2.part_options.insert(1, PartOptions { show_finish: true });
        course2.part_options.insert(0, PartOptions { show_finish: false });
        course2.relay_settings = RelaySettings::with_first_team(6, 43, 3);
        course2.relay_settings.relay_branch_assignments.add_branch_assignment('B', 1);

        let mut course3 = Course::new(CourseKind::Score, "Score", 10000.0, 3);
        course3.label_kind = ControlLabelKind::SequenceAndScore;
        course3.score_column = 7;
        course3.first_control_ordinal = 5;
        course3.first_course_control = Id::new(4);
        course3.override_course_length = Some(4200.0);
        course3.hide_from_reports = true;
        course3.load = 12;

        for course in [course1, course2, course3] {
            let (text, read) = round_trip(&course);
            assert_eq!(read, course, "{text}");
            assert_eq!(round_trip(&read).0, text);
        }
    }

    /// A new score course has the documented defaults and clones equal.
    #[test]
    fn new_course_defaults() {
        let c = Course::new(CourseKind::Score, "S", 5000.0, 4);
        assert_eq!(c.label_kind, ControlLabelKind::Code);
        assert_eq!((c.climb, c.load, c.first_control_ordinal, c.score_column), (-1.0, -1, 1, -1));
        assert_eq!(c.print_area, PrintArea::default_print_area());
        assert_eq!(c.clone(), c);
    }
}
