//! `CourseDesignator`: a course or part of a course for creating a course view.

use super::course::Course;
use super::variation::VariationInfo;
use crate::object_store::Id;
use std::fmt;
use std::hash::{Hash, Hasher};

/// Indicates a course, a part of it and a variation, for creating a course view (`CourseDesignator`). It is
/// immutable.
#[derive(Debug, Clone)]
pub struct CourseDesignator {
    /// Id of the course, none for all controls.
    course_id: Id<Course>,
    /// Which part of the course: -1 means all parts or not a multi-part course, 0 is the first part, and so on.
    part: i32,
    /// Which path through the variations, or `None` for all or no variations present.
    variation_info: Option<VariationInfo>,
}

impl CourseDesignator {
    /// The designator of all controls (`CourseDesignator.AllControls`).
    pub fn all_controls() -> CourseDesignator {
        CourseDesignator::new(Id::none())
    }

    /// Creates a designator for all parts of a course.
    pub fn new(course: Id<Course>) -> CourseDesignator {
        CourseDesignator { course_id: course, part: -1, variation_info: None }
    }

    /// Creates a designator for a part of a course (`part >= 0`, and `course` must not be none).
    pub fn with_part(course: Id<Course>, part: i32) -> CourseDesignator {
        debug_assert!(part >= 0);
        debug_assert!(course.is_not_none());
        CourseDesignator { course_id: course, part, variation_info: None }
    }

    /// Creates a designator for all parts of a variation of a course.
    pub fn with_variation(course: Id<Course>, variation_info: Option<VariationInfo>) -> CourseDesignator {
        CourseDesignator { course_id: course, part: -1, variation_info }
    }

    /// Creates a designator for a part of a variation of a course.
    pub fn with_variation_and_part(
        course: Id<Course>,
        variation_info: Option<VariationInfo>,
        part: i32,
    ) -> CourseDesignator {
        debug_assert!(part >= 0);
        debug_assert!(course.is_not_none());
        CourseDesignator { course_id: course, part, variation_info }
    }

    /// Is this the all controls designator (`IsAllControls`)?
    pub fn is_all_controls(&self) -> bool {
        self.course_id.is_none()
    }

    /// The opposite of [`CourseDesignator::is_all_controls`] (`IsNotAllControls`).
    pub fn is_not_all_controls(&self) -> bool {
        !self.is_all_controls()
    }

    /// The id of the course (`CourseId`).
    pub fn course_id(&self) -> Id<Course> {
        self.course_id
    }

    /// True when the designator is for all parts (`AllParts`).
    pub fn all_parts(&self) -> bool {
        self.part == -1
    }

    /// The part, -1 for all parts (`Part`).
    pub fn part(&self) -> i32 {
        self.part
    }

    /// The variation (`VariationInfo`).
    pub fn variation_info(&self) -> Option<&VariationInfo> {
        self.variation_info.as_ref()
    }

    /// True when a variation with a path is designated (`IsVariation`).
    pub fn is_variation(&self) -> bool {
        self.variation_info.as_ref().is_some_and(|v| v.path.is_some())
    }

    /// The same course and part, for all variations (`WithAllVariations`).
    pub fn with_all_variations(&self) -> CourseDesignator {
        if self.all_parts() {
            CourseDesignator::new(self.course_id)
        } else {
            CourseDesignator::with_part(self.course_id, self.part)
        }
    }

    /// The same course and variation, for all parts (`WithAllParts`).
    pub fn with_all_parts(&self) -> CourseDesignator {
        CourseDesignator::with_variation(self.course_id, self.variation_info.clone())
    }

    /// The same course and variation, for the given part (`WithPart`).
    pub fn with_part_of(&self, part: i32) -> CourseDesignator {
        CourseDesignator::with_variation_and_part(self.course_id, self.variation_info.clone(), part)
    }
}

impl PartialEq for CourseDesignator {
    /// Same course, same part, and the same variation when there is one (`Equals`).
    fn eq(&self, other: &Self) -> bool {
        self.course_id == other.course_id
            && self.part == other.part
            && self.is_variation() == other.is_variation()
            && (!self.is_variation() || self.variation_info == other.variation_info)
    }
}

impl Eq for CourseDesignator {}

impl Hash for CourseDesignator {
    /// Hashes the same things that `eq` compares (the C# code hashes the variation info even when it has no
    /// path, which breaks the hash contract; this does not).
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.course_id.hash(state);
        self.part.hash(state);
        if self.is_variation() {
            self.variation_info.hash(state);
        }
    }
}

impl fmt::Display for CourseDesignator {
    /// For example `Course 3, Part 1Var: AC/4|7` (`ToString`; the C# text has no separator before `Var:`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.all_parts() {
            write!(f, "Course {}", self.course_id.id)?;
        } else {
            write!(f, "Course {}, Part {}", self.course_id.id, self.part)?;
        }
        if let Some(v) = &self.variation_info {
            let path = v.path.as_ref().map(|p| p.to_string()).unwrap_or_default();
            write!(f, "Var: {}/{}", v.code_string, path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_db::variation::VariationPath;
    use std::collections::HashSet;

    /// Equality, hashing, the `with_*` conversions and the text of a designator.
    #[test]
    fn equality_and_conversions() {
        let course = Id::<Course>::new(3);
        let path = VariationPath::new([Id::new(4), Id::new(7)]);
        let var = VariationInfo::new("AC", Some(path));
        let d1 = CourseDesignator::with_variation_and_part(course, Some(var.clone()), 1);
        let d2 = CourseDesignator::with_variation_and_part(course, Some(var.clone()), 1);
        assert_eq!(d1, d2);
        assert_eq!(d1, d1.clone());
        assert_ne!(d1, d1.with_all_parts());
        assert_eq!(d1.with_all_variations(), CourseDesignator::with_part(course, 1));
        assert_eq!(d1.with_all_parts().with_part_of(1), d1);
        assert!(d1.is_variation());
        assert!(CourseDesignator::all_controls().is_all_controls());
        assert_eq!(d1.to_string(), "Course 3, Part 1Var: AC/4|7");
        let set: HashSet<CourseDesignator> = [d1.clone(), d2, CourseDesignator::new(course)].into_iter().collect();
        assert_eq!(set.len(), 2);

        // A variation info without a path is not a variation: equal to none.
        let no_path = CourseDesignator::with_variation(course, Some(VariationInfo::new("", None)));
        assert_eq!(no_path, CourseDesignator::new(course));
    }
}
