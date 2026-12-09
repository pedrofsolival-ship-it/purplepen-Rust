//! `LegAssignmentsDialogViewModel`: the relay legs fixed to each branch.

use super::support::try_parse_int;
use pp_core::event_db::FixedBranchAssignments;
use std::sync::Arc;

/// The validation of the assignments (`ValidateAssignments`): the first error, `None` when they are valid.
pub type ValidateAssignments = Arc<dyn Fn(&FixedBranchAssignments) -> Option<String> + Send + Sync>;

/// A row of the grid (`LegAssignmentRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegAssignmentRow {
    /// The branch code (`Code`).
    pub code: char,
    /// The row is in an alternate group (`AlternateGroup`).
    pub alternate_group: bool,
    /// The legs, 1-based and separated by commas (`LegsText`).
    pub legs_text: String,
}

impl LegAssignmentRow {
    /// A row (`new LegAssignmentRow(code, alternateGroup)`).
    pub fn new(code: char, alternate_group: bool) -> LegAssignmentRow {
        LegAssignmentRow { code, alternate_group, legs_text: String::new() }
    }

    /// `Branch`.
    pub fn branch(&self) -> String {
        self.code.to_string()
    }

    /// `RowBackgroundColor`.
    pub fn row_background_color(&self) -> &'static str {
        if self.alternate_group { "#FFD0FFFF" } else { "White" }
    }

    /// `ParseLegs`: the 0-based legs of the text; fields that are not numbers are skipped.
    pub fn parse_legs(&self) -> Vec<i32> {
        if self.legs_text.trim().is_empty() {
            return Vec::new();
        }
        self.legs_text
            .split([' ', ';', ','])
            .filter(|s| !s.is_empty())
            .filter_map(|s| try_parse_int(s).map(|leg| leg - 1))
            .collect()
    }
}

/// `LegAssignmentsDialogViewModel`.
#[derive(Clone, Default)]
pub struct LegAssignmentsDialogViewModel {
    branch_codes: Vec<Vec<char>>,
    /// `Rows`.
    pub rows: Vec<LegAssignmentRow>,
    /// `ValidateAssignments`.
    pub validate_assignments: Option<ValidateAssignments>,
}

impl LegAssignmentsDialogViewModel {
    /// `BranchCodes` (get).
    pub fn branch_codes(&self) -> &[Vec<char>] {
        &self.branch_codes
    }

    /// `BranchCodes` (set): one row per code, the groups alternating.
    pub fn set_branch_codes(&mut self, value: Vec<Vec<char>>) {
        self.rows.clear();
        let mut alternate_group = true;
        for group in &value {
            for code in group {
                self.rows.push(LegAssignmentRow::new(*code, alternate_group));
            }
            alternate_group = !alternate_group;
        }
        self.branch_codes = value;
    }

    /// `FixedBranchAssignments` (get).
    pub fn fixed_branch_assignments(&self) -> FixedBranchAssignments {
        let mut result = FixedBranchAssignments::new();
        for row in &self.rows {
            for leg in row.parse_legs() {
                result.add_branch_assignment(row.code, leg);
            }
        }
        result
    }

    /// `FixedBranchAssignments` (set): fills the text of the branches that are fixed.
    pub fn set_fixed_branch_assignments(&mut self, value: &FixedBranchAssignments) {
        for row in &mut self.rows {
            if let Some(legs) = value.fixed_legs_for_branch(row.code) {
                row.legs_text = create_leg_text(legs);
            }
        }
    }

    /// `Validate`: the first error of the assignments, `None` if they are valid.
    pub fn validate(&self) -> Option<String> {
        self.validate_assignments.as_ref().and_then(|f| f(&self.fixed_branch_assignments()))
    }
}

/// `CreateLegText`: the legs, 1-based, separated by ", ".
fn create_leg_text(legs: &[i32]) -> String {
    legs.iter().map(|leg| (leg + 1).to_string()).collect::<Vec<_>>().join(", ")
}
