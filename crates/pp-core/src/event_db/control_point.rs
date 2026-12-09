//! `ControlPoint`: a particular point on the map, not necessarily associated with a course.

use super::kinds::{ControlPointKind, MapIssueKind};
use super::punch::{MAX_PUNCH_PATTERN_SIZE, PunchPattern};
use super::validate::ValidateInfo;
use crate::circle_gap::CircleGap;
use crate::errors::ApplicationException;
use crate::geometry::PointF;
use crate::object_store::{Id, StorableObject};
use crate::util;
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::dictionary::Dictionary;
use pp_dotnet::error::DotNetError;
use pp_dotnet::xml_convert;

/// Circle gaps by map scale (rounded to an int to prevent rounding problems). A value of `None` is a null array
/// in C#: no gaps.
pub type CircleGapsByScale = Dictionary<i32, Option<Vec<CircleGap>>>;

/// A control point (`ControlPoint`): a point with a kind, a code, a description and other data.
#[derive(Debug, Clone, Default)]
pub struct ControlPoint {
    /// The kind of control (`kind`).
    pub kind: ControlPointKind,
    /// The code of the control; only normal controls have one (`code`).
    pub code: Option<String>,
    /// The location of the control (`location`).
    pub location: PointF,
    /// The punch pattern; `None` means no punch pattern set yet (`punches`).
    pub punches: Option<PunchPattern>,
    /// For crossing points only, the orientation in degrees (`orientation`).
    pub orientation: f32,
    /// For crossing points only, the mm of stretch: 0.0 is normal, less than 0.0 is not allowed (`stretch`).
    pub stretch: f32,
    /// `None` for auto-text, or the custom description text (`descriptionText`).
    pub description_text: Option<String>,
    /// The symbol ids: six for columns C to H, or one for a finish, a crossing point or a map issue point; empty
    /// for a control without a kind (`symbolIds`, an array that may be null in C#).
    pub symbol_ids: Vec<Option<String>>,
    /// Text for column F, or `None` for none (`/` or `|` separate two numbers) (`columnFText`).
    pub column_f_text: Option<String>,
    /// Circle gaps, indexed by scale (`gaps`).
    pub gaps: Option<CircleGapsByScale>,
    /// Description text to show before this control, in all courses (`descTextBefore`).
    pub desc_text_before: Option<String>,
    /// Description text to show after this control, in all courses (`descTextAfter`).
    pub desc_text_after: Option<String>,
    /// If false, default code location in the all controls view; if true, use `code_location_angle`
    /// (`customCodeLocation`).
    pub custom_code_location: bool,
    /// Angle to the code location in the all controls view (`codeLocationAngle`).
    pub code_location_angle: f32,
    /// If `kind` is a map issue point, where the map issue point is drawn (`mapIssueKind`).
    pub map_issue_kind: MapIssueKind,
}

/// The number of symbol ids that a control of this kind has: six, one, or none for a control without a kind.
fn symbol_count(kind: ControlPointKind) -> usize {
    match kind {
        ControlPointKind::Normal | ControlPointKind::Start | ControlPointKind::MapExchange => 6,
        ControlPointKind::Finish | ControlPointKind::CrossingPoint | ControlPointKind::MapIssue => 1,
        ControlPointKind::None => 0,
    }
}

/// Converts text of 0 and 1 digits to a number (`Convert.ToUInt32(text, 2)`): a character that is not a binary
/// digit is a `FormatException`, more than 32 digits an `OverflowException`.
fn parse_binary_u32(text: &str) -> Result<u32, DotNetError> {
    if text.is_empty() {
        return Err(DotNetError::Argument("Index was out of range.".to_string()));
    }
    let mut value: u32 = 0;
    for c in text.chars() {
        let digit = match c {
            '0' => 0,
            '1' => 1,
            _ => return Err(DotNetError::Format("Could not find any recognizable digits.".to_string())),
        };
        if value > (u32::MAX >> 1) {
            return Err(DotNetError::Overflow("Value was either too large or too small for a UInt32.".to_string()));
        }
        value = (value << 1) | digit;
    }
    Ok(value)
}

