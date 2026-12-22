//! `DescriptionFormatter.cs` (phase 3, batch 16a): a course view turned into an abstract control description
//! sheet, a list of [`DescriptionLine`]s (titles, header, one 8-box line per control, directives, text lines and
//! the key of custom symbols), with the text version of each line from the [`Textifier`]. Also
//! `CourseFormatter.GetCourseDescription` ([`get_course_description`]), the description of a course designator for
//! the map, which the description renderer of batch 16b draws.
//!
//! Deviations:
//! - **Boxes**: a C# box is a `Symbol`, a `string` or null; here `Option<DescriptionBox>`. Box equality compares
//!   symbols by identity (`Arc::ptr_eq`), as `object.Equals` does for the C# symbols.
//! - **Errors returned**: unknown ids and null references of the C# code are error values.
//! - **Numbers**: written with the .NET round-trip formats (`Convert.ToString`, `string.Format("{0} m", float)`) and
//!   the decimal separator of the program ([`util::display_decimal_separator`]), `.` in the tests (en-US, the culture
//!   of the C# reference runs).
//! - **Dump**: [`dump_description`] appends to a `String` instead of a `TextWriter`; lines end with CRLF, the
//!   `WriteLine` of the C# reference runs on Windows.

use crate::course_view::{ControlView, CourseView, CourseViewKind};
use crate::event_db::{
    ControlPoint, ControlPointKind, Course, CourseControl, CourseDesignator, DescriptionKind, EventDB, FlaggingKind,
    Leg,
};
use crate::misc_text;
use crate::net_format;
use crate::object_store::Id;
use crate::query_event;
use crate::symbol_db::{DescriptionError, DescriptionResult, Symbol, SymbolDB};
use crate::textifier::Textifier;
use crate::util;
use pp_dotnet::round_trip;
use std::fmt;
use std::sync::Arc;

/// The kinds of lines of a control description sheet (`DescriptionLineKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DescriptionLineKind {
    /// A title line; 1 box with the title text (`Title`).
    Title,
    /// A secondary title line; 1 box (`SecondaryTitle`).
    SecondaryTitle,
    /// A normal 3-box header line: name, length, climb (`Header3Box`).
    Header3Box,
    /// A 2-box header line: name, total points or number of controls (`Header2Box`).
    Header2Box,
    /// A normal 8-box line (`Normal`).
    Normal,
    /// A finish or other directive: 2 boxes, the symbol in box 0 and the text (if any) in box 1 (`Directive`).
    Directive,
    /// An arbitrary text line; the text in box 0 (`Text`).
    Text,
    /// A key line, the meaning of a special symbol: the symbol in box 0, its meaning in box 1 (`Key`).
    Key,
}

/// Which text a text line is (`DescriptionLine.TextLineKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextLineKind {
    /// Not a text line (`None`).
    #[default]
    None,
    /// The text before a control (`BeforeControl`).
    BeforeControl,
    /// The text before a course control (`BeforeCourseControl`).
    BeforeCourseControl,
    /// The text after a control (`AfterControl`).
    AfterControl,
    /// The text after a course control (`AfterCourseControl`).
    AfterCourseControl,
}

/// The content of one box of a description line: a symbol or a text (a null box is `None`).
#[derive(Debug, Clone)]
pub enum DescriptionBox {
    /// A symbol of the symbol database.
    Symbol(Arc<Symbol>),
    /// A text.
    Text(String),
}

impl PartialEq for DescriptionBox {
    /// `object.Equals`: symbols by identity, texts by value.
    fn eq(&self, other: &DescriptionBox) -> bool {
        match (self, other) {
            (DescriptionBox::Symbol(a), DescriptionBox::Symbol(b)) => Arc::ptr_eq(a, b),
            (DescriptionBox::Text(a), DescriptionBox::Text(b)) => a == b,
            _ => false,
        }
    }
}

impl DescriptionBox {
    /// A text box.
    pub fn text(text: impl Into<String>) -> DescriptionBox {
        DescriptionBox::Text(text.into())
    }

    /// The symbol of a symbol box.
    pub fn as_symbol(&self) -> Option<&Arc<Symbol>> {
        match self {
            DescriptionBox::Symbol(s) => Some(s),
            DescriptionBox::Text(_) => None,
        }
    }

    /// The text of a text box.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            DescriptionBox::Symbol(_) => None,
            DescriptionBox::Text(t) => Some(t),
        }
    }
}

