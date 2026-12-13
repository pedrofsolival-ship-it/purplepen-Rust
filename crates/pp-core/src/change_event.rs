//! `ChangeEvent` of `ChangeEvent.cs`: the changes to an event. Every function changes the [`EventDB`] by cloning
//! the affected objects and replacing them, so the shared undo manager records each step; the caller is expected
//! to run each call inside a command (`begin_command` and `end_command`), as in C#.
//!
//! The C# overloads get suffixes: `ChangeTextLine` is [`change_text_line_course_control`] and
//! [`change_text_line_control`]; `AddGap` is [`add_gap`] (array) and [`add_gap_to_control`] (event);
//! `AddControlPoint` is [`add_control_point`] and [`add_control_point_with_map_issue`].
//!
//! `UpdateDescriptionToMatchStandard` ([`update_description_to_match_standard`]) came with the `SymbolDB` of
//! phase 3 (batch 16b). The `Debug.Assert` calls of the C# are not reproduced. A .NET exception (null reference, index out of range, missing key)
//! becomes a [`ChangeError`].

use crate::circle_gap::CircleGap;
use crate::errors::{ApplicationException, MapUsageException};
use crate::event_db::{
    ControlLabelKind, ControlPoint, ControlPointKind, Course, CourseAppearance, CourseControl, CourseDesignator,
    CourseKind, DescriptionKind, EmbeddedImage, EventDB, FlaggingKind, Leg, LegRoute, LineKind, MapCrop, MapIssueKind,
    PartOptions, PrintArea, PunchPattern, PunchcardFormat, RelaySettings, Special, SpecialKind,
};
use crate::geometry::{self, Matrix, MatrixOrder, PointF, RectangleF, SizeF};
use crate::leg_gap::LegGap;
use crate::object_store::{Id, ObjectStoreError};
use crate::query_event::{self, AddVariationResult, LegInsertionLoc, QueryError};
use crate::special_color::SpecialColor;
use crate::sym_path::SymPath;
use crate::symbol_text::SymbolText;
use crate::util;
use pp_dotnet::dictionary::Dictionary;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;
use std::sync::Arc;

/// The errors of the changes.
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeError {
    /// An id is not in the database, or the undo manager refused the change.
    Store(ObjectStoreError),
    /// A query failed.
    Query(QueryError),
    /// A path could not be built (`MapUsageException`).
    Map(MapUsageException),
    /// An `ApplicationException` of the C# (for example "Bad sort order").
    Application(ApplicationException),
    /// A .NET argument, index, key or null reference exception.
    Argument(String),
}

/// The result of a change.
pub type ChangeResult<T> = Result<T, ChangeError>;

impl fmt::Display for ChangeError {
    /// Writes the message of the underlying error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChangeError::Store(e) => write!(f, "{e}"),
            ChangeError::Query(e) => write!(f, "{e}"),
            ChangeError::Map(e) => write!(f, "{e}"),
            ChangeError::Application(e) => write!(f, "{}", e.message),
            ChangeError::Argument(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ChangeError {}

impl From<ObjectStoreError> for ChangeError {
    /// Wraps a store error.
    fn from(e: ObjectStoreError) -> Self {
        ChangeError::Store(e)
    }
}

impl From<QueryError> for ChangeError {
    /// Wraps a query error.
    fn from(e: QueryError) -> Self {
        ChangeError::Query(e)
    }
}

impl From<MapUsageException> for ChangeError {
    /// Wraps a path error.
    fn from(e: MapUsageException) -> Self {
        ChangeError::Map(e)
    }
}

impl From<ApplicationException> for ChangeError {
    /// Wraps an application exception.
    fn from(e: ApplicationException) -> Self {
        ChangeError::Application(e)
    }
}

/// The error of a `NullReferenceException`.
fn null_reference() -> ChangeError {
    ChangeError::Argument("Object reference not set to an instance of an object.".to_string())
}

/// The error of an `IndexOutOfRangeException`.
fn index_out_of_range() -> ChangeError {
    ChangeError::Argument("Index was outside the bounds of the array.".to_string())
}

/// The error of a `KeyNotFoundException`.
fn key_not_found() -> ChangeError {
    ChangeError::Argument("The given key was not present in the dictionary.".to_string())
}

/// The error of adding a duplicate key to a dictionary.
fn duplicate_key() -> ChangeError {
    ChangeError::Argument("An item with the same key has already been added.".to_string())
}

/// The element at a signed index, or the index error of .NET.
fn at<T: Copy>(slice: &[T], index: i64) -> ChangeResult<T> {
    usize::try_from(index).ok().and_then(|i| slice.get(i)).copied().ok_or_else(index_out_of_range)
}

/// A dictionary with the same pairs in enumeration order and no free slots, as the C# clones build it.
fn rebuild_dictionary<K: Hash + Eq + Clone, V: Clone>(source: &Dictionary<K, V>) -> Dictionary<K, V> {
    let mut result = Dictionary::new();
    for (key, value) in source.iter() {
        result.insert(key.clone(), value.clone());
    }
    result
}

/// Clones a control point as `ControlPoint.Clone` does: the gaps dictionary is rebuilt.
fn clone_control(control: &ControlPoint) -> ControlPoint {
    let mut clone = control.clone();
    clone.gaps = control.gaps.as_ref().map(rebuild_dictionary);
    clone
}

/// Clones a course as `Course.Clone` does: the dictionaries of the parts are rebuilt.
fn clone_course(course: &Course) -> Course {
    let mut clone = course.clone();
    clone.part_print_areas = rebuild_dictionary(&course.part_print_areas);
    clone.part_options = rebuild_dictionary(&course.part_options);
    clone
}

/// The cloned control point of an id.
fn control_clone(event_db: &EventDB, control_id: Id<ControlPoint>) -> ChangeResult<ControlPoint> {
    Ok(clone_control(&*event_db.get_control(control_id)?))
}

/// The cloned course control of an id.
fn course_control_clone(event_db: &EventDB, id: Id<CourseControl>) -> ChangeResult<CourseControl> {
    Ok((*event_db.get_course_control(id)?).clone())
}

/// The cloned course of an id.
fn course_clone(event_db: &EventDB, course_id: Id<Course>) -> ChangeResult<Course> {
    Ok(clone_course(&*event_db.get_course(course_id)?))
}

/// The cloned special of an id.
fn special_clone(event_db: &EventDB, special_id: Id<Special>) -> ChangeResult<Special> {
    Ok((*event_db.get_special(special_id)?).clone())
}

/// The existing leg between two controls (cloned), or a new one, with its id (none when new).
fn leg_clone_or_new(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> ChangeResult<(Id<Leg>, Leg)> {
    let leg_id = query_event::find_leg(event_db, control_id1, control_id2)?;
    let leg = if leg_id.is_none() { Leg::new(control_id1, control_id2) } else { (*event_db.get_leg(leg_id)?).clone() };
    Ok((leg_id, leg))
}

/// Writes a changed leg: a vacuous leg is removed (or not added), another is added or replaced.
fn write_leg(event_db: &mut EventDB, leg_id: Id<Leg>, leg: &Leg) -> ChangeResult<()> {
    if leg.is_vacuous() {
        if leg_id.is_not_none() {
            event_db.remove_leg(leg_id)?;
        }
    } else if leg_id.is_none() {
        event_db.add_leg(leg)?;
    } else {
        event_db.replace_leg(leg_id, leg)?;
    }
    Ok(())
}

/// An empty string is equivalent to no text.
fn empty_to_none(text: Option<&str>) -> Option<String> {
    text.filter(|t| !t.is_empty()).map(str::to_string)
}

/// Changes the description standard of the event to the standard of the symbol database, and every control
/// description to match it: symbols missing from the new standard become their replacement (or nothing), and
/// symbols of another column move to their column (`UpdateDescriptionToMatchStandard`). Deviation: a symbol id
/// unknown to the database is an error (C# throws `KeyNotFoundException`, or a null reference for a symbol missing
/// from the old standard).
pub fn update_description_to_match_standard(
    event_db: &mut EventDB,
    symbol_db: &crate::symbol_db::SymbolDB,
) -> ChangeResult<()> {
    let new_standard = symbol_db.standard().to_string();

    let mut ev = (*event_db.get_event()).clone();
    let old_standard = ev.description_standard.clone();
    if old_standard == new_standard {
        return Ok(()); // nothing to do
    }
    ev.description_standard = new_standard.clone();
    event_db.change_event(&ev)?;

    // Change the symbols of every description as needed.
    for (control_id, control) in event_db.all_control_point_pairs() {
        let mut control_point = clone_control(&control);
        update_control_point_for_new_description_standard(&mut control_point, symbol_db, &old_standard, &new_standard)?;
        event_db.replace_control_point(control_id, &control_point)?;
    }
    Ok(())
}

/// The symbols of one control changed from one description standard to another
/// (`UpdateControlPointForNewDescriptionStandard`).
fn update_control_point_for_new_description_standard(
    control_point: &mut ControlPoint,
    symbol_db: &crate::symbol_db::SymbolDB,
    old_standard: &str,
    new_standard: &str,
) -> ChangeResult<()> {
    let db_error = |e: crate::symbol_db::DescriptionError| ChangeError::Argument(e.to_string());
    for i in 0..control_point.symbol_ids.len() {
        let Some(symbol_id) = control_point.symbol_ids[i].clone().filter(|id| !id.is_empty()) else {
            continue;
        };
        let old_symbol = symbol_db.symbol_from_id(&symbol_id, old_standard).map_err(db_error)?;
        let new_symbol = symbol_db.symbol_from_id(&symbol_id, new_standard).map_err(db_error)?;
        if new_symbol.is_none() {
            // Use the replacement id, if it exists.
            let old_symbol = old_symbol.ok_or_else(null_reference)?;
            control_point.symbol_ids[i] = old_symbol.replacement_id().map(str::to_string);
            if let Some(replacement) = &control_point.symbol_ids[i]
                && !symbol_db.symbol_exists_in_standard(replacement, new_standard)
            {
                control_point.symbol_ids[i] = None;
            }
        }

        if i > 0
            && let Some(id) = control_point.symbol_ids[i].clone()
        {
            // A symbol that belongs to another column moves there.
            if let Some(new_symbol) = symbol_db.symbol_from_id(&id, new_standard).map_err(db_error)? {
                let kind = u32::from(new_symbol.kind());
                let correct_kind = u32::from('C') + i as u32 == kind || (i == 2 && new_symbol.kind() == 'D');
                if !correct_kind {
                    control_point.symbol_ids[i] = None;
                    let column = kind.checked_sub(u32::from('C')).ok_or_else(index_out_of_range)? as usize;
                    *control_point.symbol_ids.get_mut(column).ok_or_else(index_out_of_range)? =
                        Some(new_symbol.id().to_string());
                }
            }
        }
    }

    if control_point.symbol_ids.len() > 3 && control_point.symbol_ids[3].is_some() {
        control_point.column_f_text = None;
    }
    Ok(())
}

/// Changes one of the symbols of a control (`ChangeDescriptionSymbol`). `symbol_number` is a column number, 0 is
/// C, 1 is D, and so on. `None` means no symbol there.
pub fn change_description_symbol(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    symbol_number: usize,
    new_symbol: Option<&str>,
) -> ChangeResult<()> {
    let mut control_point = control_clone(event_db, control_id)?;
    let slot = control_point.symbol_ids.get_mut(symbol_number).ok_or_else(index_out_of_range)?;
    *slot = new_symbol.map(str::to_string);
    if symbol_number == 3 {
        // If a symbol is put in column F, then no text can be there.
        control_point.column_f_text = None;
    }
    event_db.replace_control_point(control_id, &control_point)?;
    Ok(())
}

/// Changes the text in column F of a control; a symbol there is removed (`ChangeColumnFText`). `None` or an
/// empty string means no text or symbol.
pub fn change_column_f_text(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    new_text: Option<&str>,
) -> ChangeResult<()> {
    let mut control_point = control_clone(event_db, control_id)?;
    let slot = control_point.symbol_ids.get_mut(3).ok_or_else(index_out_of_range)?;
    *slot = None;
    control_point.column_f_text = empty_to_none(new_text);
    event_db.replace_control_point(control_id, &control_point)?;
    Ok(())
}

/// Changes the code of a control, without validating it (`ChangeCode`). The control must be a normal control.
pub fn change_code(event_db: &mut EventDB, control_id: Id<ControlPoint>, new_code: &str) -> ChangeResult<()> {
    let mut control_point = control_clone(event_db, control_id)?;
    control_point.code = Some(new_code.to_string());
    event_db.replace_control_point(control_id, &control_point)?;
    Ok(())
}

/// Changes a text line of a course control (`ChangeTextLine(Id<CourseControl>, ...)`). For a split course
/// control, all the course controls of the split are changed.
pub fn change_text_line_course_control(
    event_db: &mut EventDB,
    course_control_id: Id<CourseControl>,
    text_line: Option<&str>,
    above: bool,
) -> ChangeResult<()> {
    let course_control = event_db.get_course_control(course_control_id)?;
    let course_controls_to_change: Vec<Id<CourseControl>> = if course_control.split {
        course_control.split_course_controls.clone().ok_or_else(null_reference)?
    } else {
        vec![course_control_id]
    };
    let text_line = empty_to_none(text_line);

    for id in course_controls_to_change {
        let mut course_control = course_control_clone(event_db, id)?;
        if above {
            course_control.desc_text_before = text_line.clone();
        } else {
            course_control.desc_text_after = text_line.clone();
        }
        event_db.replace_course_control(id, &course_control)?;
    }
    Ok(())
}

/// Changes a text line of a control (`ChangeTextLine(Id<ControlPoint>, ...)`).
pub fn change_text_line_control(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    text_line: Option<&str>,
    above: bool,
) -> ChangeResult<()> {
    let mut control = control_clone(event_db, control_id)?;
    if above {
        control.desc_text_before = empty_to_none(text_line);
    } else {
        control.desc_text_after = empty_to_none(text_line);
    }
    event_db.replace_control_point(control_id, &control)?;
    Ok(())
}

/// Changes the control of a course control, in all its variations (`ChangeControl`). Used when typing an
/// existing code into a description sheet. Must be a normal control.
pub fn change_control(
    event_db: &mut EventDB,
    course_control_id: Id<CourseControl>,
    new_control_id: Id<ControlPoint>,
) -> ChangeResult<()> {
    for variant_id in query_event::all_variations_of_course_control(event_db, course_control_id)? {
        let mut course_control = course_control_clone(event_db, variant_id)?;
        course_control.control = new_control_id;
        // Any custom number placement is no longer valid.
        course_control.custom_number_placement = false;
        event_db.replace_course_control(variant_id, &course_control)?;
    }
    Ok(())
}

/// Changes the score of a course control, without validating it (`ChangeScore`). Use 0 for no score.
pub fn change_score(event_db: &mut EventDB, course_control_id: Id<CourseControl>, new_score: i32) -> ChangeResult<()> {
    let mut course_control = course_control_clone(event_db, course_control_id)?;
    course_control.points = new_score;
    event_db.replace_course_control(course_control_id, &course_control)?;
    Ok(())
}

/// Changes the number location of a course control (`ChangeNumberLocation`). If `custom_location` is false, the
/// number goes back to the automatic location.
pub fn change_number_location(
    event_db: &mut EventDB,
    course_control_id: Id<CourseControl>,
    custom_location: bool,
    new_location: PointF,
) -> ChangeResult<()> {
    let mut course_control = course_control_clone(event_db, course_control_id)?;
    let control = event_db.get_control(course_control.control)?;
    course_control.custom_number_placement = custom_location;
    if custom_location {
        // Number locations are stored as a delta from the center of the control circle.
        course_control.number_delta_x = new_location.x - control.location.x;
        course_control.number_delta_y = new_location.y - control.location.y;
    }
    event_db.replace_course_control(course_control_id, &course_control)?;
    Ok(())
}

/// Changes the code location of a control in the all controls view (`ChangeAllControlsCodeLocation`).
pub fn change_all_controls_code_location(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    custom_location: bool,
    new_angle: f32,
) -> ChangeResult<()> {
    let mut control_point = control_clone(event_db, control_id)?;
    control_point.custom_code_location = custom_location;
    control_point.code_location_angle = new_angle;
    event_db.replace_control_point(control_id, &control_point)?;
    Ok(())
}

/// The kind of map exchange at a course control (`MapExchangeType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MapExchangeType {
    /// No map exchange.
    #[default]
    None,
    /// Map exchange at a control.
    Exchange,
    /// The map is flipped at the control.
    MapFlip,
}

/// Changes whether a course control has a map exchange, in all its variations (`ChangeControlExchange`).
pub fn change_control_exchange(
    event_db: &mut EventDB,
    course_control_id: Id<CourseControl>,
    exchange_type: MapExchangeType,
) -> ChangeResult<()> {
    let is_exchange = exchange_type != MapExchangeType::None;
    let is_map_flip = exchange_type == MapExchangeType::MapFlip;

    for variant_id in query_event::all_variations_of_course_control(event_db, course_control_id)? {
        let mut course_control = course_control_clone(event_db, variant_id)?;
        if course_control.exchange != is_exchange || course_control.exchange_is_flip != is_map_flip {
            course_control.exchange = is_exchange;
            course_control.exchange_is_flip = is_map_flip;
            event_db.replace_course_control(variant_id, &course_control)?;
        }
    }
    Ok(())
}

/// Changes the event title (`ChangeEventTitle`). Lines are separated with "|".
pub fn change_event_title(event_db: &mut EventDB, new_title: &str) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.title = new_title.to_string();
    event_db.change_event(&e)?;
    Ok(())
}

/// Changes the map scale (`ChangeMapScale`).
pub fn change_map_scale(event_db: &mut EventDB, new_scale: f32) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.map_scale = new_scale;
    event_db.change_event(&e)?;
    Ok(())
}

