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

//! `SelectionDescriber.cs` (phase 5, batch 5.2a): the text description of the selection for the selection panel
//! and of a course object for the tooltips of the map. The texts are those of the neutral language
//! ([`crate::selection_description_text`]); the numbers use the decimal separator of the program
//! ([`crate::util::display_decimal_separator`]; the C# uses the current culture, en-US in the tests).

use crate::controller::ControllerError;
use crate::course_obj::CourseObj;
use crate::course_view::{CourseView, CourseViewKind};
use crate::description_formatter::TextLineKind;
use crate::event_db::{ControlPoint, Special};
use crate::event_db::{ControlPointKind, Course, CourseControl, CourseDesignator, EventDB, FlaggingKind, SpecialKind};
use crate::misc_text;
use crate::object_store::Id;
use crate::query_event;
use crate::selection_description_text as sdt;
use crate::selection_info::{SelectionInfo, SelectionKind};
use crate::symbol_db::SymbolDB;
use crate::textifier::Textifier;
use crate::util::{self, NameStyle};
use pp_dotnet::custom_format;
use std::collections::HashSet;

/// The result of the describer.
pub type DescribeResult<T> = Result<T, ControllerError>;

/// The formatting of one part of the text description (`TextFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextFormat {
    /// Normal text on a new line.
    NewLine,
    /// Normal text on the same line.
    SameLine,
    /// The title line (implies a new line); bigger than a normal header.
    Title,
    /// A header line (implies a new line).
    Header,
}

/// One part of the selection description (`TextPart`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPart {
    /// The format of the text (`format`).
    pub format: TextFormat,
    /// The text (`text`).
    pub text: String,
}

impl TextPart {
    /// A part (`new TextPart(format, text)`).
    pub fn new(format: TextFormat, text: impl Into<String>) -> TextPart {
        TextPart { format, text: text.into() }
    }
}

/// For the tooltip or for the description panel (`DescKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DescKind {
    /// A tooltip.
    Tooltip,
    /// The description panel.
    DescPane,
}

/// `{0:##0.0}` (and `{0:#0.0}`) of a float: at least one integer digit, one decimal.
fn one_decimal_f32(value: f32) -> String {
    util::display_number(&custom_format::format_f32(value, 1, 1))
}

/// `{0:#,###}` of a double: no decimals, groups of three digits with commas, nothing for zero.
fn grouped_no_decimals(value: f64) -> String {
    let digits = custom_format::format_f64(value, 0, 0);
    let (sign, digits) = match digits.strip_prefix('-') {
        Some(d) => ("-", d.to_string()),
        None => ("", digits),
    };
    if digits.chars().all(|c| c == '0') {
        return String::new();
    }
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    util::display_number(&format!("{sign}{grouped}"))
}

/// Describes the selection, for the selection panel (`DescribeSelection`).
pub fn describe_selection(
    symbol_db: &SymbolDB,
    event_db: &EventDB,
    active_course_view: &CourseView<'_>,
    selection: &SelectionInfo,
) -> DescribeResult<Vec<TextPart>> {
    match selection.selection_kind {
        SelectionKind::Key => Ok(describe_key()),
        SelectionKind::TextLine => {
            describe_text_line(event_db, selection.selected_control, selection.selected_text_line_kind)
        }
        SelectionKind::Control => {
            describe_control_point(symbol_db, event_db, selection.selected_control, DescKind::DescPane)
        }
        SelectionKind::Leg => describe_leg(
            event_db,
            selection.selected_course_control,
            selection.selected_course_control2,
            DescKind::DescPane,
        ),
        SelectionKind::Special => {
            describe_special(event_db, selection.selected_special, active_course_view.scale_ratio(), DescKind::DescPane)
        }
        SelectionKind::MapExchangeOrFlipAtControl => describe_map_exchange_at_control(
            symbol_db,
            event_db,
            selection.selected_control,
            selection.selected_course_control,
            DescKind::DescPane,
        ),
        _ if selection.active_course_designator.is_not_all_controls() => describe_course(event_db, active_course_view),
        _ => describe_all_controls(event_db, active_course_view),
    }
}

