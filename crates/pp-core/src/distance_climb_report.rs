//! The distance and climb report of a course (`DistanceClimbReport.cs`): the distance and climb of each leg,
//! measured along its best route option, and the totals.
//!
//! Conventions of the port:
//!
//! - The report borrows nothing: it owns its legs. The climb source is an optional `&dyn IClimbSource`
//!   (see [`crate::climb_source`]); the C# `null` is `None`.
//! - The C# `Create` overloads are [`DistanceClimbReport::create`] (no climb source) and
//!   [`DistanceClimbReport::create_with_climb_source`].
//! - A C# `null` course view cannot be passed: the functions take a reference.
//! - `CreateViewerCourses` returns the `PurplePen.Terrain.Export` types of the terrain library. `pp-core` does
//!   not depend on `pp-terrain`, so the three small data types ([`ViewerClimbKind`], [`ViewerLeg`],
//!   [`ViewerCourse`]) are defined here with the same fields; the application maps them to the terrain export.
//! - No number is formatted with the culture here, except the ordinal of a control in a label, which is an
//!   integer written without a group separator.

use crate::climb_source::IClimbSource;
use crate::course_view::{ControlView, CourseView, CourseViewKind};
use crate::event_db::{ControlPoint, ControlPointKind, CourseControl, CourseDesignator, CourseKind, EventDB, LegRoute};
use crate::geometry::PointF;
use crate::object_store::Id;
use crate::query_event::{self, QueryResult};

/// Where a climb value comes from (`ClimbOrigin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClimbOrigin {
    /// There is no climb value: nothing was entered and it could not be computed (`None`).
    #[default]
    None,
    /// Entered by hand by the course setter (`Manual`).
    Manual,
    /// Computed from the terrain model of the map (`Computed`).
    Computed,
}

/// One alternative route of a leg, as measured (`LegRouteMeasure`).
#[derive(Debug, Clone, PartialEq)]
pub struct LegRouteMeasure {
    /// Index of the route in the leg's route array (`RouteIndex`).
    pub route_index: i32,
    /// Length of the route, in meters (`Length`).
    pub length: f32,
    /// Climb along the route, in meters: entered by hand or computed (`Climb`).
    pub climb: f32,
    /// Where the climb comes from (`ClimbOrigin`).
    pub climb_origin: ClimbOrigin,
    /// Estimated uncertainty of a computed climb, in meters; 0 otherwise (`ClimbUncertainty`).
    pub climb_uncertainty: f32,
    /// True if this is the shortest route of its leg (`IsBest`).
    pub is_best: bool,
    /// The full path of the route (start control center, vertices, end control center), in map mm (`Path`).
    pub path: Vec<PointF>,
}

impl LegRouteMeasure {
    /// Creates a route measure with a climb entered by hand (`new LegRouteMeasure(routeIndex, length, climb,
    /// isBest, path)`).
    pub fn new(route_index: i32, length: f32, climb: f32, is_best: bool, path: Vec<PointF>) -> LegRouteMeasure {
        LegRouteMeasure::with_origin(route_index, length, climb, ClimbOrigin::Manual, 0.0, is_best, path)
    }

    /// Creates a route measure, stating where the climb comes from (the long C# constructor).
    pub fn with_origin(
        route_index: i32,
        length: f32,
        climb: f32,
        climb_origin: ClimbOrigin,
        climb_uncertainty: f32,
        is_best: bool,
        path: Vec<PointF>,
    ) -> LegRouteMeasure {
        LegRouteMeasure { route_index, length, climb, climb_origin, climb_uncertainty, is_best, path }
    }
}