/// Changes the description language (`ChangeDescriptionLanguage`).
pub fn change_description_language(event_db: &mut EventDB, new_lang_id: &str) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.description_lang_id = new_lang_id.to_string();
    event_db.change_event(&e)?;
    Ok(())
}

/// Changes the auto numbering options (`ChangeAutoNumbering`).
pub fn change_auto_numbering(
    event_db: &mut EventDB,
    start_code: i32,
    disallow_invertible_codes: bool,
) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.first_control_code = start_code;
    e.disallow_invertible_codes = disallow_invertible_codes;
    event_db.change_event(&e)?;
    Ok(())
}

/// Renumbers all controls according to the current start code and invertible code option
/// (`AutoRenumberControls`). A code that continues to be used stays with the same control; controls getting new
/// codes are assigned in code order, to new codes in code order.
pub fn auto_renumber_controls(event_db: &mut EventDB) -> ChangeResult<()> {
    let e = event_db.get_event();
    // New codes and whether they still need to be assigned, in insertion order.
    let mut new_codes: Vec<(String, bool)> = Vec::new();
    let mut new_code_set: HashSet<String> = HashSet::new();
    // Current codes and their control ids, in insertion order.
    let mut code_to_control: Vec<(String, Id<ControlPoint>)> = Vec::new();
    let mut current_code_set: HashSet<String> = HashSet::new();

    let mut new_code = e.first_control_code;
    let mut new_code_string = new_code.to_string();
    for control_id in event_db.all_control_point_ids() {
        let control = event_db.get_control(control_id)?;
        if control.kind == ControlPointKind::Normal {
            let code = control.code.clone().ok_or_else(null_reference)?;
            if !current_code_set.insert(code.clone()) {
                return Err(duplicate_key());
            }
            code_to_control.push((code, control_id));

            if !new_code_set.insert(new_code_string.clone()) {
                return Err(duplicate_key());
            }
            new_codes.push((new_code_string.clone(), true));

            loop {
                new_code = new_code.wrapping_add(1);
                if new_code >= 1000 {
                    new_code = 31;
                }
                new_code_string = new_code.to_string();
                // Is the new code legal and preferred? Filters out invertible codes (if selected in the event).
                let (legal, reason) = query_event::is_preferred_control_code(event_db, Some(&new_code_string))?;
                if legal && reason.is_none() {
                    break;
                }
            }
        }
    }

    // Controls with codes that continue to be used keep them; those codes are marked as assigned.
    for (code, needed) in &mut new_codes {
        if current_code_set.remove(code) {
            *needed = false;
        }
    }
    code_to_control.retain(|(code, _)| current_code_set.contains(code));
    code_to_control.sort_by(|a, b| util::compare_codes(Some(&a.0), Some(&b.0)).cmp(&0));

    let mut new_code_list: Vec<String> = new_codes.into_iter().filter(|(_, needed)| *needed).map(|(c, _)| c).collect();
    new_code_list.sort_by(|a, b| util::compare_codes(Some(a), Some(b)).cmp(&0));

    for (i, (_, control_id)) in code_to_control.iter().enumerate() {
        let code = new_code_list.get(i).ok_or_else(index_out_of_range)?;
        change_code(event_db, *control_id, code)?;
    }
    Ok(())
}

/// Changes the attributes of the all controls view (`ChangeAllControlsProperties`).
pub fn change_all_controls_properties(
    event_db: &mut EventDB,
    print_scale: f32,
    description_kind: DescriptionKind,
) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.all_controls_print_scale = print_scale;
    e.all_controls_desc_kind = description_kind;
    event_db.change_event(&e)?;
    Ok(())
}

/// Changes the course name (`ChangeCourseName`).
pub fn change_course_name(event_db: &mut EventDB, course_id: Id<Course>, new_name: &str) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.name = new_name.to_string();
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Changes the course climb (`ChangeCourseClimb`).
pub fn change_course_climb(event_db: &mut EventDB, course_id: Id<Course>, new_climb: f32) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.climb = new_climb;
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Changes whether the measured length of a course follows the best route choice of each leg.
pub fn change_course_route_choice_length(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    value: bool,
) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.route_choice_length = value;
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Changes the course override length (`ChangeCourseOverrideLength`).
pub fn change_course_override_length(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    length: Option<f32>,
) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.override_course_length = length;
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Changes the course secondary title (`ChangeCourseSecondaryTitle`). `None` or an empty string removes it.
pub fn change_course_secondary_title(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    new_title: Option<&str>,
) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.secondary_title = empty_to_none(new_title);
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Sets the relay parameters of a course (`SetRelayParameters`).
pub fn set_relay_parameters(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    relay_settings: &RelaySettings,
) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.relay_settings = relay_settings.clone();
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Sets whether the variations of a course are hidden on the map (`SetHideVariationsOnMap`).
pub fn set_hide_variations_on_map(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    hide_variations_on_map: bool,
) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    if course.hide_variations_on_map != hide_variations_on_map {
        course.hide_variations_on_map = hide_variations_on_map;
        event_db.replace_course(course_id, &course)?;
    }
    Ok(())
}

/// Changes the print area of a course, a part, or all controls (`ChangePrintArea`). If `remove_parts` is true and
/// the designator is all parts, the print areas of the parts are removed.
pub fn change_print_area(
    event_db: &mut EventDB,
    course_designator: &CourseDesignator,
    remove_parts: bool,
    print_area: PrintArea,
) -> ChangeResult<()> {
    if course_designator.is_all_controls() {
        let mut e = (*event_db.get_event()).clone();
        e.print_area = print_area;
        event_db.change_event(&e)?;
    } else {
        let mut course = course_clone(event_db, course_designator.course_id())?;
        if course_designator.all_parts() {
            course.print_area = print_area;
            if remove_parts {
                course.part_print_areas = Dictionary::new();
            }
        } else {
            course.part_print_areas.insert(course_designator.part(), print_area);
        }
        event_db.replace_course(course_designator.course_id(), &course)?;
    }
    Ok(())
}

/// Sets or removes the crop of the map (not in the C#): of the event for the all controls designator, of a
/// course for a designator of all its parts, of one part otherwise. Without a crop of its own, a part uses the
/// crop of its course, and a course the crop of the event.
pub fn change_map_crop(
    event_db: &mut EventDB,
    course_designator: &CourseDesignator,
    crop: Option<MapCrop>,
) -> ChangeResult<()> {
    if course_designator.is_all_controls() {
        let mut e = (*event_db.get_event()).clone();
        e.map_crop = crop;
        event_db.change_event(&e)?;
    } else {
        let mut course = course_clone(event_db, course_designator.course_id())?;
        if course_designator.all_parts() {
            course.map_crop = crop;
        } else {
            match crop {
                Some(crop) => {
                    course.part_map_crops.insert(course_designator.part(), crop);
                }
                None => {
                    course.part_map_crops.remove(&course_designator.part());
                }
            }
        }
        event_db.replace_course(course_designator.course_id(), &course)?;
    }
    Ok(())
}