/// One line of the abstract view of a control description sheet (`DescriptionLine`).
#[derive(Debug, Clone)]
pub struct DescriptionLine {
    /// The kind of line (`kind`).
    pub kind: DescriptionLineKind,
    /// The boxes; their number depends on the kind (`boxes`).
    pub boxes: Vec<Option<DescriptionBox>>,
    /// The text version of the line (`textual`).
    pub textual: Option<String>,
    /// The line describes a leg, else a control point (`isLeg`).
    pub is_leg: bool,
    /// For a text line, which text (`textLineKind`).
    pub text_line_kind: TextLineKind,
    /// The course control, for editing and selection (`courseControlId`).
    pub course_control_id: Id<CourseControl>,
    /// For a leg, the course control at the end of the leg (`courseControlId2`).
    pub course_control_id2: Id<CourseControl>,
    /// The control, for editing and selection (`controlId`).
    pub control_id: Id<ControlPoint>,
}

impl DescriptionLine {
    /// A line of a kind with `box_count` empty boxes and no ids.
    pub fn new(kind: DescriptionLineKind, box_count: usize) -> DescriptionLine {
        DescriptionLine {
            kind,
            boxes: vec![None; box_count],
            textual: None,
            is_leg: false,
            text_line_kind: TextLineKind::None,
            course_control_id: Id::none(),
            course_control_id2: Id::none(),
            control_id: Id::none(),
        }
    }

    /// Whether there is no boundary between two description lines (`NoBoundaryBetween`).
    pub fn no_boundary_between(line1: &DescriptionLine, line2: &DescriptionLine) -> bool {
        if line1.kind == line2.kind {
            match line1.kind {
                DescriptionLineKind::Title | DescriptionLineKind::SecondaryTitle => return true,
                DescriptionLineKind::Text => return line1.text_line_kind == line2.text_line_kind,
                _ => {}
            }
        }
        false
    }
}

impl PartialEq for DescriptionLine {
    /// `Equals`: kind, text, leg flag, ids (the second course control only for legs) and boxes; the text line
    /// kind is not compared, as in C#.
    fn eq(&self, other: &DescriptionLine) -> bool {
        other.kind == self.kind
            && other.textual == self.textual
            && other.is_leg == self.is_leg
            && other.course_control_id == self.course_control_id
            && (!self.is_leg || other.course_control_id2 == self.course_control_id2)
            && other.control_id == self.control_id
            && other.boxes == self.boxes
    }
}

/// The purpose of a description formatter (`DescriptionFormatter.Purpose`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Purpose {
    /// For the printer (`ForPrinting`).
    ForPrinting,
    /// For the map (`ForMap`).
    ForMap,
    /// For the user interface (`ForUI`).
    ForUI,
}

/// `string.Format("{0} m", distance)` for a float distance.
fn meters_text(distance: f32) -> String {
    format!("{} m", util::display_number(&round_trip::format_f32(distance)))
}

/// `(float)(Math.Round(distance / 10.0) * 10.0)`: rounded to the nearest 10 m (`Math.Round` rounds half to even).
fn round_to_10m(distance: f32) -> f32 {
    ((f64::from(distance) / 10.0).round_ties_even() * 10.0) as f32
}

/// `string.Format` of a symbol text that may be null (null format: `ArgumentNullException`).
fn format_text(format: Option<String>, args: &[&str]) -> DescriptionResult<String> {
    let format =
        format.ok_or_else(|| DescriptionError::Format("Value cannot be null. (Parameter 'format')".to_string()))?;
    Ok(net_format::format(&format, args)?)
}

/// The first course control id of a control view (`courseControlIds[0]`).
fn first_course_control(control_view: &ControlView) -> Id<CourseControl> {
    control_view.course_control_ids.first().copied().unwrap_or_default()
}

/// A null reference of the C# code.
fn null_reference(what: &str) -> DescriptionError {
    DescriptionError::NullReference(format!("Object reference not set to an instance of an object ({what})."))
}

/// Turns a course view into a description sheet, an array of [`DescriptionLine`]s (`DescriptionFormatter`).
#[derive(Debug)]
pub struct DescriptionFormatter<'v, 'a> {
    /// The event (`eventDB`).
    event_db: &'a EventDB,
    /// The symbols (`symbolDB`).
    symbol_db: &'v SymbolDB,
    /// The course view (`courseView`).
    course_view: &'v CourseView<'a>,
    /// The language of the texts: the description language of the event (`language`).
    language: String,
    /// The purpose (`purpose`).
    purpose: Purpose,
}

impl<'v, 'a> DescriptionFormatter<'v, 'a> {
    /// A formatter of a course view, in the description language of the event
    /// (`new DescriptionFormatter(courseView, symbolDB, purpose)`).
    pub fn new(
        course_view: &'v CourseView<'a>,
        symbol_db: &'v SymbolDB,
        purpose: Purpose,
    ) -> DescriptionFormatter<'v, 'a> {
        let event_db = course_view.event_db();
        DescriptionFormatter {
            event_db,
            symbol_db,
            course_view,
            language: query_event::get_description_language(event_db),
            purpose,
        }
    }

