//! `EventDB` of `EventDB.cs`: the entire persistent state of an event. It uses one [`ObjectStore`] for each kind
//! of object, and loads, saves and validates the `.ppen` file (and the older `.coursescribe` file, which has
//! the same root element `course-scribe-event`).
//!
//! Ownership. The event database owns its stores ([`EventStores`]) and its undo manager. The stored objects are
//! immutable and shared as `Arc<T>`. The undo actions are data (store, id, old and new object) that
//! [`EventDB::undo`], [`EventDB::redo`] and [`EventDB::rollback`] apply to the stores. Nothing is shared
//! mutably, so an `EventDB` is `Send + Sync`: it can be moved to another thread, and read from several.
//!
//! Differences from C#. `load` takes the culture name and a [`MapProbe`] instead of reading the thread's
//! current culture and opening the map file. The random part of the change number comes from the randomly
//! seeded hasher of the standard library instead of a static `Random`. `save` replaces an existing file with
//! `std::fs::rename` (the C# uses `File.Replace`, which also keeps the attributes of the replaced file).

use super::control_point::ControlPoint;
use super::course::Course;
use super::course_appearance::ItemScaling;
use super::course_control::CourseControl;
use super::event::Event;
use super::leg::Leg;
use super::special::Special;
use super::validate::{ValidateDb, ValidateInfo};
use crate::core_map_util::{self, MapProbe};
use crate::errors::ApplicationException;
use crate::object_store::{Id, ObjectStore, ObjectStoreError, StoreHost};
use crate::undo::UndoMgr;
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{Formatting, XmlTextWriter, XmlWriterError};
use pp_dotnet::culture;
use pp_dotnet::error::DotNetError;
use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::sync::Arc;

/// The root element of the file (`rootElement`).
const ROOT_ELEMENT: &str = "course-scribe-event";

/// The errors of [`EventDB::load`] and [`EventDB::save`].
#[derive(Debug)]
pub enum EventDbError {
    /// Reading the XML failed: the file could not be read, is not well formed or has a wrong format.
    Xml(XmlInputError),
    /// A store reported an error (a duplicate id, a missing object, an XML error inside an object).
    Store(ObjectStoreError),
    /// Writing the XML failed.
    Writer(XmlWriterError),
    /// A .NET rule was broken, such as a culture name without a region when a default page size is needed.
    DotNet(DotNetError),
    /// Writing or replacing the file failed (`IOException`).
    Io(std::io::Error),
    /// The loaded data is internally inconsistent (`validate` failed after a load).
    Invalid(ApplicationException),
}

impl fmt::Display for EventDbError {
    /// Writes the message of the underlying error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EventDbError::Xml(e) => write!(f, "{e}"),
            EventDbError::Store(e) => write!(f, "{e}"),
            EventDbError::Writer(e) => write!(f, "{e}"),
            EventDbError::DotNet(e) => write!(f, "{e}"),
            EventDbError::Io(e) => write!(f, "{e}"),
            EventDbError::Invalid(e) => write!(f, "{}", e.message),
        }
    }
}

impl std::error::Error for EventDbError {}

impl From<XmlInputError> for EventDbError {
    /// An XML reading error.
    fn from(e: XmlInputError) -> Self {
        EventDbError::Xml(e)
    }
}

impl From<ObjectStoreError> for EventDbError {
    /// A store error.
    fn from(e: ObjectStoreError) -> Self {
        EventDbError::Store(e)
    }
}

impl From<XmlWriterError> for EventDbError {
    /// An XML writing error.
    fn from(e: XmlWriterError) -> Self {
        EventDbError::Writer(e)
    }
}

impl From<DotNetError> for EventDbError {
    /// A .NET rule error.
    fn from(e: DotNetError) -> Self {
        EventDbError::DotNet(e)
    }
}

impl From<std::io::Error> for EventDbError {
    /// A file error.
    fn from(e: std::io::Error) -> Self {
        EventDbError::Io(e)
    }
}

/// Turns a store error into the `ApplicationException` that the validation reports, keeping the message.
fn to_application_exception(error: ObjectStoreError) -> ApplicationException {
    match error {
        ObjectStoreError::Application(e) => e,
        other => ApplicationException::new(other.to_string()),
    }
}

/// `(int) Math.Round(float)`: rounds half to even.
fn round_to_int(value: f32) -> i32 {
    f64::from(value).round_ties_even() as i32
}

/// The stores of an event database, one for each kind of object: the target of its undo actions
/// ([`UndoMgr<EventStores>`]). If a store is added, change `change_num`, `load`, `save` and `validate` of
/// [`EventDB`].
#[derive(Default)]
pub struct EventStores {
    /// The control points (`controlPointStore`).
    control_point_store: ObjectStore<ControlPoint>,
    /// The courses (`courseStore`).
    course_store: ObjectStore<Course>,
    /// The course controls (`courseControlStore`).
    course_control_store: ObjectStore<CourseControl>,
    /// The event, at most one, with id 1 (`eventStore`).
    event_store: ObjectStore<Event>,
    /// The legs (`legStore`).
    leg_store: ObjectStore<Leg>,
    /// The specials (`specialStore`).
    special_store: ObjectStore<Special>,
}