/// Changes the options of a part of a course (`ChangePartOptions`).
pub fn change_part_options(
    event_db: &mut EventDB,
    course_designator: &CourseDesignator,
    part_options: PartOptions,
) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_designator.course_id())?;
    course.part_options.insert(course_designator.part(), part_options);
    event_db.replace_course(course_designator.course_id(), &course)?;
    Ok(())
}

/// Changes the attributes of a course (`ChangeCourseProperties`).
#[allow(clippy::too_many_arguments)]
pub fn change_course_properties(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    course_kind: CourseKind,
    course_name: &str,
    label_kind: ControlLabelKind,
    score_column: i32,
    secondary_title: Option<&str>,
    print_scale: f32,
    climb: f32,
    length: Option<f32>,
    description_kind: DescriptionKind,
    first_control_ordinal: i32,
    hide_from_reports: bool,
) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.kind = course_kind;
    course.label_kind = label_kind;
    course.score_column = score_column;
    course.name = course_name.to_string();
    course.secondary_title = secondary_title.map(str::to_string);
    course.print_scale = print_scale;
    course.climb = climb;
    course.override_course_length = length;
    course.desc_kind = description_kind;
    course.first_control_ordinal = first_control_ordinal;
    course.hide_from_reports = hide_from_reports;
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Changes the load of a course (`ChangeCourseLoad`).
pub fn change_course_load(event_db: &mut EventDB, course_id: Id<Course>, new_load: i32) -> ChangeResult<()> {
    let mut course = course_clone(event_db, course_id)?;
    course.load = new_load;
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Changes the sort order of a course (`ChangeCourseSortOrder`). A sort order of zero or less is an error.
pub fn change_course_sort_order(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    new_sort_order: i32,
) -> ChangeResult<()> {
    if new_sort_order <= 0 {
        return Err(ApplicationException::new("Bad sort order").into());
    }
    let mut course = course_clone(event_db, course_id)?;
    course.sort_order = new_sort_order;
    event_db.replace_course(course_id, &course)?;
    Ok(())
}

/// Duplicates a course with a new name and new course controls (course controls cannot be shared), all other
/// attributes the same (`DuplicateCourse`). Returns the id of the new course.
pub fn duplicate_course(event_db: &mut EventDB, old_course_id: Id<Course>, new_name: &str) -> ChangeResult<Id<Course>> {
    let old_course = event_db.get_course(old_course_id)?;
    let new_sort_order = old_course.sort_order.wrapping_add(1);

    // Add one to the sort order of the courses after the new one.
    for course_to_change_id in event_db.all_course_ids() {
        let sort_order = event_db.get_course(course_to_change_id)?.sort_order;
        if sort_order >= new_sort_order {
            change_course_sort_order(event_db, course_to_change_id, sort_order.wrapping_add(1))?;
        }
    }

    // Duplicate the course controls with blank course controls, and record the mapping.
    let old_designator = CourseDesignator::new(old_course_id);
    let mut map_course_control: HashMap<Id<CourseControl>, Id<CourseControl>> = HashMap::new();
    for old_id in query_event::enum_course_control_ids(event_db, &old_designator)? {
        let new_id = event_db.add_course_control(&CourseControl::default())?;
        map_course_control.insert(old_id, new_id);
    }
    let mapped = |id: Id<CourseControl>| map_course_control.get(&id).copied().ok_or_else(key_not_found);

    // Create the new course with the new name and sort order.
    let mut new_course = clone_course(&old_course);
    if old_course.first_course_control.is_not_none() {
        new_course.first_course_control = mapped(old_course.first_course_control)?;
    }
    new_course.name = new_name.to_string();
    new_course.sort_order = new_sort_order;
    let new_course_id = event_db.add_course(&new_course)?;

    // Copy all the old course controls, updating the linking fields.
    for old_id in query_event::enum_course_control_ids(event_db, &old_designator)? {
        let mut new_course_control = course_control_clone(event_db, old_id)?;
        if new_course_control.next_course_control.is_not_none() {
            new_course_control.next_course_control = mapped(new_course_control.next_course_control)?;
        }
        if new_course_control.split_end.is_not_none() {
            new_course_control.split_end = mapped(new_course_control.split_end)?;
        }
        if let Some(split_ids) = &mut new_course_control.split_course_controls {
            for split_id in split_ids.iter_mut() {
                *split_id = mapped(*split_id)?;
            }
        }
        event_db.replace_course_control(mapped(old_id)?, &new_course_control)?;
    }

    // Duplicate any specials of the old course.
    for special_id in event_db.all_special_ids() {
        let special = event_db.get_special(special_id)?;
        if !special.all_courses {
            let courses = special.courses.as_ref().ok_or_else(null_reference)?;
            let mut displayed: Vec<CourseDesignator> = courses.clone();
            let mut added = false;
            for designator in courses {
                if designator.course_id() == old_course_id {
                    added = true;
                    if designator.all_parts() {
                        displayed.push(CourseDesignator::new(new_course_id));
                    } else {
                        displayed.push(CourseDesignator::with_part(new_course_id, designator.part()));
                    }
                }
            }
            if added {
                change_displayed_courses(event_db, special_id, &displayed)?;
            }
        }
    }

    Ok(new_course_id)
}

/// A leg whose gaps must be updated after a control moved (`LegGapChange`).
struct LegGapChange {
    /// The start control of the leg (`controlId1`).
    control_id1: Id<ControlPoint>,
    /// The end control of the leg (`controlId2`).
    control_id2: Id<ControlPoint>,
    /// The path of the leg before the move (`legPath`).
    leg_path: SymPath,
}

/// Changes the location of a control (`ChangeControlLocation`). The gaps of the legs that use the control are
/// moved to the new paths.
pub fn change_control_location(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    new_location: PointF,
) -> ChangeResult<()> {
    // The legs that include this control and have gaps.
    let mut leg_gap_change_list: Vec<LegGapChange> = Vec::new();
    for leg_id in event_db.all_leg_ids() {
        let leg = event_db.get_leg(leg_id)?;
        if (leg.control_id1 == control_id || leg.control_id2 == control_id) && leg.gaps.is_some() {
            let leg_path = query_event::get_leg_path_with_leg_id(event_db, leg.control_id1, leg.control_id2, leg_id)?;
            leg_gap_change_list.push(LegGapChange {
                control_id1: leg.control_id1,
                control_id2: leg.control_id2,
                leg_path,
            });
        }
    }

    // Move the control.
    let mut control = control_clone(event_db, control_id)?;
    control.location = new_location;
    event_db.replace_control_point(control_id, &control)?;

    // Reposition the leg gaps.
    for change in &leg_gap_change_list {
        let leg_id = query_event::find_leg(event_db, change.control_id1, change.control_id2)?;
        if leg_id.is_not_none() {
            let leg = event_db.get_leg(leg_id)?;
            let new_path =
                query_event::get_leg_path_with_leg_id(event_db, change.control_id1, change.control_id2, leg_id)?;
            let new_gaps = LegGap::move_gaps_to_new_path(leg.gaps.as_deref(), &change.leg_path, &new_path);
            change_leg_gaps(event_db, change.control_id1, change.control_id2, new_gaps.as_deref())?;
        }
    }
    Ok(())
}

/// Changes the orientation of a control (`ChangeControlOrientation`). Must be a crossing point.
pub fn change_control_orientation(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    new_orientation: f32,
) -> ChangeResult<()> {
    let mut control = control_clone(event_db, control_id)?;
    control.orientation = new_orientation;
    event_db.replace_control_point(control_id, &control)?;
    Ok(())
}

/// Changes the stretch of a control (`ChangeControlStretch`). Must be a crossing point.
pub fn change_control_stretch(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    new_stretch: f32,
) -> ChangeResult<()> {
    let mut control = control_clone(event_db, control_id)?;
    control.stretch = new_stretch;
    event_db.replace_control_point(control_id, &control)?;
    Ok(())
}

/// Changes the gaps of a control for a given scale (`ChangeControlGaps`). `None` or an empty array removes the
/// gaps of that scale.
pub fn change_control_gaps(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    scale: f32,
    new_gaps: Option<&[CircleGap]>,
) -> ChangeResult<()> {
    let mut control = control_clone(event_db, control_id)?;
    // The scale is stored as an integer in the gaps to prevent rounding problems (`Math.Round`: ties to even).
    let scale_int = f64::from(scale).round_ties_even() as i32;

    match new_gaps {
        None | Some([]) => {
            if let Some(gaps) = &mut control.gaps {
                gaps.remove(&scale_int);
            }
        }
        Some(new_gaps) => {
            control.gaps.get_or_insert_with(Dictionary::new).insert(scale_int, Some(new_gaps.to_vec()));
        }
    }

    event_db.replace_control_point(control_id, &control)?;
    Ok(())
}

/// Moves a print area by a matrix, scaling its size (`MovePrintArea`). An automatic print area is unchanged.
fn move_print_area(print_area: PrintArea, matrix: &Matrix, scale: f32) -> PrintArea {
    if print_area.auto_print_area {
        return print_area;
    }

    let mut new_print_area = print_area;
    let rect = print_area.print_area_rectangle;
    let mut width = rect.width;
    let mut height = rect.height;
    let center = geometry::transform_point(geometry::rect_center(rect), matrix);
    width *= scale;
    height *= scale;
    new_print_area.print_area_rectangle = geometry::rectangle_from_center_size(center, SizeF::new(width, height));
    new_print_area
}

/// Changes the location of every object by the given matrix, and rotates and scales the objects as needed
/// (`ChangeAllObjectLocations`).
#[allow(clippy::float_cmp)]
pub fn change_all_object_locations(event_db: &mut EventDB, matrix: &Matrix) -> ChangeResult<()> {
    // Rotation and scale factors of the matrix.
    let mut pts = [PointF::new(0.0, 0.0), PointF::new(1.0, 0.0)];
    matrix.transform_points(&mut pts);
    let scale = geometry::distance_f(pts[1], pts[0]); // always positive.
    let rotation = geometry::angle(pts[0], pts[1]);

    // A matrix of rotation and scale only, for the control numbers.
    let mut matrix_rotate_scale_only = Matrix::new();
    if scale != 1.0 {
        matrix_rotate_scale_only.scale_order(scale, scale, MatrixOrder::Append);
    }
    if rotation != 0.0 {
        matrix_rotate_scale_only.rotate_order(rotation, MatrixOrder::Append);
    }

    for control_id in event_db.all_control_point_ids() {
        // Not through change_control_location: the leg gaps are updated below.
        let mut control = control_clone(event_db, control_id)?;
        control.location = geometry::transform_point(control.location, matrix);
        if control.kind == ControlPointKind::CrossingPoint && rotation != 0.0 {
            control.orientation += rotation;
        }
        if control.custom_code_location && rotation != 0.0 {
            control.code_location_angle += rotation;
        }
        if control.kind == ControlPointKind::CrossingPoint && control.stretch > 0.0 && scale != 1.0 {
            control.stretch *= scale;
        }
        if rotation != 0.0
            && let Some(gaps) = &control.gaps
            && !gaps.is_empty()
        {
            let mut new_gaps = Dictionary::new();
            for (key, value) in gaps.iter() {
                new_gaps.insert(*key, CircleGap::rotate_gaps(value.as_deref(), rotation));
            }
            control.gaps = Some(new_gaps);
        }
        event_db.replace_control_point(control_id, &control)?;
    }

    for special_id in event_db.all_special_ids() {
        let mut special = special_clone(event_db, special_id)?;
        match special.kind {
            SpecialKind::Text
            | SpecialKind::Descriptions
            | SpecialKind::Image
            | SpecialKind::Rectangle
            | SpecialKind::Ellipse => {
                // These 5 kinds use a rectangle: transform the center, and scale the width and height.
                let rect = geometry::rect_from_points_pt(at(&special.locations, 0)?, at(&special.locations, 1)?);
                let mut width = rect.width;
                let mut height = rect.height;
                let center = geometry::transform_point(geometry::rect_center(rect), matrix);
                width *= scale;
                height *= scale;
                let rect = geometry::rectangle_from_center_size(center, SizeF::new(width, height));
                special.locations = vec![rect.location(), PointF::new(rect.right(), rect.bottom())];
            }
            _ => {
                special.locations = geometry::transform_points(&special.locations, matrix);
            }
        }
        if special.kind == SpecialKind::OptCrossing {
            if rotation != 0.0 {
                special.orientation += rotation;
            }
            if special.stretch > 0.0 && scale != 1.0 {
                special.stretch *= scale;
            }
        }
        event_db.replace_special(special_id, &special)?;
    }

    for leg_id in event_db.all_leg_ids() {
        let mut leg = (*event_db.get_leg(leg_id)?).clone();
        if let Some(bends) = &leg.bends {
            leg.bends = Some(geometry::transform_points(bends, matrix));
        }
        if let Some(routes) = &mut leg.routes {
            for route in routes.iter_mut() {
                route.points = geometry::transform_points(&route.points, matrix);
            }
        }
        if scale != 1.0
            && let Some(gaps) = &leg.gaps
        {
            leg.gaps =
                Some(gaps.iter().map(|g| LegGap::new(g.distance_from_start * scale, g.length * scale)).collect());
        }
        if Leg::needs_flagging_start_stop_position(leg.flagging) {
            leg.flag_start_stop = geometry::transform_point(leg.flag_start_stop, matrix);
        }
        event_db.replace_leg(leg_id, &leg)?;
    }

    // Move custom number placement, if needed.
    for course_control_id in event_db.all_course_control_ids() {
        let mut course_control = course_control_clone(event_db, course_control_id)?;
        if course_control.custom_number_placement && (scale != 1.0 || rotation != 0.0) {
            let placement = geometry::transform_point(
                PointF::new(course_control.number_delta_x, course_control.number_delta_y),
                &matrix_rotate_scale_only,
            );
            course_control.number_delta_x = placement.x;
            course_control.number_delta_y = placement.y;
            event_db.replace_course_control(course_control_id, &course_control)?;
        }
    }

    // Move print areas of the courses.
    for course_id in event_db.all_course_ids() {
        let mut replaced = false;
        let mut course = course_clone(event_db, course_id)?;
        if !course.print_area.auto_print_area {
            course.print_area = move_print_area(course.print_area, matrix, scale);
            replaced = true;
        }
        let part_areas: Vec<(i32, PrintArea)> = course.part_print_areas.iter().map(|(k, v)| (*k, *v)).collect();
        for (part, part_area) in part_areas {
            if !part_area.auto_print_area {
                replaced = true;
                course.part_print_areas.insert(part, move_print_area(part_area, matrix, scale));
            }
        }
        if replaced {
            event_db.replace_course(course_id, &course)?;
        }
    }

    // Move the print area of all controls.
    let ev = event_db.get_event();
    if !ev.print_area.auto_print_area {
        let mut ev = (*ev).clone();
        ev.print_area = move_print_area(ev.print_area, matrix, scale);
        event_db.change_event(&ev)?;
    }
    Ok(())
}

/// Changes the locations of a special (`ChangeSpecialLocations`).
pub fn change_special_locations(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    new_locations: &[PointF],
) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;
    special.locations = new_locations.to_vec();
    event_db.replace_special(special_id, &special)?;
    Ok(())
}