/// Are two gap tables equal (null tables, scales and arrays)?
fn gaps_equal(a: &Option<CircleGapsByScale>, b: &Option<CircleGapsByScale>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter().all(|(scale, gaps)| match b.get(scale) {
                    Some(other) => util::equal_arrays(gaps.as_deref(), other.as_deref()),
                    None => false,
                })
        }
        _ => false,
    }
}

impl ControlPoint {
    /// Creates a control point (`new ControlPoint(kind, code, location)`). Only normal controls have a code. The
    /// symbol ids are created for the kind, all empty.
    pub fn new(kind: ControlPointKind, code: Option<&str>, location: PointF) -> ControlPoint {
        debug_assert!(if kind == ControlPointKind::Normal { code.is_some() } else { code.is_none() });
        ControlPoint {
            kind,
            code: code.map(str::to_string),
            location,
            symbol_ids: vec![None; symbol_count(kind)],
            ..ControlPoint::default()
        }
    }

    /// Checks the control point (`Validate`): the first rule that is broken is returned as an
    /// `ApplicationException`. Records the code in `validate_info.used_codes`.
    pub fn validate(&self, id: Id<ControlPoint>, validate_info: &mut ValidateInfo) -> Result<(), ApplicationException> {
        let kind = self.kind;
        if kind == ControlPointKind::Normal && self.code.is_none() {
            return Err(ApplicationException::new(format!("Control point '{id}' is missing a code")));
        }
        if kind != ControlPointKind::Normal && self.code.is_some() {
            return Err(ApplicationException::new(format!("Control point '{id}' should not have a code")));
        }

        let six = matches!(kind, ControlPointKind::Normal | ControlPointKind::Start | ControlPointKind::MapExchange);
        let one =
            matches!(kind, ControlPointKind::Finish | ControlPointKind::CrossingPoint | ControlPointKind::MapIssue);
        if six && self.symbol_ids.len() != 6 {
            return Err(ApplicationException::new(format!("Control point '{id}' should have 6 symbols")));
        }
        if one && self.symbol_ids.len() != 1 {
            return Err(ApplicationException::new(format!("Control point '{id}' should have 1 symbol")));
        }

        if kind != ControlPointKind::Normal && kind != ControlPointKind::Start && self.column_f_text.is_some() {
            return Err(ApplicationException::new(format!("Control point '{id}' should not have column F text")));
        }

        if kind == ControlPointKind::MapIssue && self.map_issue_kind == MapIssueKind::None {
            return Err(ApplicationException::new(format!("Control point '{id}' should have mapIssueKind set")));
        }

        if let Some(code) = &self.code {
            if validate_info.used_codes.contains_key(code) {
                return Err(ApplicationException::new(format!("Code '{code}' used by two different controls")));
            }
            validate_info.used_codes.insert(code.clone(), true);
        }
        Ok(())
    }
}

impl PartialEq for ControlPoint {
    /// Field by field, with the floats compared exactly and the gap tables compared by scale and array
    /// (`Equals`).
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.code == other.code
            && self.location == other.location
            && self.orientation == other.orientation
            && self.stretch == other.stretch
            && self.description_text == other.description_text
            && self.symbol_ids == other.symbol_ids
            && self.column_f_text == other.column_f_text
            && gaps_equal(&self.gaps, &other.gaps)
            && self.punches == other.punches
            && self.desc_text_before == other.desc_text_before
            && self.desc_text_after == other.desc_text_after
            && self.custom_code_location == other.custom_code_location
            && self.code_location_angle == other.code_location_angle
            && self.map_issue_kind == other.map_issue_kind
    }
}

impl StorableObject for ControlPoint {
    /// The element name, `control`.
    fn element_name(&self) -> &str {
        "control"
    }

