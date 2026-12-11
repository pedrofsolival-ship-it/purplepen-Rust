//! Course views (`CourseView.cs`): a static snapshot of all or part of a course, with the subsetting for map
//! exchanges, relay variations, the all controls view and so on. It is the basis for the control descriptions
//! and the course drawing.
//!
//! Conventions of the port:
//!
//! - The C# `CourseView` keeps a reference to the event database; here [`CourseView`] borrows it.
//! - Every function that reads the database returns a [`QueryResult`]: the C# lookups throw for ids that are
//!   not present, and the `ApplicationException`s of the C# become [`QueryError::Argument`].
//! - A C# `null` array (`legTo`, `legId`, `legLength`) is an `Option<Vec<_>>`; `int?` is `Option<i32>`.
//! - The course view does not format any number or text that depends on the culture (the only localized text is
//!   the name of the all controls view, which is the neutral English text of [`crate::misc_text`]), so the
//!   functions take no culture parameter. The culture matters only in the code that dumps a view in the tests.
//! - `List.Sort` is reproduced with the introsort of .NET (`dotnet_sort` of [`crate::query_event`]).

use crate::event_db::{
    ControlLabelKind, ControlPoint, ControlPointKind, Course, CourseAppearance, CourseControl, CourseDesignator,
    CourseKind, EventDB, ItemScaling, Leg, Special, SpecialKind, VariationInfo,
};
use crate::geometry::RectangleF;
use crate::misc_text;
use crate::object_store::Id;
use crate::query_event::{self, QueryError, QueryResult, dotnet_sort};
use crate::route_choice;
use crate::util;

/// The kind of a course view (`CourseView.CourseViewKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CourseViewKind {
    /// A normal course (`Normal`).
    Normal,
    /// The view of all controls (`AllControls`).
    AllControls,
    /// A score course (`Score`).
    Score,
    /// All variations of a course with variations (`AllVariations`).
    AllVariations,
}

impl CourseViewKind {
    /// The name of the value, as `ToString()` writes it in C#.
    pub fn name(self) -> &'static str {
        match self {
            CourseViewKind::Normal => "Normal",
            CourseViewKind::AllControls => "AllControls",
            CourseViewKind::Score => "Score",
            CourseViewKind::AllVariations => "AllVariations",
        }
    }
}

/// One control of a course view (`CourseView.ControlView`).
#[derive(Debug, Clone)]
pub struct ControlView {
    /// Ordinal number (number in the description sheet). 0 = start, -1 = not applicable (finish, crossing,
    /// flagged route and so on) (`ordinal`).
    pub ordinal: i32,
    /// Id of the control in the event database (`controlId`).
    pub control_id: Id<ControlPoint>,
    /// Ids of the course controls in the event database; always one, except for all variations
    /// (`courseControlIds`).
    pub course_control_ids: Vec<Id<CourseControl>>,
    /// Indices in the list of the controls that a leg should be drawn to; `None` when there is no leg
    /// (`legTo`). While a view is being built it holds course control ids; they are converted to indices when
    /// the view is finished.
    pub leg_to: Option<Vec<i32>>,
    /// If special leg information exists, the id in the event database, else none (`legId`).
    pub leg_id: Option<Vec<Id<Leg>>>,
    /// The length of each leg, in meters (`legLength`).
    pub leg_length: Option<Vec<f32>>,
    /// If there are multiple legs, the index where they join together again, else -1 (`joinIndex`).
    pub join_index: i32,
    /// If true, hide this control on the map, but not the legs to it (used for map exchanges)
    /// (`hiddenControl`).
    pub hidden_control: bool,
    /// If true, this is a start control after a map exchange or flip (`exchangeStart`).
    pub exchange_start: bool,
}

impl ControlView {
    /// Creates a control view with the C# default values of the fields (`new ControlView()`).
    fn new() -> ControlView {
        ControlView {
            ordinal: 0,
            control_id: Id::none(),
            course_control_ids: Vec::new(),
            leg_to: None,
            leg_id: None,
            leg_length: None,
            join_index: 0,
            hidden_control: false,
            exchange_start: false,
        }
    }
}

/// A description that is being viewed (`CourseView.DescriptionView`).
#[derive(Debug, Clone)]
pub struct DescriptionView {
    /// The special that holds the description (`SpecialId`).
    pub special_id: Id<Special>,
    /// The course the description is viewed for (`CourseDesignator`).
    pub course_designator: CourseDesignator,
}

impl DescriptionView {
    /// Creates a description view (`new DescriptionView(specialId, courseDesignator)`).
    pub fn new(special_id: Id<Special>, course_designator: CourseDesignator) -> DescriptionView {
        DescriptionView { special_id, course_designator }
    }
}

/// The options of a course view (`CourseViewOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CourseViewOptions {
    /// Add the specials that are not descriptions (`showNonDescriptionSpecials`).
    pub show_non_description_specials: bool,
    /// Add the description specials (`showDescriptionSpecials`).
    pub show_description_specials: bool,
    /// Show the control numbers (`showControlNumbers`).
    pub show_control_numbers: bool,
}

impl Default for CourseViewOptions {
    /// All options on, as the field initializers of the C# class.
    fn default() -> Self {
        CourseViewOptions {
            show_non_description_specials: true,
            show_description_specials: true,
            show_control_numbers: true,
        }
    }
}