/// Changes the embedded image of an image special (not in the C#: used when an image is cropped).
pub fn change_special_image(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    new_image: Arc<EmbeddedImage>,
) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;
    special.image_bitmap = Some(new_image);
    event_db.replace_special(special_id, &special)?;
    Ok(())
}

/// Changes the orientation of a special (`ChangeSpecialOrientation`). Must be an optional crossing point.
pub fn change_special_orientation(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    new_orientation: f32,
) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;
    special.orientation = new_orientation;
    event_db.replace_special(special_id, &special)?;
    Ok(())
}

/// Changes the stretch of a special (`ChangeSpecialStretch`). Must be an optional crossing point.
pub fn change_special_stretch(event_db: &mut EventDB, special_id: Id<Special>, new_stretch: f32) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;
    special.stretch = new_stretch;
    event_db.replace_special(special_id, &special)?;
    Ok(())
}

/// Changes the text and font of a special (`ChangeSpecialText`). Must be a text special.
#[allow(clippy::too_many_arguments)]
pub fn change_special_text(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    new_text: &str,
    font_name: &str,
    font_bold: bool,
    font_italic: bool,
    special_color: SpecialColor,
    font_height: f32,
) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;
    special.text = Some(new_text.to_string());
    special.font_name = Some(font_name.to_string());
    special.font_bold = font_bold;
    special.font_italic = font_italic;
    special.color = Some(special_color);
    special.font_height = font_height;
    event_db.replace_special(special_id, &special)?;
    Ok(())
}

/// Changes the line properties of a special (`ChangeSpecialLineAppearance`). Must be a rectangle, line or
/// ellipse; the corner radius only applies to rectangles and ellipses.
#[allow(clippy::too_many_arguments)]
pub fn change_special_line_appearance(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    color: SpecialColor,
    line_kind: LineKind,
    line_width: f32,
    gap_size: f32,
    dash_size: f32,
    corner_radius: f32,
) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;
    special.color = Some(color);
    special.line_kind = line_kind;
    special.line_width = line_width;
    special.gap_size = gap_size;
    special.dash_size = dash_size;
    if special.kind == SpecialKind::Rectangle || special.kind == SpecialKind::Ellipse {
        special.corner_radius = corner_radius;
    }
    event_db.replace_special(special_id, &special)?;
    Ok(())
}

/// Changes the number of columns of a description (`ChangeDescriptionColumns`).
pub fn change_description_columns(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    num_columns: i32,
) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;
    special.num_columns = num_columns;
    event_db.replace_special(special_id, &special)?;
    Ok(())
}

/// Removes a course control from a course (`RemoveCourseControl`). The caller must ensure the course control is
/// in the course. Returns the control points whose course controls were removed, without repeats: the one asked
/// for, and others if it starts a fork or loop.
pub fn remove_course_control(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    course_control_id_remove: Id<CourseControl>,
) -> ChangeResult<Vec<Id<ControlPoint>>> {
    let designator = CourseDesignator::new(course_id);
    let mut course = event_db.get_course(course_id)?;
    let all_course_controls = query_event::enum_course_control_ids(event_db, &designator)?;

    let course_control_remove = event_db.get_course_control(course_control_id_remove)?;
    let kind_to_remove = event_db.get_control(course_control_remove.control)?.kind;

    // The course control to change to. Could be none.
    let mut after_remove = course_control_remove.next_course_control;
    if course_control_remove.split && !course_control_remove.loop_ {
        // Change next to another one of the split controls.
        let split_ids = course_control_remove.split_course_controls.as_deref().ok_or_else(null_reference)?;
        after_remove =
            if at(split_ids, 0)? == course_control_id_remove { at(split_ids, 1)? } else { at(split_ids, 0)? };
    }

    // Change the references to the removed course control.
    for &course_control_id in &all_course_controls {
        let mut changed = false;
        let course_control = event_db.get_course_control(course_control_id)?;
        let mut clone = (*course_control).clone();

        if course_control.next_course_control == course_control_id_remove {
            changed = true;
            clone.next_course_control = after_remove;
        }
        if course_control.split && course_control.split_end == course_control_id_remove {
            changed = true;
            clone.split_end = after_remove;
            if after_remove.is_none() {
                // No join control means the split is removed entirely.
                clone.split = false;
                clone.split_course_controls = None;
            }
        }
        if clone.split {
            let split_ids = clone.split_course_controls.as_mut().ok_or_else(null_reference)?;
            if split_ids.contains(&course_control_id_remove) {
                changed = true;
                split_ids.retain(|id| *id != course_control_id_remove);
                if split_ids.len() < 2 {
                    clone.split = false;
                    clone.loop_ = false;
                    clone.split_course_controls = None;
                    clone.split_end = Id::none();
                }
            }
        }

        if changed {
            event_db.replace_course_control(course_control_id, &clone)?;
        }
    }

    if course.first_course_control == course_control_id_remove {
        // Special case: remove the first course control.
        let mut new_course = clone_course(&course);
        new_course.first_course_control = after_remove;
        event_db.replace_course(course_id, &new_course)?;
        course = Arc::new(new_course);
    }

    // Removing a split could orphan more than one control: find the orphaned ones.
    let new_course_controls: HashSet<Id<CourseControl>> =
        query_event::enum_course_control_ids(event_db, &designator)?.into_iter().collect();
    let mut removed_controls: Vec<Id<ControlPoint>> = Vec::new();

    for &course_control_id in &all_course_controls {
        if !new_course_controls.contains(&course_control_id) {
            let control = event_db.get_course_control(course_control_id)?.control;
            if !removed_controls.contains(&control) {
                removed_controls.push(control);
            }
            event_db.remove_course_control(course_control_id)?;
        }
    }

    if kind_to_remove == ControlPointKind::Start
        && course.first_course_control.is_not_none()
        && event_db.get_control(event_db.get_course_control(course.first_course_control)?.control)?.kind
            == ControlPointKind::MapIssue
    {
        // Remove the map issue point, if any.
        for control in remove_course_control(event_db, course_id, course.first_course_control)? {
            if !removed_controls.contains(&control) {
                removed_controls.push(control);
            }
        }
    }

    Ok(removed_controls)
}

/// Removes a control from the event, with its course controls in every course and the legs that use it
/// (`RemoveControl`).
pub fn remove_control(event_db: &mut EventDB, control_id: Id<ControlPoint>) -> ChangeResult<()> {
    for course_id in query_event::courses_using_control(event_db, control_id, true)? {
        // Removing one course control could remove several, so remove the first that uses the control and
        // check again.
        loop {
            let designator = CourseDesignator::new(course_id);
            let found = query_event::get_course_controls_in_course(event_db, &designator, control_id)?;
            match found.first() {
                Some(&course_control_id) if course_control_id.is_not_none() => {
                    remove_course_control(event_db, course_id, course_control_id)?;
                }
                _ => break,
            }
        }
    }

    // Remove the legs that use this control.
    let mut leg_id_list: Vec<Id<Leg>> = Vec::new();
    for leg_id in event_db.all_leg_ids() {
        let leg = event_db.get_leg(leg_id)?;
        if leg.control_id1 == control_id || leg.control_id2 == control_id {
            leg_id_list.push(leg_id);
        }
    }
    for leg_id in leg_id_list {
        event_db.remove_leg(leg_id)?;
    }

    event_db.remove_control_point(control_id)?;
    Ok(())
}

/// Adds a new control point, with no map issue kind (`AddControlPoint` with the default argument). It is not
/// added to any course.
pub fn add_control_point(
    event_db: &mut EventDB,
    kind: ControlPointKind,
    code: Option<&str>,
    location: PointF,
    orientation: f32,
) -> ChangeResult<Id<ControlPoint>> {
    add_control_point_with_map_issue(event_db, kind, code, location, orientation, MapIssueKind::None)
}

/// Adds a new control point with a map issue kind (`AddControlPoint`). It is not added to any course.
pub fn add_control_point_with_map_issue(
    event_db: &mut EventDB,
    kind: ControlPointKind,
    code: Option<&str>,
    location: PointF,
    orientation: f32,
    map_issue_kind: MapIssueKind,
) -> ChangeResult<Id<ControlPoint>> {
    let mut new_control_point = ControlPoint::new(kind, code, location);
    new_control_point.orientation = orientation;
    new_control_point.map_issue_kind = map_issue_kind;
    Ok(event_db.add_control_point(&new_control_point)?)
}

/// Replaces a control by another in every course control of a course (`ReplaceControlInCourse`).
pub fn replace_control_in_course(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    old_control_id: Id<ControlPoint>,
    new_control_id: Id<ControlPoint>,
) -> ChangeResult<()> {
    for course_control_id in query_event::enum_course_control_ids(event_db, &CourseDesignator::new(course_id))? {
        let mut new_course_control = course_control_clone(event_db, course_control_id)?;
        if new_course_control.control == old_control_id {
            new_course_control.control = new_control_id;
            new_course_control.custom_number_placement = false;
            event_db.replace_course_control(course_control_id, &new_course_control)?;
        }
    }
    Ok(())
}

