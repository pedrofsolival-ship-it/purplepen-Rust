//! `VariationInfo`, `VariationInfo.VariationPath` and `VariationChoices`.

use super::course_control::CourseControl;
use crate::object_store::Id;
use crate::relay_variations::RelayVariations;
use pp_dotnet::error::DotNetError;
use std::fmt;

/// A path through the variations of a course (`VariationInfo.VariationPath`): every place where a course control
/// has `split` set, which course control is next.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VariationPath {
    /// The chosen course controls.
    choices: Vec<Id<CourseControl>>,
}

impl VariationPath {
    /// Creates a path from the chosen course controls.
    pub fn new(choices: impl IntoIterator<Item = Id<CourseControl>>) -> VariationPath {
        VariationPath { choices: choices.into_iter().collect() }
    }

    /// Number of choices (`Count`).
    pub fn count(&self) -> usize {
        self.choices.len()
    }

    /// A copy of the choices (`Choices`).
    pub fn choices(&self) -> Vec<Id<CourseControl>> {
        self.choices.clone()
    }

    /// The choice at an index (`this[i]`); an index out of range is the `ArgumentOutOfRangeException`, as a
    /// [`DotNetError::Argument`].
    pub fn get(&self, i: usize) -> Result<Id<CourseControl>, DotNetError> {
        self.choices.get(i).copied().ok_or_else(|| DotNetError::Argument("Index out of range".to_string()))
    }
}

impl fmt::Display for VariationPath {
    /// The ids joined with `|` (`ToString`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.choices.iter().map(|c| c.id.to_string()).collect();
        write!(f, "{}", parts.join("|"))
    }
}

/// Describes one variation of a course (`VariationInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VariationInfo {
    /// Variation code string, for example "ACE" (`CodeString`).
    pub code_string: String,
    /// Path in terms of course control ids; `None` for all variations (`Path`, may be null in C#).
    pub path: Option<VariationPath>,
    /// Team number, if any, 1-based (`Team`).
    pub team: Option<i32>,
    /// Leg number, if any, 1-based (`Leg`).
    pub leg: Option<i32>,
}

impl VariationInfo {
    /// Creates a variation without team and leg.
    pub fn new(code_string: &str, path: Option<VariationPath>) -> VariationInfo {
        VariationInfo { code_string: code_string.to_string(), path, team: None, leg: None }
    }

    /// Creates a variation with team and leg.
    pub fn with_team_leg(
        code_string: &str,
        path: Option<VariationPath>,
        team: Option<i32>,
        leg: Option<i32>,
    ) -> VariationInfo {
        VariationInfo { code_string: code_string.to_string(), path, team, leg }
    }

    /// The variation name (`Name`): `team.leg`, or the code string. When the code string is empty, the text
    /// `MiscText.AllVariations` is used; the caller passes it because the localized texts are not ported yet.
    pub fn name(&self, all_variations_text: &str) -> String {
        if let (Some(team), Some(leg)) = (self.team, self.leg) {
            format!("{team}.{leg}")
        } else if self.code_string.is_empty() {
            all_variations_text.to_string()
        } else {
            self.code_string.clone()
        }
    }
}

/// What kind of printout of variations is wanted (`VariationChoices.VariationChoicesKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VariationChoicesKind {
    /// All variations combined in one printout.
    Combined,
    /// All variations separately (the default).
    #[default]
    AllVariations,
    /// A selection of variations separately.
    ChosenVariations,
    /// A set of relay teams.
    ChosenTeams,
}

/// The choice of variations to print (`VariationChoices`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VariationChoices {
    /// The kind of choice (`Kind`).
    pub kind: VariationChoicesKind,
    /// The chosen variation codes, for `Kind == ChosenVariations` (`ChosenVariations`, null in C# until set).
    pub chosen_variations: Option<Vec<String>>,
    /// First team, for `Kind == ChosenTeams`; team 1 is the first team (`FirstTeam`).
    pub first_team: i32,
    /// Last team, for `Kind == ChosenTeams` (`LastTeam`).
    pub last_team: i32,
}

/// The data of a report of relay variations (`VariationReportData`).
#[derive(Debug, Clone)]
pub struct VariationReportData {
    /// The name of the course (`CourseName`).
    pub course_name: String,
    /// The relay variations of the course (`RelayVariations`).
    pub relay_variations: RelayVariations,
}

impl VariationReportData {
    /// Creates the report data (`new VariationReportData(courseName, relayVariations)`).
    pub fn new(course_name: &str, relay_variations: RelayVariations) -> VariationReportData {
        VariationReportData { course_name: course_name.to_string(), relay_variations }
    }
}