impl StoreHost<ControlPoint> for EventStores {
    /// The store of the control points.
    fn store_mut(&mut self) -> &mut ObjectStore<ControlPoint> {
        &mut self.control_point_store
    }
}

impl StoreHost<Course> for EventStores {
    /// The store of the courses.
    fn store_mut(&mut self) -> &mut ObjectStore<Course> {
        &mut self.course_store
    }
}

impl StoreHost<CourseControl> for EventStores {
    /// The store of the course controls.
    fn store_mut(&mut self) -> &mut ObjectStore<CourseControl> {
        &mut self.course_control_store
    }
}

impl StoreHost<Event> for EventStores {
    /// The store of the event.
    fn store_mut(&mut self) -> &mut ObjectStore<Event> {
        &mut self.event_store
    }
}

impl StoreHost<Leg> for EventStores {
    /// The store of the legs.
    fn store_mut(&mut self) -> &mut ObjectStore<Leg> {
        &mut self.leg_store
    }
}

impl StoreHost<Special> for EventStores {
    /// The store of the specials.
    fn store_mut(&mut self) -> &mut ObjectStore<Special> {
        &mut self.special_store
    }
}

/// The event database (`EventDB`). It owns the stores and the undo manager that records their changes.
pub struct EventDB {
    /// The stores, one for each kind of object.
    stores: EventStores,
    /// The undo manager that gets a record of every change of the stores (`undomgr`).
    undomgr: UndoMgr<EventStores>,
    /// The path the event was last loaded from or saved to (`pathName`).
    path_name: Option<String>,
    /// A random number added to the change numbers, so that different event databases have different change
    /// numbers (`random`).
    random: i64,
}

impl fmt::Debug for EventDB {
    /// Writes the path and the number of objects in each store.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventDB")
            .field("path_name", &self.path_name)
            .field("events", &self.stores.event_store.count())
            .field("control_points", &self.stores.control_point_store.count())
            .field("courses", &self.stores.course_store.count())
            .field("course_controls", &self.stores.course_control_store.count())
            .field("legs", &self.stores.leg_store.count())
            .field("specials", &self.stores.special_store.count())
            .finish()
    }
}

/// The id of the only event.
fn event_id() -> Id<Event> {
    Id::new(1)
}

impl EventDB {
    /// Creates an empty event database whose changes are recorded in the undo manager, which it takes
    /// ownership of (`new EventDB(undomgr)`).
    pub fn new(undomgr: UndoMgr<EventStores>) -> EventDB {
        // (long) (rand.NextDouble() * long.MaxValue / 2): a random number from 0 up to 2^62.
        let random = (RandomState::new().build_hasher().finish() >> 2) as i64;
        EventDB { stores: EventStores::default(), undomgr, path_name: None, random }
    }

    /// The undo manager, to ask about its state (dirty, can undo, names).
    pub fn undo_mgr(&self) -> &UndoMgr<EventStores> {
        &self.undomgr
    }

    /// The undo manager, to begin and end commands, mark the document clean or clear the history. To undo,
    /// redo or roll back use [`EventDB::undo`], [`EventDB::redo`] and [`EventDB::rollback`], which apply the
    /// recorded actions to the stores.
    pub fn undo_mgr_mut(&mut self) -> &mut UndoMgr<EventStores> {
        &mut self.undomgr
    }

    /// Gives back the undo manager and drops the stores, to make a new event database on the same manager as
    /// the C# code does (clear it first: its recorded actions belong to the dropped stores).
    pub fn into_undo_mgr(self) -> UndoMgr<EventStores> {
        self.undomgr
    }

    /// Undoes the last command (`undomgr.Undo()`).
    pub fn undo(&mut self) -> Result<(), ApplicationException> {
        self.undomgr.undo(&mut self.stores)
    }

    /// Redoes the command that was last undone (`undomgr.Redo()`).
    pub fn redo(&mut self) -> Result<(), ApplicationException> {
        self.undomgr.redo(&mut self.stores)
    }

    /// Rolls back the command in progress (`undomgr.Rollback()`).
    pub fn rollback(&mut self) -> Result<(), ApplicationException> {
        self.undomgr.rollback(&mut self.stores)
    }

    /// A change number for the event database (`ChangeNum`). It changes every time a change is made to the
    /// database, so it is a cheap way to detect whether any change has been made.
    pub fn change_num(&self) -> i64 {
        self.random
            + i64::from(self.stores.control_point_store.change_num())
            + i64::from(self.stores.course_store.change_num())
            + i64::from(self.stores.course_control_store.change_num())
            + i64::from(self.stores.event_store.change_num())
            + i64::from(self.stores.special_store.change_num())
            + i64::from(self.stores.leg_store.change_num())
    }

    /// The path the event was last loaded from or saved to (`PathName`).
    pub fn path_name(&self) -> Option<&str> {
        self.path_name.as_deref()
    }