/// Moves a control in a course, creating a new course control for the same control (`MoveControlInCourse`).
/// Cannot move a split control. Returns the new course control.
pub fn move_control_in_course(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    course_control_id_to_move: Id<CourseControl>,
    destination_before: Id<CourseControl>,
    destination_after: Id<CourseControl>,
    leg_insertion_loc: LegInsertionLoc,
) -> ChangeResult<Id<CourseControl>> {
    let to_move = event_db.get_course_control(course_control_id_to_move)?;

    let added_id = add_course_control(
        event_db,
        to_move.control,
        course_id,
        destination_before,
        destination_after,
        leg_insertion_loc,
    )?;

    for new_id in query_event::all_variations_of_course_control(event_db, added_id)? {
        // Copy over the applicable parts of the old course control.
        let mut update = course_control_clone(event_db, new_id)?;
        update.custom_number_placement = to_move.custom_number_placement;
        update.number_delta_x = to_move.number_delta_x;
        update.number_delta_y = to_move.number_delta_y;
        update.desc_text_after = to_move.desc_text_after.clone();
        update.desc_text_before = to_move.desc_text_before.clone();
        update.points = to_move.points;
        event_db.replace_course_control(new_id, &update)?;
    }

    // Remove the old one.
    remove_course_control(event_db, course_id, course_control_id_to_move)?;
    Ok(added_id)
}

/// Adds a new course control for `control_id` to a course, between `course_control1` and `course_control2`,
/// which should come from `find_control_insertion_point` (`AddCourseControl`). `leg_insertion_loc` says where the
/// new control goes if `course_control1` is a split or `course_control2` is a join.
pub fn add_course_control(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    course_id: Id<Course>,
    course_control1: Id<CourseControl>,
    course_control2: Id<CourseControl>,
    leg_insertion_loc: LegInsertionLoc,
) -> ChangeResult<Id<CourseControl>> {
    if course_control1.is_none() {
        // Adding at the start.
        let mut course = course_clone(event_db, course_id)?;
        let new_id = event_db.add_course_control(&CourseControl::new(control_id, course.first_course_control))?;
        course.first_course_control = new_id;
        event_db.replace_course(course_id, &course)?;
        return Ok(new_id);
    }

    match leg_insertion_loc {
        LegInsertionLoc::Normal => {
            // Adding after course_control1.
            let mut before = course_control_clone(event_db, course_control1)?;
            let new_id = event_db.add_course_control(&CourseControl::new(control_id, before.next_course_control))?;
            before.next_course_control = new_id;
            event_db.replace_course_control(course_control1, &before)?;
            Ok(new_id)
        }
        LegInsertionLoc::PreSplit => {
            let mut split_before = course_control_clone(event_db, course_control1)?;

            // Information of the old split.
            let split_ids_before = split_before.split_course_controls.clone().ok_or_else(null_reference)?;
            let index_in_split_before = split_ids_before.iter().position(|id| *id == course_control1);

            // One new course control for each course control of the split.
            let mut new_course_controls: Vec<CourseControl> = Vec::with_capacity(split_ids_before.len());
            let mut new_ids: Vec<Id<CourseControl>> = Vec::with_capacity(split_ids_before.len());
            for split_id in &split_ids_before {
                let next = event_db.get_course_control(*split_id)?.next_course_control;
                let new_course_control = CourseControl::new(control_id, next);
                new_ids.push(event_db.add_course_control(&new_course_control)?);
                new_course_controls.push(new_course_control);
            }
            for (new_course_control, new_id) in new_course_controls.iter_mut().zip(&new_ids) {
                new_course_control.split = true;
                new_course_control.loop_ = split_before.loop_;
                new_course_control.split_course_controls = Some(new_ids.clone());
                new_course_control.split_end = split_before.split_end;
                event_db.replace_course_control(*new_id, new_course_control)?;
            }

            // The first of the old split course controls is no longer a split, and points to the first of the
            // new course controls.
            split_before.split = false;
            split_before.loop_ = false;
            split_before.split_course_controls = None;
            split_before.split_end = Id::none();
            split_before.next_course_control = at(&new_ids, 0)?;
            let first_before = at(&split_ids_before, 0)?;
            event_db.replace_course_control(first_before, &split_before)?;

            // Remove the old split course controls that are not needed (from the second on).
            for split_id in split_ids_before.iter().skip(1) {
                update_pointers_to_course_control(event_db, course_id, *split_id, first_before)?;
                event_db.remove_course_control(*split_id)?;
            }

            index_in_split_before.and_then(|i| new_ids.get(i)).copied().ok_or_else(index_out_of_range)
        }
        LegInsertionLoc::PostJoin => {
            // Adding after course_control1, before course_control2, which is a join point.
            let before = event_db.get_course_control(course_control1)?;
            let new_id = event_db.add_course_control(&CourseControl::new(control_id, before.next_course_control))?;
            // Update all joins and nexts to point to the new course control.
            update_pointers_to_course_control(event_db, course_id, course_control2, new_id)?;
            Ok(new_id)
        }
    }
}

/// Changes the course controls of a course that point to `id_replace` (as next or as split end) to point to
/// `id_replace_with` (`UpdatePointersToCourseControl`).
fn update_pointers_to_course_control(
    event_db: &mut EventDB,
    course_id: Id<Course>,
    id_replace: Id<CourseControl>,
    id_replace_with: Id<CourseControl>,
) -> ChangeResult<()> {
    event_db.get_course(course_id)?;
    for current_id in query_event::enum_course_control_ids(event_db, &CourseDesignator::new(course_id))? {
        let mut current = course_control_clone(event_db, current_id)?;
        let mut changed = false;
        if current.next_course_control == id_replace {
            current.next_course_control = id_replace_with;
            changed = true;
        }
        if current.split_end == id_replace {
            current.split_end = id_replace_with;
            changed = true;
        }
        if changed {
            event_db.replace_course_control(current_id, &current)?;
        }
    }
    Ok(())
}

/// Adds a start or map issue control to a course (`AddStartOrMapIssueToCourse`). If the course already has a
/// control of that kind, it is replaced. If `add_to_other_courses` is true, the control is also added to all
/// courses without one. Returns the course control, new or changed.
pub fn add_start_or_map_issue_to_course(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    course_id: Id<Course>,
    add_to_other_courses: bool,
) -> ChangeResult<Id<CourseControl>> {
    let control_kind = event_db.get_control(control_id)?.kind;
    let course_control_id = query_event::find_control_of_kind(event_db, course_id, control_kind)?;
    let new_course_control_id = if course_control_id.is_not_none() {
        // The control already exists: replace it.
        let mut start_control = course_control_clone(event_db, course_control_id)?;
        start_control.control = control_id;
        event_db.replace_course_control(course_control_id, &start_control)?;
        course_control_id
    } else if control_kind == ControlPointKind::Start
        && query_event::find_control_of_kind(event_db, course_id, ControlPointKind::MapIssue)?.is_not_none()
    {
        // Already a map issue and a start is being added: it goes second.
        let mut cc1 = query_event::find_control_of_kind(event_db, course_id, ControlPointKind::MapIssue)?;
        let mut cc2 = Id::none();
        let mut leg_insertion_loc = LegInsertionLoc::Normal;
        query_event::find_control_insertion_point(
            event_db,
            &CourseDesignator::new(course_id),
            &mut cc1,
            &mut cc2,
            &mut leg_insertion_loc,
        )?;
        add_course_control(event_db, control_id, course_id, cc1, cc2, leg_insertion_loc)?
    } else {
        // Just add at the beginning of the course.
        let first = event_db.get_course(course_id)?.first_course_control;
        add_course_control(event_db, control_id, course_id, Id::none(), first, LegInsertionLoc::PreSplit)?
    };

    // Check for a map issue point in the middle of the marked route to the start.
    let first_course_control = event_db.get_course_control(event_db.get_course(course_id)?.first_course_control)?;
    if first_course_control.next_course_control.is_not_none() {
        let second_course_control = event_db.get_course_control(first_course_control.next_course_control)?;
        let first_control = event_db.get_control(first_course_control.control)?;
        let second_control = event_db.get_control(second_course_control.control)?;
        if first_control.kind == ControlPointKind::MapIssue
            && second_control.kind == ControlPointKind::Start
            && first_control.map_issue_kind == MapIssueKind::Middle
        {
            // A leg object with the appropriate flagging kind is needed.
            change_flagging(
                event_db,
                first_course_control.control,
                second_course_control.control,
                FlaggingKind::IssuePointMiddle,
            )?;
        }
    }

    if add_to_other_courses {
        // The courses without a control of this kind.
        let mut course_modification_list: Vec<Id<Course>> = Vec::new();
        for course_search_id in event_db.all_course_ids() {
            if query_event::find_control_of_kind(event_db, course_search_id, control_kind)?.is_none() {
                course_modification_list.push(course_search_id);
            }
        }
        for modify_course_id in course_modification_list {
            add_start_or_map_issue_to_course(event_db, control_id, modify_course_id, false)?;
        }
    }

    Ok(new_course_control_id)
}

/// Adds a finish control to a course (`AddFinishToCourse`). If the last control of the course is a finish, it is
/// replaced. If `add_to_other_courses` is true, the finish is also added to all courses without one. Returns the
/// course control, new or changed.
pub fn add_finish_to_course(
    event_db: &mut EventDB,
    control_id: Id<ControlPoint>,
    course_id: Id<Course>,
    add_to_other_courses: bool,
) -> ChangeResult<Id<CourseControl>> {
    let last_id = query_event::last_course_control(event_db, course_id, false)?;
    let new_course_control_id = if last_id.is_none() {
        // No controls in the course: this is the only one.
        let new_id = event_db.add_course_control(&CourseControl::new(control_id, Id::none()))?;
        let mut course = course_clone(event_db, course_id)?;
        course.first_course_control = new_id;
        event_db.replace_course(course_id, &course)?;
        new_id
    } else if event_db.get_control(event_db.get_course_control(last_id)?.control)?.kind == ControlPointKind::Finish {
        // The last control is a finish: replace it.
        let mut last = course_control_clone(event_db, last_id)?;
        last.control = control_id;
        event_db.replace_course_control(last_id, &last)?;
        last_id
    } else {
        // The last control is not a finish: add the finish after it.
        let new_id = event_db.add_course_control(&CourseControl::new(control_id, Id::none()))?;
        let mut last = course_control_clone(event_db, last_id)?;
        last.next_course_control = new_id;
        event_db.replace_course_control(last_id, &last)?;
        new_id
    };

    if add_to_other_courses {
        // The courses without a finish control.
        let mut course_modification_list: Vec<Id<Course>> = Vec::new();
        for course_search_id in event_db.all_course_ids() {
            if !query_event::has_finish_control(event_db, course_search_id)? {
                course_modification_list.push(course_search_id);
            }
        }
        for modify_course_id in course_modification_list {
            add_finish_to_course(event_db, control_id, modify_course_id, false)?;
        }
    }

    Ok(new_course_control_id)
}

/// Adds a point special, visible in all courses (`AddPointSpecial`).
pub fn add_point_special(
    event_db: &mut EventDB,
    special_kind: SpecialKind,
    location: PointF,
    orientation: f32,
) -> ChangeResult<Id<Special>> {
    let mut special = Special::new(special_kind, &[location]);
    special.orientation = orientation;
    Ok(event_db.add_special(&special)?)
}

/// Adds a line or area special, visible in all courses (`AddLineAreaSpecial`).
pub fn add_line_area_special(
    event_db: &mut EventDB,
    special_kind: SpecialKind,
    locations: &[PointF],
) -> ChangeResult<Id<Special>> {
    Ok(event_db.add_special(&Special::new(special_kind, locations))?)
}

/// Adds a line special with its appearance (`AddLineSpecial`).
#[allow(clippy::too_many_arguments)]
pub fn add_line_special(
    event_db: &mut EventDB,
    locations: &[PointF],
    color: SpecialColor,
    line_kind: LineKind,
    line_width: f32,
    gap_size: f32,
    dash_size: f32,
) -> ChangeResult<Id<Special>> {
    let mut special = Special::new(SpecialKind::Line, locations);
    special.color = Some(color);
    special.line_kind = line_kind;
    special.line_width = line_width;
    special.gap_size = gap_size;
    special.dash_size = dash_size;
    Ok(event_db.add_special(&special)?)
}

/// Adds a rectangle or ellipse special with its appearance (`AddRectangleSpecial`).
#[allow(clippy::too_many_arguments)]
pub fn add_rectangle_special(
    event_db: &mut EventDB,
    rect: RectangleF,
    is_ellipse: bool,
    color: SpecialColor,
    line_kind: LineKind,
    line_width: f32,
    gap_size: f32,
    dash_size: f32,
    corner_radius: f32,
) -> ChangeResult<Id<Special>> {
    let kind = if is_ellipse { SpecialKind::Ellipse } else { SpecialKind::Rectangle };
    let mut special = Special::new(kind, &[rect.location(), PointF::new(rect.right(), rect.bottom())]);
    special.color = Some(color);
    special.line_kind = line_kind;
    special.line_width = line_width;
    special.gap_size = gap_size;
    special.dash_size = dash_size;
    special.corner_radius = corner_radius;
    Ok(event_db.add_special(&special)?)
}

