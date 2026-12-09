//! `CourseControl`: a control position on one course.

use super::control_point::ControlPoint;
use super::kinds::ControlPointKind;
use super::validate::ValidateInfo;
use crate::errors::ApplicationException;
use crate::object_store::{Id, StorableObject};
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::xml_convert;

/// Describes a control position on one course (`CourseControl`).
#[derive(Debug, Clone, Default)]
pub struct CourseControl {
    /// Id of the control (`control`).
    pub control: Id<ControlPoint>,
    /// Is this control a map exchange? Must be true for `ControlPointKind::MapExchange` (`exchange`).
    pub exchange: bool,
    /// Only if `exchange` is true: use the map flip symbol on the control description (`exchangeIsFlip`).
    pub exchange_is_flip: bool,
    /// Is this the first control before a variation split (`split`)?
    pub split: bool,
    /// If `split` is true, indicates a loop rather than a fork (`loop`).
    pub loop_: bool,
    /// If a split, the course control that ends the split; the same as this one for a loop (`splitEnd`).
    pub split_end: Id<CourseControl>,
    /// The next control, or none if this is the last control of the course (`nextCourseControl`).
    pub next_course_control: Id<CourseControl>,
    /// `None` if `split` is false. Otherwise the set of course controls in the split, including this one; for a
    /// loop the first is the loop exit (`splitCourseControls`).
    pub split_course_controls: Option<Vec<Id<CourseControl>>>,
    /// If true, `number_delta_x` and `number_delta_y` show where to place the code; if false the default
    /// location is used (`customNumberPlacement`).
    pub custom_number_placement: bool,
    /// Where to place the control number relative to the control point, x part; only used if
    /// `custom_number_placement` is true (`numberDeltaX`).
    pub number_delta_x: f32,
    /// Where to place the control number relative to the control point, y part (`numberDeltaY`).
    pub number_delta_y: f32,
    /// Points for score-O (`points`).
    pub points: i32,
    /// Description text to show before this course control (`descTextBefore`).
    pub desc_text_before: Option<String>,
    /// Description text to show after this course control (`descTextAfter`).
    pub desc_text_after: Option<String>,
}

impl CourseControl {
    /// Creates a course control (`new CourseControl(controlId, nextCourseControl)`).
    pub fn new(control_id: Id<ControlPoint>, next_course_control: Id<CourseControl>) -> CourseControl {
        CourseControl { control: control_id, next_course_control, ..CourseControl::default() }
    }

    /// Checks the course control (`Validate`): the first rule that is broken is returned as an
    /// `ApplicationException`.
    pub fn validate(&self, id: Id<CourseControl>, validate_info: &ValidateInfo) -> Result<(), ApplicationException> {
        let err = |message: String| Err(ApplicationException::new(message));
        if self.points < 0 {
            return err(format!("Course control '{id}' should not have negative points"));
        }

        if self.control.is_none() {
            return err(format!("Course control '{id}' must have a control"));
        }
        let db = validate_info.db()?;
        db.check_control_id(self.control)?;

        let control_kind = db.get_control(self.control)?.kind;
        if control_kind == ControlPointKind::MapExchange && !self.exchange {
            return err(format!("Course control '{id}' should be marked as a map exchange"));
        }
        if self.exchange && control_kind != ControlPointKind::MapExchange && control_kind != ControlPointKind::Normal {
            return err(format!("Course control '{id}' is a exchange, but is not a control or map exchange"));
        }
        if self.exchange_is_flip && !self.exchange {
            return err(format!("Course control '{id}' is a flip, but is not a map exchange"));
        }

        if self.split {
            let Some(split_course_controls) = &self.split_course_controls else {
                return err(format!("Course control '{id}' must have next control array"));
            };
            if split_course_controls.len() < 2 {
                return err(format!("Course control '{id}' must have next control array with at least two controls."));
            }
            for &other_id in split_course_controls {
                db.check_course_control_id(other_id)?;
                let other = db.get_course_control(other_id)?;
                let other_id_num = other_id.id;
                if other.control != self.control {
                    return err(format!("Course control '{id}' and '{other_id_num}' should have same control."));
                }
                if other.exchange != self.exchange {
                    return err(format!("Course control '{id}' and '{other_id_num}' should have same exchange."));
                }
                if other.split_end != self.split_end {
                    return err(format!("Course control '{id}' and '{other_id_num}' should have same split end."));
                }
                if !other.split {
                    return err(format!("Course control '{other_id_num}' should be split, because '{id}' is."));
                }
                let other_len = other.split_course_controls.as_ref().map_or(0, Vec::len);
                if other_len != split_course_controls.len() {
                    return err(format!(
                        "Course control '{id}' and '{other_id_num}' should have same length of split."
                    ));
                }
                if !other.split_course_controls.as_ref().is_some_and(|list| list.contains(&id)) {
                    return err(format!(
                        "Course control '{other_id_num}' should contain '{id}' in splitCourseControls."
                    ));
                }
            }
        } else {
            if self.split_course_controls.is_some() {
                return err(format!("Course control '{id}' must not have next control array"));
            }
            if self.next_course_control.is_not_none() {
                db.check_course_control_id(self.next_course_control)?;
            }
        }

        if !validate_info.used_course_controls.contains_key(&id) {
            return err(format!("Course control '{id}' not used by any course"));
        }
        Ok(())
    }
}