    /// All the control points (`AllControlPoints`).
    pub fn all_control_points(&self) -> Vec<Arc<ControlPoint>> {
        self.stores.control_point_store.all()
    }

    /// The ids of all the control points (`AllControlPointIds`).
    pub fn all_control_point_ids(&self) -> Vec<Id<ControlPoint>> {
        self.stores.control_point_store.all_ids()
    }

    /// All the control points with their ids (`AllControlPointPairs`).
    pub fn all_control_point_pairs(&self) -> Vec<(Id<ControlPoint>, Arc<ControlPoint>)> {
        self.stores.control_point_store.all_pairs()
    }

    /// All the courses (`AllCourses`).
    pub fn all_courses(&self) -> Vec<Arc<Course>> {
        self.stores.course_store.all()
    }

    /// The ids of all the courses (`AllCourseIds`).
    pub fn all_course_ids(&self) -> Vec<Id<Course>> {
        self.stores.course_store.all_ids()
    }

    /// All the courses with their ids (`AllCoursePairs`).
    pub fn all_course_pairs(&self) -> Vec<(Id<Course>, Arc<Course>)> {
        self.stores.course_store.all_pairs()
    }

    /// All the course controls (`AllCourseControls`).
    pub fn all_course_controls(&self) -> Vec<Arc<CourseControl>> {
        self.stores.course_control_store.all()
    }

    /// The ids of all the course controls (`AllCourseControlIds`).
    pub fn all_course_control_ids(&self) -> Vec<Id<CourseControl>> {
        self.stores.course_control_store.all_ids()
    }

    /// All the course controls with their ids (`AllCourseControlPairs`).
    pub fn all_course_control_pairs(&self) -> Vec<(Id<CourseControl>, Arc<CourseControl>)> {
        self.stores.course_control_store.all_pairs()
    }

    /// All the specials (`AllSpecials`).
    pub fn all_specials(&self) -> Vec<Arc<Special>> {
        self.stores.special_store.all()
    }

    /// The ids of all the specials (`AllSpecialIds`).
    pub fn all_special_ids(&self) -> Vec<Id<Special>> {
        self.stores.special_store.all_ids()
    }

    /// All the specials with their ids (`AllSpecialPairs`).
    pub fn all_special_pairs(&self) -> Vec<(Id<Special>, Arc<Special>)> {
        self.stores.special_store.all_pairs()
    }

    /// All the legs (`AllLegs`).
    pub fn all_legs(&self) -> Vec<Arc<Leg>> {
        self.stores.leg_store.all()
    }

    /// The ids of all the legs (`AllLegIds`).
    pub fn all_leg_ids(&self) -> Vec<Id<Leg>> {
        self.stores.leg_store.all_ids()
    }

    /// All the legs with their ids (`AllLegPairs`).
    pub fn all_leg_pairs(&self) -> Vec<(Id<Leg>, Arc<Leg>)> {
        self.stores.leg_store.all_pairs()
    }

    /// The event (`GetEvent`). There is always only one event object; if it is not present, one with the
    /// default options is returned.
    pub fn get_event(&self) -> Arc<Event> {
        self.stores.event_store.get(event_id()).unwrap_or_else(|_| Arc::new(Event::default()))
    }

    /// Changes the event, adding it if it is not present (`ChangeEvent`).
    pub fn change_event(&mut self, e: &Event) -> Result<(), ObjectStoreError> {
        if self.stores.event_store.is_present(event_id()) {
            self.stores.event_store.replace(&mut self.undomgr, event_id(), e)
        } else {
            let id = self.stores.event_store.add(&mut self.undomgr, e)?;
            debug_assert_eq!(id.id, 1);
            Ok(())
        }
    }

    /// Adds a control point (`AddControlPoint`).
    pub fn add_control_point(&mut self, control: &ControlPoint) -> Result<Id<ControlPoint>, ObjectStoreError> {
        self.stores.control_point_store.add(&mut self.undomgr, control)
    }

    /// Adds a course (`AddCourse`).
    pub fn add_course(&mut self, course: &Course) -> Result<Id<Course>, ObjectStoreError> {
        self.stores.course_store.add(&mut self.undomgr, course)
    }

    /// Adds a course control (`AddCourseControl`).
    pub fn add_course_control(
        &mut self,
        course_control: &CourseControl,
    ) -> Result<Id<CourseControl>, ObjectStoreError> {
        self.stores.course_control_store.add(&mut self.undomgr, course_control)
    }

    /// Adds a special (`AddSpecial`).
    pub fn add_special(&mut self, special: &Special) -> Result<Id<Special>, ObjectStoreError> {
        self.stores.special_store.add(&mut self.undomgr, special)
    }

    /// Adds a leg (`AddLeg`).
    pub fn add_leg(&mut self, leg: &Leg) -> Result<Id<Leg>, ObjectStoreError> {
        self.stores.leg_store.add(&mut self.undomgr, leg)
    }