/// Adds a description to the event (`AddDescription`). The courses it shows are removed from the other
/// descriptions.
pub fn add_description(
    event_db: &mut EventDB,
    all_courses: bool,
    courses: Option<&[CourseDesignator]>,
    top_left: PointF,
    cell_size: f32,
    num_columns: i32,
) -> ChangeResult<Id<Special>> {
    let mut special =
        Special::new(SpecialKind::Descriptions, &[top_left, PointF::new(top_left.x + cell_size, top_left.y)]);
    special.all_courses = all_courses;
    if !all_courses {
        special.courses = courses.map(<[CourseDesignator]>::to_vec);
    }
    special.num_columns = num_columns;
    let special_id = event_db.add_special(&special)?;

    // Description specials are unique per course: enforce this.
    update_description_courses(event_db, special_id)?;
    Ok(special_id)
}

/// Adds a text special (`AddTextSpecial`).
#[allow(clippy::too_many_arguments)]
pub fn add_text_special(
    event_db: &mut EventDB,
    bounding_rectangle: RectangleF,
    text: &str,
    font_name: &str,
    bold: bool,
    italic: bool,
    color: SpecialColor,
    font_height: f32,
) -> ChangeResult<Id<Special>> {
    let mut special = Special::new(
        SpecialKind::Text,
        &[
            PointF::new(bounding_rectangle.left(), bounding_rectangle.bottom()),
            PointF::new(bounding_rectangle.right(), bounding_rectangle.top()),
        ],
    );
    special.text = Some(text.to_string());
    special.font_name = Some(font_name.to_string());
    special.font_bold = bold;
    special.font_italic = italic;
    special.color = Some(color);
    special.font_height = font_height;
    Ok(event_db.add_special(&special)?)
}

/// Adds an image special (`AddImageSpecial`). The image name is stored as the text of the special.
pub fn add_image_special(
    event_db: &mut EventDB,
    bounding_rectangle: RectangleF,
    image_bitmap: Arc<EmbeddedImage>,
    image_name: &str,
) -> ChangeResult<Id<Special>> {
    let mut special = Special::new(
        SpecialKind::Image,
        &[
            PointF::new(bounding_rectangle.left(), bounding_rectangle.bottom()),
            PointF::new(bounding_rectangle.right(), bounding_rectangle.top()),
        ],
    );
    special.text = Some(image_name.to_string());
    special.image_bitmap = Some(image_bitmap);
    Ok(event_db.add_special(&special)?)
}

/// Deletes a course and all of its course controls; the specials shown only in that course are deleted, the
/// others no longer show it (`DeleteCourse`).
pub fn delete_course(event_db: &mut EventDB, course_id: Id<Course>) -> ChangeResult<()> {
    // Remember the course controls.
    let course_controls = query_event::enum_course_control_ids(event_db, &CourseDesignator::new(course_id))?;

    event_db.remove_course(course_id)?;
    for course_control_id in course_controls {
        event_db.remove_course_control(course_control_id)?;
    }

    // The specials that are not in all courses and are in the deleted course.
    let mut specials_to_change: Vec<Id<Special>> = Vec::new();
    for special_id in event_db.all_special_ids() {
        let special = event_db.get_special(special_id)?;
        if !special.all_courses {
            let courses = special.courses.as_ref().ok_or_else(null_reference)?;
            if courses.iter().any(|cd| cd.course_id() == course_id) {
                specials_to_change.push(special_id);
            }
        }
    }

    for special_id in specials_to_change {
        let mut special = special_clone(event_db, special_id)?;
        let new_courses: Vec<CourseDesignator> = special
            .courses
            .as_ref()
            .ok_or_else(null_reference)?
            .iter()
            .filter(|cd| cd.course_id() != course_id)
            .cloned()
            .collect();
        if new_courses.is_empty() {
            delete_special(event_db, special_id)?;
        } else {
            special.courses = Some(new_courses);
            event_db.replace_special(special_id, &special)?;
        }
    }
    Ok(())
}

/// The id of the control of the given kind if exactly one exists in the event, otherwise none
/// (`FindUniqueControl`).
fn find_unique_control(event_db: &EventDB, control_point_kind: ControlPointKind) -> ChangeResult<Id<ControlPoint>> {
    let mut unique_control_id = Id::none();
    for control_id in event_db.all_control_point_ids() {
        if event_db.get_control(control_id)?.kind == control_point_kind {
            if unique_control_id.is_not_none() {
                return Ok(Id::none()); // already found one, so not unique.
            }
            unique_control_id = control_id;
        }
    }
    Ok(unique_control_id)
}

/// Creates a new course, sorted after all existing courses (`CreateCourse`). If `add_start_and_finish` is true,
/// the start, the map issue and the finish are added when exactly one of each exists.
#[allow(clippy::too_many_arguments)]
pub fn create_course(
    event_db: &mut EventDB,
    course_kind: CourseKind,
    name: &str,
    label_kind: ControlLabelKind,
    score_column: i32,
    secondary_title: Option<&str>,
    print_scale: f32,
    climb: f32,
    length: Option<f32>,
    description_kind: DescriptionKind,
    first_control_ordinal: i32,
    add_start_and_finish: bool,
    hide_from_reports: bool,
) -> ChangeResult<Id<Course>> {
    // The maximum sort order in use.
    let max_sort_order = event_db.all_courses().iter().map(|c| c.sort_order).fold(0, i32::max);

    let mut new_course = Course::new(course_kind, name, print_scale, max_sort_order.wrapping_add(1));
    new_course.secondary_title = secondary_title.map(str::to_string);
    new_course.climb = climb;
    new_course.override_course_length = length;
    new_course.desc_kind = description_kind;
    new_course.label_kind = label_kind;
    new_course.score_column = score_column;
    new_course.first_control_ordinal = first_control_ordinal;
    new_course.print_area = event_db.get_event().print_area;
    new_course.hide_from_reports = hide_from_reports;

    let new_course_id = event_db.add_course(&new_course)?;

    if add_start_and_finish {
        let unique_start = find_unique_control(event_db, ControlPointKind::Start)?;
        if unique_start.is_not_none() {
            add_start_or_map_issue_to_course(event_db, unique_start, new_course_id, false)?;
        }
        let unique_map_issue = find_unique_control(event_db, ControlPointKind::MapIssue)?;
        if unique_map_issue.is_not_none() {
            add_start_or_map_issue_to_course(event_db, unique_map_issue, new_course_id, false)?;
        }
        let unique_finish = find_unique_control(event_db, ControlPointKind::Finish)?;
        if unique_finish.is_not_none() {
            add_finish_to_course(event_db, unique_finish, new_course_id, false)?;
        }
    }

    Ok(new_course_id)
}

/// Deletes a special (`DeleteSpecial`).
pub fn delete_special(event_db: &mut EventDB, special_id: Id<Special>) -> ChangeResult<()> {
    event_db.remove_special(special_id)?;
    Ok(())
}

/// Changes the flagging of a leg (`ChangeFlagging`). For begin or end flagging, a bend is introduced if the leg
/// has none. If the leg ends in the finish, the finish symbol may be changed to match.
pub fn change_flagging(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    flagging: FlaggingKind,
) -> ChangeResult<()> {
    let control1 = event_db.get_control(control_id1)?;
    let control2 = event_db.get_control(control_id2)?;

    // A leg object is needed: the existing one or a new one.
    let (leg_id, mut leg) = leg_clone_or_new(event_db, control_id1, control_id2)?;

    // The flagging cannot change away from IssuePointMiddle.
    if leg.flagging == FlaggingKind::IssuePointMiddle && flagging != FlaggingKind::IssuePointMiddle {
        return Ok(());
    }

    leg.flagging = flagging;
    if Leg::needs_flagging_start_stop_position(flagging) {
        // These kinds of flagging require a bend in the flag start/stop field.
        match leg.bends.as_deref() {
            Some(bends) if !bends.is_empty() => {
                // Already a bend that can be used.
                leg.flag_start_stop =
                    if flagging == FlaggingKind::Begin { at(bends, bends.len() as i64 - 1)? } else { at(bends, 0)? };
            }
            _ => {
                // Create a bend half-way along the leg.
                leg.flag_start_stop = PointF::new(
                    (control1.location.x + control2.location.x) / 2.0,
                    (control1.location.y + control2.location.y) / 2.0,
                );
                leg.bends = Some(vec![leg.flag_start_stop]);
            }
        }
    }

    // Update the leg object.
    if leg_id.is_none() {
        event_db.add_leg(&leg)?;
    } else if leg.is_vacuous() {
        event_db.remove_leg(leg_id)?;
    } else {
        event_db.replace_leg(leg_id, &leg)?;
    }

    // Update the finish control symbol if reasonable: "flagged from last control" becomes "no flagging".
    if control2.kind == ControlPointKind::Finish
        && (flagging == FlaggingKind::None || flagging == FlaggingKind::Begin)
        && control2.symbol_ids.first().ok_or_else(index_out_of_range)?.as_deref() == Some("14.1")
    {
        change_description_symbol(event_db, control_id2, 0, Some("14.3"))?;
    }
    Ok(())
}

/// Changes the set of courses that a special is on (`ChangeDisplayedCourses`). If all the courses and all
/// controls are in the array, the special is displayed in all courses.
pub fn change_displayed_courses(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    displayed_courses: &[CourseDesignator],
) -> ChangeResult<()> {
    let mut special = special_clone(event_db, special_id)?;

    let mut all_courses = event_db
        .all_course_ids()
        .into_iter()
        .all(|course_id| displayed_courses.contains(&CourseDesignator::new(course_id)));
    if !displayed_courses.contains(&CourseDesignator::all_controls()) {
        all_courses = false;
    }

    special.all_courses = all_courses;
    special.courses = if all_courses { None } else { Some(displayed_courses.to_vec()) };

    event_db.replace_special(special_id, &special)?;

    // Description specials are unique per course: enforce this.
    if special.kind == SpecialKind::Descriptions {
        update_description_courses(event_db, special_id)?;
    }
    Ok(())
}

/// Checks all descriptions other than the given one, and removes from them the courses that the given one shows
/// (`UpdateDescriptionCourses`). A description left without courses is removed.
fn update_description_courses(event_db: &mut EventDB, description_id: Id<Special>) -> ChangeResult<()> {
    // Which courses to remove?
    let courses_to_remove = query_event::get_special_displayed_courses(event_db, description_id, true)?;

    // The descriptions to change.
    let mut all_description_ids: Vec<Id<Special>> = Vec::new();
    for special_id in event_db.all_special_ids() {
        if event_db.get_special(special_id)?.kind == SpecialKind::Descriptions && special_id != description_id {
            all_description_ids.push(special_id);
        }
    }

    for description_to_change in all_description_ids {
        let mut changes = false;
        let mut courses = query_event::get_special_displayed_courses(event_db, description_to_change, true)?;

        // The index goes back by one after each removal, and may be -1 for a moment, as in C#.
        let mut course_index: i64 = 0;
        while course_index < courses.len() as i64 {
            for course_to_remove in &courses_to_remove {
                if course_index < 0 || course_index >= courses.len() as i64 {
                    continue;
                }
                let index = course_index as usize;
                if *course_to_remove == courses[index] {
                    changes = true;
                    courses.remove(index);
                    course_index -= 1;
                } else if course_to_remove.course_id() == courses[index].course_id() {
                    changes = true;
                    if !course_to_remove.all_parts() && courses[index].all_parts() {
                        let removed_part = course_to_remove.part();
                        courses.remove(index);
                        course_index -= 1;
                        let mut part = 0;
                        while part < query_event::count_course_parts_with_default(event_db, course_to_remove, true)? {
                            if part != removed_part {
                                courses.push(course_to_remove.with_part_of(part));
                            }
                            part += 1;
                        }
                    } else if course_to_remove.all_parts() {
                        courses.remove(index);
                        course_index -= 1;
                    }
                }
            }
            course_index += 1;
        }

        // Commit the removal to the event database.
        if changes {
            if courses.is_empty() {
                // The description has no displayed courses: remove it.
                event_db.remove_special(description_to_change)?;
            } else {
                let mut new_description = special_clone(event_db, description_to_change)?;
                new_description.all_courses = false;
                new_description.courses = Some(courses);
                event_db.replace_special(description_to_change, &new_description)?;
            }
        }
    }
    Ok(())
}

