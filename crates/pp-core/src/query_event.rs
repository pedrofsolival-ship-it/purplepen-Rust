//! Queries on the event database (`QueryEvent.cs`), batch 4 part A. All members of the C# static class are free
//! functions here, with the snake_case name of the C# method.
//!
//! Conventions of the port:
//!
//! - Every function that reads the database returns a [`QueryResult`]: the C# lookups throw
//!   `KeyNotFoundException` for an id that is not present, and the error value takes its place.
//! - The C# `IEnumerable` results (`EnumCourseControlIds`, `EnumLegs`, ...) are returned as vectors.
//! - C# overloads get a suffix: `count_course_parts_with_default`, `get_leg_flagging_with_leg_id`,
//!   `get_leg_gaps_with_leg_id` and `get_leg_path_with_leg_id` take the extra parameter; the plain names are
//!   the shorter C# overloads.
//! - `out` parameters are returned in tuples; `ref` parameters are `&mut`.
//! - `List.Sort` is reproduced with the introsort of .NET, so that equal keys end in the .NET order.
//! - The texts come from the neutral language of `MiscText` (see [`crate::misc_text`]); the translations are
//!   not ported in this phase.
//! - The relay variations (batch 4 part B) are reached through [`crate::relay_variations`], which is a stub
//!   in part A.

use crate::circle_gap::CircleGap;
use crate::errors::MapUsageException;
use crate::event_db::{
    ControlPoint, ControlPointKind, Course, CourseControl, CourseDesignator, CourseKind, DescriptionKind, EventDB,
    FlaggingKind, Leg, LegRoute, MapCrop, PartOptions, PrintArea, PunchPattern, Special, SpecialKind, VariationChoices,
    VariationChoicesKind, VariationInfo, VariationPath,
};
use crate::geometry::{self, PointF};
use crate::leg_gap::LegGap;
use crate::misc_text;
use crate::object_store::{Id, ObjectStoreError};
use crate::relay_variations::{RelayVariations, RelayVariationsError};
use crate::sym_path::SymPath;
use crate::symbol_text::SymbolText;
use crate::util;
use pp_dotnet::dictionary::Dictionary;
use std::collections::{HashMap, HashSet};
use std::fmt;

/// Number of meters a control must move to get a warning (`MOVE_THRESHOLD`).
const MOVE_THRESHOLD: f32 = 50.0;

/// The errors of the queries.
#[derive(Debug, Clone, PartialEq)]
pub enum QueryError {
    /// An id is not in the database (`KeyNotFoundException`).
    Store(ObjectStoreError),
    /// A path could not be built (`MapUsageException`).
    Map(MapUsageException),
    /// The relay variations failed (stub of part A: not ported).
    Relay(RelayVariationsError),
    /// A .NET argument or index exception (duplicate dictionary key, index out of range, empty sequence).
    Argument(String),
}

/// The result of a query.
pub type QueryResult<T> = Result<T, QueryError>;

impl fmt::Display for QueryError {
    /// Writes the message of the underlying error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryError::Store(e) => write!(f, "{e}"),
            QueryError::Map(e) => write!(f, "{e}"),
            QueryError::Relay(e) => write!(f, "{e}"),
            QueryError::Argument(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for QueryError {}

impl From<ObjectStoreError> for QueryError {
    /// Wraps a store error.
    fn from(e: ObjectStoreError) -> Self {
        QueryError::Store(e)
    }
}

impl From<MapUsageException> for QueryError {
    /// Wraps a path error.
    fn from(e: MapUsageException) -> Self {
        QueryError::Map(e)
    }
}

impl From<RelayVariationsError> for QueryError {
    /// Wraps a relay variations error.
    fn from(e: RelayVariationsError) -> Self {
        QueryError::Relay(e)
    }
}

/// A course control with the fraction of the variations that visit it (`CourseControlWithPercent`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct CourseControlWithPercent {
    /// The course control (`courseControlId`).
    course_control_id: Id<CourseControl>,
    /// 1.0 if always visited, 0.5 if visited on half of the loops, and so on (`visitFraction`).
    visit_fraction: f64,
}

/// A course control with the course control that starts its fork (`CourseControlAndSplitStart`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct CourseControlAndSplitStart {
    /// The course control (`courseControlId`).
    course_control_id: Id<CourseControl>,
    /// The first course control of the fork, or none (`splitStart`).
    split_start: Id<CourseControl>,
}

/// Information about a leg (`QueryEvent.LegInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LegInfo {
    /// The course control at the start of the leg (`courseControlId1`).
    pub course_control_id1: Id<CourseControl>,
    /// The course control at the end of the leg (`courseControlId2`).
    pub course_control_id2: Id<CourseControl>,
    /// Fraction of the variations that use the leg (`visitFraction`).
    pub visit_fraction: f64,
}

impl LegInfo {
    /// Creates a leg visited always (`new LegInfo(id1, id2)`, fraction 1.0).
    pub fn new(course_control_id1: Id<CourseControl>, course_control_id2: Id<CourseControl>) -> LegInfo {
        LegInfo { course_control_id1, course_control_id2, visit_fraction: 1.0 }
    }

    /// Creates a leg with a visit fraction (`new LegInfo(id1, id2, visitFraction)`).
    pub fn with_visit_fraction(
        course_control_id1: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        visit_fraction: f64,
    ) -> LegInfo {
        LegInfo { course_control_id1, course_control_id2, visit_fraction }
    }
}

/// The result of asking whether a variation can be added (`QueryEvent.AddVariationResult`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AddVariationResult {
    /// A variation can be added.
    OK,
    /// The all controls view has no variations.
    CantAddInAllControls,
    /// Score courses have no variations.
    CantAddInScoreCourse,
    /// No control is selected.
    NoControlSelected,
    /// The last control of the course cannot start a variation.
    CantAddToLastControl,
    /// A finish control cannot start a variation.
    CantAddToFinishControl,
    /// The control already starts a variation.
    VariationAlreadyExists,
}

/// Possible locations along a leg to insert a control, given the course variations (`LegInsertionLoc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LegInsertionLoc {
    /// Regular location on the leg.
    #[default]
    Normal,
    /// On the first part of the leg, before the split that starts it.
    PreSplit,
    /// On the last part of the leg, after the join that ends it.
    PostJoin,
}

/// The split course controls of a course control, empty when there are none.
fn splits(course_control: &CourseControl) -> &[Id<CourseControl>] {
    course_control.split_course_controls.as_deref().unwrap_or(&[])
}

/// Sorts a slice like `List<T>.Sort(Comparison<T>)` of .NET (introsort: insertion sort up to 16 elements,
/// quicksort with median of three, heap sort when too deep), so that equal keys end up in the .NET order.
pub(crate) fn dotnet_sort<T: Clone>(keys: &mut [T], compare: &mut dyn FnMut(&T, &T) -> i32) {
    if keys.len() < 2 {
        return;
    }
    let depth_limit = 2 * (keys.len().ilog2() as usize + 1);
    intro_sort(keys, depth_limit, compare);
}

/// Swaps two elements when the first is greater (`SwapIfGreater`).
fn swap_if_greater<T>(keys: &mut [T], i: usize, j: usize, compare: &mut dyn FnMut(&T, &T) -> i32) {
    if i != j && compare(&keys[i], &keys[j]) > 0 {
        keys.swap(i, j);
    }
}

/// The introsort loop of .NET (`IntroSort`).
fn intro_sort<T: Clone>(keys: &mut [T], mut depth_limit: usize, compare: &mut dyn FnMut(&T, &T) -> i32) {
    let mut partition_size = keys.len();
    while partition_size > 1 {
        if partition_size <= 16 {
            if partition_size == 2 {
                swap_if_greater(keys, 0, 1, compare);
                return;
            }
            if partition_size == 3 {
                swap_if_greater(keys, 0, 1, compare);
                swap_if_greater(keys, 0, 2, compare);
                swap_if_greater(keys, 1, 2, compare);
                return;
            }
            insertion_sort(&mut keys[..partition_size], compare);
            return;
        }
        if depth_limit == 0 {
            heap_sort(&mut keys[..partition_size], compare);
            return;
        }
        depth_limit -= 1;
        let p = pick_pivot_and_partition(&mut keys[..partition_size], compare);
        intro_sort(&mut keys[p + 1..partition_size], depth_limit, compare);
        partition_size = p;
    }
}

/// Chooses a pivot by median of three and partitions (`PickPivotAndPartition`); returns the pivot position.
fn pick_pivot_and_partition<T: Clone>(keys: &mut [T], compare: &mut dyn FnMut(&T, &T) -> i32) -> usize {
    let hi = keys.len() - 1;
    let middle = hi >> 1;
    swap_if_greater(keys, 0, middle, compare);
    swap_if_greater(keys, 0, hi, compare);
    swap_if_greater(keys, middle, hi, compare);
    let pivot = keys[middle].clone();
    keys.swap(middle, hi - 1);
    let mut left = 0usize;
    let mut right = hi - 1;
    while left < right {
        loop {
            left += 1;
            if left >= keys.len() || compare(&keys[left], &pivot) >= 0 {
                break;
            }
        }
        loop {
            right = right.saturating_sub(1);
            if compare(&pivot, &keys[right]) >= 0 || right == 0 {
                break;
            }
        }
        if left >= right {
            break;
        }
        keys.swap(left, right);
    }
    if left != hi - 1 {
        keys.swap(left, hi - 1);
    }
    left
}

/// Insertion sort (`InsertionSort`).
fn insertion_sort<T: Clone>(keys: &mut [T], compare: &mut dyn FnMut(&T, &T) -> i32) {
    for i in 0..keys.len().saturating_sub(1) {
        let t = keys[i + 1].clone();
        let mut j = i as isize;
        while j >= 0 && compare(&t, &keys[j as usize]) < 0 {
            keys[(j + 1) as usize] = keys[j as usize].clone();
            j -= 1;
        }
        keys[(j + 1) as usize] = t;
    }
}

/// Heap sort (`HeapSort`).
fn heap_sort<T: Clone>(keys: &mut [T], compare: &mut dyn FnMut(&T, &T) -> i32) {
    let n = keys.len();
    let mut i = n / 2;
    while i >= 1 {
        down_heap(keys, i, n, compare);
        i -= 1;
    }
    let mut i = n;
    while i > 1 {
        keys.swap(0, i - 1);
        down_heap(keys, 1, i - 1, compare);
        i -= 1;
    }
}

/// Sifts an element down the heap (`DownHeap`).
fn down_heap<T: Clone>(keys: &mut [T], mut i: usize, n: usize, compare: &mut dyn FnMut(&T, &T) -> i32) {
    let d = keys[i - 1].clone();
    while i <= n / 2 {
        let mut child = 2 * i;
        if child < n && compare(&keys[child - 1], &keys[child]) < 0 {
            child += 1;
        }
        if compare(&d, &keys[child - 1]) >= 0 {
            break;
        }
        keys[i - 1] = keys[child - 1].clone();
        i = child;
    }
    keys[i - 1] = d;
}