/// Describes a course object, for a tooltip; `None` if nothing useful can be said (`DescribeCourseObject`).
pub fn describe_course_object(
    symbol_db: &SymbolDB,
    event_db: &EventDB,
    course_obj: &CourseObj,
    scale_ratio: f32,
) -> DescribeResult<Option<Vec<TextPart>>> {
    if let Some(line) = course_obj.as_line()
        && course_obj.course_control_id.is_not_none()
        && line.course_control_id2.is_not_none()
    {
        return describe_leg(event_db, course_obj.course_control_id, line.course_control_id2, DescKind::Tooltip)
            .map(Some);
    }
    if course_obj.control_id.is_not_none() {
        return describe_control_point(symbol_db, event_db, course_obj.control_id, DescKind::Tooltip).map(Some);
    }
    if course_obj.special_id.is_not_none() {
        return describe_special(event_db, course_obj.special_id, scale_ratio, DescKind::Tooltip).map(Some);
    }
    Ok(None)
}

/// Describes a control, for a tooltip (`DescribeControl`).
pub fn describe_control(
    symbol_db: &SymbolDB,
    event_db: &EventDB,
    control_id: Id<ControlPoint>,
) -> DescribeResult<Vec<TextPart>> {
    describe_control_point(symbol_db, event_db, control_id, DescKind::Tooltip)
}

/// The text name of a special: the resource `SpecialName_<kind>` (`SpecialName`).
fn special_name(kind: SpecialKind) -> Option<&'static str> {
    Some(match kind {
        SpecialKind::Boundary => sdt::SPECIAL_NAME_BOUNDARY(),
        SpecialKind::Dangerous => sdt::SPECIAL_NAME_DANGEROUS(),
        SpecialKind::Descriptions => sdt::SPECIAL_NAME_DESCRIPTIONS(),
        SpecialKind::FirstAid => sdt::SPECIAL_NAME_FIRST_AID(),
        SpecialKind::Image => sdt::SPECIAL_NAME_IMAGE(),
        SpecialKind::Forbidden => sdt::SPECIAL_NAME_FORBIDDEN(),
        SpecialKind::Oob => sdt::SPECIAL_NAME_OOB(),
        SpecialKind::OptCrossing => sdt::SPECIAL_NAME_OPT_CROSSING(),
        SpecialKind::RegMark => sdt::SPECIAL_NAME_REG_MARK(),
        SpecialKind::Text => sdt::SPECIAL_NAME_TEXT(),
        SpecialKind::Water => sdt::SPECIAL_NAME_WATER(),
        SpecialKind::WhiteOut => sdt::SPECIAL_NAME_WHITE_OUT(),
        SpecialKind::Line => sdt::SPECIAL_NAME_LINE(),
        SpecialKind::Rectangle => sdt::SPECIAL_NAME_RECTANGLE(),
        _ => return None,
    })
}

/// The text of a list of courses, in the order of the tabs; "None" for no courses and "All courses" for all
/// courses (`CourseListText(eventDB, Id<Course>[])`). Id 0 is all controls.
fn course_list_text(event_db: &EventDB, course_ids: &[Id<Course>]) -> DescribeResult<String> {
    if course_ids.is_empty() {
        return Ok(sdt::COURSE_LIST_NONE().to_string());
    }
    let sorted_course_ids = query_event::sorted_course_ids(event_db, false)?;
    let mut course_names = Vec::new();
    if course_ids.contains(&Id::new(0)) {
        course_names.push(misc_text::ALL_CONTROLS().to_string());
    }
    let mut in_all_courses = true;
    for id in sorted_course_ids {
        if course_ids.contains(&id) {
            course_names.push(event_db.get_course(id)?.name.clone());
        } else {
            in_all_courses = false;
        }
    }
    if in_all_courses {
        return Ok(sdt::COURSE_LIST_ALL_COURSES().to_string());
    }
    Ok(course_names.join(", "))
}