    /// The textifier of the formatter.
    fn textifier(&self) -> Textifier<'_> {
        Textifier::new(self.event_db, self.symbol_db, &self.language)
    }

    /// The text of the first (main) title line (`GetTitleLine1`).
    fn get_title_line1(&self) -> String {
        query_event::get_event_title(self.event_db, "|")
    }

    /// The text of the second title line, or `None` (`GetTitleLine2`).
    fn get_title_line2(&self) -> DescriptionResult<Option<String>> {
        let id = self.course_view.base_course_id();
        if id.is_not_none() {
            let course: Arc<Course> = self.event_db.get_course(id)?;
            Ok(course.secondary_title.clone())
        } else {
            Ok(None) // Probably all controls; no second line is correct for that.
        }
    }

    /// The title lines of a text, split at vertical bars (`GetTitleLineFromText`).
    fn get_title_line_from_text(kind: DescriptionLineKind, text: &str) -> Vec<DescriptionLine> {
        text.split('|')
            .map(|t| {
                let mut line = DescriptionLine::new(kind, 1);
                line.boxes[0] = Some(DescriptionBox::text(t));
                line.textual = Some(t.to_string());
                line
            })
            .collect()
    }

    /// The normal header line: name, length, climb (`GetNormalHeaderLine`).
    fn get_normal_header_line(&self) -> DescriptionResult<DescriptionLine> {
        let mut line = DescriptionLine::new(DescriptionLineKind::Header3Box, 3);
        let cv = self.course_view;
        line.boxes[0] = Some(DescriptionBox::Text(cv.course_full_name()));
        let length = util::get_length_in_km(cv.min_total_length(), cv.max_total_length(), 1, true)?;
        line.boxes[1] = Some(DescriptionBox::Text(length.clone()));

        if self.purpose == Purpose::ForMap {
            let course_id = cv.course_designator().course_id();
            if course_id.is_not_none() && self.event_db.get_course(course_id)?.hide_variations_on_map {
                line.boxes[0] = Some(DescriptionBox::Text(cv.course_name_and_part()));
            }
        }

        if cv.total_climb() < 0.0 {
            line.boxes[2] = None;
            line.textual =
                Some(format_text(self.symbol_db.symbol("course_length")?.get_text(&self.language), &[&length])?);
        } else {
            let climb = (f64::from(cv.total_climb() / 5.0)).round() * 5.0;
            let climb_text = format!("{} m", round_trip::format_f64(climb));
            line.textual = Some(format_text(
                self.symbol_db.symbol("course_length_climb")?.get_text(&self.language),
                &[&length, &climb_text],
            )?);
            line.boxes[2] = Some(DescriptionBox::Text(climb_text));
        }
        Ok(line)
    }

    /// `string.Format(number_controls, TotalNormalControls)`.
    fn number_controls_text(&self) -> DescriptionResult<String> {
        format_text(
            self.symbol_db.symbol("number_controls")?.get_text(&self.language),
            &[&self.course_view.total_normal_controls().to_string()],
        )
    }

    /// The header line of the all controls listing (`GetAllControlsHeaderLine`).
    fn get_all_controls_header_line(&self) -> DescriptionResult<DescriptionLine> {
        let mut line = DescriptionLine::new(DescriptionLineKind::Header2Box, 2);
        line.boxes[0] = self.symbol_db.symbol("all_controls")?.get_text(&self.language).map(DescriptionBox::Text);
        let text = self.number_controls_text()?;
        line.boxes[1] = Some(DescriptionBox::Text(text.clone()));
        line.textual = Some(text);
        Ok(line)
    }

    /// The header line of the all variations listing (`GetAllVariationsHeaderLine`).
    fn get_all_variations_header_line(&self) -> DescriptionResult<DescriptionLine> {
        let mut line = DescriptionLine::new(DescriptionLineKind::Header2Box, 2);
        line.boxes[0] = Some(DescriptionBox::text(misc_text::ALL_VARIATIONS()));
        let text = self.number_controls_text()?;
        line.boxes[1] = Some(DescriptionBox::Text(text.clone()));
        line.textual = Some(text);
        Ok(line)
    }

    /// The header line of a score course: the total points, or the number of controls when there are no points
    /// (`GetScoreHeaderLine`).
    fn get_score_header_line(&self) -> DescriptionResult<DescriptionLine> {
        let mut line = DescriptionLine::new(DescriptionLineKind::Header2Box, 2);
        line.boxes[0] = Some(DescriptionBox::Text(self.course_view.course_full_name()));
        let text = if self.course_view.total_score() > 0.0 {
            format_text(
                self.symbol_db.symbol("number_points")?.get_text(&self.language),
                &[&round_trip::format_f32(self.course_view.total_score())],
            )?
        } else {
            self.number_controls_text()?
        };
        line.boxes[1] = Some(DescriptionBox::Text(text.clone()));
        line.textual = Some(text);
        Ok(line)
    }

    /// Adds the text lines of a text, split at vertical bars, when the text is not empty (`AddTextLine` and
    /// `GetTextLineFromText`).
    fn add_text_line(
        list: &mut Vec<DescriptionLine>,
        text: Option<&str>,
        course_control_id: Id<CourseControl>,
        control_id: Id<ControlPoint>,
        text_line_kind: TextLineKind,
    ) {
        let Some(text) = text.filter(|t| !t.is_empty()) else {
            return;
        };
        for t in text.split('|') {
            let mut line = DescriptionLine::new(DescriptionLineKind::Text, 1);
            line.boxes[0] = Some(DescriptionBox::text(t));
            line.textual = Some(t.to_string());
            line.course_control_id = course_control_id;
            line.control_id = control_id;
            line.text_line_kind = text_line_kind;
            list.push(line);
        }
    }

    /// A regular 8-box line of a start or normal control (`GetRegularLine`). Custom symbols to be keyed are added
    /// to `description_key`, in first-seen order (a C# dictionary).
    fn get_regular_line(
        &self,
        kind: CourseViewKind,
        score_column: i32,
        control_view: &ControlView,
        description_key: &mut Vec<(String, String)>,
    ) -> DescriptionResult<DescriptionLine> {
        let ev = self.event_db.get_event();
        let control = self.event_db.get_control(control_view.control_id)?;
        let course_control_id = first_course_control(control_view);
        let course_control =
            if course_control_id.is_none() { None } else { Some(self.event_db.get_course_control(course_control_id)?) };
        debug_assert!(matches!(
            control.kind,
            ControlPointKind::Normal | ControlPointKind::Start | ControlPointKind::MapExchange
        ));

        let mut line = DescriptionLine::new(DescriptionLineKind::Normal, 8);

        // Box A: ordinal or start triangle.
        line.boxes[0] = if matches!(control.kind, ControlPointKind::Start | ControlPointKind::MapExchange) {
            Some(DescriptionBox::Symbol(self.symbol_db.symbol("start")?))
        } else if kind != CourseViewKind::AllControls && control_view.ordinal > 0 {
            Some(DescriptionBox::Text(control_view.ordinal.to_string()))
        } else {
            None
        };

        // Box B: the code of the control.
        if control.kind == ControlPointKind::Normal {
            line.boxes[1] = Some(DescriptionBox::Text(control.code.clone().unwrap_or_default()));
        }

        // Boxes C to H, from the symbols.
        for i in 2..8 {
            let Some(symbol_id) = control.symbol_ids.get(i - 2).cloned().flatten() else {
                continue;
            };
            if self.symbol_db.symbol_exists_in_standard(&symbol_id, self.symbol_db.standard()) {
                line.boxes[i] = Some(DescriptionBox::Symbol(self.symbol_db.symbol(&symbol_id)?));

                // Should this symbol be in the key?
                if ev.custom_symbol_key.get(&symbol_id).copied() == Some(true) {
                    let texts = ev.custom_symbol_text.get(&symbol_id).ok_or_else(|| {
                        DescriptionError::KeyNotFound(format!(
                            "The given key '{symbol_id}' was not present in the dictionary."
                        ))
                    })?;
                    if Symbol::contains_language(texts, &self.language) {
                        let text = Symbol::get_best_symbol_text(self.symbol_db, texts, &self.language, false, "", "")
                            .unwrap_or_default();
                        match description_key.iter_mut().find(|(id, _)| *id == symbol_id) {
                            Some(entry) => entry.1 = text,
                            None => description_key.push((symbol_id.clone(), text)),
                        }
                    }
                }
            }
        }

        // Box F may be text instead of a symbol.
        if let Some(column_f) = &control.column_f_text {
            debug_assert!(line.boxes[5].is_none());
            line.boxes[5] = Some(DescriptionBox::Text(column_f.clone()));
        }

        // The points in the score column of a score course.
        if control.kind == ControlPointKind::Normal
            && score_column >= 0
            && let Some(course_control) = &course_control
        {
            let column = usize::try_from(score_column).unwrap_or(0);
            if column < line.boxes.len() {
                line.boxes[column] = if course_control.points > 0 {
                    Some(DescriptionBox::Text(course_control.points.to_string()))
                } else {
                    None
                };
            }
        }

        // The text version of the control.
        line.textual = self.textifier().create_text_for_control(control_view.control_id, "")?;

        // The ids, for coordinating the selection.
        line.control_id = control_view.control_id;
        line.course_control_id = course_control_id;
        Ok(line)
    }

    /// A directive line of a finish, crossing point or map issue point (`GetDirectiveLine`).
    fn get_directive_line(
        &self,
        kind: CourseViewKind,
        control_view: &ControlView,
        control_view_prev: Option<&ControlView>,
    ) -> DescriptionResult<DescriptionLine> {
        let control = self.event_db.get_control(control_view.control_id)?;
        debug_assert!(matches!(
            control.kind,
            ControlPointKind::Finish | ControlPointKind::CrossingPoint | ControlPointKind::MapIssue
        ));

        let mut line = DescriptionLine::new(DescriptionLineKind::Directive, 2);

        // The distance of the directive, rounded to the nearest 10 m.
        let mut distance = f32::NAN;
        if control.kind == ControlPointKind::MapIssue {
            if let Some(lengths) = &control_view.leg_length {
                distance = lengths.first().copied().ok_or_else(|| null_reference("legLength[0]"))?;
            }
        } else if let Some(prev) = control_view_prev
            && let Some(lengths) = &prev.leg_length
        {
            distance = lengths.first().copied().ok_or_else(|| null_reference("legLength[0]"))?;
        }
        let distance_text = if distance.is_nan() { String::new() } else { meters_text(round_to_10m(distance)) };

        // Box 1: the directive symbol.
        let mut directive_id = control.symbol_ids.first().cloned().flatten();

        // The leg flagging may change the finish symbol.
        if control.kind == ControlPointKind::Finish
            && matches!(kind, CourseViewKind::Normal | CourseViewKind::AllVariations)
        {
            let mut flagging = FlaggingKind::None;
            if let Some(prev) = control_view_prev {
                flagging = query_event::get_leg_flagging(self.event_db, prev.control_id, control_view.control_id)?;
            }
            if flagging == FlaggingKind::All {
                directive_id = Some("14.1".to_string()); // flagging all the way: flagged route to the finish.
            } else if flagging == FlaggingKind::End {
                directive_id = Some("14.2".to_string()); // flagging at the end: flagged route to the funnel.
            }
        }

        let directive = directive_id
            .as_deref()
            .ok_or_else(|| DescriptionError::Argument("Value cannot be null. (Parameter 'key')".to_string()))?;
        line.boxes[0] = Some(DescriptionBox::Symbol(self.symbol_db.symbol(directive)?));

        // Box 2: the distance, if any.
        if matches!(control.kind, ControlPointKind::Finish | ControlPointKind::MapIssue) {
            line.boxes[1] = Some(DescriptionBox::Text(distance_text.clone()));
        }

        line.textual = self.textifier().create_text_for_directive(Some(directive), &distance_text)?;
        line.control_id = control_view.control_id;
        line.course_control_id = first_course_control(control_view);
        Ok(line)
    }

    /// A directive line of a marked route that does not go to the finish (`GetMarkedRouteLine`).
    fn get_marked_route_line(
        &self,
        control_view_from: &ControlView,
        control_view_to: &ControlView,
        leg_id: Id<Leg>,
    ) -> DescriptionResult<DescriptionLine> {
        let leg = self.event_db.get_leg(leg_id)?;
        debug_assert!(leg.flagging != FlaggingKind::None && leg.flagging != FlaggingKind::End);

        let mut line = DescriptionLine::new(DescriptionLineKind::Directive, 2);
        let distance =
            query_event::compute_flagged_leg_length(self.event_db, leg.control_id1, leg.control_id2, leg_id)?;
        let distance_text = meters_text(round_to_10m(distance));

        let symbol_id = if leg.flagging == FlaggingKind::Begin { "13.1" } else { "13.2" };
        line.boxes[0] = Some(DescriptionBox::Symbol(self.symbol_db.symbol(symbol_id)?));
        line.boxes[1] = Some(DescriptionBox::Text(distance_text.clone()));
        line.textual = self.textifier().create_text_for_directive(Some(symbol_id), &distance_text)?;

        line.is_leg = true;
        line.control_id = control_view_from.control_id;
        line.course_control_id = first_course_control(control_view_from);
        line.course_control_id2 = first_course_control(control_view_to);
        Ok(line)
    }

    /// A directive line of a flagged route to a map exchange, not at the finish (`GetMapExchangeLine`).
    fn get_map_exchange_line(
        &self,
        control_view_from: &ControlView,
        control_view_to: &ControlView,
    ) -> DescriptionResult<DescriptionLine> {
        let mut line = DescriptionLine::new(DescriptionLineKind::Directive, 2);
        let distance = control_view_from
            .leg_length
            .as_ref()
            .and_then(|l| l.first().copied())
            .ok_or_else(|| null_reference("legLength[0]"))?;
        let distance_text = meters_text(round_to_10m(distance));

        let symbol_id = "13.5";
        line.boxes[0] = Some(DescriptionBox::Symbol(self.symbol_db.symbol(symbol_id)?));
        line.boxes[1] = Some(DescriptionBox::Text(distance_text.clone()));
        line.textual = self.textifier().create_text_for_directive(Some(symbol_id), &distance_text)?;

        line.is_leg = true;
        line.control_id = control_view_from.control_id;
        line.course_control_id = first_course_control(control_view_from);
        line.course_control_id2 = first_course_control(control_view_to);
        Ok(line)
    }

    /// A directive line of a map exchange (or map flip) at a control, not at the finish
    /// (`GetMapExchangeAtControlLine`).
    fn get_map_exchange_at_control_line(
        &self,
        control_with_exchange: &ControlView,
    ) -> DescriptionResult<DescriptionLine> {
        let course_control_id = first_course_control(control_with_exchange);
        let course_control = self.event_db.get_course_control(course_control_id)?;
        let mut line = DescriptionLine::new(DescriptionLineKind::Directive, 2);

        if course_control.exchange_is_flip && self.symbol_db.standard() != "2004" {
            let symbol_id = "15.6";
            line.boxes[0] = Some(DescriptionBox::Symbol(self.symbol_db.symbol(symbol_id)?));
            line.textual = self.textifier().create_text_for_directive(Some(symbol_id), "")?;
        } else {
            // The distance is 0 m at the control.
            let distance_text = "0 m".to_string();
            let symbol_id = "13.5control";
            line.boxes[0] = Some(DescriptionBox::Symbol(self.symbol_db.symbol(symbol_id)?));
            line.boxes[1] = Some(DescriptionBox::Text(distance_text.clone()));
            line.textual = self.textifier().create_text_for_directive(Some(symbol_id), &distance_text)?;
        }

        line.control_id = control_with_exchange.control_id;
        line.course_control_id = course_control_id;
        Ok(line)
    }

    /// Whether a control is shown (`FilterControl`).
    fn filter_control(
        kind: CourseViewKind,
        control: &ControlPoint,
        control_prev: Option<&ControlPoint>,
        control_next: Option<&ControlPoint>,
    ) -> bool {
        match kind {
            // The all controls list shows all kinds.
            CourseViewKind::AllControls => true,
            CourseViewKind::Normal | CourseViewKind::AllVariations => {
                // Filter out duplicate crossing points.
                if control.kind == ControlPointKind::CrossingPoint
                    && control_prev.is_some_and(|p| p.kind == ControlPointKind::CrossingPoint)
                {
                    return false;
                }
                // No map exchange that is the last control shown.
                !(control.kind == ControlPointKind::MapExchange && control_next.is_none())
            }
            // A score course shows the start, normal controls and map issue points.
            CourseViewKind::Score => {
                matches!(control.kind, ControlPointKind::Normal | ControlPointKind::Start | ControlPointKind::MapIssue)
            }
        }
    }

    /// Whether a leg gets a line (`FilterLeg`).
    fn filter_leg(from: &ControlPoint, to: Option<&ControlPoint>, leg: Option<&Leg>) -> DescriptionResult<bool> {
        let Some(leg) = leg else {
            return Ok(false);
        };
        if leg.flagging == FlaggingKind::None || leg.flagging == FlaggingKind::End {
            return Ok(false);
        }
        // Flagged legs that end at the finish or a map exchange are in the finish or exchange line.
        let to = to.ok_or_else(|| null_reference("to"))?;
        if to.kind == ControlPointKind::Finish || to.kind == ControlPointKind::MapExchange {
            return Ok(false);
        }
        // Flagged legs that start at a map issue point are in the map issue line.
        Ok(from.kind != ControlPointKind::MapIssue)
    }

    /// The control view at an index of the course view.
    fn control_view_at(&self, index: i32) -> DescriptionResult<&'v ControlView> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.course_view.control_views().get(i))
            .ok_or_else(|| DescriptionError::Argument(format!("Index was out of range: {index}")))
    }

    /// Creates the description lines of the course (`CreateDescription`). With `create_key`, key lines are added
    /// for the symbols with custom text that should be keyed (done when text descriptions are not printed).
    pub fn create_description(&self, create_key: bool) -> DescriptionResult<Vec<DescriptionLine>> {
        let event_db = self.event_db;
        let course_view = self.course_view;
        let kind = course_view.kind()?;
        let score_column = course_view.score_column();
        let control_views = course_view.control_views();
        let mut list: Vec<DescriptionLine> = Vec::with_capacity(control_views.len() + 4);
        let mut description_key: Vec<(String, String)> = Vec::new();

        // The first title line.
        list.extend(Self::get_title_line_from_text(DescriptionLineKind::Title, &self.get_title_line1()));

        // The second title line.
        if let Some(text) = self.get_title_line2()? {
            list.extend(Self::get_title_line_from_text(DescriptionLineKind::SecondaryTitle, &text));
        }

        // The header line, depending on the kind of course.
        list.push(match kind {
            CourseViewKind::Normal => self.get_normal_header_line()?,
            CourseViewKind::AllControls => self.get_all_controls_header_line()?,
            CourseViewKind::Score => self.get_score_header_line()?,
            CourseViewKind::AllVariations => self.get_all_variations_header_line()?,
        });

        // The lines of the controls.
        for (i_line, control_view) in control_views.iter().enumerate() {
            let control = event_db.get_control(control_view.control_id)?;
            let course_control_id = first_course_control(control_view);
            let course_control =
                if course_control_id.is_none() { None } else { Some(event_db.get_course_control(course_control_id)?) };
            let control_prev =
                if i_line > 0 { Some(event_db.get_control(control_views[i_line - 1].control_id)?) } else { None };
            let control_next = match control_views.get(i_line + 1) {
                Some(next) => Some(event_db.get_control(next.control_id)?),
                None => None,
            };

            // The control.
            if Self::filter_control(kind, &control, control_prev.as_deref(), control_next.as_deref()) {
                // The texts before, of the control and the course control.
                Self::add_text_line(
                    &mut list,
                    control.desc_text_before.as_deref(),
                    course_control_id,
                    control_view.control_id,
                    TextLineKind::BeforeControl,
                );
                if let Some(cc) = &course_control {
                    Self::add_text_line(
                        &mut list,
                        cc.desc_text_before.as_deref(),
                        course_control_id,
                        control_view.control_id,
                        TextLineKind::BeforeCourseControl,
                    );
                }

                // The control itself.
                let line = if matches!(
                    control.kind,
                    ControlPointKind::Finish | ControlPointKind::CrossingPoint | ControlPointKind::MapIssue
                ) {
                    let prev = if i_line > 0 { control_views.get(i_line - 1) } else { None };
                    self.get_directive_line(kind, control_view, prev)?
                } else {
                    self.get_regular_line(kind, score_column, control_view, &mut description_key)?
                };
                list.push(line);

                // The texts after, of the course control and the control.
                if let Some(cc) = &course_control {
                    Self::add_text_line(
                        &mut list,
                        cc.desc_text_after.as_deref(),
                        course_control_id,
                        control_view.control_id,
                        TextLineKind::AfterCourseControl,
                    );
                }
                Self::add_text_line(
                    &mut list,
                    control.desc_text_after.as_deref(),
                    course_control_id,
                    control_view.control_id,
                    TextLineKind::AfterControl,
                );
            }

            // The map exchange lines.
            if matches!(kind, CourseViewKind::Normal | CourseViewKind::AllVariations) {
                if control_next.as_ref().is_some_and(|n| n.kind == ControlPointKind::MapExchange) {
                    let leg_to = control_view.leg_to.as_ref().and_then(|l| l.first().copied());
                    let to = self.control_view_at(leg_to.ok_or_else(|| null_reference("legTo[0]"))?)?;
                    list.push(self.get_map_exchange_line(control_view, to)?);
                } else if course_control.as_ref().is_some_and(|cc| cc.exchange)
                    && control.kind != ControlPointKind::MapExchange
                    && control_prev.is_some()
                {
                    list.push(self.get_map_exchange_at_control_line(control_view)?);
                }
            }

            // The leg, if any.
            if let Some(leg_to) = control_view.leg_to.as_ref().and_then(|l| l.first().copied()) {
                let leg_id = control_view.leg_id.as_ref().and_then(|l| l.first().copied()).unwrap_or_default();
                let leg = if leg_id.is_not_none() { Some(event_db.get_leg(leg_id)?) } else { None };
                if Self::filter_leg(&control, control_next.as_deref(), leg.as_deref())? {
                    let to = self.control_view_at(leg_to)?;
                    list.push(self.get_marked_route_line(control_view, to, leg_id)?);
                }
            }
        }

        // The key, if desired.
        if create_key {
            for (symbol_id, text) in description_key {
                let mut line = DescriptionLine::new(DescriptionLineKind::Key, 2);
                line.boxes[0] = Some(DescriptionBox::Symbol(self.symbol_db.symbol(&symbol_id)?));
                line.boxes[1] = Some(DescriptionBox::Text(text));
                list.push(line);
            }
        }

        Ok(list)
    }
}