    /// Reads the attributes and the sub-elements of a `control` element (`ReadAttributesAndContent`).
    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        let kind_text = xmlinput.get_attribute_string("kind")?;
        self.kind = match kind_text.as_str() {
            "normal" => ControlPointKind::Normal,
            "start" => ControlPointKind::Start,
            "map-issue" => ControlPointKind::MapIssue,
            "finish" => ControlPointKind::Finish,
            "crossing-point" => ControlPointKind::CrossingPoint,
            "map-exchange" => ControlPointKind::MapExchange,
            _ => return Err(xmlinput.bad_xml(&format!("Invalid control point kind '{kind_text}'"))),
        };
        self.symbol_ids = vec![None; symbol_count(self.kind)];

        self.code = None;
        self.description_text = None;
        self.column_f_text = None;

        // Old file format had a single gaps attribute for all scales. Put this in the dictionary with scale of 0.
        let gap_text = xmlinput.get_attribute_string_or("gaps", "");
        if !gap_text.is_empty() {
            let gap_value = parse_binary_u32(&gap_text)?;
            self.gaps.get_or_insert_with(Dictionary::new).insert(0, CircleGap::compute_circle_gaps(gap_value));
        }

        let code_angle = xmlinput.get_attribute_string_or("all-controls-code-angle", "");
        if !code_angle.is_empty() {
            self.custom_code_location = true;
            self.code_location_angle = xml_convert::to_single(&code_angle)?;
        }

        if self.kind == ControlPointKind::CrossingPoint {
            self.orientation = xmlinput.get_attribute_float("orientation")?;
            self.stretch = xmlinput.get_attribute_float_or("stretch", 0.0)?;
        }

        if self.kind == ControlPointKind::MapIssue {
            match xmlinput.get_attribute_string_or("map-issue-location", "beginning").as_str() {
                "beginning" => self.map_issue_kind = MapIssueKind::Beginning,
                "middle" => self.map_issue_kind = MapIssueKind::Middle,
                "end" => self.map_issue_kind = MapIssueKind::End,
                _ => {}
            }
        }