/// One leg of a course, measured along its best route option (`LegDistanceMeasure`).
#[derive(Debug, Clone, PartialEq)]
pub struct LegDistanceMeasure {
    /// Start control of the leg (`ControlId1`).
    pub control_id1: Id<ControlPoint>,
    /// End control of the leg (`ControlId2`).
    pub control_id2: Id<ControlPoint>,
    /// Course control at the start of the leg, used to select the leg (`CourseControlId1`).
    pub course_control_id1: Id<CourseControl>,
    /// Course control at the end of the leg, used to select the leg (`CourseControlId2`).
    pub course_control_id2: Id<CourseControl>,
    /// Kind of the start control (`Kind1`).
    pub kind1: ControlPointKind,
    /// Kind of the end control (`Kind2`).
    pub kind2: ControlPointKind,
    /// Label of the start control: its number on the course and code, or empty for start and finish
    /// (`Label1`).
    pub label1: String,
    /// Label of the end control (`Label2`).
    pub label2: String,
    /// The alternative routes of the leg, in drawing order (`Routes`).
    pub routes: Vec<LegRouteMeasure>,
    /// Length of the leg as measured without routes (straight line or along bends), in meters
    /// (`StandardLength`).
    pub standard_length: f32,
    /// Distance of the leg: the best route if there is one, otherwise the standard length (`Distance`).
    pub distance: f32,
    /// Climb of the leg: the climb of the best route, or the climb computed along the leg line without routes
    /// (`Climb`).
    pub climb: f32,
    /// Where the climb of the leg comes from (`ClimbOrigin`).
    pub climb_origin: ClimbOrigin,
    /// Estimated uncertainty of a computed climb, in meters; 0 otherwise (`ClimbUncertainty`).
    pub climb_uncertainty: f32,
    /// True if the leg counts in the course totals; for forks, only the first branch counts
    /// (`CountsInTotal`).
    pub counts_in_total: bool,
}

impl LegDistanceMeasure {
    /// True if the course setter drew at least one route on this leg (`HasRoutes`).
    pub fn has_routes(&self) -> bool {
        !self.routes.is_empty()
    }

    /// Creates a leg measure. The last three parameters are the C# optional parameters `standardClimb`,
    /// `standardClimbOrigin` and `standardClimbUncertainty` (defaults 0, [`ClimbOrigin::None`] and 0).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        course_control_id1: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        kind1: ControlPointKind,
        kind2: ControlPointKind,
        label1: String,
        label2: String,
        routes: Vec<LegRouteMeasure>,
        standard_length: f32,
        counts_in_total: bool,
        standard_climb: f32,
        standard_climb_origin: ClimbOrigin,
        standard_climb_uncertainty: f32,
    ) -> LegDistanceMeasure {
        let mut distance = standard_length;
        let mut climb = standard_climb;
        let mut climb_origin = standard_climb_origin;
        let mut climb_uncertainty = standard_climb_uncertainty;
        for route in &routes {
            if route.is_best {
                distance = route.length;
                climb = route.climb;
                climb_origin = route.climb_origin;
                climb_uncertainty = route.climb_uncertainty;
            }
        }

        LegDistanceMeasure {
            control_id1,
            control_id2,
            course_control_id1,
            course_control_id2,
            kind1,
            kind2,
            label1,
            label2,
            routes,
            standard_length,
            distance,
            climb,
            climb_origin,
            climb_uncertainty,
            counts_in_total,
        }
    }
}

/// Where the climb of a leg shown in the viewer comes from (`ViewerClimbKind` of the terrain export).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewerClimbKind {
    /// There is no climb value (`None`).
    None,
    /// Entered by hand by the course setter (`Manual`).
    Manual,
    /// Computed from the terrain model (`Computed`).
    Computed,
}

/// One leg of a course, as shown in the viewer (`ViewerLeg` of the terrain export).
#[derive(Debug, Clone, PartialEq)]
pub struct ViewerLeg {
    /// Label of the start of the leg (`StartLabel`).
    pub start_label: String,
    /// Label of the end of the leg (`EndLabel`).
    pub end_label: String,
    /// Distance of the leg, in meters (`Distance`).
    pub distance: f64,
    /// Positive climb of the leg, in meters (`Climb`).
    pub climb: f64,
    /// Where the climb comes from (`ClimbKind`).
    pub climb_kind: ViewerClimbKind,
    /// Estimated uncertainty of a computed climb, in meters; 0 otherwise (`ClimbUncertainty`).
    pub climb_uncertainty: f64,
    /// True if the leg counts in the course totals (`CountsInTotal`).
    pub counts_in_total: bool,
    /// True if the path is the best route option; false if it is the leg line (`AlongRoute`).
    pub along_route: bool,
    /// The path the leg is measured along, in mm on the map, Y up (`Path`).
    pub path: Vec<PointF>,
}