/// Moves a bend of a leg to a new location (`MoveLegBend`). The gaps of the leg follow the new path.
pub fn move_leg_bend(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    old_bend: PointF,
    new_bend: PointF,
) -> ChangeResult<()> {
    let leg_id = query_event::find_leg(event_db, control_id1, control_id2)?;
    let mut leg = (*event_db.get_leg(leg_id)?).clone();
    let old_path = query_event::get_leg_path_with_leg_id(event_db, control_id1, control_id2, leg_id)?;

    // Change the bend.
    for bend in leg.bends.as_mut().ok_or_else(null_reference)?.iter_mut() {
        if *bend == old_bend {
            *bend = new_bend;
        }
    }
    if leg.flag_start_stop == old_bend {
        leg.flag_start_stop = new_bend;
    }

    event_db.replace_leg(leg_id, &leg)?;

    // If the leg had gaps, update the gaps for the new path.
    if leg.gaps.is_some() {
        let new_path = query_event::get_leg_path(event_db, control_id1, control_id2)?;
        leg.gaps = LegGap::move_gaps_to_new_path(leg.gaps.as_deref(), &old_path, &new_path);
        event_db.replace_leg(leg_id, &leg)?;
    }
    Ok(())
}

/// Adds a bend to a leg, at the place of the path where it fits best (`AddLegBend`).
pub fn add_leg_bend(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    new_bend: PointF,
) -> ChangeResult<()> {
    // The leg object of this leg, created if needed.
    let (leg_id, mut leg) = leg_clone_or_new(event_db, control_id1, control_id2)?;
    let old_path = query_event::get_leg_path_with_leg_id(event_db, control_id1, control_id2, leg_id)?;

    // The start point, the bends and the end point.
    let mut old_bend_array: Vec<PointF> = Vec::new();
    old_bend_array.push(event_db.get_control(control_id1)?.location);
    if let Some(bends) = &leg.bends {
        old_bend_array.extend_from_slice(bends);
    }
    old_bend_array.push(event_db.get_control(control_id2)?.location);

    // Insert the new point at the right place, and copy the bends back.
    let new_bend_array = util::add_point_to_array(Some(&old_bend_array), new_bend)?;
    let last = new_bend_array.len().checked_sub(1).filter(|l| *l >= 1).ok_or_else(index_out_of_range)?;
    leg.bends = Some(new_bend_array[1..last].to_vec());

    // Update the leg.
    if leg_id.is_none() {
        event_db.add_leg(&leg)?;
    } else {
        event_db.replace_leg(leg_id, &leg)?;
    }

    // If the leg had gaps, update the gaps for the new path.
    if leg.gaps.is_some() {
        let new_path = query_event::get_leg_path(event_db, control_id1, control_id2)?;
        let new_gaps = LegGap::move_gaps_to_new_path(leg.gaps.as_deref(), &old_path, &new_path);
        change_leg_gaps(event_db, control_id1, control_id2, new_gaps.as_deref())?;
    }
    Ok(())
}

/// Removes a bend from a leg (`RemoveLegBend`). If the bend is where the flagging starts or stops, the flagging
/// point moves to another bend, or the flagging changes when no bend is left.
pub fn remove_leg_bend(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    bend_to_remove: PointF,
) -> ChangeResult<()> {
    let mut new_flagging = false;
    let mut new_flagging_kind = FlaggingKind::None;

    // The leg object of this leg. One must exist.
    let leg_id = query_event::find_leg(event_db, control_id1, control_id2)?;
    let mut leg = (*event_db.get_leg(leg_id)?).clone();
    let old_path = query_event::get_leg_path_with_leg_id(event_db, control_id1, control_id2, leg_id)?;

    if Leg::needs_flagging_start_stop_position(leg.flagging) && leg.flag_start_stop == bend_to_remove {
        // The point at which flagging starts or stops is being removed. It must move to another bend, unless
        // there are no other bends left.
        let bends = leg.bends.as_deref().ok_or_else(null_reference)?;
        if bends.len() == 1 {
            // No other bends left. The leg becomes all flagging, except for the map issue kind, which requires a
            // bend.
            new_flagging = true;
            new_flagging_kind = if leg.flagging == FlaggingKind::IssuePointMiddle {
                FlaggingKind::IssuePointMiddle
            } else {
                FlaggingKind::All
            };
        } else {
            // Move to the bend that is at the flagging end, unless there is no such bend.
            let index = bends.iter().position(|b| *b == bend_to_remove).map_or(-1, |i| i as i64);
            if (index == 0 || leg.flagging == FlaggingKind::End) && index != bends.len() as i64 - 1 {
                // Move to the next bend after the one removed.
                leg.flag_start_stop = at(bends, index + 1)?;
            } else {
                // Move to the previous bend before the one removed.
                leg.flag_start_stop = at(bends, index - 1)?;
            }
        }
    }

    // Remove the bend from the bend array.
    let bends = util::remove_point_from_array(leg.bends.as_deref().ok_or_else(null_reference)?, bend_to_remove);
    leg.bends = if bends.is_empty() { None } else { Some(bends) };

    // Update the leg object.
    if leg.is_vacuous() {
        event_db.remove_leg(leg_id)?;
    } else {
        event_db.replace_leg(leg_id, &leg)?;
    }

    // Change the flagging if needed. For a map issue point, this adds a bend in the middle.
    if new_flagging {
        change_flagging(event_db, control_id1, control_id2, new_flagging_kind)?;
    }

    // If the leg had gaps, update the gaps for the new path.
    if leg.gaps.is_some() {
        let new_path = query_event::get_leg_path(event_db, control_id1, control_id2)?;
        let new_gaps = LegGap::move_gaps_to_new_path(leg.gaps.as_deref(), &old_path, &new_path);
        change_leg_gaps(event_db, control_id1, control_id2, new_gaps.as_deref())?;
    }
    Ok(())
}

/// Changes the routes of a leg (`ChangeLegRoutes`). `None` or an empty array removes the routes.
pub fn change_leg_routes(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    new_routes: Option<&[LegRoute]>,
) -> ChangeResult<()> {
    let (leg_id, mut leg) = leg_clone_or_new(event_db, control_id1, control_id2)?;
    leg.routes = new_routes.filter(|r| !r.is_empty()).map(<[LegRoute]>::to_vec);
    write_leg(event_db, leg_id, &leg)
}

/// Adds a route to a leg (`AddLegRoute`).
pub fn add_leg_route(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    intermediate_points: &[PointF],
) -> ChangeResult<()> {
    let mut routes = query_event::get_leg_routes(event_db, control_id1, control_id2)?;
    routes.push(LegRoute::new(intermediate_points.to_vec()));
    change_leg_routes(event_db, control_id1, control_id2, Some(&routes))
}

/// Removes a route from a leg (`RemoveLegRoute`). An index out of range does nothing.
pub fn remove_leg_route(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    route_index: i32,
) -> ChangeResult<()> {
    let mut routes = query_event::get_leg_routes(event_db, control_id1, control_id2)?;
    match usize::try_from(route_index) {
        Ok(index) if index < routes.len() => {
            routes.remove(index);
            change_leg_routes(event_db, control_id1, control_id2, Some(&routes))
        }
        _ => Ok(()),
    }
}

/// Replaces the intermediate vertices of a route of a leg: this moves, inserts or removes vertices. An index out of
/// range, or no change, does nothing.
pub fn change_leg_route_points(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    route_index: usize,
    new_points: &[PointF],
) -> ChangeResult<()> {
    let mut routes = query_event::get_leg_routes(event_db, control_id1, control_id2)?;
    let Some(route) = routes.get_mut(route_index) else {
        return Ok(());
    };
    if route.points == new_points {
        return Ok(());
    }
    route.points = new_points.to_vec();
    change_leg_routes(event_db, control_id1, control_id2, Some(&routes))
}

/// Marks a route of a leg as its best route, and unmarks the others; `None` unmarks every route, so that the best
/// route is again the shortest one. An index out of range, or no change, does nothing.
pub fn set_preferred_leg_route(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    route_index: Option<usize>,
) -> ChangeResult<()> {
    let mut routes = query_event::get_leg_routes(event_db, control_id1, control_id2)?;
    if route_index.is_some_and(|i| i >= routes.len()) {
        return Ok(());
    }
    let mut changed = false;
    for (i, route) in routes.iter_mut().enumerate() {
        let preferred = route_index == Some(i);
        if route.preferred != preferred {
            route.preferred = preferred;
            changed = true;
        }
    }
    if !changed {
        return Ok(());
    }
    change_leg_routes(event_db, control_id1, control_id2, Some(&routes))
}

/// Changes the gaps of a leg (`ChangeLegGaps`). A leg left with nothing to store is removed.
pub fn change_leg_gaps(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    new_gaps: Option<&[LegGap]>,
) -> ChangeResult<()> {
    let (leg_id, mut leg) = leg_clone_or_new(event_db, control_id1, control_id2)?;
    leg.gaps = new_gaps.map(<[LegGap]>::to_vec);
    write_leg(event_db, leg_id, &leg)
}

/// Moves a start or stop point of a gap of a leg (`MoveLegGap`).
pub fn move_leg_gap(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    old_point: PointF,
    new_point: PointF,
) -> ChangeResult<()> {
    let path = query_event::get_leg_path(event_db, control_id1, control_id2)?;
    let gaps = query_event::get_leg_gaps(event_db, control_id1, control_id2)?.ok_or_else(null_reference)?;
    let moved = LegGap::move_start_stop_point(&path, &gaps, old_point, new_point);
    let new_gaps = LegGap::simplify_gaps(Some(&moved), path.length());
    change_leg_gaps(event_db, control_id1, control_id2, new_gaps.as_deref())
}

/// Removes the gap of a leg that a given point lies in (`RemoveLegGap`).
pub fn remove_leg_gap(
    event_db: &mut EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    gap_location: PointF,
) -> ChangeResult<()> {
    let path = query_event::get_leg_path(event_db, control_id1, control_id2)?;
    let mut list = query_event::get_leg_gaps(event_db, control_id1, control_id2)?.ok_or_else(null_reference)?;

    // Where, in distance along the path, does the location lie?
    let distance_to_gap_location = path.length_to_point(gap_location);

    // If the location is within a gap, remove that gap and commit the change.
    let found = list.iter().position(|gap| {
        gap.distance_from_start <= distance_to_gap_location
            && gap.distance_from_start + gap.length >= distance_to_gap_location
    });
    if let Some(index) = found {
        list.remove(index);
        let new_gaps = LegGap::simplify_gaps(Some(&list), path.length());
        change_leg_gaps(event_db, control_id1, control_id2, new_gaps.as_deref())?;
    }
    Ok(())
}

/// Adds a corner to a line or area special, at the place where it fits best (`AddSpecialCorner`).
pub fn add_special_corner(event_db: &mut EventDB, special_id: Id<Special>, new_corner: PointF) -> ChangeResult<()> {
    let special = event_db.get_special(special_id)?;
    let is_area = special.kind != SpecialKind::Boundary && special.kind != SpecialKind::Line;

    // For an area special, the first location is also the last.
    let mut old_locations = special.locations.clone();
    if is_area {
        old_locations.push(at(&special.locations, 0)?);
    }

    // Add the corner in the right place.
    let mut new_locations = util::add_point_to_array(Some(&old_locations), new_corner)?;

    // For an area special, remove the first location from the end.
    if is_area {
        new_locations.pop();
    }

    change_special_locations(event_db, special_id, &new_locations)
}

/// Removes a corner from a line or area special (`RemoveSpecialCorner`).
pub fn remove_special_corner(
    event_db: &mut EventDB,
    special_id: Id<Special>,
    corner_to_remove: PointF,
) -> ChangeResult<()> {
    let special = event_db.get_special(special_id)?;
    let new_points = util::remove_point_from_array(&special.locations, corner_to_remove);
    change_special_locations(event_db, special_id, &new_points)
}

/// Adds a gap of 30 degrees centered at an angle in radians to circle gaps (`AddGap(CircleGap[], double)`).
pub fn add_gap(gaps: Option<&[CircleGap]>, radians: f64) -> Option<Vec<CircleGap>> {
    let angle_in_degrees = (180.0 * radians / std::f64::consts::PI) as f32;
    const GAP_ANGLE: f32 = 30.0;
    CircleGap::add_gap(gaps, angle_in_degrees - GAP_ANGLE / 2.0, angle_in_degrees + GAP_ANGLE / 2.0)
}

