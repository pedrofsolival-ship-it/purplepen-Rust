//! `EventDB.ValidateInfo`: the state of the validation process, and the view of the event database that the
//! `Validate` methods of the entities need.

use super::control_point::ControlPoint;
use super::course::Course;
use super::course_control::CourseControl;
use super::course_designator::CourseDesignator;
use crate::errors::ApplicationException;
use crate::object_store::Id;
use pp_dotnet::dictionary::Dictionary;
use std::fmt::Debug;
use std::sync::Arc;

/// What the `Validate` methods of the entities need from the event database (the `eventDB` member of
/// `ValidateInfo`). Batch 3 implements it for `EventDB`. A missing id is reported as an
/// `ApplicationException` with the message of the C# exception (`KeyNotFoundException` or
/// `ApplicationException`).
pub trait ValidateDb: Debug {
    /// Gets a course control (`GetCourseControl`).
    fn get_course_control(&self, id: Id<CourseControl>) -> Result<Arc<CourseControl>, ApplicationException>;
    /// Checks that a course control id is present (`CheckCourseControlId`).
    fn check_course_control_id(&self, id: Id<CourseControl>) -> Result<(), ApplicationException>;
    /// Gets a control point (`GetControl`).
    fn get_control(&self, id: Id<ControlPoint>) -> Result<Arc<ControlPoint>, ApplicationException>;
    /// Checks that a control point id is present (`CheckControlId`).
    fn check_control_id(&self, id: Id<ControlPoint>) -> Result<(), ApplicationException>;
    /// Checks that a course id is present (`CheckCourseId`).
    fn check_course_id(&self, id: Id<Course>) -> Result<(), ApplicationException>;
    /// The ids of all the courses (`AllCourseIds`).
    fn all_course_ids(&self) -> Vec<Id<Course>>;
}

/// Holds the state information for the validation process (`EventDB.ValidateInfo`).
#[derive(Debug, Default)]
pub struct ValidateInfo<'a> {
    /// The event database being validated, borrowed for the validation (`eventDB`); `None` when the entity
    /// being checked does not need it.
    pub event_db: Option<&'a dyn ValidateDb>,
    /// Remembers which course uses which course controls, to make sure there are no duplicates or dangling
    /// course controls (`usedCourseControls`).
    pub used_course_controls: Dictionary<Id<CourseControl>, Id<Course>>,
    /// The control codes already used, to detect two controls with the same code (`usedCodes`).
    pub used_codes: Dictionary<String, bool>,
    /// Remembers used courses, to make sure that no course has more than one description
    /// (`usedDescriptionCourses`).
    pub used_description_courses: Dictionary<CourseDesignator, bool>,
    /// Remembers used sort orders, to make sure that no sort order is used more than once (`sortOrders`).
    pub sort_orders: Dictionary<i32, Id<Course>>,
}

impl<'a> ValidateInfo<'a> {
    /// Creates the state for validating the given event database (`new ValidateInfo { eventDB = ... }`).
    pub fn new(event_db: &'a dyn ValidateDb) -> ValidateInfo<'a> {
        ValidateInfo { event_db: Some(event_db), ..ValidateInfo::default() }
    }

    /// The event database, or an error when none was set.
    pub fn db(&self) -> Result<&'a dyn ValidateDb, ApplicationException> {
        self.event_db.ok_or_else(|| ApplicationException::new("The validation state has no event database"))
    }
}