/// One course, as shown in the viewer (`ViewerCourse` of the terrain export).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewerCourse {
    /// Name of the course (`Name`).
    pub name: String,
    /// The legs, in course order (`Legs`).
    pub legs: Vec<ViewerLeg>,
    /// Total distance of the legs that count, in meters (`TotalDistance`).
    pub total_distance: f64,
    /// Total positive climb of the legs that count, in meters (`TotalClimb`).
    pub total_climb: f64,
    /// Estimated uncertainty of the computed part of the total climb, in meters (`TotalClimbUncertainty`).
    pub total_climb_uncertainty: f64,
}

/// The distance and climb of a course, measured along the best route options (`DistanceClimbReport`).
#[derive(Debug, Clone, Default)]
pub struct DistanceClimbReport {
    /// The legs of the course, in course order; the map issue leg is excluded (`Legs`).
    pub legs: Vec<LegDistanceMeasure>,
    /// The leg from the map issue point to the start, measured along the purple line; `None` if there is none
    /// (`MapIssueLeg`).
    pub map_issue_leg: Option<LegDistanceMeasure>,
    /// Total distance of the legs that count, in meters; the map issue leg is excluded (`TotalDistance`).
    pub total_distance: f32,
    /// Total climb of the legs that count, in meters (`TotalClimb`).
    pub total_climb: f32,
    /// Estimated uncertainty of the computed part of the total climb, in meters (`TotalClimbUncertainty`).
    pub total_climb_uncertainty: f32,
    /// Number of counted legs whose climb was computed from the terrain model (`LegsWithComputedClimb`).
    pub legs_with_computed_climb: i32,
    /// Number of counted legs without any climb value (`LegsWithoutClimb`).
    pub legs_without_climb: i32,
    /// Number of counted legs that have no routes drawn (`LegsWithoutRoutes`).
    pub legs_without_routes: i32,
}

impl DistanceClimbReport {
    /// Measures a course view along the best route options, without a terrain model (`Create(eventDB,
    /// courseView)`). The report has no legs for score courses and the all controls view.
    pub fn create(event_db: &EventDB, course_view: &CourseView<'_>) -> QueryResult<DistanceClimbReport> {
        DistanceClimbReport::create_with_climb_source(event_db, course_view, None)
    }

    /// Measures a course view along the best route options, computing the climb that was not entered by hand
    /// (`Create(eventDB, courseView, climbSource)`). `climb_source` measures the climb along a path, or is
    /// `None` if there is no terrain model.
    pub fn create_with_climb_source(
        event_db: &EventDB,
        course_view: &CourseView<'_>,
        climb_source: Option<&dyn IClimbSource>,
    ) -> QueryResult<DistanceClimbReport> {
        let mut report = DistanceClimbReport::default();
        let kind = course_view.kind()?;
        if kind == CourseViewKind::AllControls || kind == CourseViewKind::Score {
            return Ok(report);
        }

        let mut variance_sum = 0.0_f64; // the uncertainties of the legs are combined as independent
        let control_views = course_view.control_views();
        for from in control_views {
            let Some(leg_to) = &from.leg_to else {
                continue;
            };
            if from.control_id.is_none() {
                continue;
            }
            let Some(leg_length) = &from.leg_length else {
                continue;
            };

            for (leg_index, &to_index) in leg_to.iter().enumerate() {
                let Some(to) = usize::try_from(to_index).ok().and_then(|t| control_views.get(t)) else {
                    continue;
                };
                if to.control_id.is_none() {
                    continue;
                }

                let leg = measure_leg(event_db, from, to, leg_length[leg_index], leg_index == 0, climb_source)?;

                if leg.kind1 == ControlPointKind::MapIssue {
                    // The marked route to the start is reported apart, measured along the purple line.
                    report.map_issue_leg = Some(leg);
                    continue;
                }

                if leg.counts_in_total {
                    report.total_distance += leg.distance;
                    report.total_climb += leg.climb;
                    if leg.climb_origin == ClimbOrigin::Computed {
                        report.legs_with_computed_climb += 1;
                        // The C# squares the float uncertainty in single precision, then widens it.
                        variance_sum += f64::from(leg.climb_uncertainty * leg.climb_uncertainty);
                    } else if leg.climb_origin == ClimbOrigin::None {
                        report.legs_without_climb += 1;
                    }
                    if !leg.has_routes() {
                        report.legs_without_routes += 1;
                    }
                }
                report.legs.push(leg);
            }
        }

        report.total_climb_uncertainty = variance_sum.sqrt() as f32;
        Ok(report)
    }