    /// Removes a control point (`RemoveControlPoint`).
    pub fn remove_control_point(&mut self, id: Id<ControlPoint>) -> Result<(), ObjectStoreError> {
        self.stores.control_point_store.remove(&mut self.undomgr, id)
    }

    /// Removes a course (`RemoveCourse`).
    pub fn remove_course(&mut self, id: Id<Course>) -> Result<(), ObjectStoreError> {
        self.stores.course_store.remove(&mut self.undomgr, id)
    }

    /// Removes a course control (`RemoveCourseControl`).
    pub fn remove_course_control(&mut self, id: Id<CourseControl>) -> Result<(), ObjectStoreError> {
        self.stores.course_control_store.remove(&mut self.undomgr, id)
    }

    /// Removes a special (`RemoveSpecial`).
    pub fn remove_special(&mut self, id: Id<Special>) -> Result<(), ObjectStoreError> {
        self.stores.special_store.remove(&mut self.undomgr, id)
    }

    /// Removes a leg (`RemoveLeg`).
    pub fn remove_leg(&mut self, id: Id<Leg>) -> Result<(), ObjectStoreError> {
        self.stores.leg_store.remove(&mut self.undomgr, id)
    }

    /// Replaces a control point (`ReplaceControlPoint`).
    pub fn replace_control_point(
        &mut self,
        id: Id<ControlPoint>,
        control: &ControlPoint,
    ) -> Result<(), ObjectStoreError> {
        self.stores.control_point_store.replace(&mut self.undomgr, id, control)
    }

    /// Replaces a course (`ReplaceCourse`).
    pub fn replace_course(&mut self, id: Id<Course>, course: &Course) -> Result<(), ObjectStoreError> {
        self.stores.course_store.replace(&mut self.undomgr, id, course)
    }

    /// Replaces a course control (`ReplaceCourseControl`).
    pub fn replace_course_control(
        &mut self,
        id: Id<CourseControl>,
        course_control: &CourseControl,
    ) -> Result<(), ObjectStoreError> {
        self.stores.course_control_store.replace(&mut self.undomgr, id, course_control)
    }

    /// Replaces a special (`ReplaceSpecial`).
    pub fn replace_special(&mut self, id: Id<Special>, special: &Special) -> Result<(), ObjectStoreError> {
        self.stores.special_store.replace(&mut self.undomgr, id, special)
    }

    /// Replaces a leg (`ReplaceLeg`).
    pub fn replace_leg(&mut self, id: Id<Leg>, leg: &Leg) -> Result<(), ObjectStoreError> {
        self.stores.leg_store.replace(&mut self.undomgr, id, leg)
    }

    /// Gets a control point (`GetControl`).
    pub fn get_control(&self, control_id: Id<ControlPoint>) -> Result<Arc<ControlPoint>, ObjectStoreError> {
        self.stores.control_point_store.get(control_id)
    }

    /// Gets a course (`GetCourse`).
    pub fn get_course(&self, course_id: Id<Course>) -> Result<Arc<Course>, ObjectStoreError> {
        self.stores.course_store.get(course_id)
    }

    /// Gets a course control (`GetCourseControl`).
    pub fn get_course_control(
        &self,
        course_control_id: Id<CourseControl>,
    ) -> Result<Arc<CourseControl>, ObjectStoreError> {
        self.stores.course_control_store.get(course_control_id)
    }

    /// Gets a special (`GetSpecial`).
    pub fn get_special(&self, special_id: Id<Special>) -> Result<Arc<Special>, ObjectStoreError> {
        self.stores.special_store.get(special_id)
    }

    /// Gets a leg (`GetLeg`).
    pub fn get_leg(&self, leg_id: Id<Leg>) -> Result<Arc<Leg>, ObjectStoreError> {
        self.stores.leg_store.get(leg_id)
    }

    /// An error when the control point is not present (`CheckControlId`).
    pub fn check_control_id(&self, id: Id<ControlPoint>) -> Result<(), ObjectStoreError> {
        self.stores.control_point_store.check_present(id)
    }

    /// An error when the course is not present (`CheckCourseId`).
    pub fn check_course_id(&self, id: Id<Course>) -> Result<(), ObjectStoreError> {
        self.stores.course_store.check_present(id)
    }

    /// An error when the course control is not present (`CheckCourseControlId`).
    pub fn check_course_control_id(&self, id: Id<CourseControl>) -> Result<(), ObjectStoreError> {
        self.stores.course_control_store.check_present(id)
    }

    /// An error when the special is not present (`CheckSpecialId`).
    pub fn check_special_id(&self, id: Id<Special>) -> Result<(), ObjectStoreError> {
        self.stores.special_store.check_present(id)
    }

    /// An error when the leg is not present (`CheckLegId`).
    pub fn check_leg_id(&self, id: Id<Leg>) -> Result<(), ObjectStoreError> {
        self.stores.leg_store.check_present(id)
    }

    /// True when the control point is present (`IsControlPresent`).
    pub fn is_control_present(&self, id: Id<ControlPoint>) -> bool {
        self.stores.control_point_store.is_present(id)
    }