/// A static view of all or part of a course (`CourseView`). It does not change if the underlying course
/// changes.
#[derive(Debug, Clone)]
pub struct CourseView<'a> {
    /// The event database (`eventDB`).
    event_db: &'a EventDB,
    /// The name of the course, without variations (`courseName`).
    course_name: String,
    /// The designator of the view (`courseDesignator`).
    course_designator: CourseDesignator,
    /// The controls of the view (`controlViews`).
    control_views: Vec<ControlView>,
    /// The specials on this course, without the description blocks (`specialIds`).
    special_ids: Vec<Id<Special>>,
    /// The descriptions of the view (`descriptionViews`).
    description_views: Vec<DescriptionView>,
    /// Extra course controls that are not in the list of control views, for example the finish on the first
    /// part of a multi-part course (`extraCourseControls`).
    extra_course_controls: Vec<Id<CourseControl>>,
    /// The column to put the score into (`scoreColumn`).
    score_column: i32,
    /// The number of normal controls; with all variations, the total number of controls
    /// (`normalControlCount`).
    normal_control_count: i32,
    /// The minimum number of normal controls over all variations (`minNormalControls`).
    min_normal_controls: i32,
    /// The maximum number of normal controls over all variations (`maxNormalControls`).
    max_normal_controls: i32,
    /// The total points (`totalPoints`).
    total_points: f32,
    /// The minimum length of the whole course as measured (`minMeasuredLength`).
    min_measured_length: f32,
    /// The maximum length of the whole course as measured; differs from the minimum only for a view of all
    /// variations (`maxMeasuredLength`).
    max_measured_length: f32,
    /// The minimum total length; differs from the measured length only if the course properties override it
    /// (`minTotalLength`).
    min_total_length: f32,
    /// The maximum total length (`maxTotalLength`).
    max_total_length: f32,
    /// The length of this part only (`partLength`).
    part_length: f32,
    /// The length of this part measured the other way: along the best route choices if the course is measured
    /// along the leg lines, or along the leg lines if it is measured along the route choices.
    alt_part_length: f32,
    /// The minimum length of the whole course measured the other way.
    min_alt_measured_length: f32,
    /// The maximum length of the whole course measured the other way.
    max_alt_measured_length: f32,
    /// Some leg of the course has route choice lines.
    has_route_choices: bool,
    /// The course is measured along the best route choices (option of the course).
    measured_along_route_choices: bool,
    /// The total climb, -1 for the all controls view (`totalClimb`).
    total_climb: f32,
    /// The scale of the map (`mapScale`).
    map_scale: f32,
    /// The scale to print at (`printScale`).
    print_scale: f32,
}

/// The error for the C# `ApplicationException`s and `InvalidOperationException`s of the course views.
fn application_error(message: &str) -> QueryError {
    QueryError::Argument(message.to_string())
}

/// Minimum and maximum of a sequence of floats like `Enumerable.Min` and `Enumerable.Max`; an empty sequence
/// is an error, as `InvalidOperationException` in C#.
fn min_max_f32(values: impl Iterator<Item = f32>) -> QueryResult<(f32, f32)> {
    let mut result: Option<(f32, f32)> = None;
    for v in values {
        result = Some(match result {
            None => (v, v),
            Some((lo, hi)) => (if v < lo { v } else { lo }, if v > hi { v } else { hi }),
        });
    }
    result.ok_or_else(|| application_error("Sequence contains no elements"))
}

/// Minimum and maximum of a sequence of integers (`Enumerable.Min` and `Enumerable.Max`).
fn min_max_i32(values: impl Iterator<Item = i32>) -> QueryResult<(i32, i32)> {
    let mut result: Option<(i32, i32)> = None;
    for v in values {
        result = Some(match result {
            None => (v, v),
            Some((lo, hi)) => (lo.min(v), hi.max(v)),
        });
    }
    result.ok_or_else(|| application_error("Sequence contains no elements"))
}

/// A control view with the keys of the score course sort, read before sorting so that the comparison cannot
/// fail.
#[derive(Clone)]
struct ScoreSortItem {
    /// The control view being sorted.
    view: ControlView,
    /// The kind of its control.
    kind: ControlPointKind,
    /// The points of its first course control.
    points: i32,
    /// The code of its control.
    code: Option<String>,
}

impl<'a> CourseView<'a> {
    // ----------------------------------------------------------------------------------------------------
    // Properties.
    // ----------------------------------------------------------------------------------------------------

    /// The control views (`ControlViews`).
    pub fn control_views(&self) -> &[ControlView] {
        &self.control_views
    }

    /// All the specials on this course, not including description blocks (`SpecialIds`).
    pub fn special_ids(&self) -> &[Id<Special>] {
        &self.special_ids
    }

    /// The descriptions of the view (`DescriptionViews`).
    pub fn description_views(&self) -> &[DescriptionView] {
        &self.description_views
    }

    /// The extra course controls that are not part of the control views (`ExtraCourseControls`).
    pub fn extra_course_controls(&self) -> &[Id<CourseControl>] {
        &self.extra_course_controls
    }