/// The text of a box for the dump: the id of a symbol, the text, or empty for none.
fn box_text(b: Option<&Option<DescriptionBox>>) -> String {
    match b.and_then(Option::as_ref) {
        None => String::new(),
        Some(DescriptionBox::Symbol(s)) => s.id().to_string(),
        Some(DescriptionBox::Text(t)) => t.clone(),
    }
}

/// `{0,n}` (right-aligned, `n` > 0) or `{0,-n}` (left-aligned) of .NET: padding in characters.
fn pad(text: &str, width: i32) -> String {
    let len = text.chars().count();
    let w = width.unsigned_abs() as usize;
    if len >= w {
        text.to_string()
    } else if width > 0 {
        format!("{}{text}", " ".repeat(w - len))
    } else {
        format!("{text}{}", " ".repeat(w - len))
    }
}

/// Dumps one description line (`DumpDescriptionLine`).
fn dump_description_line(line: &DescriptionLine, out: &mut String) {
    if line.control_id.is_not_none() {
        out.push_str(&format!("({}) |", pad(&line.control_id.to_string(), 3)));
    } else {
        out.push_str("      |");
    }
    match line.kind {
        DescriptionLineKind::Title | DescriptionLineKind::SecondaryTitle | DescriptionLineKind::Text => {
            out.push_str(&format!(" {}|", pad(&box_text(line.boxes.first()), -46)));
        }
        DescriptionLineKind::Normal => {
            for i in 0..8 {
                out.push_str(&format!("{}|", pad(&box_text(line.boxes.get(i)), 5)));
            }
        }
        DescriptionLineKind::Header3Box => {
            out.push_str(&format!("{}|", pad(&box_text(line.boxes.first()), -17)));
            out.push_str(&format!("{}|", pad(&box_text(line.boxes.get(1)), -17)));
            out.push_str(&format!("{}|", pad(&box_text(line.boxes.get(2)), -11)));
        }
        DescriptionLineKind::Header2Box | DescriptionLineKind::Key => {
            out.push_str(&format!("{}|", pad(&box_text(line.boxes.first()), -17)));
            out.push_str(&format!("{}|", pad(&box_text(line.boxes.get(1)), -29)));
        }
        DescriptionLineKind::Directive => {
            out.push_str(&format!(
                "     {}: {}|",
                pad(&box_text(line.boxes.first()), 16),
                pad(&box_text(line.boxes.get(1)), -24)
            ));
        }
    }
    if let Some(textual) = &line.textual {
        out.push_str(&format!("   [{textual}]"));
    }
    out.push_str("\r\n");
}