    /// True when the course is present (`IsCoursePresent`).
    pub fn is_course_present(&self, id: Id<Course>) -> bool {
        self.stores.course_store.is_present(id)
    }

    /// True when the course control is present (`IsCourseControlPresent`).
    pub fn is_course_control_present(&self, id: Id<CourseControl>) -> bool {
        self.stores.course_control_store.is_present(id)
    }

    /// True when the special is present (`IsSpecialPresent`).
    pub fn is_special_present(&self, id: Id<Special>) -> bool {
        self.stores.special_store.is_present(id)
    }

    /// True when the leg is present (`IsLegPresent`).
    pub fn is_leg_present(&self, id: Id<Leg>) -> bool {
        self.stores.leg_store.is_present(id)
    }

    /// Older versions of Purple Pen did not have the sort order on courses. If any sort order is missing, the
    /// sort orders are assigned by name (`FixCourseSortOrders`). The names compare like
    /// `StringComparison.CurrentCultureIgnoreCase` (the `en-GB` approximation of `pp_dotnet::culture` on the
    /// lower case names), with a stable sort.
    fn fix_course_sort_orders(&mut self) -> Result<(), ObjectStoreError> {
        let pairs = self.all_course_pairs();
        if pairs.iter().any(|(_, course)| course.sort_order <= 0) {
            // Some or all course orders are missing. Sort by name.
            let mut named: Vec<(Id<Course>, String)> =
                pairs.iter().map(|(id, course)| (*id, course.name.to_lowercase())).collect();
            named.sort_by(|a, b| culture::compare_strings(&a.1, &b.1).cmp(&0));

            // The course objects are modified directly, bypassing the undo manager: this is a load-time
            // operation which should not be undoable.
            for (i, (course_id, _)) in named.iter().enumerate() {
                let sort_order = i32::try_from(i + 1).unwrap_or(i32::MAX);
                self.stores.course_store.update_in_place(*course_id, |course| course.sort_order = sort_order)?;
            }
        }
        Ok(())
    }

    /// Fixes the circle gaps of files of older versions (`FixControlPointGaps`).
    fn fix_control_point_gaps(&mut self) -> Result<(), ObjectStoreError> {
        let ev = self.get_event();
        let control_ids = self.all_control_point_ids();

        // Fix 1: older versions did not store control gaps on a per-scale basis. These are loaded with a scale
        // of 0, and get the gap value in each scale being used (the map scale and each course scale).
        let map_scale = round_to_int(ev.map_scale);
        let course_scales: Vec<i32> =
            self.all_courses().iter().map(|course| round_to_int(course.print_scale)).collect();
        for control_id in &control_ids {
            let control = self.get_control(*control_id)?;
            if control.gaps.as_ref().is_some_and(|gaps| gaps.contains_key(&0)) {
                // The control objects are modified directly, bypassing the undo manager (a load-time operation).
                self.stores.control_point_store.update_in_place(*control_id, |control| {
                    if let Some(all_gaps) = control.gaps.as_mut()
                        && let Some(gaps) = all_gaps.remove(&0)
                    {
                        all_gaps.insert(map_scale, gaps.clone());
                        for scale in &course_scales {
                            all_gaps.insert(*scale, gaps.clone());
                        }
                    }
                })?;
            }
        }

        // Fix 2: the per-scale gap storage did not take item scaling into account. The old version stored the
        // gap with the course print scale even if item scaling was scaling things.
        let item_scaling = ev.course_appearance.item_scaling;
        if !ev.item_scaling_applied_to_circle_gaps
            && (item_scaling == ItemScaling::RelativeTo15000 || item_scaling == ItemScaling::RelativeToMap)
        {
            let scale_to = if item_scaling == ItemScaling::RelativeTo15000 { 15000 } else { map_scale };
            for control_id in &control_ids {
                let control = self.get_control(*control_id)?;
                let needs_fix =
                    control.gaps.as_ref().is_some_and(|gaps| !gaps.is_empty() && !gaps.contains_key(&scale_to));
                if needs_fix {
                    self.stores.control_point_store.update_in_place(*control_id, |control| {
                        // Copy from the largest scale that has gaps.
                        if let Some(all_gaps) = control.gaps.as_mut()
                            && let Some(scale_from) = all_gaps.keys().copied().max()
                            && let Some(gaps) = all_gaps.get(&scale_from).cloned()
                        {
                            all_gaps.insert(scale_to, gaps);
                        }
                    })?;
                }
            }
        }
        Ok(())
    }