    /// Measures every course of the event that has legs (score courses have none), as in the Distance and
    /// Climb tab, for the 3D terrain viewer. Each leg comes with the path its climb is measured along: its best
    /// route option, or the leg line when no route was drawn. Returns the courses in the order of the course
    /// tabs (`CreateViewerCourses`).
    pub fn create_viewer_courses(
        event_db: &EventDB,
        climb_source: Option<&dyn IClimbSource>,
    ) -> QueryResult<Vec<ViewerCourse>> {
        let mut courses = Vec::new();

        for course_id in query_event::sorted_course_ids(event_db, false)? {
            let course = event_db.get_course(course_id)?;
            if course.kind == CourseKind::Score {
                continue;
            }

            let course_view = CourseView::create_viewing_course_view(event_db, &CourseDesignator::new(course_id))?;
            let report = DistanceClimbReport::create_with_climb_source(event_db, &course_view, climb_source)?;
            if report.legs.is_empty() {
                continue;
            }

            let mut viewer_course = ViewerCourse {
                name: course.name.clone(),
                legs: Vec::new(),
                total_distance: f64::from(report.total_distance),
                total_climb: f64::from(report.total_climb),
                total_climb_uncertainty: f64::from(report.total_climb_uncertainty),
            };

            for leg in &report.legs {
                let mut path: Option<Vec<PointF>> = None;
                for route in &leg.routes {
                    if route.is_best {
                        path = Some(route.path.clone());
                    }
                }
                let along_route = path.is_some();
                let path = match path {
                    Some(p) => p,
                    None => query_event::get_leg_path(event_db, leg.control_id1, leg.control_id2)?
                        .flattened_points()
                        .to_vec(),
                };

                viewer_course.legs.push(ViewerLeg {
                    start_label: leg_end_label(leg.kind1, &leg.label1),
                    end_label: leg_end_label(leg.kind2, &leg.label2),
                    distance: f64::from(leg.distance),
                    climb: f64::from(leg.climb),
                    climb_kind: match leg.climb_origin {
                        ClimbOrigin::Computed => ViewerClimbKind::Computed,
                        ClimbOrigin::Manual => ViewerClimbKind::Manual,
                        ClimbOrigin::None => ViewerClimbKind::None,
                    },
                    climb_uncertainty: f64::from(leg.climb_uncertainty),
                    counts_in_total: leg.counts_in_total,
                    along_route,
                    path,
                });
            }

            courses.push(viewer_course);
        }

        Ok(courses)
    }

    /// The label of one end of a leg, as shown to the user: a triangle for the start, circles for the finish,
    /// otherwise the label of the control (number and code), or a dot when it is empty (`LegEndLabel`).
    pub fn leg_end_label(kind: ControlPointKind, label: &str) -> String {
        leg_end_label(kind, label)
    }
}

/// The label of one end of a leg (`DistanceClimbReport.LegEndLabel`).
fn leg_end_label(kind: ControlPointKind, label: &str) -> String {
    match kind {
        ControlPointKind::Start => "\u{25B3}".to_string(),
        ControlPointKind::Finish => "\u{25CE}".to_string(),
        _ => {
            if label.is_empty() {
                "\u{B7}".to_string()
            } else {
                label.to_string()
            }
        }
    }
}