/// The text of a list of course designators: parts are ignored and a course is named once
/// (`CourseListText(eventDB, CourseDesignator[])`).
fn course_list_text_designators(event_db: &EventDB, designators: &[CourseDesignator]) -> DescribeResult<String> {
    let mut seen = HashSet::new();
    let mut courses = Vec::new();
    for designator in designators {
        let id = if designator.is_all_controls() { Id::new(0) } else { designator.course_id() };
        if seen.insert(id) {
            courses.push(id);
        }
    }
    course_list_text(event_db, &courses)
}

/// Describes the symbol key (`DescribeKey`).
fn describe_key() -> Vec<TextPart> {
    vec![TextPart::new(TextFormat::Title, sdt::CUSTOMIZED_SYMBOL_DESC())]
}

/// Describes a text line (`DescribeTextLine`).
fn describe_text_line(
    event_db: &EventDB,
    control_id: Id<ControlPoint>,
    text_line_kind: TextLineKind,
) -> DescribeResult<Vec<TextPart>> {
    let mut list =
        vec![TextPart::new(TextFormat::Title, sdt::TEXT_LINE()), TextPart::new(TextFormat::Header, sdt::LOCATION())];
    let format = match text_line_kind {
        TextLineKind::BeforeControl => sdt::TEXT_LINE_ABOVE_ALL_COURSES(),
        TextLineKind::BeforeCourseControl => sdt::TEXT_LINE_ABOVE_THIS_COURSE(),
        TextLineKind::AfterControl => sdt::TEXT_LINE_BELOW_ALL_COURSES(),
        TextLineKind::AfterCourseControl => sdt::TEXT_LINE_BELOW_THIS_COURSE(),
        TextLineKind::None => return Ok(list),
    };
    let name = util::control_point_name(event_db, control_id, NameStyle::Long)?;
    list.push(TextPart::new(TextFormat::NewLine, format.replace("{0}", &name)));
    Ok(list)
}

/// Describes a control point (`DescribeControlPoint`).
fn describe_control_point(
    symbol_db: &SymbolDB,
    event_db: &EventDB,
    control_id: Id<ControlPoint>,
    desc_kind: DescKind,
) -> DescribeResult<Vec<TextPart>> {
    let mut list = Vec::new();
    let control = event_db.get_control(control_id)?;

    // Control name/code.
    list.push(TextPart::new(TextFormat::Title, util::control_point_name(event_db, control_id, NameStyle::Long)?));

    // Control location.
    if desc_kind == DescKind::DescPane {
        list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::LOCATION())));
        list.push(TextPart::new(
            TextFormat::SameLine,
            format!("({}, {})", one_decimal_f32(control.location.x), one_decimal_f32(control.location.y)),
        ));
    }

    // Which courses is it used in?
    let tooltip = desc_kind == DescKind::Tooltip;
    list.push(TextPart::new(TextFormat::Header, if tooltip { sdt::USED_IN() } else { sdt::USED_IN_COURSES() }));
    let courses_using_control = query_event::courses_using_control(event_db, control_id, false)?;
    list.push(TextPart::new(
        if tooltip { TextFormat::SameLine } else { TextFormat::NewLine },
        course_list_text(event_db, &courses_using_control)?,
    ));

    // What is the competitor load?
    let load = query_event::get_control_load(event_db, control_id)?;
    let visits = query_event::get_control_visit_load(event_db, control_id)?;
    if load >= 0 {
        list.push(TextPart::new(TextFormat::Header, if tooltip { sdt::LOAD() } else { sdt::COMPETITOR_LOAD() }));
        if visits != load {
            list.push(TextPart::new(TextFormat::SameLine, format!("{load}/{visits}")));
        } else {
            list.push(TextPart::new(TextFormat::SameLine, format!("{load}")));
        }
    }

    // Text version of the descriptions.
    if desc_kind == DescKind::DescPane {
        let textifier = Textifier::new(event_db, symbol_db, &query_event::get_description_language(event_db));
        let desc_text = textifier.create_text_for_control_opt(control_id, None)?.unwrap_or_default();
        list.push(TextPart::new(TextFormat::Header, sdt::TEXT_DESCRIPTION()));
        list.push(TextPart::new(TextFormat::NewLine, desc_text));
    }
    Ok(list)
}