    /// Older versions of Purple Pen did not store page sizes; updates them if needed (`FixPrintAreas`). As in
    /// C#, the map scale is passed as the scale ratio of the print area of the event.
    fn fix_print_areas(&mut self, culture_name: &str, map_probe: &dyn MapProbe) -> Result<(), EventDbError> {
        let ev = self.get_event();
        let map_scale = ev.map_scale;
        // If the probe fails, the bounds are the empty rectangle, which is what the page size choice wants.
        let map_bounds = core_map_util::probe_map_bounds(ev.map_file_name.as_deref(), map_probe);

        if self.stores.event_store.is_present(event_id()) {
            self.stores.event_store.update_in_place(event_id(), |event| {
                event.print_area.update_unknown_page_size(map_bounds, map_scale, culture_name)
            })??;
        } else {
            // The C# updates the temporary default event, which only matters for the culture error.
            let mut print_area = ev.print_area;
            print_area.update_unknown_page_size(map_bounds, map_scale, culture_name)?;
        }

        for course_id in self.all_course_ids() {
            self.stores.course_store.update_in_place(course_id, |course| {
                course.update_unknown_page_sizes(map_bounds, map_scale, culture_name)
            })??;
        }
        Ok(())
    }

    /// Validates that the items in the event database are internally consistent (`Validate`).
    pub fn validate(&self) -> Result<(), ApplicationException> {
        let mut validate_info = ValidateInfo::new(self);

        if self.stores.event_store.is_present(event_id()) {
            self.get_event().validate(event_id(), &validate_info)?;
        }
        for (control_id, control) in self.all_control_point_pairs() {
            control.validate(control_id, &mut validate_info)?;
        }
        for (course_id, course) in self.all_course_pairs() {
            course.validate(course_id, &mut validate_info)?;
        }
        for (course_control_id, course_control) in self.all_course_control_pairs() {
            course_control.validate(course_control_id, &validate_info)?;
        }
        for (special_id, special) in self.all_special_pairs() {
            special.validate(special_id, &mut validate_info)?;
        }
        for (leg_id, leg) in self.all_leg_pairs() {
            leg.validate(leg_id, &validate_info)?;
        }
        Ok(())
    }

    /// The bytes of the file that [`EventDB::save`] writes for the given file name: UTF-8 with a byte order
    /// mark, indented, without an XML declaration. The file name is only used to make the map file name
    /// relative.
    pub fn save_to_bytes(&self, filename: &str) -> Result<Vec<u8>, EventDbError> {
        let mut xmloutput = XmlTextWriter::for_file(filename);
        xmloutput.set_formatting(Formatting::Indented);
        xmloutput.write_start_element(ROOT_ELEMENT)?;
        self.stores.event_store.save(&mut xmloutput)?;
        self.stores.control_point_store.save(&mut xmloutput)?;
        self.stores.course_store.save(&mut xmloutput)?;
        self.stores.course_control_store.save(&mut xmloutput)?;
        self.stores.leg_store.save(&mut xmloutput)?;
        self.stores.special_store.save(&mut xmloutput)?;
        xmloutput.write_end_element()?;
        xmloutput.close()?;
        Ok(xmloutput.to_utf8_bytes(true))
    }

    /// Saves the entire state of the event database to a file (`Save`). The data is written to a temporary
    /// file `<filename>.saving` in the same folder first, which only replaces the real file once it is
    /// complete. If saving fails part way, the previous version of the file is left untouched and the
    /// temporary file is removed.
    pub fn save(&mut self, filename: &str) -> Result<(), EventDbError> {
        let temp_filename = format!("{filename}.saving");
        let result = self.save_to_bytes(&temp_filename).and_then(|bytes| {
            std::fs::write(&temp_filename, bytes)?;
            // File.Replace when the file exists, File.Move otherwise; rename does both.
            std::fs::rename(&temp_filename, filename)?;
            Ok(())
        });
        if let Err(error) = result {
            // Do not leave a half-written temporary file behind; nothing more can be done if this fails.
            let _ = std::fs::remove_file(&temp_filename);
            return Err(error);
        }

        if self.path_name.as_deref() != Some(filename) {
            self.path_name = Some(filename.to_string());
            self.random += 1; // Update the change number.
        }
        Ok(())
    }

    /// Loads the entire state of the event database from a `.ppen` or `.coursescribe` file (`Load`), and fixes
    /// the backward compatibility issues of older files (sort orders, circle gaps, page sizes).
    ///
    /// `culture_name` replaces the thread's current culture of C# (for example `en-GB`): its region chooses
    /// between metric and English paper when the file has no page size; a name without a region is then an
    /// error, as in C#. `map_probe` replaces the opening of the map file, which gives the map bounds for the
    /// default page size.
    pub fn load(&mut self, filename: &str, culture_name: &str, map_probe: &dyn MapProbe) -> Result<(), EventDbError> {
        let mut xmlinput = XmlInput::from_file(filename)?;
        xmlinput.check_element(ROOT_ELEMENT)?;
        xmlinput.read()?;

        self.stores.event_store.load(&mut xmlinput)?;
        // The end of Event.ReadAttributesAndContent in C#: the default print area needs the culture and the map.
        if self.stores.event_store.is_present(event_id()) {
            self.stores.event_store.update_in_place(event_id(), |event| {
                event.set_default_print_area_if_missing(culture_name, map_probe)
            })??;
        }
        self.stores.control_point_store.load(&mut xmlinput)?;
        self.stores.course_store.load(&mut xmlinput)?;
        self.stores.course_control_store.load(&mut xmlinput)?;
        self.stores.leg_store.load(&mut xmlinput)?;
        self.stores.special_store.load(&mut xmlinput)?;

        // Fix backward compatibility issues.
        self.fix_course_sort_orders()?;
        self.fix_control_point_gaps()?;
        self.fix_print_areas(culture_name, map_probe)?;

        self.path_name = Some(filename.to_string());
        Ok(())
    }