/// Determines if a code is in use in the database (`IsCodeInUse`).
pub fn is_code_in_use(event_db: &EventDB, code: Option<&str>) -> QueryResult<bool> {
    Ok(find_code(event_db, code)?.is_not_none())
}

/// Finds the control with a code and returns its id, else none (`FindCode`).
pub fn find_code(event_db: &EventDB, code: Option<&str>) -> QueryResult<Id<ControlPoint>> {
    let code = match code {
        Some(c) if !c.trim().is_empty() => c,
        _ => return Ok(Id::none()),
    };

    for control_id in event_db.all_control_point_ids() {
        if event_db.get_control(control_id)?.code.as_deref() == Some(code) {
            return Ok(control_id);
        }
    }

    Ok(Id::none())
}

/// Enumerates all the course control ids of a course designator (`EnumCourseControlIds`).
pub fn enum_course_control_ids(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
) -> QueryResult<Vec<Id<CourseControl>>> {
    Ok(enum_course_control_ids_with_percent(event_db, course_designator)?
        .into_iter()
        .map(|c| c.course_control_id)
        .collect())
}

/// Enumerates the course control ids of a course. For "all variations" of a course with variations, also
/// computes the fraction of the variations that visit each course control (`EnumCourseControlIdsWithPercent`).
fn enum_course_control_ids_with_percent(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
) -> QueryResult<Vec<CourseControlWithPercent>> {
    debug_assert!(course_designator.is_not_all_controls());

    let course_id = course_designator.course_id();
    let first_course_control_id = event_db.get_course(course_id)?.first_course_control;

    let variation_choices: Option<Vec<Id<CourseControl>>> = if course_designator.is_variation() {
        course_designator.variation_info().and_then(|v| v.path.as_ref()).map(|p| p.choices())
    } else {
        None
    };

    enum_course_controls_to_join(
        event_db,
        course_designator,
        first_course_control_id,
        Id::none(),
        variation_choices.as_deref(),
        false,
        0,
        1.0,
        TraversalGuard { depth: 0, limit: event_db.all_course_control_ids().len() + 1 },
    )
}

/// Bounds for the walk over the course control links, so that cyclic data (which `EventDB::validate` rejects)
/// gives an error instead of an endless loop or a stack overflow. Valid data never reaches the limit, because a
/// walk visits each course control at most once and forks nest at most once per course control.
#[derive(Clone, Copy)]
struct TraversalGuard {
    /// Nesting depth of the recursive walks so far.
    depth: usize,
    /// Largest number of steps in one walk, and largest nesting depth, before the data is taken as cyclic.
    limit: usize,
}

/// The error of a walk over course control links that does not end.
fn cycle_error() -> QueryError {
    QueryError::Argument("The course control links form a cycle".to_string())
}

/// Walks the course control links from `start` up to (not including) `join`, following forks and loops
/// (`EnumCourseControlsToJoin`).
#[allow(clippy::too_many_arguments)]
fn enum_course_controls_to_join(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    start: Id<CourseControl>,
    join: Id<CourseControl>,
    variation_choices: Option<&[Id<CourseControl>]>,
    ignore_first_split: bool,
    mut current_part: i32,
    current_fraction: f64,
    guard: TraversalGuard,
) -> QueryResult<Vec<CourseControlWithPercent>> {
    if guard.depth > guard.limit {
        return Err(cycle_error());
    }
    let inner_guard = TraversalGuard { depth: guard.depth + 1, limit: guard.limit };
    let mut steps = 0usize;
    let mut result: Vec<CourseControlWithPercent> = Vec::new();
    let mut variation_choices = variation_choices;

    let part = course_designator.part();
    let mut next_course_control_id = start;
    let mut first = true;

    // Traverse the course control links.
    while next_course_control_id.is_not_none() && next_course_control_id != join {
        steps += 1;
        if steps > guard.limit {
            return Err(cycle_error());
        }
        let mut course_ctl = event_db.get_course_control(next_course_control_id)?;

        if course_ctl.split && !(first && ignore_first_split) {
            match variation_choices {
                Some(choices) if !choices.is_empty() => {
                    // Follow the path given by the variation choices. May be the same as this control.
                    let choice = choices[0];
                    debug_assert!(splits(&course_ctl).contains(&choice));

                    variation_choices = Some(&choices[1..]);

                    next_course_control_id = choice;
                    course_ctl = event_db.get_course_control(next_course_control_id)?;
                }
                _ => {
                    let fork_count = splits(&course_ctl).len();
                    let new_fraction = if course_ctl.loop_ {
                        current_fraction // loops traverse all parts at some time.
                    } else {
                        current_fraction / fork_count as f64
                    };

                    for &fork in splits(&course_ctl) {
                        if fork != next_course_control_id {
                            result.extend(enum_course_controls_to_join(
                                event_db,
                                course_designator,
                                fork,
                                course_ctl.split_end,
                                variation_choices,
                                true,
                                current_part,
                                new_fraction,
                                inner_guard,
                            )?);
                        }
                    }

                    if !course_ctl.loop_ {
                        result.extend(enum_course_controls_to_join(
                            event_db,
                            course_designator,
                            next_course_control_id,
                            course_ctl.split_end,
                            variation_choices,
                            true,
                            current_part,
                            new_fraction,
                            inner_guard,
                        )?);

                        next_course_control_id = course_ctl.split_end;
                        if next_course_control_id.is_none() || next_course_control_id == join {
                            break;
                        }
                        continue;
                    }
                }
            }
        }

        if course_designator.all_parts() || current_part == part {
            result.push(CourseControlWithPercent {
                course_control_id: next_course_control_id,
                visit_fraction: current_fraction,
            });
        }

        if course_ctl.exchange {
            current_part += 1;
            if !course_designator.all_parts() && current_part == part {
                result.push(CourseControlWithPercent {
                    course_control_id: next_course_control_id,
                    visit_fraction: current_fraction,
                });
            }
        }

        next_course_control_id = course_ctl.next_course_control;
        first = false;
    }

    Ok(result)
}

/// Enumerates all the course controls and the corresponding split starts of a course
/// (`EnumCourseControlsAndSplitStarts`).
fn enum_course_controls_and_split_starts(
    event_db: &EventDB,
    course_id: Id<Course>,
) -> QueryResult<Vec<CourseControlAndSplitStart>> {
    debug_assert!(course_id.is_not_none());

    let first_course_control_id = event_db.get_course(course_id)?.first_course_control;

    enum_course_controls_and_split_starts_to_join(event_db, course_id, first_course_control_id, Id::none(), Id::none())
}

/// The recursive part of [`enum_course_controls_and_split_starts`] (`EnumCourseControlsAndSplitStartsToJoin`).
fn enum_course_controls_and_split_starts_to_join(
    event_db: &EventDB,
    _course_id: Id<Course>,
    begin: Id<CourseControl>,
    join: Id<CourseControl>,
    split_start: Id<CourseControl>,
) -> QueryResult<Vec<CourseControlAndSplitStart>> {
    let mut result: Vec<CourseControlAndSplitStart> = Vec::new();

    let mut next_course_control_id = begin;

    // Traverse the course control links.
    while next_course_control_id.is_not_none() && next_course_control_id != join {
        let course_ctl = event_db.get_course_control(next_course_control_id)?;

        if course_ctl.split {
            // Follow all of the alternate paths.
            for (i, &fork_start) in splits(&course_ctl).iter().enumerate() {
                if !(course_ctl.loop_ && i == 0) {
                    result.push(CourseControlAndSplitStart { course_control_id: fork_start, split_start: fork_start });
                    let split_controls = enum_course_controls_and_split_starts_to_join(
                        event_db,
                        _course_id,
                        event_db.get_course_control(fork_start)?.next_course_control,
                        course_ctl.split_end,
                        fork_start,
                    )?;
                    result.extend(split_controls);
                }
            }

            if !course_ctl.loop_ {
                next_course_control_id = course_ctl.split_end;
            } else {
                next_course_control_id = course_ctl.next_course_control;
            }
        } else {
            result.push(CourseControlAndSplitStart { course_control_id: next_course_control_id, split_start });
            next_course_control_id = course_ctl.next_course_control;
        }
    }

    Ok(result)
}

/// Finds a control of the given kind in the given course; typically the start, finish or map issue
/// (`FindControlOfKind`).
pub fn find_control_of_kind(
    event_db: &EventDB,
    course_id: Id<Course>,
    control_kind: ControlPointKind,
) -> QueryResult<Id<CourseControl>> {
    for course_control_id in enum_course_control_ids(event_db, &CourseDesignator::new(course_id))? {
        if event_db.get_control(event_db.get_course_control(course_control_id)?.control)?.kind == control_kind {
            return Ok(course_control_id);
        }
    }

    Ok(Id::none())
}

/// Gets the fork start control that started the fork that the course control is on, or none (`GetForkStart`).
pub fn get_fork_start(
    event_db: &EventDB,
    course_id: Id<Course>,
    course_control_id: Id<CourseControl>,
) -> QueryResult<Id<CourseControl>> {
    let all_split_starts = enum_course_controls_and_split_starts(event_db, course_id)?;
    for cc_and_ss in all_split_starts {
        if cc_and_ss.course_control_id == course_control_id {
            return Ok(cc_and_ss.split_start);
        }
    }

    Ok(Id::none())
}

/// Gets the next course control (`GetNextControl`).
fn get_next_control(
    event_db: &EventDB,
    _course_designator: &CourseDesignator,
    course_control_id: Id<CourseControl>,
) -> QueryResult<Id<CourseControl>> {
    Ok(event_db.get_course_control(course_control_id)?.next_course_control)
}