/// Describes a course (`DescribeCourse`).
fn describe_course(event_db: &EventDB, active_course_view: &CourseView<'_>) -> DescribeResult<Vec<TextPart>> {
    let mut list = Vec::new();
    let course_designator = active_course_view.course_designator();

    // Course name.
    if course_designator.all_parts() {
        list.push(TextPart::new(
            TextFormat::Title,
            sdt::COURSE_NAME().replace("{0}", active_course_view.course_name()),
        ));
    } else {
        list.push(TextPart::new(
            TextFormat::Title,
            sdt::COURSE_NAME_AND_PART()
                .replace("{0}", active_course_view.course_name())
                .replace("{1}", &(course_designator.part() + 1).to_string()),
        ));
    }

    let kind = active_course_view.kind()?;
    if kind == CourseViewKind::Normal || kind == CourseViewKind::AllVariations {
        // Course length.
        list.push(TextPart::new(TextFormat::Header, sdt::LENGTH()));
        // With route choice lines, the length measured the other way is shown too.
        let alt_header = if active_course_view.measured_along_route_choices() {
            sdt::STRAIGHT_LENGTH()
        } else {
            sdt::ROUTE_CHOICE_LENGTH()
        };
        if !course_designator.all_parts() {
            let length = active_course_view.part_length();
            list.push(TextPart::new(TextFormat::SameLine, util::get_length_in_km(length, length, 2, true)?));
            if active_course_view.has_route_choices() {
                let alt = active_course_view.alt_part_length();
                list.push(TextPart::new(TextFormat::Header, alt_header));
                list.push(TextPart::new(TextFormat::SameLine, util::get_length_in_km(alt, alt, 2, true)?));
            }
        } else {
            list.push(TextPart::new(
                TextFormat::SameLine,
                util::get_length_in_km(
                    active_course_view.min_total_length(),
                    active_course_view.max_total_length(),
                    2,
                    true,
                )?,
            ));
            // If the user specified a length, show both that length and the calculated length.
            if active_course_view.min_total_length() != active_course_view.min_measured_length()
                || active_course_view.max_total_length() != active_course_view.max_measured_length()
            {
                list.push(TextPart::new(TextFormat::Header, sdt::CALCULATED_LENGTH()));
                list.push(TextPart::new(
                    TextFormat::SameLine,
                    util::get_length_in_km(
                        active_course_view.min_measured_length(),
                        active_course_view.max_measured_length(),
                        2,
                        true,
                    )?,
                ));
            }
            if active_course_view.has_route_choices() {
                list.push(TextPart::new(TextFormat::Header, alt_header));
                list.push(TextPart::new(
                    TextFormat::SameLine,
                    util::get_length_in_km(
                        active_course_view.min_alt_measured_length(),
                        active_course_view.max_alt_measured_length(),
                        2,
                        true,
                    )?,
                ));
            }
        }

        // Don't have climb for a single part of multi-part course.
        if active_course_view.total_climb() >= 0.0 && course_designator.all_parts() {
            list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::CLIMB())));
            let climb = util::math_round_away_from_zero(f64::from(active_course_view.total_climb()), 0)?;
            list.push(TextPart::new(TextFormat::SameLine, format!("{} m", grouped_no_decimals(climb))));
        }
    } else if kind == CourseViewKind::Score {
        // Total controls.
        list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::TOTAL_CONTROLS())));
        list.push(TextPart::new(TextFormat::SameLine, active_course_view.total_normal_controls().to_string()));

        if active_course_view.total_score() > 0.0 {
            list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::TOTAL_SCORE())));
            list.push(TextPart::new(
                TextFormat::SameLine,
                pp_dotnet::round_trip::format_f32(active_course_view.total_score()),
            ));
        }
    }

    // What is the competitor load?
    let load = query_event::get_course_load(event_db, active_course_view.base_course_id())?;
    if load >= 0 {
        list.push(TextPart::new(TextFormat::Header, sdt::COMPETITOR_LOAD()));
        list.push(TextPart::new(TextFormat::SameLine, load.to_string()));
    }
    Ok(list)
}