    /// Loads like [`EventDB::load`] and then checks that the data is internally consistent with
    /// [`EventDB::validate`], as the C# `Controller` does after loading. Corrupt data (for example cyclic
    /// course control links) is rejected here instead of reaching the queries.
    pub fn load_and_validate(
        &mut self,
        filename: &str,
        culture_name: &str,
        map_probe: &dyn MapProbe,
    ) -> Result<(), EventDbError> {
        self.load(filename, culture_name, map_probe)?;
        self.validate().map_err(EventDbError::Invalid)
    }
}

impl ValidateDb for EventDB {
    /// Gets a course control (`GetCourseControl`).
    fn get_course_control(&self, id: Id<CourseControl>) -> Result<Arc<CourseControl>, ApplicationException> {
        self.stores.course_control_store.get(id).map_err(to_application_exception)
    }

    /// Checks that a course control id is present (`CheckCourseControlId`).
    fn check_course_control_id(&self, id: Id<CourseControl>) -> Result<(), ApplicationException> {
        self.stores.course_control_store.check_present(id).map_err(to_application_exception)
    }

    /// Gets a control point (`GetControl`).
    fn get_control(&self, id: Id<ControlPoint>) -> Result<Arc<ControlPoint>, ApplicationException> {
        self.stores.control_point_store.get(id).map_err(to_application_exception)
    }

    /// Checks that a control point id is present (`CheckControlId`).
    fn check_control_id(&self, id: Id<ControlPoint>) -> Result<(), ApplicationException> {
        self.stores.control_point_store.check_present(id).map_err(to_application_exception)
    }

    /// Checks that a course id is present (`CheckCourseId`).
    fn check_course_id(&self, id: Id<Course>) -> Result<(), ApplicationException> {
        self.stores.course_store.check_present(id).map_err(to_application_exception)
    }

    /// The ids of all the courses (`AllCourseIds`).
    fn all_course_ids(&self) -> Vec<Id<Course>> {
        self.stores.course_store.all_ids()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_map_util::NoMapProbe;
    use crate::undo::UndoMgr;

    /// A file of `rust/reference/corpus-fase2/TestFiles/eventdb` (read only).
    fn test_file(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../reference/corpus-fase2/TestFiles/eventdb")
            .join(name);
        path.to_string_lossy().into_owned()
    }

    /// Loads a test file with the given culture and no map reader.
    fn load(name: &str, culture_name: &str) -> EventDB {
        let mut event_db = EventDB::new(UndoMgr::new(5));
        event_db.load(&test_file(name), culture_name, &NoMapProbe).unwrap();
        event_db
    }

    /// The scales that have gaps for a control.
    fn gap_scales(event_db: &EventDB, id: i32) -> Vec<i32> {
        let control = event_db.get_control(Id::new(id)).unwrap();
        let mut scales: Vec<i32> = control.gaps.as_ref().unwrap().keys().copied().collect();
        scales.sort_unstable();
        scales
    }

    /// `EventDBTests.ValidateSampleEvent1`: an old `.coursescribe` file loads, gets sort orders by name and
    /// page sizes, and is valid.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn validate_sample_event1() {
        let event_db = load("sampleevent1.coursescribe", "en-US");
        event_db.validate().unwrap();
        assert!(event_db.path_name().unwrap().ends_with("sampleevent1.coursescribe"));

        let mut courses: Vec<(i32, String)> =
            event_db.all_courses().iter().map(|c| (c.sort_order, c.name.to_lowercase())).collect();
        courses.sort();
        assert!(!courses.is_empty());
        assert!(courses.iter().enumerate().all(|(i, (order, _))| *order == i as i32 + 1));
        assert!(courses.windows(2).all(|w| culture::compare_strings(&w[0].1, &w[1].1) <= 0));

        let ev = event_db.get_event();
        assert!(!ev.print_area_missing);
        assert_eq!((ev.print_area.page_width, ev.print_area.page_height), (850, 1100));
        assert!(event_db.all_courses().iter().all(|c| c.print_area.page_width > 0 && c.print_area.page_height > 0));
    }