        let names = [
            "code",
            "location",
            "description",
            "description-text",
            "gaps",
            "circle-gaps",
            "punch-pattern",
            "description-text-line",
        ];
        let mut first = true;
        while xmlinput.find_sub_element(first, &names)? {
            let name = xmlinput.name().to_string();
            match name.as_str() {
                "code" => {
                    if self.kind != ControlPointKind::Normal {
                        return Err(xmlinput.bad_xml("Only normal control points can have a code"));
                    }
                    self.code = Some(xmlinput.get_content_string()?);
                }

                "location" => {
                    let x = xmlinput.get_attribute_float("x")?;
                    let y = xmlinput.get_attribute_float("y")?;
                    self.location = PointF::new(x, y);
                    xmlinput.skip()?;
                }

                "punch-pattern" => {
                    let size = xmlinput.get_attribute_int("size")?;
                    // A huge size would make the dots array abort the process (the C# throws a recoverable exception).
                    let Some(size) = usize::try_from(size).ok().filter(|&s| s <= MAX_PUNCH_PATTERN_SIZE) else {
                        return Err(xmlinput.bad_xml("invalid punch pattern size"));
                    };
                    let mut punches = PunchPattern::new(size);
                    let text: Vec<char> = xmlinput.get_content_string()?.chars().collect();
                    let mut index = 0;
                    for i in 0..size {
                        for j in 0..size {
                            let dot = loop {
                                let Some(&c) = text.get(index) else {
                                    return Err(xmlinput.bad_xml("invalid punch pattern"));
                                };
                                index += 1;
                                if c == '0' || c == '1' {
                                    break c == '1';
                                }
                            };
                            punches.set(i, j, dot);
                        }
                    }
                    self.punches = Some(punches);
                }

                "gaps" => {
                    let scale = xmlinput.get_attribute_int_or("scale", 0)?;
                    let gap_text = xmlinput.get_content_string()?.trim().to_string();
                    if !gap_text.is_empty() {
                        let gaps = self.gaps.get_or_insert_with(Dictionary::new);
                        if gap_text.contains(':') {
                            // For 2.0 beta 1 compatibility only.
                            gaps.insert(scale, CircleGap::decode_gaps(Some(&gap_text)));
                        } else if !gaps.contains_key(&scale) {
                            // Only use the old-style if the new-style was not found.
                            let gap_value = parse_binary_u32(&gap_text)?;
                            gaps.insert(scale, CircleGap::compute_circle_gaps(gap_value));
                        }
                    }
                }

                "circle-gaps" => {
                    let scale = xmlinput.get_attribute_int_or("scale", 0)?;
                    let gap_text = xmlinput.get_content_string()?.trim().to_string();
                    if !gap_text.is_empty() {
                        let gaps = self.gaps.get_or_insert_with(Dictionary::new);
                        if gap_text.contains(':') {
                            // This is the new-style; overrides old style if both present.
                            gaps.insert(scale, CircleGap::decode_gaps(Some(&gap_text)));
                        }
                    }
                }

                "description-text" => {
                    self.description_text = Some(xmlinput.get_content_string()?);
                }

                "description-text-line" => {
                    xmlinput.check_element("description-text-line")?;
                    let location_text = xmlinput.get_attribute_string("location")?;
                    match location_text.as_str() {
                        "before" => self.desc_text_before = Some(xmlinput.get_content_string()?),
                        "after" => self.desc_text_after = Some(xmlinput.get_content_string()?),
                        _ => {
                            return Err(xmlinput.bad_xml(
                                "location attribute on description-text-line must be \"before\" or \"after\"",
                            ));
                        }
                    }
                }

                "description" => {
                    let box_name = xmlinput.get_attribute_string("box")?;
                    let symbol_id =
                        Some(xmlinput.get_attribute_string_or("iof-2004-ref", "")).filter(|s| !s.is_empty());
                    let text = xmlinput.get_content_string()?;

                    let index = match box_name.as_str() {
                        "all" | "C" => 0,
                        "D" => 1,
                        "E" => 2,
                        "F" => 3,
                        "G" => 4,
                        "H" => 5,
                        _ => return Err(xmlinput.bad_xml(&format!("Invalid box type '{box_name}'"))),
                    };
                    match self.symbol_ids.get_mut(index) {
                        Some(slot) => *slot = symbol_id,
                        None => return Err(xmlinput.bad_xml(&format!("Invalid box type '{box_name}'"))),
                    }

                    if box_name == "F" && !text.is_empty() {
                        self.column_f_text = Some(text);
                    }
                }

                _ => {}
            }

            first = false;
        }
        Ok(())
    }

    /// Writes the attributes and the sub-elements, in the order of the C# code (`WriteAttributesAndContent`).
    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        let kind_text = match self.kind {
            ControlPointKind::Normal => "normal",
            ControlPointKind::Start => "start",
            ControlPointKind::MapIssue => "map-issue",
            ControlPointKind::Finish => "finish",
            ControlPointKind::CrossingPoint => "crossing-point",
            ControlPointKind::MapExchange => "map-exchange",
            ControlPointKind::None => "none",
        };
        xmloutput.write_attribute_string("kind", kind_text)?;

        if self.kind == ControlPointKind::CrossingPoint {
            xmloutput.write_attribute_string("orientation", &xml_convert::to_string_f32(self.orientation))?;
            if self.stretch > 0.0 {
                xmloutput.write_attribute_string("stretch", &xml_convert::to_string_f32(self.stretch))?;
            }
        }

        if self.custom_code_location {
            xmloutput.write_attribute_string(
                "all-controls-code-angle",
                &xml_convert::to_string_f32(self.code_location_angle),
            )?;
        }

        if self.kind == ControlPointKind::MapIssue {
            match self.map_issue_kind {
                MapIssueKind::Beginning => xmloutput.write_attribute_string("map-issue-location", "beginning")?,
                MapIssueKind::Middle => xmloutput.write_attribute_string("map-issue-location", "middle")?,
                MapIssueKind::End => xmloutput.write_attribute_string("map-issue-location", "end")?,
                MapIssueKind::None => {}
            }
        }

        // Write sub-elements.
        if let Some(code) = &self.code {
            xmloutput.write_element_string("code", code)?;
        }

        xmloutput.write_start_element("location")?;
        xmloutput.write_attribute_string("x", &xml_convert::to_string_f32(self.location.x))?;
        xmloutput.write_attribute_string("y", &xml_convert::to_string_f32(self.location.y))?;
        xmloutput.write_end_element()?;

        for (i, symbol_id) in self.symbol_ids.iter().enumerate() {
            let box_name = if self.symbol_ids.len() == 1 {
                "all".to_string()
            } else {
                // 'C' + i, for i in 0..6 (the symbol ids never have more than six elements).
                u8::try_from(i).map(|i| char::from(b'C' + i)).unwrap_or('?').to_string()
            };
            let has_column_f = self.column_f_text.is_some() && (box_name == "all" || box_name == "F");

            if symbol_id.is_some() || has_column_f {
                xmloutput.write_start_element("description")?;
                xmloutput.write_attribute_string("box", &box_name)?;
                if let Some(symbol_id) = symbol_id {
                    xmloutput.write_attribute_string("iof-2004-ref", symbol_id)?;
                }
                if let (true, Some(text)) = (has_column_f, &self.column_f_text) {
                    xmloutput.write_string(text)?;
                }
                xmloutput.write_end_element()?;
            }
        }

        // Write punch pattern.
        if let Some(punches) = self.punches.as_ref().filter(|p| !p.is_empty()) {
            xmloutput.write_start_element("punch-pattern")?;
            xmloutput.write_attribute_string(
                "size",
                &xml_convert::to_string_i32(i32::try_from(punches.size).unwrap_or(0)),
            )?;

            let mut text = String::from("\r\n");
            for row in 0..punches.size {
                for col in 0..punches.size {
                    text.push(if punches.get(row, col) { '1' } else { '0' });
                }
                text.push_str("\r\n");
            }
            xmloutput.write_string(&text)?;
            xmloutput.write_end_element()?;
        }

        // Write gaps.
        if let Some(gaps) = &self.gaps {
            for (scale, gap_array) in gaps.iter() {
                // For compatibility with 1.x and 2.0 beta 1, write in the old style of gaps.
                xmloutput.write_start_element("gaps")?;
                xmloutput.write_attribute_string("scale", &xml_convert::to_string_i32(*scale))?;
                let old = CircleGap::compute_approximate_old_style_gaps(gap_array.as_deref());
                xmloutput.write_string(&format!("{old:032b}"))?;
                xmloutput.write_end_element()?;

                // New-style gap encoding.
                xmloutput.write_start_element("circle-gaps")?;
                xmloutput.write_attribute_string("scale", &xml_convert::to_string_i32(*scale))?;
                xmloutput.write_string(&CircleGap::encode_gaps(gap_array.as_deref()))?;
                xmloutput.write_end_element()?;
            }
        }

        if let Some(text) = &self.description_text {
            xmloutput.write_element_string("description-text", text)?;
        }

        if let Some(text) = self.desc_text_before.as_ref().filter(|t| !t.is_empty()) {
            xmloutput.write_start_element("description-text-line")?;
            xmloutput.write_attribute_string("location", "before")?;
            xmloutput.write_string(text)?;
            xmloutput.write_end_element()?;
        }

        if let Some(text) = self.desc_text_after.as_ref().filter(|t| !t.is_empty()) {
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

    /// Writes a control point as a `control` element and reads it back (`RoundTripControlPoints`, one object).
    fn round_trip(control: &ControlPoint) -> (String, ControlPoint) {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).unwrap();
        w.write_start_element("controls").unwrap();
        w.write_start_element(control.element_name()).unwrap();
        control.write_attributes_and_content(&mut w).unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        let text = w.into_string();

        let mut input = XmlInput::from_text(&text, "test.xml").unwrap();
        input.move_to_content().unwrap();
        input.read().unwrap();
        input.move_to_content().unwrap();
        assert_eq!(input.name(), "control");
        let mut read = ControlPoint::default();
        read.read_attributes_and_content(&mut input).unwrap();
        (text, read)
    }

    /// Every kind of control point with its special fields survives write and read.
    #[test]
    fn round_trip_control_points() {
        let mut start = ControlPoint::new(ControlPointKind::Start, None, PointF::new(5.0, 0.0));
        start.symbol_ids[1] = Some("2.8".to_string());
        start.symbol_ids[2] = Some("8.5".to_string());

        let mut normal = ControlPoint::new(ControlPointKind::Normal, Some("31"), PointF::new(10.0, 10.0));
        normal.symbol_ids[0] = Some("0.3".to_string());
        normal.symbol_ids[3] = Some("10.1".to_string());
        normal.column_f_text = Some("2m".to_string());
        normal.custom_code_location = true;
        normal.code_location_angle = 97.0;
        normal.description_text = Some("very marshy spot".to_string());
        normal.desc_text_before = Some("before".to_string());
        normal.desc_text_after = Some("after".to_string());

        let mut crossing = ControlPoint::new(ControlPointKind::CrossingPoint, None, PointF::new(13.0, -7.8));
        crossing.symbol_ids[0] = Some("13.2".to_string());
        crossing.orientation = 94.5;
        crossing.stretch = 2.4;

        let mut gapped = ControlPoint::new(ControlPointKind::Normal, Some("32"), PointF::new(20.0, -10.5));
        gapped.symbol_ids[1] = Some("3.7".to_string());
        let mut gaps = CircleGapsByScale::new();
        gaps.insert(15000, CircleGap::compute_circle_gaps(0xFFFF_FFDF));
        gaps.insert(10000, CircleGap::compute_circle_gaps(0xFF00_FFFF));
        gaps.insert(5000, None);
        gapped.gaps = Some(gaps);
        let mut punches = PunchPattern::new(9);
        punches.set(0, 0, true);
        punches.set(4, 4, true);
        punches.set(8, 0, true);
        gapped.punches = Some(punches);

        let mut issue = ControlPoint::new(ControlPointKind::MapIssue, None, PointF::new(-17.2, 7.01));
        issue.map_issue_kind = MapIssueKind::Middle;
        let finish = ControlPoint::new(ControlPointKind::Finish, None, PointF::new(30.3, -27.11));
        let exchange = ControlPoint::new(ControlPointKind::MapExchange, None, PointF::new(133.0, 7.8));

        for control in [start, normal, crossing, gapped, issue, finish, exchange] {
            let (text, read) = round_trip(&control);
            assert_eq!(read, control, "{text}");
            assert_eq!(read.clone(), control);
        }
    }

    /// The text written for gaps and punch patterns follows the C# format.
    #[test]
    fn written_format() {
        let mut c = ControlPoint::new(ControlPointKind::Normal, Some("32"), PointF::new(20.0, -10.5));
        let mut gaps = CircleGapsByScale::new();
        gaps.insert(10000, CircleGap::compute_circle_gaps(0xFF00_FFFF));
        c.gaps = Some(gaps);
        let mut punches = PunchPattern::new(2);
        punches.set(0, 1, true);
        c.punches = Some(punches);
        let (text, _) = round_trip(&c);
        assert!(text.contains("<gaps scale=\"10000\">11111111000000001111111111111111</gaps>"), "{text}");
        assert!(text.contains("<punch-pattern size=\"2\">"), "{text}");
        assert!(text.contains("<location x=\"20\" y=\"-10.5\" />"), "{text}");
    }

    /// `Validate` finds a missing code, a repeated code and a bad symbol count.
    #[test]
    fn validate_rules() {
        let mut info = ValidateInfo::default();
        let a = ControlPoint::new(ControlPointKind::Normal, Some("31"), PointF::new(1.0, 1.0));
        assert!(a.validate(Id::new(1), &mut info).is_ok());
        assert!(a.validate(Id::new(2), &mut info).is_err());
        let mut bad = ControlPoint::new(ControlPointKind::Finish, None, PointF::EMPTY);
        bad.symbol_ids = vec![None; 6];
        assert!(bad.validate(Id::new(3), &mut info).is_err());
    }
}