/// Adds a count of objects to a text: only non-zero counts, with the singular or plural (`AddCount`).
fn add_count(existing: String, count: i32, singular: &str, plural: &str) -> String {
    if count <= 0 {
        return existing;
    }
    let mut existing = existing;
    if !existing.is_empty() {
        existing.push_str(", ");
    }
    existing.push_str(&format!("{count} {}", if count == 1 { singular } else { plural }));
    existing
}

/// Counts the controls of a course view that match a predicate, by kind (`CountControls`).
fn count_controls(
    course_view: &CourseView<'_>,
    mut predicate: impl FnMut(Id<ControlPoint>) -> DescribeResult<bool>,
) -> DescribeResult<String> {
    let mut count = [0i32; 7];
    for control_view in course_view.control_views() {
        if predicate(control_view.control_id)? {
            let control = course_view.event_db().get_control(control_view.control_id)?;
            if matches!(
                control.kind,
                ControlPointKind::Normal
                    | ControlPointKind::Start
                    | ControlPointKind::Finish
                    | ControlPointKind::CrossingPoint
                    | ControlPointKind::MapExchange
            ) {
                count[control.kind as usize] += 1;
            }
        }
    }

    // Add the counts of each control kind to a string.
    let mut desc = String::new();
    desc = add_count(desc, count[ControlPointKind::Normal as usize], sdt::CONTROL_SINGULAR(), sdt::CONTROL_PLURAL());
    desc = add_count(desc, count[ControlPointKind::Start as usize], sdt::START_SINGULAR(), sdt::START_PLURAL());
    desc = add_count(desc, count[ControlPointKind::Finish as usize], sdt::FINISH_SINGULAR(), sdt::FINISH_PLURAL());
    desc = add_count(
        desc,
        count[ControlPointKind::CrossingPoint as usize],
        sdt::MAND_CROSSING_SINGULAR(),
        sdt::MAND_CROSSING_PLURAL(),
    );
    desc = add_count(
        desc,
        count[ControlPointKind::MapExchange as usize],
        sdt::MAP_EXCHANGE_SINGULAR(),
        sdt::MAP_EXCHANGE_PLURAL(),
    );
    desc =
        add_count(desc, count[ControlPointKind::MapIssue as usize], sdt::MAP_ISSUE_SINGULAR(), sdt::MAP_ISSUE_PLURAL());

    // If nothing was found the count string is still empty.
    if desc.is_empty() {
        desc = sdt::NONE().to_string();
    }
    Ok(desc)
}

/// Describes the all controls view (`DescribeAllControls`).
fn describe_all_controls(event_db: &EventDB, active_course_view: &CourseView<'_>) -> DescribeResult<Vec<TextPart>> {
    let mut list = vec![TextPart::new(TextFormat::Title, active_course_view.course_name())];

    // Count controls in use.
    list.push(TextPart::new(TextFormat::Header, sdt::CONTROLS_IN_USE()));
    list.push(TextPart::new(
        TextFormat::NewLine,
        count_controls(active_course_view, |id| {
            Ok(!query_event::courses_using_control(event_db, id, false)?.is_empty())
        })?,
    ));

    // Count controls not in use.
    list.push(TextPart::new(TextFormat::Header, sdt::CONTROLS_NOT_IN_USE()));
    list.push(TextPart::new(
        TextFormat::NewLine,
        count_controls(active_course_view, |id| {
            Ok(query_event::courses_using_control(event_db, id, false)?.is_empty())
        })?,
    ));
    Ok(list)
}