/// Dumps description lines as text, one line each, ended by CRLF (`DumpDescription`). The symbol database
/// argument of C# is unused there and is not taken.
pub fn dump_description(lines: &[DescriptionLine], out: &mut String) {
    for line in lines {
        dump_description_line(line, out);
    }
}

/// Removes all the texts and symbols of description lines, leaving only the grid when rendered
/// (`ClearTextAndSymbols`).
pub fn clear_text_and_symbols(lines: &mut [DescriptionLine]) {
    for line in lines {
        line.textual = None;
        line.boxes.fill(None);
    }
}

/// The description of a course designator for the map, with its kind (`CourseFormatter.GetCourseDescription`).
#[derive(Debug, Clone, PartialEq)]
pub struct CourseDescription {
    /// The description lines.
    pub lines: Vec<DescriptionLine>,
    /// The default description kind of the course (`descKind`).
    pub kind: DescriptionKind,
    /// Text descriptions of a score course with the points in column H (`columnHScore`).
    pub column_h_score: bool,
}

impl fmt::Display for DescriptionLineKind {
    /// The name of the value, as `ToString()` writes it in C#.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// The description and description kind of a course designator, formatted for the map
/// (`CourseFormatter.GetCourseDescription`): the key is created for symbol descriptions.
pub fn get_course_description(
    event_db: &EventDB,
    symbol_db: &SymbolDB,
    course_designator: &CourseDesignator,
) -> DescriptionResult<CourseDescription> {
    // The course view of the description. The course id is none only for all controls.
    let course_view = CourseView::create_viewing_course_view(event_db, course_designator)?;
    let formatter = DescriptionFormatter::new(&course_view, symbol_db, Purpose::ForMap);
    let kind = query_event::get_default_desc_kind(event_db, course_designator.course_id())?;
    let column_h_score = kind == DescriptionKind::Text && course_view.score_column() == 7;
    let lines = formatter.create_description(kind == DescriptionKind::Symbols)?;
    Ok(CourseDescription { lines, kind, column_h_score })
}