impl PartialEq for CourseControl {
    /// Field by field (`Equals`). As in the C#, the loop flag is ignored and the custom number position only
    /// differs when both of its coordinates differ.
    fn eq(&self, other: &Self) -> bool {
        if other.control != self.control
            || other.split != self.split
            || other.split_end != self.split_end
            || other.exchange != self.exchange
            || other.exchange_is_flip != self.exchange_is_flip
            || other.points != self.points
        {
            return false;
        }

        if self.split && other.split_course_controls != self.split_course_controls {
            return false;
        }

        if other.next_course_control != self.next_course_control
            || other.custom_number_placement != self.custom_number_placement
        {
            return false;
        }
        if self.custom_number_placement
            && other.number_delta_x != self.number_delta_x
            && other.number_delta_y != self.number_delta_y
        {
            return false;
        }

        other.desc_text_before == self.desc_text_before && other.desc_text_after == self.desc_text_after
    }
}

impl StorableObject for CourseControl {
    /// The element name, `course-control`.
    fn element_name(&self) -> &str {
        "course-control"
    }

    /// Reads the attributes and the sub-elements of a `course-control` element (`ReadAttributesAndContent`).
    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        let _my_id = xmlinput.get_attribute_int("id")?;

        self.next_course_control = Id::none();
        self.split_course_controls = None;
        self.control = Id::new(xmlinput.get_attribute_int("control")?);

        let variation_type = xmlinput.get_attribute_string_or("variation", "");
        match variation_type.as_str() {
            "fork" => {
                self.split = true;
                self.loop_ = false;
            }
            "loop" => {
                self.split = true;
                self.loop_ = true;
            }
            _ => self.split = false,
        }
        if self.split {
            self.split_end = Id::new(xmlinput.get_attribute_int("variation-end")?);
        }
        self.exchange = xmlinput.get_attribute_bool_or("map-exchange", false)?;
        // A flip is not possible without an exchange.
        self.exchange_is_flip = if self.exchange { xmlinput.get_attribute_bool_or("map-flip", false)? } else { false };
        self.points = xmlinput.get_attribute_int_or("points", 0)?;

        let mut variation_course_controls: Option<Vec<Id<CourseControl>>> = None;

        let mut first = true;
        while xmlinput.find_sub_element(first, &["next", "variation", "number-location", "description-text-line"])? {
            let element = xmlinput.name().to_string();
            match element.as_str() {
                "next" => {
                    xmlinput.check_element("next")?;
                    self.next_course_control = Id::new(xmlinput.get_attribute_int("course-control")?);
                    xmlinput.skip()?;
                }

                "variation" => {
                    xmlinput.check_element("variation")?;
                    let id = Id::new(xmlinput.get_attribute_int("course-control")?);
                    variation_course_controls.get_or_insert_with(Vec::new).push(id);
                    xmlinput.skip()?;
                }

                "number-location" => {
                    xmlinput.check_element("number-location")?;
                    self.custom_number_placement = true;
                    self.number_delta_x = xmlinput.get_attribute_float("x")?;
                    self.number_delta_y = xmlinput.get_attribute_float("y")?;
                    xmlinput.skip()?;
                }

                "description-text-line" => {
                    xmlinput.check_element("description-text-line")?;
                    let location = xmlinput.get_attribute_string("location")?;
                    if location == "before" {
                        self.desc_text_before = Some(xmlinput.get_content_string()?);
                    } else if location == "after" {
                        self.desc_text_after = Some(xmlinput.get_content_string()?);
                    } else {
                        return Err(xmlinput
                            .bad_xml("location attribute on description-text-line must be \"before\" or \"after\""));
                    }
                }

                _ => {}
            }
            first = false;
        }

        if !self.split && variation_course_controls.is_some() {
            return Err(xmlinput.bad_xml("Non-variation course control shouldn't have variation sub-element."));
        }