    /// A culture without a region is an error when a page size must be chosen, as in C#.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn load_needs_a_region_for_unknown_page_sizes() {
        let mut event_db = EventDB::new(UndoMgr::new(5));
        let result = event_db.load(&test_file("sampleevent1.coursescribe"), "", &NoMapProbe);
        assert!(matches!(result, Err(EventDbError::DotNet(_))));
    }

    /// `EventDBTests.UpdateCircleGapsForItemScaling` and `DontUpdateCircleGapsForItemScaling`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn circle_gaps_for_item_scaling() {
        let event_db = load("CircleGapScaling_MapScale.ppen", "en-US");
        event_db.validate().unwrap();
        let control = event_db.get_control(Id::new(4)).unwrap();
        let gaps = control.gaps.as_ref().unwrap();
        assert!(gaps.contains_key(&5000) && gaps.contains_key(&10000));
        assert_eq!(gaps.get(&5000), gaps.get(&10000));
        assert_eq!(gap_scales(&event_db, 5), vec![10000]);
        assert_eq!(gap_scales(&event_db, 6), vec![10000, 15000]);

        let event_db = load("CircleGapScaling_15000.ppen", "en-US");
        event_db.validate().unwrap();
        assert_eq!(gap_scales(&event_db, 5), vec![5000, 15000]);
        assert_eq!(gap_scales(&event_db, 4), vec![10000, 15000]);
        assert_eq!(gap_scales(&event_db, 6), vec![15000]);

        let event_db = load("CircleGapScaling_MapScale_new.ppen", "en-US");
        event_db.validate().unwrap();
        assert_eq!(gap_scales(&event_db, 4), vec![5000]);
        assert_eq!(gap_scales(&event_db, 5), vec![10000]);
        assert_eq!(gap_scales(&event_db, 6), vec![15000]);
    }

    /// The default event, `change_event` and the change number (`EventDBTests.Event`, `HasChanged`).
    #[test]
    fn event_and_change_num() {
        let mut event_db = EventDB::new(UndoMgr::new(5));
        assert_eq!(*event_db.get_event(), Event::default());
        let before = event_db.change_num();

        event_db.undo_mgr_mut().begin_command(1, "event").unwrap();
        let e = Event {
            title: "Hello".to_string(),
            map_scale: 10000.0,
            all_controls_print_scale: 10000.0,
            ..Event::default()
        };
        event_db.change_event(&e).unwrap();
        event_db.undo_mgr_mut().end_command(1).unwrap();

        assert_eq!(event_db.get_event().title, "Hello");
        assert_ne!(event_db.change_num(), before);
        event_db.validate().unwrap();
        let db: &dyn ValidateDb = &event_db;
        assert!(db.check_course_id(Id::new(7)).is_err());
        assert!(db.all_course_ids().is_empty());

        event_db.undo().unwrap();
        assert_eq!(event_db.get_event().title, "");
    }

    /// Writes a modified copy of a corpus file to the temporary folder and returns its path.
    fn mutated_copy(source: &str, from: &str, to: &str, tag: &str) -> String {
        let text = std::fs::read_to_string(source).unwrap();
        assert!(text.contains(from), "pattern not in the source file");
        let path = std::env::temp_dir().join(format!("pp_core_g2_{tag}_{}.ppen", std::process::id()));
        std::fs::write(&path, text.replacen(from, to, 1)).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Regression (G2 B1): a huge `punch-pattern size` is a load error, not an allocation abort.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn huge_punch_pattern_size_is_a_load_error() {
        let source = test_file("../marymoor.ppen");
        let path = mutated_copy(&source, "<punch-pattern size=\"7\">", "<punch-pattern size=\"2147483647\">", "b1");
        let mut event_db = EventDB::new(UndoMgr::new(5));
        let result = event_db.load(&path, "en-US", &NoMapProbe);
        let _ = std::fs::remove_file(&path);
        assert!(result.is_err());
    }

    /// Regression (G2 I3): an id of `i32::MAX` does not overflow (wraps, as the unchecked C#).
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn max_id_does_not_panic_on_load() {
        let source = test_file("CircleGapScaling_15000.ppen");
        let path = mutated_copy(&source, "<control id=\"6\"", "<control id=\"2147483647\"", "i3");
        let mut event_db = EventDB::new(UndoMgr::new(5));
        let _ = event_db.load(&path, "en-US", &NoMapProbe);
        let _ = std::fs::remove_file(&path);
    }

    /// Regression (G2 I4): cyclic course control links give a query error instead of a hang or stack overflow,
    /// and `load_and_validate` rejects the file.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn cyclic_course_controls_are_an_error_not_a_hang() {
        let source = test_file("CircleGapScaling_15000.ppen");
        let path = mutated_copy(&source, "<next course-control=\"10\" />", "<next course-control=\"1\" />", "i4");
        let mut event_db = EventDB::new(UndoMgr::new(5));
        event_db.load(&path, "en-US", &NoMapProbe).unwrap();
        let course = event_db.all_course_ids()[0];
        let designator = crate::event_db::course_designator::CourseDesignator::new(course);
        assert!(crate::query_event::enum_legs(&event_db, &designator).is_err());
        let mut strict = EventDB::new(UndoMgr::new(5));
        let strict_result = strict.load_and_validate(&path, "en-US", &NoMapProbe);
        let _ = std::fs::remove_file(&path);
        assert!(strict_result.is_err());
    }
}