/// Measures one leg between two control views (`MeasureLeg`).
fn measure_leg(
    event_db: &EventDB,
    from: &ControlView,
    to: &ControlView,
    standard_length: f32,
    counts_in_total: bool,
    climb_source: Option<&dyn IClimbSource>,
) -> QueryResult<LegDistanceMeasure> {
    let control1 = event_db.get_control(from.control_id)?;
    let control2 = event_db.get_control(to.control_id)?;

    // The map issue leg is measured only along the purple line; routes are not used there.
    let routes: Vec<LegRoute> = if control1.kind == ControlPointKind::MapIssue {
        Vec::new()
    } else {
        query_event::get_leg_routes(event_db, from.control_id, to.control_id)?
    };

    let mut lengths: Vec<f32> = Vec::with_capacity(routes.len());
    let mut paths: Vec<Vec<PointF>> = Vec::with_capacity(routes.len());
    let mut best: Option<usize> = None;
    for (r, route) in routes.iter().enumerate() {
        let path = query_event::get_leg_route_path(event_db, from.control_id, to.control_id, route)?;
        let length = query_event::compute_path_length_in_meters(event_db, &path);
        if best.is_none_or(|b| length < lengths[b]) {
            best = Some(r);
        }
        lengths.push(length);
        paths.push(path);
    }

    let mut measures = Vec::with_capacity(routes.len());
    for (r, route) in routes.iter().enumerate() {
        let mut climb = route.climb;
        let mut uncertainty = 0.0_f32;
        let mut origin = ClimbOrigin::Manual;
        if !route.climb_manual {
            // Not entered by hand: compute it, if there is a terrain model.
            match climb_source.and_then(|source| source.try_measure_climb(&paths[r])) {
                Some((c, u)) => {
                    climb = c;
                    uncertainty = u;
                    origin = ClimbOrigin::Computed;
                }
                None => {
                    origin = ClimbOrigin::None;
                    climb = 0.0;
                    uncertainty = 0.0;
                }
            }
        }
        measures.push(LegRouteMeasure::with_origin(
            r as i32,
            lengths[r],
            climb,
            origin,
            uncertainty,
            Some(r) == best,
            paths[r].clone(),
        ));
    }

    // Without routes, the climb is computed along the leg as drawn (straight, or along its bends).
    let mut standard_climb = 0.0_f32;
    let mut standard_uncertainty = 0.0_f32;
    let mut standard_origin = ClimbOrigin::None;
    if routes.is_empty()
        && control1.kind != ControlPointKind::MapIssue
        && let Some(source) = climb_source
    {
        let leg_path = query_event::get_leg_path(event_db, from.control_id, to.control_id)?;
        if let Some((c, u)) = source.try_measure_climb(leg_path.flattened_points()) {
            standard_climb = c;
            standard_uncertainty = u;
            standard_origin = ClimbOrigin::Computed;
        }
    }

    Ok(LegDistanceMeasure::new(
        from.control_id,
        to.control_id,
        from.course_control_ids[0],
        to.course_control_ids[0],
        control1.kind,
        control2.kind,
        get_label(from, &control1),
        get_label(to, &control2),
        measures,
        standard_length,
        counts_in_total,
        standard_climb,
        standard_origin,
        standard_uncertainty,
    ))
}