/// Adds a gap between two points to the circle of a control, for a scale (`AddGap(EventDB, ...)`). Nothing
/// happens if one of the points is the center of the control.
pub fn add_gap_to_control(
    event_db: &mut EventDB,
    scale: f32,
    control_id: Id<ControlPoint>,
    pt1: PointF,
    pt2: PointF,
) -> ChangeResult<()> {
    let center = event_db.get_control(control_id)?.location;
    if center == pt1 || center == pt2 {
        return Ok(());
    }

    let mut angle1 = geometry::angle(center, pt1);
    let mut angle2 = geometry::angle(center, pt2);
    CircleGap::order_gap_angles(&mut angle1, &mut angle2);

    let gaps = query_event::get_control_gaps(event_db, control_id, scale)?;
    let gaps = CircleGap::add_gap(gaps.as_deref(), angle1, angle2);
    change_control_gaps(event_db, control_id, scale, gaps.as_deref())
}

/// Removes the gap at an angle in radians from circle gaps (`RemoveGap`).
pub fn remove_gap(start: Option<&[CircleGap]>, radians: f64) -> Option<Vec<CircleGap>> {
    let angle_in_degrees = (180.0 * radians / std::f64::consts::PI) as f32;
    CircleGap::remove_gap(start, angle_in_degrees)
}

/// Sets the punch patterns of the controls, by code (`SetAllPunchPatterns`). Codes not in the event are skipped.
pub fn set_all_punch_patterns(
    event_db: &mut EventDB,
    all_patterns: &Dictionary<String, Option<PunchPattern>>,
) -> ChangeResult<()> {
    for (code, pattern) in all_patterns.iter() {
        let control_id = query_event::find_code(event_db, Some(code))?;
        if control_id.is_not_none() {
            let mut control_point = control_clone(event_db, control_id)?;
            control_point.punches = pattern.clone();
            event_db.replace_control_point(control_id, &control_point)?;
        }
    }
    Ok(())
}

/// Sets the punch card format of the event (`ChangePunchcardFormat`).
pub fn change_punchcard_format(event_db: &mut EventDB, punchcard_format: &PunchcardFormat) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.punchcard_format = punchcard_format.clone();
    event_db.change_event(&e)?;
    Ok(())
}

/// Sets the course appearance of the event (`ChangeCourseAppearance`).
pub fn change_course_appearance(event_db: &mut EventDB, course_appearance: &CourseAppearance) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.course_appearance = course_appearance.clone();
    event_db.change_event(&e)?;
    Ok(())
}

/// Changes the custom symbol text of the event (`ChangeCustomSymbolText`).
pub fn change_custom_symbol_text(
    event_db: &mut EventDB,
    custom_symbol_text: &Dictionary<String, Vec<SymbolText>>,
    custom_symbol_key: &Dictionary<String, bool>,
) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.custom_symbol_text = rebuild_dictionary(custom_symbol_text);
    e.custom_symbol_key = rebuild_dictionary(custom_symbol_key);
    event_db.change_event(&e)?;
    Ok(())
}

/// Adds a variation (a loop or a fork) at a course control (`AddVariation`). Returns false, changing nothing, if
/// a variation cannot be added there.
pub fn add_variation(
    event_db: &mut EventDB,
    course_designator: &CourseDesignator,
    variation_course_control_id: Id<CourseControl>,
    loop_: bool,
    number_of_forks: i32,
) -> ChangeResult<bool> {
    if query_event::can_add_variation(event_db, course_designator, variation_course_control_id)?
        != AddVariationResult::OK
    {
        return Ok(false);
    }

    let variation_course_control = event_db.get_course_control(variation_course_control_id)?;
    let mut new_variation_course_control = (*variation_course_control).clone();
    new_variation_course_control.split = true;
    new_variation_course_control.loop_ = loop_;
    new_variation_course_control.split_end =
        if loop_ { variation_course_control_id } else { variation_course_control.next_course_control };

    // For a loop, a new course control is added for each loop. A fork already has one leg of the fork.
    let new_course_controls = if loop_ { number_of_forks } else { number_of_forks - 1 };
    if new_course_controls < 0 {
        // `new CourseControl[newCourseControls + 1]` with -1 gives an empty array, then index 0 fails.
        return Err(index_out_of_range());
    }

    let mut split_course_controls: Vec<CourseControl> = vec![new_variation_course_control.clone()];
    let mut split_course_control_ids: Vec<Id<CourseControl>> = vec![variation_course_control_id];
    for _ in 1..=new_course_controls {
        let mut split_course_control = new_variation_course_control.clone();
        if loop_ {
            split_course_control.next_course_control = variation_course_control_id;
        }
        split_course_control_ids.push(event_db.add_course_control(&split_course_control)?);
        split_course_controls.push(split_course_control);
    }

    for (split_course_control, id) in split_course_controls.iter_mut().zip(&split_course_control_ids) {
        split_course_control.split_course_controls = Some(split_course_control_ids.clone());
        event_db.replace_course_control(*id, split_course_control)?;
    }

    Ok(true)
}

/// Sets the Livelox importable event id (`SetLiveloxImportableEventId`).
pub fn set_livelox_importable_event_id(
    event_db: &mut EventDB,
    new_livelox_importable_event_id: Option<&str>,
) -> ChangeResult<()> {
    let mut e = (*event_db.get_event()).clone();
    e.livelox_importable_event_id = new_livelox_importable_event_id.map(str::to_string);
    event_db.change_event(&e)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_map_util::NoMapProbe;
    use crate::undo::UndoMgr;
    use std::path::Path;

    /// The path of a test event of the `changeevent` folder of the reference corpus.
    fn test_file(name: &str) -> String {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../reference/corpus-fase2/TestFiles/changeevent")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    /// Loads a test event with its undo manager.
    fn setup(name: &str) -> (EventDB, String) {
        let mut event_db = EventDB::new(UndoMgr::new(10));
        let path = test_file(name);
        event_db.load(&path, "en-US", &NoMapProbe).unwrap();
        (event_db, path)
    }

    /// The id of the first control with the given code.
    fn control_with_code(event_db: &EventDB, code: &str) -> Id<ControlPoint> {
        query_event::find_code(event_db, Some(code)).unwrap()
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn change_code_and_column_f() {
        let (mut event_db, _) = setup("sampleevent1.coursescribe");
        let id = control_with_code(&event_db, "31");
        event_db.undo_mgr_mut().begin_command(1, "change").unwrap();
        change_code(&mut event_db, id, "99").unwrap();
        change_description_symbol(&mut event_db, id, 3, Some("5.1")).unwrap();
        change_column_f_text(&mut event_db, id, Some("hello")).unwrap();
        event_db.undo_mgr_mut().end_command(1).unwrap();

        let control = event_db.get_control(id).unwrap();
        assert_eq!(control.code.as_deref(), Some("99"));
        assert_eq!(control.symbol_ids[3], None);
        assert_eq!(control.column_f_text.as_deref(), Some("hello"));
        event_db.validate().unwrap();
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn control_gaps_add_and_remove() {
        let (mut event_db, _) = setup("sampleevent1.coursescribe");
        let id = control_with_code(&event_db, "31");
        let gaps = add_gap(None, std::f64::consts::FRAC_PI_2).unwrap();
        assert_eq!(gaps, vec![CircleGap::new(75.0, 105.0)]);

        event_db.undo_mgr_mut().begin_command(2, "gaps").unwrap();
        change_control_gaps(&mut event_db, id, 12345.4, Some(&gaps)).unwrap();
        event_db.undo_mgr_mut().end_command(2).unwrap();
        let control = event_db.get_control(id).unwrap();
        assert_eq!(control.gaps.as_ref().unwrap().get(&12345), Some(&Some(gaps.clone())));

        event_db.undo_mgr_mut().begin_command(3, "gaps").unwrap();
        change_control_gaps(&mut event_db, id, 12345.0, remove_gap(Some(&gaps), 1.6).as_deref()).unwrap();
        event_db.undo_mgr_mut().end_command(3).unwrap();
        let control = event_db.get_control(id).unwrap();
        assert!(!control.gaps.as_ref().unwrap().contains_key(&12345));
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn bad_sort_order_is_an_error() {
        let (mut event_db, _) = setup("sampleevent1.coursescribe");
        let course_id = event_db.all_course_ids()[0];
        event_db.undo_mgr_mut().begin_command(4, "sort").unwrap();
        let result = change_course_sort_order(&mut event_db, course_id, 0);
        event_db.undo_mgr_mut().end_command(4).unwrap();
        assert_eq!(result, Err(ChangeError::Application(ApplicationException::new("Bad sort order"))));
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn create_and_delete_course() {
        let (mut event_db, _) = setup("sampleevent1.coursescribe");
        let count = event_db.all_course_ids().len();
        let max_sort = event_db.all_courses().iter().map(|c| c.sort_order).max().unwrap();

        event_db.undo_mgr_mut().begin_command(5, "create").unwrap();
        let course_id = create_course(
            &mut event_db,
            CourseKind::Normal,
            "New",
            ControlLabelKind::Sequence,
            -1,
            None,
            10000.0,
            25.0,
            None,
            DescriptionKind::Symbols,
            1,
            false,
            false,
        )
        .unwrap();
        event_db.undo_mgr_mut().end_command(5).unwrap();
        assert_eq!(event_db.all_course_ids().len(), count + 1);
        assert_eq!(event_db.get_course(course_id).unwrap().sort_order, max_sort + 1);
        event_db.validate().unwrap();

        event_db.undo_mgr_mut().begin_command(6, "delete").unwrap();
        delete_course(&mut event_db, course_id).unwrap();
        event_db.undo_mgr_mut().end_command(6).unwrap();
        assert_eq!(event_db.all_course_ids().len(), count);
        event_db.validate().unwrap();
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn auto_renumber_from_new_start_code() {
        let (mut event_db, _) = setup("sampleevent1.coursescribe");
        event_db.undo_mgr_mut().begin_command(7, "renumber").unwrap();
        change_auto_numbering(&mut event_db, 50, true).unwrap();
        auto_renumber_controls(&mut event_db).unwrap();
        event_db.undo_mgr_mut().end_command(7).unwrap();

        let mut codes: Vec<i32> = event_db
            .all_control_points()
            .iter()
            .filter(|c| c.kind == ControlPointKind::Normal)
            .map(|c| c.code.as_deref().unwrap().parse().unwrap())
            .collect();
        codes.sort_unstable();
        assert_eq!(codes[0], 50);
        assert!(codes.windows(2).all(|w| w[0] < w[1]));
        assert!(!codes.contains(&66) && !codes.contains(&68));
        event_db.validate().unwrap();
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn undo_redo_round_trip_restores_bytes() {
        let (mut event_db, path) = setup("sampleevent1.coursescribe");
        let before = event_db.save_to_bytes(&path).unwrap();

        event_db.undo_mgr_mut().begin_command(8, "many changes").unwrap();
        let removed = control_with_code(&event_db, "31");
        remove_control(&mut event_db, removed).unwrap();
        let added =
            add_control_point(&mut event_db, ControlPointKind::Normal, Some("299"), PointF::new(3.5, -7.25), 0.0)
                .unwrap();
        let course_id = event_db.all_course_ids()[0];
        let first = event_db.get_course(course_id).unwrap().first_course_control;
        let next = event_db.get_course_control(first).unwrap().next_course_control;
        add_course_control(&mut event_db, added, course_id, first, next, LegInsertionLoc::Normal).unwrap();
        duplicate_course(&mut event_db, course_id, "Copy").unwrap();
        add_point_special(&mut event_db, SpecialKind::Water, PointF::new(1.0, 2.0), 0.0).unwrap();
        let mut matrix = Matrix::new();
        matrix.rotate(30.0);
        matrix.scale(1.5, 1.5);
        matrix.translate(10.0, -4.0);
        change_all_object_locations(&mut event_db, &matrix).unwrap();
        change_event_title(&mut event_db, "Another title").unwrap();
        event_db.undo_mgr_mut().end_command(8).unwrap();

        event_db.validate().unwrap();
        let after = event_db.save_to_bytes(&path).unwrap();
        assert_ne!(before, after);

        event_db.undo().unwrap();
        assert_eq!(event_db.save_to_bytes(&path).unwrap(), before);
        event_db.redo().unwrap();
        assert_eq!(event_db.save_to_bytes(&path).unwrap(), after);
    }
}