    /// The event database (`EventDB`).
    pub fn event_db(&self) -> &'a EventDB {
        self.event_db
    }

    /// The course designator (`CourseDesignator`).
    pub fn course_designator(&self) -> &CourseDesignator {
        &self.course_designator
    }

    /// The id of the course in the event database; none for an all controls view (`BaseCourseId`).
    pub fn base_course_id(&self) -> Id<Course> {
        self.course_designator.course_id()
    }

    /// The kind of the course view (`Kind`).
    pub fn kind(&self) -> QueryResult<CourseViewKind> {
        if self.course_designator.is_all_controls() {
            return Ok(CourseViewKind::AllControls);
        }
        let course = self.event_db.get_course(self.course_designator.course_id())?;
        match course.kind {
            CourseKind::Score => Ok(CourseViewKind::Score),
            CourseKind::Normal => {
                if !self.course_designator.is_variation()
                    && query_event::has_variations(self.event_db, self.course_designator.course_id())?
                {
                    Ok(CourseViewKind::AllVariations)
                } else {
                    Ok(CourseViewKind::Normal)
                }
            }
        }
    }

    /// The label kind to use (`ControlLabelKind`).
    pub fn control_label_kind(&self) -> QueryResult<ControlLabelKind> {
        if self.course_designator.is_all_controls() {
            Ok(ControlLabelKind::Code)
        } else {
            Ok(self.event_db.get_course(self.course_designator.course_id())?.label_kind)
        }
    }

    /// The name of the course, without variations (`CourseName`).
    pub fn course_name(&self) -> &str {
        &self.course_name
    }

    /// The course name with the variation name, and with "-1", "-2" and so on for a part of a multi-part
    /// course (`CourseFullName`).
    pub fn course_full_name(&self) -> String {
        let mut name_with_variation = self.course_name.clone();

        if let Some(info) = self.variation_of_designator() {
            name_with_variation.push(' ');
            name_with_variation.push_str(&info.name(misc_text::ALL_VARIATIONS()));
        }

        if !self.course_designator.is_all_controls() && !self.course_designator.all_parts() {
            format!("{}-{}", name_with_variation, self.course_designator.part() + 1)
        } else {
            name_with_variation
        }
    }

    /// The course name with "-1", "-2" and so on for a part of a multi-part course (`CourseNameAndPart`).
    pub fn course_name_and_part(&self) -> String {
        if !self.course_designator.is_all_controls() && !self.course_designator.all_parts() {
            format!("{}-{}", self.course_name, self.course_designator.part() + 1)
        } else {
            self.course_name.clone()
        }
    }

    /// The variation code string, empty if the view is not of a variation (`VariationName`).
    pub fn variation_name(&self) -> String {
        match self.variation_of_designator() {
            Some(info) => info.code_string.clone(),
            None => String::new(),
        }
    }

    /// If a variation that is part of a relay team, the team number (`RelayTeam`).
    pub fn relay_team(&self) -> Option<i32> {
        self.variation_of_designator().and_then(|info| info.team)
    }

    /// If a variation that is part of a relay team, the leg number (`RelayLeg`).
    pub fn relay_leg(&self) -> Option<i32> {
        self.variation_of_designator().and_then(|info| info.leg)
    }

    /// The variation info of the designator when it designates a variation (`IsVariation`).
    fn variation_of_designator(&self) -> Option<&VariationInfo> {
        if self.course_designator.is_variation() { self.course_designator.variation_info() } else { None }
    }

    /// The length of all parts of the course; if the user specified a course length, that length. The minimum
    /// and maximum differ only for a view of all variations (`MinTotalLength`).
    pub fn min_total_length(&self) -> f32 {
        self.min_total_length
    }

    /// The maximum of the total length (`MaxTotalLength`).
    pub fn max_total_length(&self) -> f32 {
        self.max_total_length
    }

    /// The length of all parts of the course as calculated, not affected by a length that the user specified;
    /// the minimum for a view of all variations (`MinMeasuredLength`).
    pub fn min_measured_length(&self) -> f32 {
        self.min_measured_length
    }

    /// The maximum of the measured length (`MaxMeasuredLength`).
    pub fn max_measured_length(&self) -> f32 {
        self.max_measured_length
    }

    /// The length of this part only (`PartLength`).
    pub fn part_length(&self) -> f32 {
        self.part_length
    }

    /// Some leg of the course has route choice lines.
    pub fn has_route_choices(&self) -> bool {
        self.has_route_choices
    }

    /// The course length is measured along the best route choice of each leg that has route choice lines.
    pub fn measured_along_route_choices(&self) -> bool {
        self.measured_along_route_choices
    }

    /// The length of this part measured the other way (along the leg lines when the course is measured along the
    /// route choices, and the reverse).
    pub fn alt_part_length(&self) -> f32 {
        self.alt_part_length
    }

    /// The minimum length of the whole course measured the other way.
    pub fn min_alt_measured_length(&self) -> f32 {
        self.min_alt_measured_length
    }

    /// The maximum length of the whole course measured the other way.
    pub fn max_alt_measured_length(&self) -> f32 {
        self.max_alt_measured_length
    }

    /// The total score (`TotalScore`).
    pub fn total_score(&self) -> f32 {
        self.total_points
    }

    /// The total climb, -1 for the all controls view (`TotalClimb`).
    pub fn total_climb(&self) -> f32 {
        self.total_climb
    }

    /// The number of normal controls (`TotalNormalControls`).
    pub fn total_normal_controls(&self) -> i32 {
        self.normal_control_count
    }

    /// With all variations, the minimum number of controls in a variation (`MinNormalControls`).
    pub fn min_normal_controls(&self) -> i32 {
        self.min_normal_controls
    }

    /// With all variations, the maximum number of controls in a variation (`MaxNormalControls`).
    pub fn max_normal_controls(&self) -> i32 {
        self.max_normal_controls
    }

    /// The column to put the score into, -1 if none (`ScoreColumn`).
    pub fn score_column(&self) -> i32 {
        self.score_column
    }

    /// The scale of the map (`MapScale`).
    pub fn map_scale(&self) -> f32 {
        self.map_scale
    }

    /// The scale to print at (`PrintScale`).
    pub fn print_scale(&self) -> f32 {
        self.print_scale
    }

    /// The ratio of the print scale to the map scale; 1 when either is zero, and exactly 1 when the ratio is
    /// within rounding error of 1 (`ScaleRatio`).
    pub fn scale_ratio(&self) -> f32 {
        if self.print_scale == 0.0 || self.map_scale == 0.0 {
            1.0
        } else {
            let mut ratio = self.print_scale / self.map_scale;
            if ratio > 0.99999_f32 && ratio < 1.00001_f32 {
                ratio = 1.0; // In case of rounding errors.
            }
            ratio
        }
    }

    /// The ratio between the course objects and the map size; always 1 if the course objects scale with the
    /// map (`CourseObjRatio`).
    pub fn course_obj_ratio(&self, appearance: &CourseAppearance) -> f32 {
        match appearance.item_scaling {
            ItemScaling::None => self.scale_ratio(),
            ItemScaling::RelativeToMap => 1.0,
            ItemScaling::RelativeTo15000 => 15000.0_f32 / self.map_scale,
        }
    }

    /// The scale that the circle gaps are stored at (`CircleGapScale`).
    pub fn circle_gap_scale(&self, appearance: &CourseAppearance) -> f32 {
        match appearance.item_scaling {
            ItemScaling::None => self.print_scale,
            ItemScaling::RelativeToMap => self.map_scale,
            ItemScaling::RelativeTo15000 => 15000.0,
        }
    }

    // ----------------------------------------------------------------------------------------------------
    // Navigation and bounds.
    // ----------------------------------------------------------------------------------------------------

    /// The index of the next control; for a splitting control, the first one. -1 if there is no next control
    /// (`GetNextControl`). The index must be valid.
    pub fn get_next_control(&self, control_index: usize) -> i32 {
        match self.control_views.get(control_index).and_then(|cv| cv.leg_to.as_ref()) {
            Some(leg_to) if !leg_to.is_empty() => leg_to[0],
            _ => -1,
        }
    }

    /// The index of the previous control; for a joining control, one of the previous controls. -1 if there is
    /// none (`GetPrevControl`).
    pub fn get_prev_control(&self, control_index: usize) -> i32 {
        for i in (0..control_index.min(self.control_views.len())).rev() {
            if let Some(leg_to) = &self.control_views[i].leg_to {
                for &target in leg_to {
                    if i64::from(target) == control_index as i64 {
                        return i as i32;
                    }
                }
            }
        }
        -1
    }

    /// The bounds of the course view, with a 10 mm border around the controls (`GetViewBounds`).
    pub fn get_view_bounds(&self) -> QueryResult<RectangleF> {
        const BORDER: f32 = 10.0; // amount of border around the controls.

        let mut bounds = RectangleF::EMPTY;
        for control_view in &self.control_views {
            if control_view.control_id.is_not_none() {
                let location = self.event_db.get_control(control_view.control_id)?.location;
                let control_bounds =
                    RectangleF::new(location.x - BORDER, location.y - BORDER, BORDER * 2.0, BORDER * 2.0);
                bounds = if bounds.is_empty() { control_bounds } else { RectangleF::union(bounds, control_bounds) };
            }
        }
        Ok(bounds)
    }

    // ----------------------------------------------------------------------------------------------------
    // Construction helpers.
    // ----------------------------------------------------------------------------------------------------

    /// Creates an empty view (the private constructor).
    fn new(event_db: &'a EventDB, course_designator: CourseDesignator) -> CourseView<'a> {
        CourseView {
            event_db,
            course_name: String::new(),
            course_designator,
            control_views: Vec::new(),
            special_ids: Vec::new(),
            description_views: Vec::new(),
            extra_course_controls: Vec::new(),
            score_column: 0,
            normal_control_count: 0,
            min_normal_controls: 0,
            max_normal_controls: 0,
            total_points: 0.0,
            min_measured_length: 0.0,
            max_measured_length: 0.0,
            min_total_length: 0.0,
            max_total_length: 0.0,
            part_length: 0.0,
            alt_part_length: 0.0,
            min_alt_measured_length: 0.0,
            max_alt_measured_length: 0.0,
            has_route_choices: false,
            measured_along_route_choices: false,
            total_climb: 0.0,
            map_scale: 0.0,
            print_scale: 0.0,
        }
    }

    /// Gets the map and print scales (`GetScales`).
    fn get_scales(&mut self) -> QueryResult<()> {
        self.map_scale = self.event_db.get_event().map_scale;
        self.print_scale = query_event::get_print_scale(self.event_db, self.course_designator.course_id())?;
        Ok(())
    }

    /// Converts the course control ids in the `leg_to` arrays to indices into the control view list, and fills
    /// in the leg ids and the leg lengths (`UpdateLegToIndices`).
    fn update_leg_to_indices(&mut self) -> QueryResult<()> {
        let db = self.event_db;
        let count = self.control_views.len();

        for i in 0..count {
            let Some(mut leg_to) = self.control_views[i].leg_to.clone() else {
                continue;
            };

            let mut leg_id: Vec<Id<Leg>> = vec![Id::none(); leg_to.len()];
            let mut leg_length: Vec<f32> = vec![0.0; leg_to.len()];

            for leg_index in 0..leg_to.len() {
                let course_control_id = Id::<CourseControl>::new(leg_to[leg_index]);

                if course_control_id.is_not_none() {
                    let mut found = false;
                    for j in 0..count {
                        if self.control_views[j].course_control_ids.contains(&course_control_id) {
                            leg_to[leg_index] = j as i32;
                            leg_id[leg_index] = query_event::find_leg(
                                db,
                                self.control_views[i].control_id,
                                self.control_views[j].control_id,
                            )?;
                            found = true;
                            break;
                        }
                    }
                    debug_assert!(found); // make sure we found it.
                }

                let target = usize::try_from(leg_to[leg_index])
                    .ok()
                    .filter(|&t| t < count)
                    .ok_or_else(|| application_error("Index was out of range."))?;
                leg_length[leg_index] = query_event::compute_leg_length(
                    db,
                    self.control_views[i].control_id,
                    self.control_views[target].control_id,
                    leg_id[leg_index],
                )?;
            }

            let mut join_index = self.control_views[i].join_index;
            if join_index > 0 {
                let course_control_id = Id::<CourseControl>::new(join_index);
                for j in 0..count {
                    if self.control_views[j].course_control_ids.contains(&course_control_id) {
                        join_index = j as i32;
                        break;
                    }
                }
            } else {
                join_index = -1;
            }

            let control_view = &mut self.control_views[i];
            control_view.leg_to = Some(leg_to);
            control_view.leg_id = Some(leg_id);
            control_view.leg_length = Some(leg_length);
            control_view.join_index = join_index;
        }
        Ok(())
    }

    /// Computes the statistics: total length, total score, number of controls and so on
    /// (`ComputeStatistics`).
    fn compute_statistics(&mut self) -> QueryResult<()> {
        let db = self.event_db;
        self.total_points = 0.0;
        self.normal_control_count = 0;
        self.part_length = 0.0;
        let course = if self.course_designator.is_all_controls() {
            None
        } else {
            Some(db.get_course(self.course_designator.course_id())?)
        };

        self.total_climb = match &course {
            None => -1.0,
            Some(c) => c.climb,
        };
        self.measured_along_route_choices = course.as_ref().is_some_and(|c| c.route_choice_length);
        self.has_route_choices = false;
        let mut straight_length = 0.0_f32;
        let mut route_length = 0.0_f32;

        for i in 0..self.control_views.len() {
            let control_view = &self.control_views[i];

            if control_view.control_id.is_not_none() {
                let control = db.get_control(control_view.control_id)?;
                if control.kind == ControlPointKind::Normal {
                    self.normal_control_count += 1;
                }
            }

            if control_view.course_control_ids[0].is_not_none() {
                let control = db.get_control(control_view.control_id)?;
                let course_control = db.get_course_control(control_view.course_control_ids[0])?;
                if control.kind == ControlPointKind::Normal && course_control.points > 0 {
                    self.total_points += course_control.points as f32;
                }
            }

            // Always use the first leg for split controls.
            if let Some(leg_to) = &control_view.leg_to
                && !leg_to.is_empty()
                && let Some(leg_length) = &control_view.leg_length
            {
                straight_length += leg_length[0];
                let best = match usize::try_from(leg_to[0]).ok().and_then(|t| self.control_views.get(t)) {
                    Some(to) if control_view.control_id.is_not_none() && to.control_id.is_not_none() => {
                        route_choice::best_route_length(db, control_view.control_id, to.control_id)?
                    }
                    _ => None,
                };
                if best.is_some() {
                    self.has_route_choices = true;
                }
                route_length += best.unwrap_or(leg_length[0]);
            }
        }

        if self.measured_along_route_choices {
            self.part_length = route_length;
            self.alt_part_length = straight_length;
        } else {
            self.part_length = straight_length;
            self.alt_part_length = route_length;
        }

        let course_id = self.course_designator.course_id();
        let has_variations = query_event::has_variations(db, course_id)?;

        // Get the total length from another course view, if this is just a partial course.
        if self.course_designator.is_all_controls() {
            self.min_measured_length = self.part_length;
            self.max_measured_length = self.part_length;
            self.min_alt_measured_length = self.alt_part_length;
            self.max_alt_measured_length = self.alt_part_length;
        } else if !self.course_designator.is_variation() && has_variations {
            // All variations. Get range from every variation.
            debug_assert!(self.course_designator.all_parts());
            let all_variations = self.all_course_variations(course_id)?;
            let (lo, _) = min_max_f32(all_variations.iter().map(|v| v.min_measured_length))?;
            let (_, hi) = min_max_f32(all_variations.iter().map(|v| v.max_measured_length))?;
            self.min_measured_length = lo;
            self.max_measured_length = hi;
            self.part_length = hi;
            let (alt_lo, _) = min_max_f32(all_variations.iter().map(|v| v.min_alt_measured_length))?;
            let (_, alt_hi) = min_max_f32(all_variations.iter().map(|v| v.max_alt_measured_length))?;
            self.min_alt_measured_length = alt_lo;
            self.max_alt_measured_length = alt_hi;
            self.alt_part_length = alt_hi;
            self.has_route_choices = all_variations.iter().any(|v| v.has_route_choices);
        } else if self.course_designator.all_parts() {
            self.min_measured_length = self.part_length;
            self.max_measured_length = self.part_length;
            self.min_alt_measured_length = self.alt_part_length;
            self.max_alt_measured_length = self.alt_part_length;
        } else {
            let view_entire_course = CourseView::create_course_view(
                db,
                &self.course_designator.with_all_parts(),
                &CourseViewOptions::default(),
            )?;
            self.min_measured_length = view_entire_course.min_measured_length;
            self.max_measured_length = view_entire_course.max_measured_length;
            self.min_alt_measured_length = view_entire_course.min_alt_measured_length;
            self.max_alt_measured_length = view_entire_course.max_alt_measured_length;
            self.has_route_choices |= view_entire_course.has_route_choices;
        }

        match course.as_ref().and_then(|c| c.override_course_length) {
            Some(length) => {
                self.min_total_length = length;
                self.max_total_length = length;
            }
            None => {
                self.min_total_length = self.min_measured_length;
                self.max_total_length = self.max_measured_length;
            }
        }

        if !self.course_designator.is_variation() && has_variations {
            let all_variations = self.all_course_variations(course_id)?;
            let (lo, hi) = min_max_i32(all_variations.iter().map(|v| v.normal_control_count))?;
            self.min_normal_controls = lo;
            self.max_normal_controls = hi;
        } else {
            self.min_normal_controls = self.normal_control_count;
            self.max_normal_controls = self.normal_control_count;
        }
        Ok(())
    }

    /// Creates the course view of every variation of a course (`AllCourseVariations`).
    fn all_course_variations(&self, course_id: Id<Course>) -> QueryResult<Vec<CourseView<'a>>> {
        let mut result = Vec::new();
        for variation_info in query_event::get_all_variations(self.event_db, course_id)? {
            let designator = CourseDesignator::with_variation(course_id, Some(variation_info));
            result.push(CourseView::create_course_view(self.event_db, &designator, &CourseViewOptions::default())?);
        }
        Ok(result)
    }

    /// Finishes the course view (`Finish`).
    fn finish(&mut self) -> QueryResult<()> {
        self.get_scales()?;
        self.update_leg_to_indices()?;
        self.compute_statistics()
    }

    /// Adds the appropriate specials for the given course to the course view (`AddSpecials`).
    fn add_specials(&mut self, course_designator: &CourseDesignator, options: &CourseViewOptions) -> QueryResult<()> {
        for special_id in self.event_db.all_special_ids() {
            let special_kind = self.event_db.get_special(special_id)?.kind;

            if Self::should_add_special(special_kind, options)
                && query_event::course_contains_special(self.event_db, course_designator, special_id)?
            {
                if special_kind == SpecialKind::Descriptions {
                    // Descriptions can be associated with all parts of a multi-part course. When a description
                    // has "all parts", it appears on each individual part as well as on all parts together.
                    self.description_views.push(DescriptionView::new(special_id, course_designator.clone()));
                } else {
                    self.special_ids.push(special_id);
                }
            }
        }
        Ok(())
    }

    /// Should the given kind of special be added (`ShouldAddSpecial`)?
    fn should_add_special(kind: SpecialKind, options: &CourseViewOptions) -> bool {
        if kind == SpecialKind::Descriptions {
            options.show_description_specials
        } else {
            options.show_non_description_specials
        }
    }

    // ----------------------------------------------------------------------------------------------------
    // Static methods that create a course view.
    // ----------------------------------------------------------------------------------------------------

    /// Creates a normal course view: the standard view in order, from the start control to the finish control.
    /// The course designator must not be all controls (`CreateCourseView`).
    pub fn create_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
        options: &CourseViewOptions,
    ) -> QueryResult<CourseView<'a>> {
        debug_assert!(!course_designator.is_all_controls());

        let course = event_db.get_course(course_designator.course_id())?;
        let mut course_view = match course.kind {
            CourseKind::Score => Self::create_score_course_view(event_db, course_designator)?,
            CourseKind::Normal => {
                if query_event::has_variations(event_db, course_designator.course_id())?
                    && !course_designator.is_variation()
                {
                    Self::create_all_variations_course_view(event_db, course_designator)?
                } else {
                    Self::create_standard_course_view(event_db, course_designator)?
                }
            }
        };

        course_view.add_specials(course_designator, options)?;
        Ok(course_view)
    }

    /// Creates the all controls view: all controls, sorted (`CreateAllControlsView`).
    fn create_all_controls_view(event_db: &'a EventDB) -> QueryResult<CourseView<'a>> {
        Self::create_filtered_all_controls_view(
            event_db,
            None,
            ControlPointKind::None,
            &CourseViewOptions {
                show_non_description_specials: true,
                show_description_specials: true,
                ..Default::default()
            },
        )
    }

    /// Creates a filtered all controls view: the controls of the control collection, but only some of them.
    /// `excluded_courses` lists courses whose controls are excluded; `kind_filter`, if not
    /// [`ControlPointKind::None`], limits the controls to that kind (`CreateFilteredAllControlsView`).
    pub fn create_filtered_all_controls_view(
        event_db: &'a EventDB,
        excluded_courses: Option<&[CourseDesignator]>,
        kind_filter: ControlPointKind,
        options: &CourseViewOptions,
    ) -> QueryResult<CourseView<'a>> {
        let mut course_view = CourseView::new(event_db, CourseDesignator::all_controls());

        course_view.course_name = misc_text::ALL_CONTROLS().to_string();
        course_view.score_column = -1;

        // Add every control to the course view, subject to the filters.
        'controls: for control_id in event_db.all_control_point_ids() {
            let control = event_db.get_control(control_id)?;

            // Check if the control is filtered out.
            if let Some(excluded) = excluded_courses {
                for excluded_course_designator in excluded {
                    if query_event::course_uses_control(event_db, excluded_course_designator, control_id)? {
                        continue 'controls;
                    }
                }
            }

            if kind_filter != ControlPointKind::None && control.kind != kind_filter {
                continue 'controls;
            }

            // We are going to include this control in the collection.
            let mut control_view = ControlView::new();
            control_view.course_control_ids = vec![Id::none()];
            control_view.control_id = control_id;
            // All controls doesn't have ordinals.
            control_view.ordinal = -1;
            control_view.join_index = -1;
            course_view.control_views.push(control_view);
        }

        // Sort the control views: first by kind, then by code. The ids are all present, so the comparison
        // cannot fail; a failure would count as equal.
        dotnet_sort(&mut course_view.control_views, &mut |view1, view2| {
            query_event::compare_control_ids(event_db, view1.control_id, view2.control_id).unwrap_or(0)
        });

        course_view.finish()?;

        // Add specials only if in all courses or the all controls course specifically.
        let all_controls = CourseDesignator::all_controls();
        for special_id in event_db.all_special_ids() {
            let special = event_db.get_special(special_id)?;

            if special.kind == SpecialKind::Descriptions {
                if options.show_description_specials
                    && query_event::course_contains_special(event_db, &all_controls, special_id)?
                {
                    course_view.description_views.push(DescriptionView::new(special_id, all_controls.clone()));
                }
            } else if options.show_non_description_specials
                && query_event::course_contains_special(event_db, &all_controls, special_id)?
            {
                course_view.special_ids.push(special_id);
            }
        }

        Ok(course_view)
    }

    /// Creates a course view for normal viewing (`CreateViewingCourseView`).
    pub fn create_viewing_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
    ) -> QueryResult<CourseView<'a>> {
        if course_designator.is_all_controls() {
            Self::create_all_controls_view(event_db)
        } else {
            Self::create_course_view(
                event_db,
                course_designator,
                &CourseViewOptions {
                    show_non_description_specials: true,
                    show_description_specials: true,
                    ..Default::default()
                },
            )
        }
    }

    /// Creates the course view for printing and OCAD export; for all controls, the all controls view for
    /// printing (`CreatePrintingCourseView`).
    pub fn create_printing_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
    ) -> QueryResult<CourseView<'a>> {
        let options = CourseViewOptions {
            show_non_description_specials: true,
            show_description_specials: true,
            ..Default::default()
        };
        Self::create_with_options(event_db, course_designator, &options)
    }

    /// Creates the course view for positioning the print area (`CreatePositioningCourseView`).
    pub fn create_positioning_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
    ) -> QueryResult<CourseView<'a>> {
        let options = CourseViewOptions {
            show_non_description_specials: false,
            show_description_specials: true,
            ..Default::default()
        };
        Self::create_with_options(event_db, course_designator, &options)
    }

    /// Creates the course view for positioning the print area for just the controls
    /// (`CreateControlsOnlyPositioningCourseView`).
    pub fn create_controls_only_positioning_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
    ) -> QueryResult<CourseView<'a>> {
        let options = CourseViewOptions {
            show_non_description_specials: false,
            show_description_specials: false,
            ..Default::default()
        };
        Self::create_with_options(event_db, course_designator, &options)
    }

    /// The common tail of the printing and positioning views: the unfiltered all controls view for all
    /// controls, else the course view.
    fn create_with_options(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
        options: &CourseViewOptions,
    ) -> QueryResult<CourseView<'a>> {
        if course_designator.is_all_controls() {
            Self::create_filtered_all_controls_view(event_db, None, ControlPointKind::None, options)
        } else {
            Self::create_course_view(event_db, course_designator, options)
        }
    }

    /// Creates the standard view onto a regular course, or a single variation of a variation course
    /// (`CreateStandardCourseView`).
    fn create_standard_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
    ) -> QueryResult<CourseView<'a>> {
        let course = event_db.get_course(course_designator.course_id())?;

        if query_event::has_variations(event_db, course_designator.course_id())?
            && course_designator.variation_info().is_none()
        {
            return Err(application_error("Cannot create course view without specifying which variation"));
        }

        let mut course_view = CourseView::new(event_db, course_designator.clone());

        course_view.course_name = course.name.clone();
        course_view.score_column = -1;

        let mut ordinal = course.first_control_ordinal;

        // To get the ordinals correct, we get the course control ids for all parts.
        let course_controls = query_event::enum_course_control_ids(event_db, &course_designator.with_all_parts())?;
        let mut index = 0usize;

        // Get the sub-part of the course. `first_course_control` is the first control to process,
        // `last_course_control` is the last one to process, or none to process to the end of the course.
        let (first_course_control, last_course_control): (Id<CourseControl>, Id<CourseControl>) =
            if course_designator.all_parts() {
                (course_controls.first().copied().unwrap_or_else(Id::none), Id::none())
            } else {
                let (_, first, last) = query_event::get_course_part_bounds(event_db, course_designator)?;
                (first, last)
            };

        // Increase the ordinal value for each normal control before the first one we're considering.
        while index < course_controls.len() && course_controls[index] != first_course_control {
            let course_control = event_db.get_course_control(course_controls[index])?;
            let control = event_db.get_control(course_control.control)?;
            if control.kind == ControlPointKind::Normal {
                ordinal += 1;
            }
            index += 1;
        }

        while index < course_controls.len() {
            let course_control_id = course_controls[index];

            let mut control_view = ControlView::new();
            let course_control = event_db.get_course_control(course_control_id)?;
            let control = event_db.get_control(course_control.control)?;

            control_view.course_control_ids = vec![course_control_id];
            control_view.control_id = course_control.control;

            // Set the ordinal number.
            if control.kind == ControlPointKind::Normal {
                control_view.ordinal = ordinal;
                ordinal += 1;
            } else if control.kind == ControlPointKind::Start || control.kind == ControlPointKind::MapExchange {
                control_view.ordinal = 0;
            } else {
                control_view.ordinal = -1;
            }

            control_view.join_index = -1;

            // Don't show the map exchange for the next part at the end of this part.
            if course_control_id == last_course_control
                && !course_designator.all_parts()
                && control.kind == ControlPointKind::MapExchange
            {
                control_view.hidden_control = true;
            }

            // Make the exchanges at control be viewed as exchange starts.
            if course_control.exchange && course_control_id != last_course_control {
                control_view.exchange_start = true;
            }

            // Set the leg_to array with the next course control id. This is later updated to the indices.
            if index + 1 < course_controls.len() && course_control_id != last_course_control {
                control_view.leg_to = Some(vec![course_controls[index + 1].id]);
            }

            course_view.control_views.push(control_view);

            if course_control_id == last_course_control {
                break;
            }
            index += 1;
        }

        // If this is a part that should also have the finish on it, and it isn't the last part, then add the
        // finish.
        if course_designator.is_not_all_controls()
            && !course_designator.all_parts()
            && course_designator.part() != query_event::count_course_parts(event_db, course_designator)? - 1
            && query_event::get_part_options(event_db, course_designator)?.is_some_and(|p| p.show_finish)
            && query_event::has_finish_control(event_db, course_designator.course_id())?
        {
            course_view.extra_course_controls.push(query_event::last_course_control(
                event_db,
                course_designator.course_id(),
                false,
            )?);
        }

        course_view.finish()?;
        Ok(course_view)
    }

    /// Creates the view of all variations of a course with variations. It cannot be a single part of a
    /// multi-part course and has no ordinals (`CreateAllVariationsCourseView`).
    fn create_all_variations_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
    ) -> QueryResult<CourseView<'a>> {
        let course = event_db.get_course(course_designator.course_id())?;

        if !course_designator.all_parts() {
            return Err(application_error("Cannot create all variations of a single part"));
        }

        let mut course_view = CourseView::new(event_db, course_designator.clone());

        course_view.course_name = course.name.clone();
        course_view.score_column = -1;

        let course_controls = query_event::enum_course_control_ids(event_db, course_designator)?;

        for &course_control_id in &course_controls {
            let course_control = event_db.get_course_control(course_control_id)?;

            // We add each split control only once, even though it has multiple variations. Check to see if we
            // have already handled it.
            let already_handled = course_control.split
                && course_view.control_views.iter().any(|cv| cv.course_control_ids.contains(&course_control_id));

            if !already_handled {
                let mut control_view = ControlView::new();

                control_view.control_id = course_control.control;

                // All variations does not include an ordinal.
                control_view.ordinal = -1;

                // Set all course control ids associated with a split control, or a single one for a non-split
                // control. Set the leg_to array with the next course control id(s). This is later updated to
                // the indices.
                if course_control.split {
                    control_view.course_control_ids =
                        query_event::all_variations_of_course_control(event_db, course_control_id)?;
                    if course_control.next_course_control.is_not_none() {
                        let mut leg_to = Vec::with_capacity(control_view.course_control_ids.len());
                        for &id in &control_view.course_control_ids {
                            leg_to.push(event_db.get_course_control(id)?.next_course_control.id);
                        }
                        control_view.leg_to = Some(leg_to);
                    }
                    control_view.join_index =
                        if course_control.loop_ { course_control_id.id } else { course_control.split_end.id };
                } else {
                    control_view.course_control_ids = vec![course_control_id];
                    if course_control.next_course_control.is_not_none() {
                        control_view.leg_to = Some(vec![course_control.next_course_control.id]);
                    }
                    control_view.join_index = -1;
                }

                if course_control.exchange {
                    control_view.exchange_start = true;
                }

                course_view.control_views.push(control_view);
            }
        }

        course_view.finish()?;
        Ok(course_view)
    }

    /// Creates the normal view onto a score course (`CreateScoreCourseView`).
    fn create_score_course_view(
        event_db: &'a EventDB,
        course_designator: &CourseDesignator,
    ) -> QueryResult<CourseView<'a>> {
        let course = event_db.get_course(course_designator.course_id())?;
        let mut course_view = CourseView::new(event_db, course_designator.clone());

        course_view.course_name = course.name.clone();
        course_view.score_column = course.score_column;

        let mut course_control_id = course.first_course_control;

        let show_ordinals = course_view.score_column != 0
            && matches!(
                course.label_kind,
                ControlLabelKind::Sequence | ControlLabelKind::SequenceAndCode | ControlLabelKind::SequenceAndScore
            );

        while course_control_id.is_not_none() {
            let mut control_view = ControlView::new();
            let course_control = event_db.get_course_control(course_control_id)?;

            control_view.course_control_ids = vec![course_control_id];
            control_view.control_id = course_control.control;

            // Ordinals are assigned after sorting.
            control_view.ordinal = -1;
            control_view.join_index = -1;

            // Move to the next control.
            course_view.control_views.push(control_view);
            course_control_id = course_control.next_course_control;
        }

        // Sort the control views: first by kind, then by score, then by code.
        let mut items = Vec::with_capacity(course_view.control_views.len());
        for view in std::mem::take(&mut course_view.control_views) {
            let control = event_db.get_control(view.control_id)?;
            let course_control = event_db.get_course_control(view.course_control_ids[0])?;
            items.push(ScoreSortItem {
                kind: control.kind,
                points: course_control.points,
                code: control.code.clone(),
                view,
            });
        }

        dotnet_sort(&mut items, &mut |item1, item2| {
            if item1.kind < item2.kind {
                return -1;
            } else if item1.kind > item2.kind {
                return 1;
            }

            if item1.points != item2.points {
                return item1.points.cmp(&item2.points) as i32;
            }
            let result = util::compare_codes(item1.code.as_deref(), item2.code.as_deref());
            if result != 0 {
                return result;
            }

            item1.view.control_id.id.cmp(&item2.view.control_id.id) as i32
        });
        course_view.control_views = items.into_iter().map(|item| item.view).collect();

        // Assign ordinals, if applicable.
        if show_ordinals {
            let mut ordinal = course.first_control_ordinal;
            for control_view in &mut course_view.control_views {
                if event_db.get_control(control_view.control_id)?.kind == ControlPointKind::Normal {
                    control_view.ordinal = ordinal;
                    ordinal += 1;
                }
            }
        }

        // Add the leg from the map issue point to the start, if both exist.
        if course_view.control_views.len() >= 2
            && event_db.get_control(course_view.control_views[0].control_id)?.kind == ControlPointKind::MapIssue
            && event_db.get_control(course_view.control_views[1].control_id)?.kind == ControlPointKind::Start
        {
            let target = course_view.control_views[1].course_control_ids[0].id;
            course_view.control_views[0].leg_to = Some(vec![target]);
        }

        course_view.finish()?;
        Ok(course_view)
    }
}