/// The label of a control on the course: its number and code, or its code alone, or empty for the start and
/// the finish (`GetLabel`).
fn get_label(control_view: &ControlView, control: &ControlPoint) -> String {
    let code = control.code.as_deref().unwrap_or("");
    if control_view.ordinal > 0 {
        if code.is_empty() {
            return control_view.ordinal.to_string();
        }
        return format!("{} ({})", control_view.ordinal, code);
    }

    code.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climb_source::IClimbSource;
    use crate::core_map_util::NoMapProbe;
    use crate::course_view::{CourseView, CourseViewKind};
    use crate::event_db::{ControlPointKind, CourseDesignator, EventDB};
    use crate::geometry::RectangleF;
    use crate::object_store::Id;
    use crate::undo::UndoMgr;
    use std::path::Path;

    /// Loads a test event of `corpus-fase2/TestFiles/courseview` under en-US, as the C# test suite runs.
    fn load(name: &str) -> EventDB {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/corpus-fase2/TestFiles/courseview").join(name);
        let mut event_db = EventDB::new(UndoMgr::new(5));
        event_db.load(&path.to_string_lossy(), "en-US", &NoMapProbe).unwrap();
        event_db.validate().unwrap();
        event_db
    }

    /// A climb source that measures 1 m of climb per 100 mm of path, with an uncertainty of 0.5 m.
    struct MockClimbSource;

    impl IClimbSource for MockClimbSource {
        /// Climb is the path length in map mm divided by 100; paths shorter than 1 mm are not measured.
        fn try_measure_climb(&self, path: &[PointF]) -> Option<(f32, f32)> {
            let mut length = 0.0_f32;
            for pair in path.windows(2) {
                length += crate::geometry::distance(pair[0], pair[1]) as f32;
            }
            if length < 1.0 { None } else { Some((length / 100.0, 0.5)) }
        }
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn standard_course_view_of_sample_course_4() {
        let db = load("sampleevent1.coursescribe");
        let view = CourseView::create_viewing_course_view(&db, &CourseDesignator::new(Id::new(4))).unwrap();

        assert_eq!(view.course_name(), "SampleCourse4");
        assert_eq!(view.kind().unwrap(), CourseViewKind::Normal);
        assert_eq!(view.base_course_id().id, 4);
        assert_eq!(view.total_climb(), 173.0);
        assert_eq!(view.score_column(), -1);
        assert_eq!(view.total_score(), 0.0);
        assert_eq!(view.total_normal_controls(), 4);
        // The C# test prints Total Length=4667.3 and Part Length=4667.3 (G5).
        assert!((view.max_total_length() - 4667.3).abs() < 0.05);
        assert!((view.part_length() - 4667.3).abs() < 0.05);

        let ordinals: Vec<i32> = view.control_views().iter().map(|cv| cv.ordinal).collect();
        assert_eq!(&ordinals[..9], &[0, 1, -1, -1, 2, -1, 3, 4, -1]);
        let first = &view.control_views()[0];
        assert_eq!(first.control_id.id, 1);
        assert_eq!(first.course_control_ids[0].id, 11);
        assert_eq!(first.leg_to.as_deref(), Some(&[1][..]));
        assert!((first.leg_length.as_ref().unwrap()[0] - 340.1).abs() < 0.05);
        assert_eq!(view.get_next_control(0), 1);
        assert_eq!(view.get_prev_control(1), 0);
        assert_eq!(view.get_prev_control(0), -1);

        let special_ids: Vec<i32> = view.special_ids().iter().map(|s| s.id).collect();
        assert_eq!(special_ids, vec![1, 4]);
        assert_eq!(view.description_views().len(), 1);
        assert_eq!(view.description_views()[0].special_id.id, 6);
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn custom_first_number_and_all_controls_view() {
        let db = load("sampleevent2.coursescribe");
        let view = CourseView::create_viewing_course_view(&db, &CourseDesignator::new(Id::new(4))).unwrap();
        assert_eq!(view.control_views()[1].ordinal, 3);

        let all = CourseView::create_viewing_course_view(&db, &CourseDesignator::all_controls()).unwrap();
        assert_eq!(all.kind().unwrap(), CourseViewKind::AllControls);
        assert_eq!(all.course_name(), "All controls");
        assert_eq!(all.total_climb(), -1.0);
        assert!(all.control_views().iter().all(|cv| cv.ordinal == -1));
        let bounds: RectangleF = all.get_view_bounds().unwrap();
        assert!(!bounds.is_empty());
        let report = DistanceClimbReport::create(&db, &all).unwrap();
        assert!(report.legs.is_empty());
    }

    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn distance_climb_report_with_mock_source() {
        let db = load("sampleevent1.coursescribe");
        let view = CourseView::create_viewing_course_view(&db, &CourseDesignator::new(Id::new(4))).unwrap();

        let without = DistanceClimbReport::create(&db, &view).unwrap();
        assert_eq!(without.legs.len(), 8);
        assert!(without.map_issue_leg.is_none());
        assert_eq!(without.legs_with_computed_climb, 0);
        assert_eq!(without.legs_without_climb, 8);
        assert_eq!(without.legs_without_routes, 8);
        let sum: f32 = view.control_views().iter().filter_map(|cv| cv.leg_length.as_ref().map(|l| l[0])).sum();
        assert!((without.total_distance - sum).abs() < 0.01);
        assert_eq!(without.legs[0].label1, "");
        assert!(without.legs[0].label2.starts_with("1 ("));
        assert_eq!(without.legs[0].kind1, ControlPointKind::Start);

        let with = DistanceClimbReport::create_with_climb_source(&db, &view, Some(&MockClimbSource)).unwrap();
        assert_eq!(with.legs_with_computed_climb, 8);
        assert_eq!(with.legs_without_climb, 0);
        assert!(with.total_climb > 0.0);
        assert!((with.total_climb_uncertainty - (8.0_f32 * 0.25).sqrt()).abs() < 1e-5);
        assert!(with.legs.iter().all(|l| l.climb_origin == ClimbOrigin::Computed));

        let courses = DistanceClimbReport::create_viewer_courses(&db, Some(&MockClimbSource)).unwrap();
        assert!(!courses.is_empty());
        assert!(courses.iter().all(|c| !c.legs.is_empty()));
        assert_eq!(DistanceClimbReport::leg_end_label(ControlPointKind::Start, ""), "\u{25B3}");
    }
}