/// The type of flagging of a leg (`FlaggingType`).
fn flagging_type(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    leg_id: Id<crate::event_db::Leg>,
) -> DescribeResult<&'static str> {
    let kind = query_event::get_leg_flagging_with_leg_id(event_db, control_id1, control_id2, leg_id)?;
    let mut flagging_type = match kind {
        FlaggingKind::All => sdt::ENTIRE_LEG(),
        FlaggingKind::Begin => sdt::AWAY_FROM_CONTROL(),
        FlaggingKind::End => sdt::INTO_CONTROL(),
        _ => sdt::NONE(),
    };

    // Slightly different wording for the finish control, which can influence flagging.
    let ending = event_db.get_control(control_id2)?;
    if ending.kind == ControlPointKind::Finish {
        let first_symbol = ending.symbol_ids.first().and_then(|s| s.as_deref());
        if first_symbol == Some("14.2") && kind == FlaggingKind::None {
            flagging_type = sdt::FINISH_FUNNEL();
        } else if first_symbol == Some("14.2") && kind == FlaggingKind::End {
            flagging_type = sdt::INTO_FINISH_FUNNEL();
        }
    }
    Ok(flagging_type)
}

/// Describes a leg (`DescribeLeg`).
fn describe_leg(
    event_db: &EventDB,
    course_control_id1: Id<CourseControl>,
    course_control_id2: Id<CourseControl>,
    desc_kind: DescKind,
) -> DescribeResult<Vec<TextPart>> {
    let control_id1 = event_db.get_course_control(course_control_id1)?.control;
    let control_id2 = event_db.get_course_control(course_control_id2)?.control;
    let leg_id = query_event::find_leg(event_db, control_id1, control_id2)?;
    let tooltip = desc_kind == DescKind::Tooltip;

    let mut list = vec![TextPart::new(
        TextFormat::Title,
        format!(
            "{} \u{2013} {}",
            util::control_point_name(event_db, control_id1, NameStyle::Long)?,
            util::control_point_name(event_db, control_id2, NameStyle::Long)?
        ),
    )];

    // Leg length.
    list.push(TextPart::new(TextFormat::Header, sdt::LENGTH()));
    let length = query_event::compute_leg_length(event_db, control_id1, control_id2, leg_id)?;
    list.push(TextPart::new(TextFormat::SameLine, format!("{} m", grouped_no_decimals(f64::from(length)))));

    // Which courses.
    list.push(TextPart::new(TextFormat::Header, if tooltip { sdt::USED_IN() } else { sdt::USED_IN_COURSES() }));
    let courses = query_event::courses_using_leg(event_db, control_id1, control_id2, false)?;
    list.push(TextPart::new(
        if tooltip { TextFormat::SameLine } else { TextFormat::NewLine },
        course_list_text(event_db, &courses)?,
    ));

    // What is the competitor load?
    let load = query_event::get_leg_load(event_db, control_id1, control_id2)?;
    if load >= 0 {
        list.push(TextPart::new(TextFormat::Header, if tooltip { sdt::LOAD() } else { sdt::COMPETITOR_LOAD() }));
        list.push(TextPart::new(TextFormat::SameLine, load.to_string()));
    }

    if desc_kind == DescKind::DescPane {
        // Flagging.
        list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::FLAGGING())));
        list.push(TextPart::new(TextFormat::SameLine, flagging_type(event_db, control_id1, control_id2, leg_id)?));
    }
    Ok(list)
}

/// Describes a map exchange or map flip at a control (`DescribeMapExchangeAtControl`).
fn describe_map_exchange_at_control(
    symbol_db: &SymbolDB,
    event_db: &EventDB,
    control_id: Id<ControlPoint>,
    course_control_id: Id<CourseControl>,
    desc_kind: DescKind,
) -> DescribeResult<Vec<TextPart>> {
    let course_control =
        if course_control_id.is_not_none() { Some(event_db.get_course_control(course_control_id)?) } else { None };
    let (title_text, symbol_id) =
        if course_control.is_some_and(|cc| cc.exchange_is_flip) && symbol_db.standard() != "2004" {
            (sdt::MAP_FLIP_AT_CONTROL(), "15.6")
        } else {
            (sdt::MAP_EXCHANGE_AT_CONTROL(), "13.5control")
        };

    let name = util::control_point_name(event_db, control_id, NameStyle::Long)?;
    let mut list = vec![TextPart::new(TextFormat::Title, title_text.replace("{0}", &name))];

    // Text version of the descriptions.
    if desc_kind == DescKind::DescPane {
        let textifier = Textifier::new(event_db, symbol_db, &query_event::get_description_language(event_db));
        let desc_text = textifier.create_text_for_directive(Some(symbol_id), "0")?.unwrap_or_default();
        list.push(TextPart::new(TextFormat::Header, sdt::TEXT_DESCRIPTION()));
        list.push(TextPart::new(TextFormat::NewLine, desc_text));
    }
    Ok(list)
}