        if variation_course_controls.is_some() {
            self.split_course_controls = variation_course_controls;
        }
        Ok(())
    }

    /// Writes the attributes and the sub-elements of a `course-control` element (`WriteAttributesAndContent`).
    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        xmloutput.write_attribute_string("control", &xml_convert::to_string_i32(self.control.id))?;
        if self.split {
            xmloutput.write_attribute_string("variation", if self.loop_ { "loop" } else { "fork" })?;
            xmloutput.write_attribute_string("variation-end", &xml_convert::to_string_i32(self.split_end.id))?;
        }
        if self.exchange {
            xmloutput.write_attribute_string("map-exchange", &xml_convert::to_string_bool(true))?;
        }
        if self.exchange_is_flip && self.exchange {
            xmloutput.write_attribute_string("map-flip", &xml_convert::to_string_bool(true))?;
        }
        if self.points != 0 {
            xmloutput.write_attribute_string("points", &xml_convert::to_string_i32(self.points))?;
        }

        if self.next_course_control.is_not_none() {
            xmloutput.write_start_element("next")?;
            xmloutput
                .write_attribute_string("course-control", &xml_convert::to_string_i32(self.next_course_control.id))?;
            xmloutput.write_end_element()?;
        }
        if let Some(split_course_controls) = &self.split_course_controls {
            for variation_control_id in split_course_controls {
                xmloutput.write_start_element("variation")?;
                xmloutput
                    .write_attribute_string("course-control", &xml_convert::to_string_i32(variation_control_id.id))?;
                xmloutput.write_end_element()?;
            }
        }

        if self.custom_number_placement {
            xmloutput.write_start_element("number-location")?;
            xmloutput.write_attribute_string("x", &xml_convert::to_string_f32(self.number_delta_x))?;
            xmloutput.write_attribute_string("y", &xml_convert::to_string_f32(self.number_delta_y))?;
            xmloutput.write_end_element()?;
        }

        if let Some(text) = self.desc_text_before.as_deref().filter(|t| !t.is_empty()) {
            xmloutput.write_start_element("description-text-line")?;
            xmloutput.write_attribute_string("location", "before")?;
            xmloutput.write_string(text)?;
            xmloutput.write_end_element()?;
        }

        if let Some(text) = self.desc_text_after.as_deref().filter(|t| !t.is_empty()) {
            xmloutput.write_start_element("description-text-line")?;
            xmloutput.write_attribute_string("location", "after")?;
            xmloutput.write_string(text)?;
            xmloutput.write_end_element()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_output::Formatting;

    /// Writes a course control as a `course-control` element and reads it back (`RoundTripCourseControls`).
    fn round_trip(ctl: &CourseControl) -> (String, CourseControl) {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).unwrap();
        w.write_start_element("course-controls").unwrap();
        w.write_start_element(ctl.element_name()).unwrap();
        w.write_attribute_string("id", "1").unwrap();
        ctl.write_attributes_and_content(&mut w).unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        let text = w.into_string();

        let mut input = XmlInput::from_text(&text, "test.xml").unwrap();
        input.move_to_content().unwrap();
        input.read().unwrap();
        input.move_to_content().unwrap();
        assert_eq!(input.name(), "course-control");
        let mut read = CourseControl::default();
        read.read_attributes_and_content(&mut input).unwrap();
        (text, read)
    }

    /// Plain, split, score, exchange, number placement and description text controls survive write and read.
    #[test]
    fn round_trip_course_controls() {
        let cc = |n: i32| Id::<CourseControl>::new(n);
        let mut list = vec![CourseControl::new(Id::new(1), cc(2))];

        let mut split = CourseControl::new(Id::new(2), Id::none());
        split.split = true;
        split.split_end = cc(5);
        split.split_course_controls = Some(vec![cc(2), cc(3), cc(4)]);
        list.push(split);

        let mut looped = split_clone_as_loop();
        looped.loop_ = true;
        list.push(looped);

        let mut scored = CourseControl::new(Id::new(5), cc(5));
        scored.points = 10;
        list.push(scored);

        let mut custom = CourseControl::new(Id::new(6), cc(5));
        custom.points = 20;
        custom.custom_number_placement = true;
        custom.number_delta_x = -6.3;
        custom.number_delta_y = 7.41;
        custom.exchange = true;
        custom.exchange_is_flip = true;
        list.push(custom);

        let mut text = CourseControl::new(Id::new(6), cc(5));
        text.desc_text_before = Some("hello".to_string());
        text.desc_text_after = Some("goodbye".to_string());
        list.push(text);

        for ctl in list {
            let (xml, read) = round_trip(&ctl);
            assert_eq!(read, ctl, "{xml}");
            assert_eq!(read.loop_, ctl.loop_);
            assert_eq!(round_trip(&read).0, xml);
        }
    }

    /// A split course control for the loop test.
    fn split_clone_as_loop() -> CourseControl {
        let mut c = CourseControl::new(Id::new(3), Id::none());
        c.split = true;
        c.split_end = Id::new(7);
        c.split_course_controls = Some(vec![Id::new(8), Id::new(9)]);
        c
    }

    /// The `Equals` quirk: the custom number position only differs when both coordinates differ.
    #[test]
    fn equality_quirks() {
        let mut a = CourseControl::new(Id::new(1), Id::none());
        a.custom_number_placement = true;
        let mut b = a.clone();
        b.number_delta_x = 1.0;
        assert_eq!(a, b);
        b.number_delta_y = 1.0;
        assert_ne!(a, b);
    }
}