/// Enumerates the legs of a course designator (`EnumLegs`). The all controls designator and score courses have
/// no legs.
pub fn enum_legs(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<Vec<LegInfo>> {
    let mut legs = Vec::new();

    if course_designator.is_all_controls() {
        return Ok(legs);
    }

    let course_id = course_designator.course_id();

    // Score courses, by definition, have no legs.
    if event_db.get_course(course_id)?.kind == CourseKind::Score {
        return Ok(legs);
    }

    let mut first = true;
    for ccwp in enum_course_control_ids_with_percent(event_db, course_designator)? {
        let course_control_id = ccwp.course_control_id;
        let course_control = event_db.get_course_control(course_control_id)?;
        if first || course_designator.all_parts() || !course_control.exchange {
            let next_course_control_id = get_next_control(event_db, course_designator, course_control_id)?;
            if next_course_control_id.is_not_none() {
                legs.push(LegInfo::with_visit_fraction(course_control_id, next_course_control_id, ccwp.visit_fraction));
            }
        }
        first = false;
    }

    Ok(legs)
}

/// Finds the closest leg to a given point on a course. The leg is none/none if the course has no legs
/// (`FindClosestLeg`).
pub fn find_closest_leg(event_db: &EventDB, course_designator: &CourseDesignator, pt: PointF) -> QueryResult<LegInfo> {
    let mut closest_leg_so_far = LegInfo::default();
    let mut closest_so_far: f32 = 1E10;

    for leg in enum_legs(event_db, course_designator)? {
        let leg_path = get_leg_path(
            event_db,
            event_db.get_course_control(leg.course_control_id1)?.control,
            event_db.get_course_control(leg.course_control_id2)?.control,
        )?;
        let (distance, _closest_point) = leg_path.distance_from_point(pt);
        if distance < closest_so_far {
            closest_so_far = distance;
            closest_leg_so_far = leg;
        } else if distance == closest_so_far {
            // Distances are equal. Use the leg with the largest angle between the end points.
            let closest_leg_path = get_leg_path(
                event_db,
                event_db.get_course_control(closest_leg_so_far.course_control_id1)?.control,
                event_db.get_course_control(closest_leg_so_far.course_control_id2)?.control,
            )?;
            if geometry::angle3(leg_path.first_point(), pt, leg_path.last_point())
                > geometry::angle3(closest_leg_path.first_point(), pt, closest_leg_path.last_point())
            {
                closest_so_far = distance;
                closest_leg_so_far = leg;
            }
        }
    }

    Ok(closest_leg_so_far)
}

/// Finds all the course controls for a control in a course; empty if the course does not contain the control
/// (`GetCourseControlsInCourse`).
pub fn get_course_controls_in_course(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    control_id: Id<ControlPoint>,
) -> QueryResult<Vec<Id<CourseControl>>> {
    let mut list = Vec::new();

    for course_control_id in enum_course_control_ids(event_db, course_designator)? {
        if event_db.get_course_control(course_control_id)?.control == control_id {
            list.push(course_control_id);
        }
    }

    Ok(list)
}

/// Returns whether a course uses a control (`CourseUsesControl`).
pub fn course_uses_control(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    control_id: Id<ControlPoint>,
) -> QueryResult<bool> {
    event_db.check_control_id(control_id)?;

    for course_control_id in enum_course_control_ids(event_db, course_designator)? {
        if event_db.get_course_control(course_control_id)?.control == control_id {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Returns whether a course uses the leg from `control1` to `control2` (`CourseUsesLeg`).
pub fn course_uses_leg(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    control1: Id<ControlPoint>,
    control2: Id<ControlPoint>,
) -> QueryResult<bool> {
    for leg in enum_legs(event_db, course_designator)? {
        if event_db.get_course_control(leg.course_control_id1)?.control == control1
            && event_db.get_course_control(leg.course_control_id2)?.control == control2
        {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Determines whether to warn about moving a shared control. A normal control that moves 50 meters or more
/// and is in other courses warns. Returns `None` to not warn, or the other courses to warn about
/// (`ShouldWarnAboutMovingControl`).
pub fn should_warn_about_moving_control(
    event_db: &EventDB,
    course_id: Id<Course>,
    course_control_id: Id<CourseControl>,
    new_location: PointF,
) -> QueryResult<Option<Vec<Id<Course>>>> {
    let control_id = event_db.get_course_control(course_control_id)?.control;

    debug_assert!(course_uses_control(event_db, &CourseDesignator::new(course_id), control_id)?);

    let control = event_db.get_control(control_id)?;
    if control.kind != ControlPointKind::Normal {
        return Ok(None);
    }

    let distance = distance_between_points_in_meters(event_db, control.location, new_location);
    if distance < MOVE_THRESHOLD {
        return Ok(None);
    }

    let mut list = Vec::new();

    for containing_course_id in sorted_course_ids(event_db, true)? {
        if containing_course_id != course_id
            && course_uses_control(event_db, &CourseDesignator::new(containing_course_id), control_id)?
        {
            list.push(containing_course_id);
        }
    }

    if list.is_empty() { Ok(None) } else { Ok(Some(list)) }
}

/// Finds which courses use a control; empty if none (`CoursesUsingControl`).
pub fn courses_using_control(
    event_db: &EventDB,
    control_id: Id<ControlPoint>,
    include_hidden_courses: bool,
) -> QueryResult<Vec<Id<Course>>> {
    let mut list = Vec::new();

    for course_id in sorted_course_ids(event_db, include_hidden_courses)? {
        if course_uses_control(event_db, &CourseDesignator::new(course_id), control_id)? {
            list.push(course_id);
        }
    }

    Ok(list)
}

/// Finds which courses use a leg; empty if none (`CoursesUsingLeg`).
pub fn courses_using_leg(
    event_db: &EventDB,
    control1: Id<ControlPoint>,
    control2: Id<ControlPoint>,
    include_hidden_courses: bool,
) -> QueryResult<Vec<Id<Course>>> {
    let mut list = Vec::new();

    for course_id in sorted_course_ids(event_db, include_hidden_courses)? {
        for leg in enum_legs(event_db, &CourseDesignator::new(course_id))? {
            if event_db.get_course_control(leg.course_control_id1)?.control == control1
                && event_db.get_course_control(leg.course_control_id2)?.control == control2
            {
                list.push(course_id);
                break;
            }
        }
    }

    Ok(list)
}

/// Returns whether the course has a fork or loop (`CourseIsForked`).
pub fn course_is_forked(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<bool> {
    for course_control_id in enum_course_control_ids(event_db, course_designator)? {
        if event_db.get_course_control(course_control_id)?.split {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Does the course have any map exchanges? It can be true even when the course has variations, which do not
/// allow access to the parts of all variations (`HasAnyMapExchanges`).
pub fn has_any_map_exchanges(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<bool> {
    for course_control_id in enum_course_control_ids(event_db, &CourseDesignator::new(course_id))? {
        if event_db.get_course_control(course_control_id)?.exchange {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Gets the number of parts of a course: one more than the number of map exchanges (`CountCourseParts`, the
/// overload without `useDefaultVariation`).
pub fn count_course_parts(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<i32> {
    count_course_parts_with_default(event_db, course_designator, false)
}

/// Gets the number of parts of a course; with `use_default_variation` a course with variations but without a
/// variation path counts the parts of its first variation (`CountCourseParts(designator, useDefaultVariation)`).
pub fn count_course_parts_with_default(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    use_default_variation: bool,
) -> QueryResult<i32> {
    if course_designator.is_all_controls() {
        return Ok(1);
    }

    let mut course_designator = course_designator.with_all_parts();

    if use_default_variation {
        course_designator = add_default_variation_if_necessary(event_db, &course_designator)?;
    }

    if has_variations(event_db, course_designator.course_id())? && !course_designator.is_variation() {
        // The All Variations course designator does not have "parts" as such.
        // Note that this case does not occur if "use_default_variation" is true.
        return Ok(1);
    }

    let mut current_part = 0;

    for course_control_id in enum_course_control_ids(event_db, &course_designator)? {
        if event_db.get_course_control(course_control_id)?.exchange {
            current_part += 1;
        }
    }

    Ok(current_part + 1)
}

/// If a course designator has no variation path and the course has variations, picks the first variation and
/// uses it (`AddDefaultVariationIfNecessary`).
pub fn add_default_variation_if_necessary(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
) -> QueryResult<CourseDesignator> {
    if course_designator.is_all_controls() {
        return Ok(course_designator.clone());
    }
    if !has_variations(event_db, course_designator.course_id())? {
        return Ok(course_designator.clone());
    }
    if course_designator.variation_info().is_some() {
        return Ok(course_designator.clone());
    }

    let variations = get_all_variations(event_db, course_designator.course_id())?;
    let first_variation_info = variations
        .into_iter()
        .next()
        .ok_or_else(|| QueryError::Argument("Sequence contains no elements".to_string()))?;

    let old_part = course_designator.part();
    let with_variation =
        CourseDesignator::with_variation(course_designator.course_id(), Some(first_variation_info.clone()));
    if old_part >= 0 && old_part < count_course_parts(event_db, &with_variation)? {
        Ok(CourseDesignator::with_variation_and_part(with_variation.course_id(), Some(first_variation_info), old_part))
    } else {
        Ok(with_variation)
    }
}

/// Enumerates all course designators of a list of course ids, possibly enumerating the parts separately
/// (`EnumerateCourseDesignators`).
pub fn enumerate_course_designators(
    event_db: &EventDB,
    course_ids: &[Id<Course>],
    variation_choices_per_course: &HashMap<Id<Course>, VariationChoices>,
    enumerate_parts_separately: bool,
) -> QueryResult<Vec<CourseDesignator>> {
    let mut result = Vec::new();

    for &course_id in course_ids {
        if has_variations(event_db, course_id)? {
            let variation_choices = variation_choices_per_course.get(&course_id).cloned().unwrap_or_default();
            for course_designator in get_designators_from_variation_choices(event_db, course_id, &variation_choices)? {
                let parts = count_course_parts(event_db, &course_designator)?;
                if enumerate_parts_separately && parts > 1 {
                    // Create files for each part.
                    for part in 0..parts {
                        result.push(CourseDesignator::with_variation_and_part(
                            course_designator.course_id(),
                            course_designator.variation_info().cloned(),
                            part,
                        ));
                    }
                } else {
                    result.push(course_designator);
                }
            }
        } else {
            // No variation.
            let number_of_parts = count_course_parts(event_db, &CourseDesignator::new(course_id))?;
            if course_id.is_not_none() && enumerate_parts_separately && number_of_parts > 1 {
                // Create files for each part.
                for part in 0..number_of_parts {
                    result.push(CourseDesignator::with_part(course_id, part));
                }
            } else {
                result.push(CourseDesignator::new(course_id));
            }
        }
    }

    Ok(result)
}

/// Gets the start and end course controls (inclusive) of a part of a course. Returns `(false, none, none)` if the
/// part does not exist; without map exchanges part 0 is the entire course (`GetCoursePartBounds`, with the `out`
/// parameters in the tuple `(found, start, end)`).
pub fn get_course_part_bounds(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
) -> QueryResult<(bool, Id<CourseControl>, Id<CourseControl>)> {
    debug_assert!(course_designator.is_not_all_controls());

    let mut start_course_control_id = Id::none();
    let mut end_course_control_id = Id::none();
    let mut start_found = false; // did we find the beginning of the part?

    for course_control_id in enum_course_control_ids(event_db, course_designator)? {
        if !start_found {
            start_found = true;
            start_course_control_id = course_control_id;
        }
        end_course_control_id = course_control_id;
    }

    Ok((start_found, start_course_control_id, end_course_control_id))
}

/// Gets a textual version of a list of courses, separated by commas (`CourseList`).
pub fn course_list(event_db: &EventDB, courses: &[Id<Course>]) -> QueryResult<String> {
    let mut course_names = String::new();
    let mut first = true;

    for &course_id in courses {
        if !first {
            course_names.push_str(", ");
        }
        course_names.push_str(&event_db.get_course(course_id)?.name);
        first = false;
    }

    Ok(course_names)
}

/// Determines if the course control is in the course designator (`IsCourseControlInPart`).
pub fn is_course_control_in_part(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    course_control_id: Id<CourseControl>,
) -> QueryResult<bool> {
    Ok(enum_course_control_ids(event_db, course_designator)?.contains(&course_control_id))
}

/// Given courses, computes the control load; -1 if no course has a load set (`ComputeLoad` for a control).
fn compute_load(event_db: &EventDB, control_id: Id<ControlPoint>, courses: &[Id<Course>]) -> QueryResult<i32> {
    let mut any_load_found = false;
    let mut total_load = 0;

    for &course_id in courses {
        let load = event_db.get_course(course_id)?.load;
        if load >= 0 {
            any_load_found = true;
            if has_variations(event_db, course_id)? {
                // If this course is a relay, compute what fraction of the variations use this control.
                let variation_percent = compute_load_fraction(event_db, course_id, control_id)?;
                total_load += (variation_percent * f64::from(load)).ceil() as i32;
            } else {
                total_load += load;
            }
        }
    }

    Ok(if any_load_found { total_load } else { -1 })
}

/// Given courses, computes the control visits, counting visits with multiplicity; -1 if no course has a load
/// set (`ComputeVisits`).
fn compute_visits(event_db: &EventDB, control_id: Id<ControlPoint>, courses: &[Id<Course>]) -> QueryResult<i32> {
    let mut any_load_found = false;
    let mut total_load = 0;

    for &course_id in courses {
        let load = event_db.get_course(course_id)?.load;
        if load >= 0 {
            any_load_found = true;
            let variation_percent = compute_visit_fraction(event_db, course_id, control_id)?;
            total_load += (variation_percent * f64::from(load)).ceil() as i32;
        }
    }

    Ok(if any_load_found { total_load } else { -1 })
}

/// Given courses, computes the leg load; -1 if no course has a load set (`ComputeLoad` for a leg).
fn compute_load_leg(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    courses: &[Id<Course>],
) -> QueryResult<i32> {
    let mut any_load_found = false;
    let mut total_load = 0;

    for &course_id in courses {
        let load = event_db.get_course(course_id)?.load;
        if load >= 0 {
            any_load_found = true;
            if has_variations(event_db, course_id)? {
                // If this course is a relay, compute what fraction of the variations use this leg.
                let variation_percent = compute_load_fraction_leg(event_db, course_id, control_id1, control_id2)?;
                total_load += (variation_percent * f64::from(load)).ceil() as i32;
            } else {
                total_load += load;
            }
        }
    }

    Ok(if any_load_found { total_load } else { -1 })
}

/// Determines what fraction of the variations of a course use the control: 1 if all use it, 0.5 if half use it
/// (`ComputeLoadFraction` for a control).
fn compute_load_fraction(event_db: &EventDB, course_id: Id<Course>, control_id: Id<ControlPoint>) -> QueryResult<f64> {
    let mut max: Option<f64> = None;
    for c in enum_course_control_ids_with_percent(event_db, &CourseDesignator::new(course_id))? {
        if event_db.get_course_control(c.course_control_id)?.control == control_id {
            let fraction = load_fraction(event_db, &c)?;
            max = Some(match max {
                Some(m) if m >= fraction => m,
                _ => fraction,
            });
        }
    }
    Ok(max.unwrap_or(0.0))
}

/// Determines what fraction of the variations use the control, counting multiple visits with multiplicity:
/// 1 if all use it once, 0.5 if half do, 2 if all use it twice (`ComputeVisitFraction`).
fn compute_visit_fraction(event_db: &EventDB, course_id: Id<Course>, control_id: Id<ControlPoint>) -> QueryResult<f64> {
    let mut sum = 0.0;
    for c in enum_course_control_ids_with_percent(event_db, &CourseDesignator::new(course_id))? {
        if event_db.get_course_control(c.course_control_id)?.control == control_id {
            sum += c.visit_fraction;
        }
    }
    Ok(sum)
}

/// For non-loop split controls, multiplies the visit fraction by the number of forks, because of the way that
/// multiple course controls are used for the split (`LoadFraction`).
fn load_fraction(event_db: &EventDB, c: &CourseControlWithPercent) -> QueryResult<f64> {
    let cc = event_db.get_course_control(c.course_control_id)?;
    if cc.split && !cc.loop_ { Ok(c.visit_fraction * splits(&cc).len() as f64) } else { Ok(c.visit_fraction) }
}

/// Determines what fraction of the variations of a course use the leg (`ComputeLoadFraction` for a leg).
fn compute_load_fraction_leg(
    event_db: &EventDB,
    course_id: Id<Course>,
    control1: Id<ControlPoint>,
    control2: Id<ControlPoint>,
) -> QueryResult<f64> {
    let mut max: Option<f64> = None;
    for l in enum_legs(event_db, &CourseDesignator::new(course_id))? {
        if event_db.get_course_control(l.course_control_id1)?.control == control1
            && event_db.get_course_control(l.course_control_id2)?.control == control2
        {
            max = Some(match max {
                Some(m) if m >= l.visit_fraction => m,
                _ => l.visit_fraction,
            });
        }
    }
    Ok(max.unwrap_or(0.0))
}

/// Does course control 1 precede course control 2 in the course? (`DoesCourseControlPrecede`)
pub fn does_course_control_precede(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    course_control1: Id<CourseControl>,
    course_control2: Id<CourseControl>,
) -> QueryResult<bool> {
    let mut saw_first = false;
    let mut saw_second = false;

    for id in enum_course_control_ids(event_db, course_designator)? {
        if id == course_control1 {
            saw_first = true;
        } else if saw_first && id == course_control2 {
            saw_second = true;
        }
    }

    Ok(saw_first && saw_second)
}

/// The control load of a control; -1 if not used in any course that has a load (`GetControlLoad`).
pub fn get_control_load(event_db: &EventDB, control_id: Id<ControlPoint>) -> QueryResult<i32> {
    let courses = courses_using_control(event_db, control_id, false)?;
    compute_load(event_db, control_id, &courses)
}

/// The visit load of a control, counting multiple visits with multiplicity; -1 if not used in any course that
/// has a load (`GetControlVisitLoad`).
pub fn get_control_visit_load(event_db: &EventDB, control_id: Id<ControlPoint>) -> QueryResult<i32> {
    let courses = courses_using_control(event_db, control_id, false)?;
    compute_visits(event_db, control_id, &courses)
}

/// The load of a leg; -1 if not used in any course that has a load (`GetLegLoad`).
pub fn get_leg_load(event_db: &EventDB, control1: Id<ControlPoint>, control2: Id<ControlPoint>) -> QueryResult<i32> {
    let courses = courses_using_leg(event_db, control1, control2, false)?;
    compute_load_leg(event_db, control1, control2, &courses)
}

/// The load of a course; -1 if not set (`GetCourseLoad`).
pub fn get_course_load(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<i32> {
    let load = event_db.get_course(course_id)?.load;
    Ok(if load >= 0 { load } else { -1 })
}

/// Figures out all unused controls (`ControlsUnusedInCourses`).
pub fn controls_unused_in_courses(
    event_db: &EventDB,
    include_hidden_courses: bool,
) -> QueryResult<Vec<Id<ControlPoint>>> {
    let mut unused_controls = Vec::new();

    for control_id in event_db.all_control_point_ids() {
        if courses_using_control(event_db, control_id, include_hidden_courses)?.is_empty() {
            unused_controls.push(control_id);
        }
    }

    Ok(unused_controls)
}

/// The sort order of a course, an integer greater than 0 (`GetCourseSortOrder`).
pub fn get_course_sort_order(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<i32> {
    Ok(event_db.get_course(course_id)?.sort_order)
}

/// The print scale of a course; none gets the all controls print scale (`GetPrintScale`).
pub fn get_print_scale(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<f32> {
    if course_id.is_none() {
        Ok(event_db.get_event().all_controls_print_scale)
    } else {
        Ok(event_db.get_course(course_id)?.print_scale)
    }
}

/// The default description kind of a course; none gets the all controls kind (`GetDefaultDescKind`).
pub fn get_default_desc_kind(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<DescriptionKind> {
    if course_id.is_none() {
        Ok(event_db.get_event().all_controls_desc_kind)
    } else {
        Ok(event_db.get_course(course_id)?.desc_kind)
    }
}

/// Compares control ids by kind, then code, then id number (`CompareControlIds`).
pub fn compare_control_ids(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<i32> {
    let control1 = event_db.get_control(control_id1)?;
    let control2 = event_db.get_control(control_id2)?;
    if control1.kind < control2.kind {
        return Ok(-1);
    } else if control1.kind > control2.kind {
        return Ok(1);
    }

    let result = util::compare_codes(control1.code.as_deref(), control2.code.as_deref());
    if result != 0 {
        return Ok(result);
    }

    Ok(match control_id1.id.cmp(&control_id2.id) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

/// Do all (reported) courses have loads set? (`AllCoursesHaveLoads`)
pub fn all_courses_have_loads(event_db: &EventDB) -> bool {
    for course in event_db.all_courses() {
        if !course.hide_from_reports && course.load < 0 {
            return false;
        }
    }

    true
}

/// Do any (reported) courses have loads set? (`AnyCoursesHaveLoads`)
pub fn any_courses_have_loads(event_db: &EventDB) -> bool {
    for course in event_db.all_courses() {
        if !course.hide_from_reports && course.load >= 0 {
            return true;
        }
    }

    false
}

/// Numbers that should not be control codes because they look different upside down (`badUpsideDownNumbers`).
const BAD_UPSIDE_DOWN_NUMBERS: &[i32] = &[
    61, 66, 68, 81, 86, 89, 98, 99, 106, 108, 109, 116, 118, 119, 161, 166, 168, 169, 186, 188, 189, 191, 196, 198,
    199, 601, 606, 608, 611, 616, 618, 661, 666, 668, 669, 681, 686, 688, 691, 696, 698, 699, 801, 806, 809, 811, 816,
    819, 861, 866, 868, 869, 881, 886, 889, 891, 896, 898, 899, 901, 908, 909, 911, 918, 919, 961, 966, 968, 969, 981,
    988, 989, 991, 996, 998, 999,
];

/// Determines if a control code is valid. Returns the verdict and, when illegal, the reason
/// (`IsLegalControlCode`, with the `out` reason in the tuple).
pub fn is_legal_control_code(code: Option<&str>) -> (bool, Option<&'static str>) {
    let code = match code {
        Some(c) if !c.is_empty() => c,
        _ => return (false, Some(misc_text::CODE_BAD_LENGTH())),
    };
    if code.encode_utf16().count() > 3 {
        return (false, Some(misc_text::CODE_BAD_LENGTH()));
    }
    if code.contains(' ') {
        return (false, Some(misc_text::CODE_CONTAINS_SPACE()));
    }

    (true, None)
}

/// Determines if a code is legal and preferred. Some legal codes are never preferred; invertible codes are
/// preferred only if the event allows them. Returns `(legal, reason)`: when legal but not preferred (leading
/// zero, upside-down number that the event disallows) the reason is set (`IsPreferredControlCode`).
pub fn is_preferred_control_code(event_db: &EventDB, code: Option<&str>) -> QueryResult<(bool, Option<&'static str>)> {
    let disallow_invertible_codes = event_db.get_event().disallow_invertible_codes;

    let (legal, reason) = is_legal_control_code(code);
    if !legal {
        return Ok((false, reason));
    }
    let code = code.unwrap_or_default();

    if util::is_integer(code) {
        let code_number: i32 = code.parse().unwrap_or(0);
        if code.starts_with('0') {
            return Ok((true, Some(misc_text::CODE_BEGINS_WITH_ZERO()))); // legal but not preferred.
        }
        if disallow_invertible_codes && BAD_UPSIDE_DOWN_NUMBERS.contains(&code_number) {
            return Ok((true, Some(misc_text::CODE_COULD_BE_UPSIDE_DOWN()))); // legal but not preferred.
        }

        // It's OK.
        Ok((true, None))
    } else {
        // Non-numerics are OK.
        Ok((true, None))
    }
}

/// Gets the next unused control code: starting at the initial code of the event, the next legal numeric code
/// that is not in use, taking the invertibility setting into account (`NextUnusedControlCode`).
pub fn next_unused_control_code(event_db: &EventDB) -> QueryResult<String> {
    let ev = event_db.get_event();

    let lowest_code = ev.first_control_code;

    // Loop to find a legal, unused control code.
    let mut wrapped = false;
    let mut code_number = lowest_code;
    loop {
        let code = code_number.to_string();

        if find_code(event_db, Some(&code))?.is_none() {
            let (_legal, reason) = is_preferred_control_code(event_db, Some(&code))?;
            if reason.is_none() {
                return Ok(code);
            }
        }

        code_number += 1;
        if code_number == 1000 {
            // Hit 1000. Wrap around to find another place.
            if wrapped {
                return Ok("XX".to_string()); // all the numbers are used! Unlikely, but we don't want to hang!
            }
            wrapped = true;
            code_number = 31;
        }
    }
}

/// Gets the last course control of a course. With `dont_return_finish` never returns a finish control but the
/// control before it. None if the course has no controls (or only a finish) (`LastCourseControl`).
pub fn last_course_control(
    event_db: &EventDB,
    course_id: Id<Course>,
    dont_return_finish: bool,
) -> QueryResult<Id<CourseControl>> {
    let mut last = Id::none();

    for course_control_id in enum_course_control_ids(event_db, &CourseDesignator::new(course_id))? {
        if !dont_return_finish
            || event_db.get_control(event_db.get_course_control(course_control_id)?.control)?.kind
                != ControlPointKind::Finish
        {
            last = course_control_id;
        }
    }

    Ok(last)
}

/// Does the course have a finish control? (`HasFinishControl`)
pub fn has_finish_control(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<bool> {
    let last_id = last_course_control(event_db, course_id, false)?;

    Ok(!(last_id.is_none()
        || event_db.get_control(event_db.get_course_control(last_id)?.control)?.kind != ControlPointKind::Finish))
}

/// Does the course have a start control? (`HasStartControl`)
pub fn has_start_control(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<bool> {
    Ok(find_control_of_kind(event_db, course_id, ControlPointKind::Start)?.is_not_none())
}

/// Does the course have a map issue point? (`HasMapIssue`)
pub fn has_map_issue(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<bool> {
    Ok(find_control_of_kind(event_db, course_id, ControlPointKind::MapIssue)?.is_not_none())
}

/// Does the course (or all controls) contain the special? (`CourseContainsSpecial`)
pub fn course_contains_special(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    special_id: Id<Special>,
) -> QueryResult<bool> {
    let special = event_db.get_special(special_id)?;

    if special.all_courses {
        return Ok(true);
    }

    let course_designator = course_designator.with_all_variations();
    let courses: &[CourseDesignator] = special.courses.as_deref().unwrap_or(&[]);

    if course_designator.all_parts() && special.kind != SpecialKind::Descriptions {
        Ok(courses.iter().any(|cd| cd.course_id() == course_designator.course_id()))
    } else {
        Ok(courses.contains(&course_designator)
            || courses.contains(&CourseDesignator::new(course_designator.course_id())))
    }
}

/// Gets the gaps of a control for a scale; `None` if no gaps are defined for that scale (`GetControlGaps`).
pub fn get_control_gaps(
    event_db: &EventDB,
    control_id: Id<ControlPoint>,
    scale: f32,
) -> QueryResult<Option<Vec<CircleGap>>> {
    let scale_int = f64::from(scale).round_ties_even() as i32;

    let control = event_db.get_control(control_id)?;
    Ok(control.gaps.as_ref().and_then(|gaps| gaps.get(&scale_int)).and_then(|g| g.clone()))
}

/// Finds where a new regular control would be inserted into an existing course. `course_control1` and
/// `course_control2` can either or both be none, to identify a leg to insert into, a control to insert after, or
/// no information about where to insert. They are updated to identify exactly where the control goes:
///
/// - between two course controls: these are the two;
/// - as the last control: `course_control1` is the current last control and `course_control2` is none (only when
///   there is no finish);
/// - as the first control: `course_control1` is none and `course_control2` is the current first control (only
///   when there is no start);
/// - as the only control: both are none (only if the course is empty).
///
/// (`FindControlInsertionPoint`, with the `ref` parameters as `&mut`.)
pub fn find_control_insertion_point(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    course_control1: &mut Id<CourseControl>,
    course_control2: &mut Id<CourseControl>,
    leg_insertion_loc: &mut LegInsertionLoc,
) -> QueryResult<()> {
    let course_id = course_designator.course_id();

    if course_control1.is_not_none() && course_control2.is_not_none() {
        let cc1 = event_db.get_course_control(*course_control1)?;
        let cc2 = event_db.get_course_control(*course_control2)?;

        if cc1.next_course_control != *course_control2 {
            if course_designator.course_id().is_not_none()
                && event_db.get_course(course_designator.course_id())?.kind == CourseKind::Score
            {
                // This can happen between map issue and start on a score course, for example.
                *course_control2 = Id::none();
                return find_control_insertion_point(
                    event_db,
                    course_designator,
                    course_control1,
                    course_control2,
                    leg_insertion_loc,
                );
            } else {
                debug_assert!(cc2.split && splits(&cc2).contains(course_control2));
                *course_control2 = cc1.next_course_control;
            }
        }
    } else {
        // Adding after course_control1. If none, or a finish control, add at end, before the finish control if any.
        if course_control1.is_none()
            || event_db.get_control(event_db.get_course_control(*course_control1)?.control)?.kind
                == ControlPointKind::Finish
        {
            *course_control1 = last_course_control(event_db, course_id, true)?;
        }

        if course_control1.is_none() {
            // Empty course or adding at start.
            *course_control2 = event_db.get_course(course_id)?.first_course_control;
            *leg_insertion_loc = LegInsertionLoc::Normal;
        } else {
            // Adding after course_control1.
            let before = event_db.get_course_control(*course_control1)?;
            *course_control2 = before.next_course_control;
            if before.split && !before.loop_ {
                *leg_insertion_loc = LegInsertionLoc::PreSplit;
            } else {
                *leg_insertion_loc = LegInsertionLoc::Normal;
            }
        }
    }

    // Don't allow insertion between the map issue point and the start. Instead, put it after the start.
    if course_control1.is_not_none()
        && course_control2.is_not_none()
        && event_db.get_control(event_db.get_course_control(*course_control1)?.control)?.kind
            == ControlPointKind::MapIssue
        && event_db.get_control(event_db.get_course_control(*course_control2)?.control)?.kind == ControlPointKind::Start
    {
        *course_control1 = *course_control2;
        *course_control2 = Id::none();
        find_control_insertion_point(event_db, course_designator, course_control1, course_control2, leg_insertion_loc)?;
    }

    Ok(())
}

/// Gets the real world distance, in meters, between two points (`DistanceBetweenPointsInMeters`).
pub fn distance_between_points_in_meters(event_db: &EventDB, pt1: PointF, pt2: PointF) -> f32 {
    ((f64::from(event_db.get_event().map_scale) * geometry::distance(pt1, pt2)) / 1000.0) as f32
}

/// Computes the length of a leg between two controls, in meters. The leg id, if not none, gives the bends
/// (`ComputeLegLength`).
pub fn compute_leg_length(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    leg_id: Id<Leg>,
) -> QueryResult<f32> {
    let path = get_leg_path_with_leg_id(event_db, control_id1, control_id2, leg_id)?;
    // The C# multiplies float by float (single precision) and divides by the double 1000.0.
    let scaled: f32 = event_db.get_event().map_scale * path.length();
    Ok((f64::from(scaled) / 1000.0) as f32)
}

/// Computes the distance between two control points, in meters, ignoring any bends
/// (`ComputeStraightLineControlDistance`).
pub fn compute_straight_line_control_distance(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<f32> {
    let location1 = event_db.get_control(control_id1)?.location;
    let location2 = event_db.get_control(control_id2)?.location;

    Ok(distance_between_points_in_meters(event_db, location1, location2))
}

/// Like [`compute_leg_length`], but a leg flagged partially gives only the length of the flagged portion. A
/// flagging of none still gives the length of the whole leg (`ComputeFlaggedLegLength`).
pub fn compute_flagged_leg_length(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    leg_id: Id<Leg>,
) -> QueryResult<f32> {
    let location1 = event_db.get_control(control_id1)?.location;
    let location2 = event_db.get_control(control_id2)?.location;
    let map_scale = f64::from(event_db.get_event().map_scale);
    let mut bends: Option<Vec<PointF>> = None;
    let mut leg: Option<std::sync::Arc<Leg>> = None;

    if leg_id.is_not_none() {
        let l = event_db.get_leg(leg_id)?;
        debug_assert!(l.control_id1 == control_id1 && l.control_id2 == control_id2);
        bends = l.bends.clone();
        leg = Some(l);
    }

    let (Some(bends), Some(leg)) = (bends, leg) else {
        return Ok(((map_scale * geometry::distance(location1, location2)) / 1000.0) as f32);
    };

    let mut points: Vec<PointF> = Vec::new();
    points.push(location1);
    points.extend(bends);
    points.push(location2);

    // Which part is flagged? The index of a point that is not in the list is -1, as in .NET.
    let index_of = |p: PointF| -> isize { points.iter().position(|q| *q == p).map_or(-1, |i| i as isize) };
    let (bend_index_start, bend_index_stop): (isize, isize) = match leg.flagging {
        FlaggingKind::Begin => (0, index_of(leg.flag_start_stop)),
        FlaggingKind::End => (index_of(leg.flag_start_stop), points.len() as isize - 1),
        _ => (0, points.len() as isize - 1),
    };

    let mut dist = 0.0;

    let mut i = bend_index_start + 1;
    while i <= bend_index_stop {
        if i < 1 || i as usize >= points.len() {
            return Err(QueryError::Argument("Index was out of range.".to_string()));
        }
        dist += geometry::distance(points[(i - 1) as usize], points[i as usize]);
        i += 1;
    }

    Ok(((map_scale * dist) / 1000.0) as f32)
}

/// Gets the length of a special, in meters (`ComputeSpecialLength`).
pub fn compute_special_length(event_db: &EventDB, special_id: Id<Special>) -> QueryResult<f32> {
    let special = event_db.get_special(special_id)?;
    let path = SymPath::new(&special.locations)?;
    let scaled: f32 = event_db.get_event().map_scale * path.length();
    Ok((f64::from(scaled) / 1000.0) as f32)
}

/// Gets copies of the alternative routes drawn for the leg between two controls, in drawing order; empty if the
/// leg has none (`GetLegRoutes`).
pub fn get_leg_routes(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<Vec<LegRoute>> {
    let leg_id = find_leg(event_db, control_id1, control_id2)?;
    if leg_id.is_none() {
        return Ok(Vec::new());
    }

    let leg = event_db.get_leg(leg_id)?;
    Ok(leg.routes.clone().unwrap_or_default())
}

/// Gets the full path of an alternative route: the center of the start control, the route's intermediate
/// vertices and the center of the end control, in map coordinates (mm) (`GetLegRoutePath`).
pub fn get_leg_route_path(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    route: &LegRoute,
) -> QueryResult<Vec<PointF>> {
    let mut path = Vec::with_capacity(route.points.len() + 2);
    path.push(event_db.get_control(control_id1)?.location);
    path.extend_from_slice(&route.points);
    path.push(event_db.get_control(control_id2)?.location);
    Ok(path)
}

/// Computes the real world length of a path in map coordinates (mm), in meters (`ComputePathLengthInMeters`).
pub fn compute_path_length_in_meters(event_db: &EventDB, path: &[PointF]) -> f32 {
    let mut dist = 0.0;
    for i in 1..path.len() {
        dist += geometry::distance(path[i - 1], path[i]);
    }
    ((f64::from(event_db.get_event().map_scale) * dist) / 1000.0) as f32
}

/// Finds a leg object, if one exists, between the two controls; else none (`FindLeg`).
pub fn find_leg(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<Id<Leg>> {
    // Go through all the legs to find one that matches.
    for (leg_id, leg) in event_db.all_leg_pairs() {
        if leg.control_id1 == control_id1 && leg.control_id2 == control_id2 {
            return Ok(leg_id);
        }
    }

    // Didn't find it.
    Ok(Id::none())
}

/// Finds the kind of flagging for the leg from `control_id1` to `control_id2`. The leg id, if not none, must be
/// the correct leg (`GetLegFlagging`, overload with the leg id).
pub fn get_leg_flagging_with_leg_id(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    leg_id: Id<Leg>,
) -> QueryResult<FlaggingKind> {
    let mut flagging = FlaggingKind::None;
    if leg_id.is_not_none() {
        let leg = event_db.get_leg(leg_id)?;
        debug_assert!(leg.control_id1 == control_id1 && leg.control_id2 == control_id2);
        flagging = leg.flagging;
    }

    let control1 = event_db.get_control(control_id1)?;
    let control2 = event_db.get_control(control_id2)?;
    if control2.kind == ControlPointKind::Finish
        && control2.symbol_ids.first().and_then(|s| s.as_deref()) == Some("14.1")
    {
        flagging = FlaggingKind::All;
    }
    if control2.kind == ControlPointKind::MapExchange {
        flagging = FlaggingKind::All;
    }
    if control1.kind == ControlPointKind::MapIssue {
        flagging = FlaggingKind::All;
    }

    Ok(flagging)
}

/// Finds the kind of flagging for the leg from `control_id1` to `control_id2` (`GetLegFlagging`, overload that
/// finds the leg).
pub fn get_leg_flagging(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<FlaggingKind> {
    let leg_id = find_leg(event_db, control_id1, control_id2)?;
    get_leg_flagging_with_leg_id(event_db, control_id1, control_id2, leg_id)
}

/// Finds the start/stop gaps of the leg from `control_id1` to `control_id2`. The leg id, if not none, must be the
/// correct leg (`GetLegGaps`, overload with the leg id).
pub fn get_leg_gaps_with_leg_id(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    leg_id: Id<Leg>,
) -> QueryResult<Option<Vec<LegGap>>> {
    if leg_id.is_not_none() {
        let leg = event_db.get_leg(leg_id)?;
        debug_assert!(leg.control_id1 == control_id1 && leg.control_id2 == control_id2);
        Ok(leg.gaps.clone())
    } else {
        Ok(None)
    }
}

/// Finds the start/stop gaps of the leg from `control_id1` to `control_id2` (`GetLegGaps`, overload that finds
/// the leg).
pub fn get_leg_gaps(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<Option<Vec<LegGap>>> {
    let leg_id = find_leg(event_db, control_id1, control_id2)?;
    get_leg_gaps_with_leg_id(event_db, control_id1, control_id2, leg_id)
}

/// Finds the path between two controls, taking any bends into account; without bends it is the simple path
/// between the controls (`GetLegPath`, overload with the leg id).
pub fn get_leg_path_with_leg_id(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
    leg_id: Id<Leg>,
) -> QueryResult<SymPath> {
    let location1 = event_db.get_control(control_id1)?.location;
    let location2 = event_db.get_control(control_id2)?.location;

    if leg_id.is_not_none() {
        let leg = event_db.get_leg(leg_id)?;
        debug_assert!(leg.control_id1 == control_id1 && leg.control_id2 == control_id2);

        if let Some(bends) = &leg.bends {
            let mut points = Vec::with_capacity(bends.len() + 2);
            points.push(location1);
            points.extend_from_slice(bends);
            points.push(location2);
            return Ok(SymPath::new(&points)?);
        }
    }

    // No bends.
    Ok(SymPath::new(&[location1, location2])?)
}

/// Finds the path between two controls, taking any bends into account (`GetLegPath`, overload that finds the
/// leg).
pub fn get_leg_path(
    event_db: &EventDB,
    control_id1: Id<ControlPoint>,
    control_id2: Id<ControlPoint>,
) -> QueryResult<SymPath> {
    let leg_id = find_leg(event_db, control_id1, control_id2)?;
    get_leg_path_with_leg_id(event_db, control_id1, control_id2, leg_id)
}

/// Gets the set of courses that a special is displayed on (`GetSpecialDisplayedCourses`).
pub fn get_special_displayed_courses(
    event_db: &EventDB,
    special_id: Id<Special>,
    include_hidden_courses: bool,
) -> QueryResult<Vec<CourseDesignator>> {
    let special = event_db.get_special(special_id)?;

    if special.all_courses {
        // The special is on all courses. Return all courses.
        let mut list: Vec<CourseDesignator> =
            sorted_course_ids(event_db, include_hidden_courses)?.into_iter().map(CourseDesignator::new).collect();

        // Also on all controls.
        list.push(CourseDesignator::all_controls());

        Ok(list)
    } else {
        // Cloned so that changes do not affect it.
        Ok(special.courses.clone().unwrap_or_default())
    }
}

/// Gets the number of courses (`CountCourses`).
pub fn count_courses(event_db: &EventDB) -> usize {
    event_db.all_courses().len()
}

/// Does any course control have a map exchange? (`AnyMultipartCourses`)
pub fn any_multipart_courses(event_db: &EventDB) -> bool {
    event_db.all_course_controls().iter().any(|course_control| course_control.exchange)
}

/// Gets all course ids in the sorted order of their sort order field. With `include_hidden_courses` false only
/// courses where "hide from reports" is false are included (`SortedCourseIds`).
pub fn sorted_course_ids(event_db: &EventDB, include_hidden_courses: bool) -> QueryResult<Vec<Id<Course>>> {
    let mut all_course_ids = Vec::new();
    for course_id in event_db.all_course_ids() {
        if include_hidden_courses || !event_db.get_course(course_id)?.hide_from_reports {
            all_course_ids.push(course_id);
        }
    }

    // Sort by the sort order field of the Course objects, with the sort of .NET (not stable).
    let mut keyed: Vec<(Id<Course>, i32)> = Vec::with_capacity(all_course_ids.len());
    for course_id in all_course_ids {
        keyed.push((course_id, event_db.get_course(course_id)?.sort_order));
    }
    dotnet_sort(&mut keyed, &mut |a, b| match a.1.cmp(&b.1) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    });

    Ok(keyed.into_iter().map(|(id, _)| id).collect())
}

/// Gets the auto numbering values: `(first_code, disallow_invertible_codes)` (`GetAutoNumbering`).
pub fn get_auto_numbering(event_db: &EventDB) -> (i32, bool) {
    let ev = event_db.get_event();
    (ev.first_control_code, ev.disallow_invertible_codes)
}

/// Gets all the punch patterns of the event in a dictionary indexed by code (`GetAllPunchPatterns`). A duplicate
/// code is an error, as the `ArgumentException` of `Dictionary.Add`.
pub fn get_all_punch_patterns(event_db: &EventDB) -> QueryResult<Dictionary<String, Option<PunchPattern>>> {
    let mut result: Dictionary<String, Option<PunchPattern>> = Dictionary::new();

    for control in event_db.all_control_points() {
        if let Some(code) = &control.code {
            if result.contains_key(code) {
                return Err(QueryError::Argument("An item with the same key has already been added.".to_string()));
            }
            result.insert(code.clone(), control.punches.clone());
        }
    }

    Ok(result)
}

/// Gets the print area of a course, or of all controls (`GetPrintArea`).
pub fn get_print_area(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<PrintArea> {
    if course_designator.is_all_controls() {
        return Ok(event_db.get_event().print_area);
    }

    let course = event_db.get_course(course_designator.course_id())?;
    if !course_designator.all_parts()
        && let Some(part_area) = course.part_print_areas.get(&course_designator.part())
    {
        return Ok(*part_area);
    }
    Ok(course.print_area)
}

/// The crop of the map set for exactly this designator (not in the C#): of the event for all controls, of the
/// course for all its parts, of the part otherwise; `None` if that level has none.
pub fn get_own_map_crop(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<Option<MapCrop>> {
    if course_designator.is_all_controls() {
        return Ok(event_db.get_event().map_crop.clone());
    }
    let course = event_db.get_course(course_designator.course_id())?;
    if course_designator.all_parts() {
        Ok(course.map_crop.clone())
    } else {
        Ok(course.part_map_crops.get(&course_designator.part()).cloned())
    }
}

/// The crop of the map that applies to a designator (not in the C#): the one of the part, else the one of the
/// course, else the one of the event. A crop that is switched off still applies: it hides nothing.
pub fn get_map_crop(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<Option<MapCrop>> {
    if !course_designator.is_all_controls() {
        let course = event_db.get_course(course_designator.course_id())?;
        if !course_designator.all_parts()
            && let Some(crop) = course.part_map_crops.get(&course_designator.part())
        {
            return Ok(Some(crop.clone()));
        }
        if let Some(crop) = &course.map_crop {
            return Ok(Some(crop.clone()));
        }
    }
    Ok(event_db.get_event().map_crop.clone())
}

/// True if the course designator is a specific part and that part has a custom print area just for it
/// (`HasPartSpecificPrintArea`).
pub fn has_part_specific_print_area(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<bool> {
    if course_designator.is_all_controls() {
        Ok(false)
    } else {
        Ok(!course_designator.all_parts()
            && event_db
                .get_course(course_designator.course_id())?
                .part_print_areas
                .contains_key(&course_designator.part()))
    }
}

/// Gets the part options of a specific course part; `None` for all controls (`GetPartOptions`).
pub fn get_part_options(event_db: &EventDB, course_designator: &CourseDesignator) -> QueryResult<Option<PartOptions>> {
    if course_designator.is_all_controls() {
        return Ok(None);
    }

    let course = event_db.get_course(course_designator.course_id())?;
    let mut part_options = course.part_options.get(&course_designator.part()).copied().unwrap_or(PartOptions::DEFAULT);

    // Show Finish is always true for the last part of the course.
    if course_designator.part() == count_course_parts(event_db, course_designator)? - 1 {
        part_options.show_finish = true;
    }

    Ok(Some(part_options))
}

/// Gets copies of the custom symbol text and key dictionaries (`GetCustomSymbolText`, with the `out`
/// parameters in the tuple `(text, key)`).
pub fn get_custom_symbol_text(event_db: &EventDB) -> (Dictionary<String, Vec<SymbolText>>, Dictionary<String, bool>) {
    let ev = event_db.get_event();

    (ev.custom_symbol_text.clone(), ev.custom_symbol_key.clone())
}

/// Gets the description language id (`GetDescriptionLanguage`).
pub fn get_description_language(event_db: &EventDB) -> String {
    event_db.get_event().description_lang_id.clone()
}

/// Gets the number of columns of a descriptions special (`GetDescriptionColumns`).
pub fn get_description_columns(event_db: &EventDB, special_id: Id<Special>) -> QueryResult<i32> {
    let special = event_db.get_special(special_id)?;
    debug_assert!(special.kind == SpecialKind::Descriptions);
    Ok(special.num_columns)
}

/// Gets the event title, with a particular string for newlines; internally `|` is the line separator
/// (`GetEventTitle`).
pub fn get_event_title(event_db: &EventDB, line_sep: &str) -> String {
    event_db.get_event().title.replace('|', line_sep)
}

/// Gets the output file name: the name of the course (or the event title when `course_designator` is `None`),
/// with prefix, variation, part and suffix, bad characters removed and the extension added
/// (`CreateOutputFileName`).
pub fn create_output_file_name(
    event_db: &EventDB,
    course_designator: Option<&CourseDesignator>,
    file_prefix: Option<&str>,
    file_suffix: Option<&str>,
    extension: &str,
) -> QueryResult<String> {
    // Get the course name.
    let mut basename = match course_designator {
        None => get_event_title(event_db, " "),
        Some(cd) if cd.is_all_controls() => misc_text::ALL_CONTROLS().to_string(),
        Some(cd) => event_db.get_course(cd.course_id())?.name.clone(),
    };

    // Add prefix, if requested.
    if let Some(prefix) = file_prefix.filter(|p| !p.is_empty()) {
        basename = format!("{prefix}-{basename}");
    }

    // Add variation.
    if let Some(cd) = course_designator
        && cd.is_variation()
        && let Some(vi) = cd.variation_info()
    {
        basename = format!("{basename} {}", vi.name(misc_text::ALL_VARIATIONS()));
    }

    // Add part.
    if let Some(cd) = course_designator
        && !cd.all_parts()
    {
        basename = format!("{basename}-{}", cd.part() + 1);
    }

    if let Some(suffix) = file_suffix.filter(|s| !s.is_empty()) {
        basename.push_str(suffix);
    }

    // Remove bad characters.
    basename = util::filter_invalid_path_chars(&basename);
    basename.push_str(extension); // add the extension.

    Ok(basename)
}

/// Are there any image specials? (`HasAnyImages`)
pub fn has_any_images(event_db: &EventDB) -> bool {
    event_db.all_specials().iter().any(|special| special.kind == SpecialKind::Image)
}

/// Is the image name in use? The comparison ignores case (`IsImageNameUsed`).
pub fn is_image_name_used(event_db: &EventDB, image_name: &str) -> bool {
    let wanted = image_name.to_uppercase();
    event_db.all_specials().iter().any(|special| {
        special.kind == SpecialKind::Image && special.text.as_deref().is_some_and(|t| t.to_uppercase() == wanted)
    })
}

/// Gets a unique image name by adding `(n)` before the extension (`UniqueImageName`).
pub fn unique_image_name(event_db: &EventDB, image_name: &str) -> String {
    if !is_image_name_used(event_db, image_name) {
        return image_name.to_string();
    }

    for i in 1..999_999 {
        let last_dot = image_name.rfind('.').unwrap_or(image_name.len());
        let new_name = format!("{}({}){}", &image_name[..last_dot], i, &image_name[last_dot..]);
        if !is_image_name_used(event_db, &new_name) {
            return new_name;
        }
    }

    image_name.to_string()
}

/// Gets all fonts used by text specials, each once, in the order of first use (`GetTextSpecialFonts`; the
/// C# `HashSet` can hold a null font name, which is `None` here).
pub fn get_text_special_fonts(event_db: &EventDB) -> Vec<Option<String>> {
    let mut fonts: Vec<Option<String>> = Vec::new();
    for special in event_db.all_specials() {
        if special.kind == SpecialKind::Text && !fonts.contains(&special.font_name) {
            fonts.push(special.font_name.clone());
        }
    }

    fonts
}

/// Does the course have any variations? (`HasVariations`)
pub fn has_variations(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<bool> {
    if course_id.is_none() {
        return Ok(false); // All Controls has no variations.
    }
    let course = event_db.get_course(course_id)?;
    if course.kind == CourseKind::Score {
        return Ok(false); // Score courses do not have variations.
    }

    for course_control_id in enum_course_control_ids(event_db, &CourseDesignator::new(course_id))? {
        if event_db.get_course_control(course_control_id)?.split {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Does any course have variations? (`AnyCourseHasVariations`)
pub fn any_course_has_variations(event_db: &EventDB) -> QueryResult<bool> {
    for course_id in event_db.all_course_ids() {
        if has_variations(event_db, course_id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// If a course control begins a variation split, returns all course controls assigned to that split; otherwise
/// just that course control (`AllVariationsOfCourseControl`).
pub fn all_variations_of_course_control(
    event_db: &EventDB,
    course_control_id: Id<CourseControl>,
) -> QueryResult<Vec<Id<CourseControl>>> {
    let course_control = event_db.get_course_control(course_control_id)?;
    if course_control.split { Ok(splits(&course_control).to_vec()) } else { Ok(vec![course_control_id]) }
}

/// Gets the mapping from split course control to letter (`GetVariantCodeMapping`).
pub fn get_variant_code_mapping(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
) -> QueryResult<Dictionary<Id<CourseControl>, char>> {
    debug_assert!(!course_designator.is_variation());

    let mut next_letter = 'A';
    let mut result: Dictionary<Id<CourseControl>, char> = Dictionary::new();

    for course_control_id in enum_course_control_ids(event_db, course_designator)? {
        let course_control = event_db.get_course_control(course_control_id)?;
        if course_control.split {
            for &split_id in splits(&course_control) {
                // The loop escape path doesn't get a letter.
                if !(course_control.loop_ && splits(&course_control)[0] == split_id) && !result.contains_key(&split_id)
                {
                    result.insert(split_id, next_letter);
                    next_letter = if next_letter == 'Z' {
                        'a'
                    } else {
                        char::from_u32(u32::from(next_letter) + 1).unwrap_or('a')
                    };
                }
            }
        }
    }

    Ok(result)
}

/// The variation string of a list of choices (`GetVariationString`, private overload).
fn variation_string_of_choices(
    choices: &[Id<CourseControl>],
    variation_mapper: &Dictionary<Id<CourseControl>, char>,
) -> String {
    let mut builder = String::new();

    for choice in choices {
        if let Some(c) = variation_mapper.get(choice) {
            builder.push(*c);
        }
    }

    builder
}

/// Gets the variation string (for example "ACE") of a variation path of a course (`GetVariationString`).
pub fn get_variation_string(
    event_db: &EventDB,
    course_id: Id<Course>,
    variation_path: &VariationPath,
) -> QueryResult<String> {
    let variation_mapper = get_variant_code_mapping(event_db, &CourseDesignator::new(course_id))?;
    Ok(variation_string_of_choices(&variation_path.choices(), &variation_mapper))
}

/// Compares two strings ordinally, ignoring case (`StringComparison.OrdinalIgnoreCase`).
fn compare_ordinal_ignore_case(a: &str, b: &str) -> i32 {
    let ua: Vec<u16> = a.to_uppercase().encode_utf16().collect();
    let ub: Vec<u16> = b.to_uppercase().encode_utf16().collect();
    match ua.cmp(&ub) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// Gets all the possible variations of a course, based on the loops and forks: the code string, the variation
/// path and the name, sorted by code string (`GetAllVariations`).
pub fn get_all_variations(event_db: &EventDB, course_id: Id<Course>) -> QueryResult<Vec<VariationInfo>> {
    let mut already_visited: HashSet<Id<CourseControl>> = HashSet::new();

    let course_designator = CourseDesignator::new(course_id);
    let variation_mapper = get_variant_code_mapping(event_db, &course_designator)?;
    let variations = get_variations(
        event_db,
        &course_designator,
        event_db.get_course(course_id)?.first_course_control,
        &mut already_visited,
    )?;

    let mut result: Vec<VariationInfo> = Vec::new();

    // Check for no variations.
    if variations.len() == 1 && variations[0].is_empty() {
        return Ok(result);
    }

    for choices in &variations {
        let variation_string = variation_string_of_choices(choices, &variation_mapper);
        let variation_path = VariationPath::new(choices.iter().copied());
        result.push(VariationInfo::new(&variation_string, Some(variation_path)));
    }
    dotnet_sort(&mut result, &mut |a, b| compare_ordinal_ignore_case(&a.code_string, &b.code_string));

    Ok(result)
}

/// Gets the lists of choices for all variations that start at a course control (`GetVariations`).
fn get_variations(
    event_db: &EventDB,
    _course_designator: &CourseDesignator,
    start: Id<CourseControl>,
    already_visited: &mut HashSet<Id<CourseControl>>,
) -> QueryResult<Vec<Vec<Id<CourseControl>>>> {
    let mut result: Vec<Vec<Id<CourseControl>>> = Vec::new();
    let mut next_course_control_id = start;

    // Traverse the course control links.
    while next_course_control_id.is_not_none() {
        let course_ctl = event_db.get_course_control(next_course_control_id)?;

        if course_ctl.split {
            let forks = splits(&course_ctl);

            // If it's a loop, we can only continue on the loop skipping path if all other loop paths have been
            // visited.
            let mut all_loops_visited = true; // true if all loops in this loop are visited, or it is a fork.
            if course_ctl.loop_ {
                for fork in forks.iter().skip(1) {
                    if !already_visited.contains(fork) {
                        all_loops_visited = false;
                    }
                }
            }

            let first_index = if all_loops_visited { 0 } else { 1 };
            for &split in forks.iter().skip(first_index) {
                let after_split = event_db.get_course_control(split)?.next_course_control;

                if after_split.is_not_none() && !already_visited.contains(&split) {
                    // Mark this path as visited so if it is part of a loop, we don't visit it again.
                    already_visited.insert(split);
                    let tail_variants = get_variations(event_db, _course_designator, after_split, already_visited)?;
                    already_visited.remove(&split);

                    for v in tail_variants {
                        let mut l: Vec<Id<CourseControl>> = Vec::with_capacity(v.len() + 1);
                        l.push(split);
                        l.extend(v);
                        result.push(l);
                    }
                }
            }

            break;
        }

        next_course_control_id = course_ctl.next_course_control;
    }

    // If no variations found, there is one way to go.
    if result.is_empty() {
        result.push(Vec::new());
    }

    Ok(result)
}

/// Given a `VariationChoices`, selects all the course designators that match
/// (`GetDesignatorsFromVariationChoices`). The `ChosenTeams` kind uses [`RelayVariations`], which part B of
/// batch 4 completes.
pub fn get_designators_from_variation_choices(
    event_db: &EventDB,
    course_id: Id<Course>,
    variation_choices: &VariationChoices,
) -> QueryResult<Vec<CourseDesignator>> {
    match variation_choices.kind {
        VariationChoicesKind::Combined => Ok(vec![CourseDesignator::new(course_id)]),

        VariationChoicesKind::AllVariations => Ok(get_all_variations(event_db, course_id)?
            .into_iter()
            .map(|vi| CourseDesignator::with_variation(course_id, Some(vi)))
            .collect()),

        VariationChoicesKind::ChosenVariations => {
            let chosen: &[String] = variation_choices.chosen_variations.as_deref().unwrap_or(&[]);
            Ok(get_all_variations(event_db, course_id)?
                .into_iter()
                .filter(|vi| chosen.contains(&vi.code_string))
                .map(|vi| CourseDesignator::with_variation(course_id, Some(vi)))
                .collect())
        }

        VariationChoicesKind::ChosenTeams => {
            let course = event_db.get_course(course_id)?;
            let relay_variations = RelayVariations::new(event_db, course_id, &course.relay_settings)?;

            let mut result = Vec::new();
            for team in variation_choices.first_team..=variation_choices.last_team {
                for leg in 1..=relay_variations.number_of_legs() {
                    result.push(CourseDesignator::with_variation(
                        course_id,
                        Some(relay_variations.get_variation(team, leg)?),
                    ));
                }
            }

            Ok(result)
        }
    }
}

/// Can a variation be added at the course control? (`CanAddVariation`)
pub fn can_add_variation(
    event_db: &EventDB,
    course_designator: &CourseDesignator,
    course_control_id: Id<CourseControl>,
) -> QueryResult<AddVariationResult> {
    // Can't be all controls or score course.
    if course_designator.is_all_controls() {
        return Ok(AddVariationResult::CantAddInAllControls);
    }
    let course_id = course_designator.course_id();
    if event_db.get_course(course_id)?.kind == CourseKind::Score {
        return Ok(AddVariationResult::CantAddInScoreCourse);
    }

    if course_control_id.is_none() {
        return Ok(AddVariationResult::NoControlSelected);
    }

    let course_control = event_db.get_course_control(course_control_id)?;
    let control = event_db.get_control(course_control.control)?;

    if control.kind == ControlPointKind::Finish {
        return Ok(AddVariationResult::CantAddToFinishControl); // Can't add to finish control.
    }

    // Must not be the last control in the course.
    if last_course_control(event_db, course_id, false)? == course_control_id {
        return Ok(AddVariationResult::CantAddToFinishControl);
    }

    // Can't already have a variation there.
    if course_control.split {
        return Ok(AddVariationResult::VariationAlreadyExists);
    }

    Ok(AddVariationResult::OK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_map_util::NoMapProbe;
    use crate::undo::UndoMgr;
    use std::path::Path;

    /// Loads one of the `queryevent` test events (read only).
    fn load(name: &str) -> EventDB {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/corpus-fase2/TestFiles/queryevent").join(name);
        let mut event_db = EventDB::new(UndoMgr::new(10));
        event_db.load(&path.to_string_lossy(), "en-US", &NoMapProbe).unwrap();
        event_db
    }

    /// The sort of .NET orders keys and keeps the insertion order for small lists with equal keys.
    #[test]
    fn dotnet_sort_orders_keys() {
        let mut small: Vec<(i32, char)> = vec![(3, 'a'), (1, 'b'), (3, 'c'), (1, 'd'), (2, 'e')];
        dotnet_sort(&mut small, &mut |a, b| (a.0 - b.0).signum());
        assert_eq!(small.iter().map(|p| p.1).collect::<String>(), "bdeac");

        let mut big: Vec<i32> = (0..200).map(|i| (i * 37) % 101).collect();
        let mut expected = big.clone();
        expected.sort_unstable();
        dotnet_sort(&mut big, &mut |a, b| (a - b).signum());
        assert_eq!(big, expected);
    }

    /// Control code rules and the text of the reasons.
    #[test]
    fn control_codes() {
        assert_eq!(is_legal_control_code(Some("A1")), (true, None));
        assert_eq!(is_legal_control_code(Some("1234")), (false, Some(misc_text::CODE_BAD_LENGTH())));
        assert_eq!(is_legal_control_code(Some("1 2")), (false, Some(misc_text::CODE_CONTAINS_SPACE())));
        assert_eq!(is_legal_control_code(None), (false, Some(misc_text::CODE_BAD_LENGTH())));
        assert_eq!(BAD_UPSIDE_DOWN_NUMBERS.len(), 76);
    }

    /// Variations, designators and part counting on the variations event.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn variations_event() {
        let event_db = load("variations.ppen");
        let mut with_variations = 0;
        for course_id in event_db.all_course_ids() {
            if has_variations(&event_db, course_id).unwrap() {
                with_variations += 1;
                let all = get_all_variations(&event_db, course_id).unwrap();
                assert!(!all.is_empty());
                let designators =
                    get_designators_from_variation_choices(&event_db, course_id, &VariationChoices::default()).unwrap();
                assert_eq!(designators.len(), all.len());
                let mapping = get_variant_code_mapping(&event_db, &CourseDesignator::new(course_id)).unwrap();
                assert!(!mapping.is_empty());
                assert_eq!(count_course_parts(&event_db, &CourseDesignator::new(course_id)).unwrap(), 1);
            }
        }
        assert!(with_variations > 0);
        assert!(any_course_has_variations(&event_db).unwrap());
    }

    /// Controls, legs, loads and print areas on a plain event.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn plain_event() {
        let event_db = load("marymoor5.ppen");
        let courses = sorted_course_ids(&event_db, true).unwrap();
        assert_eq!(courses.len(), count_courses(&event_db));
        for course_id in courses {
            let designator = CourseDesignator::new(course_id);
            let ids = enum_course_control_ids(&event_db, &designator).unwrap();
            let legs = enum_legs(&event_db, &designator).unwrap();
            if event_db.get_course(course_id).unwrap().kind == CourseKind::Normal && !ids.is_empty() {
                assert_eq!(legs.len(), ids.len() - 1);
            }
            let (found, start, end) = get_course_part_bounds(&event_db, &designator).unwrap();
            assert_eq!(found, !ids.is_empty());
            if found {
                assert_eq!((start, end), (ids[0], ids[ids.len() - 1]));
            }
            for id in &ids {
                assert!(is_course_control_in_part(&event_db, &designator, *id).unwrap());
            }
            let area = get_print_area(&event_db, &designator).unwrap();
            assert_eq!(area, event_db.get_course(course_id).unwrap().print_area);
        }
        assert_eq!(
            get_print_area(&event_db, &CourseDesignator::all_controls()).unwrap(),
            event_db.get_event().print_area
        );
        assert!(!next_unused_control_code(&event_db).unwrap().is_empty());
    }

    /// Part counting and part bounds on an event with a map exchange.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn map_exchange_event() {
        let event_db = load("mapexchange1.ppen");
        assert!(any_multipart_courses(&event_db));
        let mut checked = false;
        for course_id in event_db.all_course_ids() {
            if has_any_map_exchanges(&event_db, course_id).unwrap() {
                let parts = count_course_parts(&event_db, &CourseDesignator::new(course_id)).unwrap();
                assert!(parts >= 2);
                for part in 0..parts {
                    let designator = CourseDesignator::with_part(course_id, part);
                    let (found, _, _) = get_course_part_bounds(&event_db, &designator).unwrap();
                    assert!(found);
                    let options = get_part_options(&event_db, &designator).unwrap().unwrap();
                    if part == parts - 1 {
                        assert!(options.show_finish);
                    }
                }
                checked = true;
            }
        }
        assert!(checked);
    }
}