/// Describes a special (`DescribeSpecial`).
fn describe_special(
    event_db: &EventDB,
    special_id: Id<Special>,
    scale_ratio: f32,
    desc_kind: DescKind,
) -> DescribeResult<Vec<TextPart>> {
    let special = event_db.get_special(special_id)?;
    let tooltip = desc_kind == DescKind::Tooltip;

    // Name of the special (a missing resource is null in C#).
    let mut list = vec![TextPart::new(TextFormat::Title, special_name(special.kind).unwrap_or_default())];

    if desc_kind == DescKind::DescPane
        && matches!(
            special.kind,
            SpecialKind::FirstAid
                | SpecialKind::Water
                | SpecialKind::Forbidden
                | SpecialKind::OptCrossing
                | SpecialKind::RegMark
                | SpecialKind::Descriptions
        )
    {
        // Special location.
        let location = special.locations.first().copied().ok_or_else(ControllerError::index_out_of_range)?;
        list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::LOCATION())));
        list.push(TextPart::new(
            TextFormat::SameLine,
            format!("({}, {})", one_decimal_f32(location.x), one_decimal_f32(location.y)),
        ));
    }

    if special.kind == SpecialKind::Image {
        list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::FILE_NAME())));
        list.push(TextPart::new(TextFormat::SameLine, special.text.clone().unwrap_or_default()));
    }

    if special.kind == SpecialKind::Boundary || special.kind == SpecialKind::Line {
        list.push(TextPart::new(TextFormat::Header, sdt::LENGTH()));
        let length = query_event::compute_special_length(event_db, special_id)?;
        list.push(TextPart::new(TextFormat::SameLine, format!("{} m", grouped_no_decimals(f64::from(length)))));
    }

    // Line height for descriptions.
    if special.kind == SpecialKind::Descriptions {
        let (p0, p1) = match special.locations.as_slice() {
            [p0, p1, ..] => (*p0, *p1),
            _ => return Err(ControllerError::index_out_of_range()),
        };
        let height = pp_graphics::geometry::distance(p0, p1) / f64::from(scale_ratio);
        list.push(TextPart::new(TextFormat::Header, format!("{}  ", sdt::LINE_HEIGHT())));
        let height = util::display_number(&custom_format::format_f64(height, 1, 1));
        list.push(TextPart::new(TextFormat::SameLine, format!("{height} mm")));
    }

    // Which courses is it used in?
    list.push(TextPart::new(TextFormat::Header, if tooltip { sdt::USED_IN() } else { sdt::USED_IN_COURSES() }));
    let format = if tooltip { TextFormat::SameLine } else { TextFormat::NewLine };
    if special.all_courses {
        list.push(TextPart::new(format, sdt::COURSE_LIST_ALL_COURSES()));
    } else {
        let courses = special.courses.clone().unwrap_or_default();
        list.push(TextPart::new(format, course_list_text_designators(event_db, &courses)?));
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `#,###` format: groups of three digits, nothing for zero.
    #[test]
    fn grouped() {
        assert_eq!(grouped_no_decimals(0.0), "");
        assert_eq!(grouped_no_decimals(5.4), "5");
        assert_eq!(grouped_no_decimals(1234.5), "1,235");
        assert_eq!(grouped_no_decimals(1234567.0), "1,234,567");
        assert_eq!(one_decimal_f32(-12.94), "-12.9");
        assert_eq!(one_decimal_f32(0.04), "0.0");
    }
}
