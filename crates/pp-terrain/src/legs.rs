//! Course legs of the sample event with their paths and the climb measured by the C# program
//! (`legs.json`, written by the reference tool from `DistanceClimbReport` and `TerrainModel.Measure`).
//!
//! The path of each leg is the input of the Rust climb measurement; the other values are the expected results.

use std::path::Path;

use serde::Deserialize;

use crate::Error;
use crate::geom::PointF;

/// Where the climb of a leg comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ClimbOrigin {
    /// No climb is known.
    None,
    /// Computed by the terrain model.
    Computed,
    /// Entered by the user.
    Manual,
}

/// Which path was measured for a leg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum PathSource {
    /// The best route drawn by the user.
    #[serde(rename = "best route")]
    BestRoute,
    /// The straight or bent leg path.
    #[serde(rename = "leg path")]
    LegPath,
}

/// The climb measured along a path, in contour intervals (`ClimbMeasure`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct LegMeasure {
    /// Total ascent.
    pub climb: f64,
    /// Total descent.
    pub descent: f64,
    /// Height at the end minus height at the start.
    pub height_difference: f64,
    /// Uncertainty of the climb.
    pub uncertainty: f64,
    /// Fraction of the path where the surface has a height (0 to 1).
    pub coverage: f64,
    /// True if climb plus descent minus the contour crossings is at most 1.
    pub within_crossings: bool,
}

/// One leg of a course.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Leg {
    /// Id of the control at the start of the leg.
    pub control_id1: i32,
    /// Id of the control at the end of the leg.
    pub control_id2: i32,
    /// Kind of the start control (Start, Normal, Finish...).
    pub kind1: String,
    /// Kind of the end control.
    pub kind2: String,
    /// Label of the start control.
    pub label1: String,
    /// Label of the end control.
    pub label2: String,
    /// Length of the leg, in meters.
    pub distance: f64,
    /// Where the climb comes from.
    pub climb_origin: ClimbOrigin,
    /// Climb of the leg, in meters.
    pub climb: f64,
    /// Uncertainty of the climb, in meters.
    pub climb_uncertainty: f64,
    /// Number of contours crossed (`TerrainModel.CountContourCrossings`).
    pub crossings: i32,
    /// The measure in contour intervals, or none if no part of the path has a height.
    pub measure: Option<LegMeasure>,
    /// Which path was measured.
    pub path_source: PathSource,
    /// The path, in mm on paper, Y up.
    pub path: Vec<PointF>,
}

/// One course of the event.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Course {
    /// Id of the course.
    pub course_id: i32,
    /// Name of the course.
    pub name: String,
    /// Climb saved in the event, in meters (negative if none).
    pub stored_climb: f64,
    /// Total length, in meters.
    pub total_distance: f64,
    /// Total climb, in meters.
    pub total_climb: f64,
    /// Uncertainty of the total climb, in meters.
    pub total_climb_uncertainty: f64,
    /// The legs, in course order.
    pub legs: Vec<Leg>,
}

/// The legs of all courses of the event.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EventLegs {
    /// File name of the event.
    pub event_file: String,
    /// Contour interval, in meters.
    pub equidistance_m: f64,
    /// The courses.
    pub courses: Vec<Course>,
    /// Number of legs with a measure.
    pub legs_measured: usize,
    /// Number of measured legs whose measure agrees with the contour crossings.
    pub legs_within_crossings: usize,
}

impl EventLegs {
    /// Reads the legs from a `legs.json` file written by the reference tool.
    pub fn load(path: &Path) -> Result<EventLegs, Error> {
        crate::error::read_json(path)
    }
}
