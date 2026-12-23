//! The event database (`EventDB.cs`), batch 2 of phase 2: the entities (lines 1 to 2762 of the C# file, except
//! `VariationReportData`, which is batch 4) and `ValidateInfo`.
//!
//! - [`kinds`] holds the enums `ControlPointKind`, `MapIssueKind`, `CourseKind`, `ControlLabelKind`, `DescriptionKind`.
//! - [`util`] holds `EventDBUtil`, the attribute helpers shared by the XML code.
//! - [`punch`] holds `PunchPattern` and `PunchcardFormat`.
//! - [`variation`] holds `VariationInfo`, `VariationPath` and `VariationChoices`.
//! - [`course_designator`] holds `CourseDesignator`.
//! - [`control_point`] holds `ControlPoint`, a storable object with XML reading and writing.
//! - [`relay`] holds `PartOptions`, `FixedBranchAssignments` and `RelaySettings`.
//! - [`course`] holds `Course`; [`course_control`] holds `CourseControl`.
//! - [`special`] holds `SpecialKind`, `LineKind`, `Special` and the embedded image type.
//! - [`leg`] holds `FlaggingKind`, `LegRoute` and `Leg`.
//! - [`validate`] holds `ValidateInfo` and the `ValidateDb` trait that batch 3 implements for `EventDB`.
//! - [`course_appearance`] holds `MapType`, `ItemScaling`, `PurpleColorBlend` and `CourseAppearance` (batch 3).
//! - [`print_area`] holds `PrintArea`; [`event`] holds `Event`; [`db`] holds `EventDB` with load, save and validate.

pub mod control_point;
pub mod course;
pub mod course_appearance;
pub mod course_control;
pub mod course_designator;
pub mod db;
pub mod event;
pub mod kinds;
pub mod leg;
pub mod map_crop;
pub mod print_area;
pub mod punch;
pub mod relay;
pub mod rust_only;
pub mod special;
pub mod util;
pub mod validate;
pub mod variation;

pub use control_point::ControlPoint;
pub use course::Course;
pub use course_appearance::{CourseAppearance, ItemScaling, MapType, PurpleColorBlend};
pub use course_control::CourseControl;
pub use course_designator::CourseDesignator;
pub use db::{EventDB, EventDbError, EventStores};
pub use event::Event;
pub use kinds::{ControlLabelKind, ControlPointKind, CourseKind, DescriptionKind, MapIssueKind};
pub use leg::{FlaggingKind, Leg, LegRoute};
pub use map_crop::{MapCrop, MapCropShape};
pub use print_area::PrintArea;
pub use punch::{PunchPattern, PunchcardFormat};
pub use relay::{FixedBranchAssignments, PartOptions, RelaySettings};
pub use special::{EmbeddedImage, LineKind, Special, SpecialKind};
pub use validate::{ValidateDb, ValidateInfo};
pub use variation::{VariationChoices, VariationChoicesKind, VariationInfo, VariationPath};
