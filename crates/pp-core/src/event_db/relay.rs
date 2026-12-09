//! `PartOptions`, `FixedBranchAssignments` and `RelaySettings`.

use pp_dotnet::dictionary::Dictionary;
use std::hash::{Hash, Hasher};

/// Options of one part of a multi-part course (`PartOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PartOptions {
    /// Show the course finish of this part if it is not the last part (`ShowFinish`).
    pub show_finish: bool,
}

impl PartOptions {
    /// The default for parts that do not have part options set (`PartOptions.Default`).
    pub const DEFAULT: PartOptions = PartOptions { show_finish: false };
}

/// The legs that are fixed to each relay branch code (`FixedBranchAssignments`). The branch codes enumerate in
/// the order of a .NET `Dictionary`.
#[derive(Debug, Default)]
pub struct FixedBranchAssignments {
    /// For each branch code, the legs fixed to it (`fixedLegsByBranchCode`).
    fixed_legs_by_branch_code: Dictionary<char, Vec<i32>>,
}

impl FixedBranchAssignments {
    /// Creates an empty set of assignments.
    pub fn new() -> FixedBranchAssignments {
        FixedBranchAssignments::default()
    }

    /// Creates the assignments from a dictionary of legs by branch code (`new FixedBranchAssignments(dict)`).
    pub fn from_dictionary(fixed_legs: Dictionary<char, Vec<i32>>) -> FixedBranchAssignments {
        FixedBranchAssignments { fixed_legs_by_branch_code: fixed_legs }
    }

    /// Fixes a leg to a branch code (`AddBranchAssignment`).
    pub fn add_branch_assignment(&mut self, code: char, leg: i32) {
        if let Some(legs) = self.fixed_legs_by_branch_code.get(&code) {
            let mut legs = legs.clone();
            legs.push(leg);
            self.fixed_legs_by_branch_code.insert(code, legs);
        } else {
            self.fixed_legs_by_branch_code.insert(code, vec![leg]);
        }
    }

    /// Are there no assignments (`IsEmpty`)?
    pub fn is_empty(&self) -> bool {
        self.fixed_legs_by_branch_code.is_empty()
    }

    /// Does the branch code have fixed legs (`BranchIsFixed`)?
    pub fn branch_is_fixed(&self, code: char) -> bool {
        self.fixed_legs_by_branch_code.contains_key(&code)
    }

    /// The legs fixed to a branch code, or `None` when the branch is not fixed (`FixedLegsForBranch`, which throws
    /// `KeyNotFoundException` in that case).
    pub fn fixed_legs_for_branch(&self, code: char) -> Option<&[i32]> {
        self.fixed_legs_by_branch_code.get(&code).map(|legs| legs.as_slice())
    }

    /// All the (branch code, leg) pairs, in the enumeration order of the dictionary (`AllAssignments`).
    pub fn all_assignments(&self) -> Vec<(char, i32)> {
        let mut result = Vec::new();
        for (code, legs) in self.fixed_legs_by_branch_code.iter() {
            for leg in legs {
                result.push((*code, *leg));
            }
        }
        result
    }

    /// The branch codes sorted, for comparing and hashing independently of the dictionary order.
    fn sorted_codes(&self) -> Vec<char> {
        let mut codes: Vec<char> = self.fixed_legs_by_branch_code.keys().copied().collect();
        codes.sort_unstable();
        codes
    }
}

impl Clone for FixedBranchAssignments {
    /// Builds a new dictionary by adding the assignments in enumeration order, like the C# `Clone`, so the
    /// enumeration order of the copy is the same as the order of the original.
    fn clone(&self) -> Self {
        let mut other = FixedBranchAssignments::new();
        for (code, leg) in self.all_assignments() {
            other.add_branch_assignment(code, leg);
        }
        other
    }
}

impl PartialEq for FixedBranchAssignments {
    /// Same branch codes with the same legs in the same order (`Equals`).
    fn eq(&self, other: &Self) -> bool {
        if self.fixed_legs_by_branch_code.len() != other.fixed_legs_by_branch_code.len() {
            return false;
        }
        self.sorted_codes()
            .iter()
            .all(|code| self.fixed_legs_by_branch_code.get(code) == other.fixed_legs_by_branch_code.get(code))
    }
}

impl Eq for FixedBranchAssignments {}

impl Hash for FixedBranchAssignments {
    /// Hashes the assignments independently of the dictionary order (the C# class does not override
    /// `GetHashCode`, so its hash is the object identity; this one follows `eq`).
    fn hash<H: Hasher>(&self, state: &mut H) {
        for code in self.sorted_codes() {
            code.hash(state);
            self.fixed_legs_by_branch_code.get(&code).hash(state);
        }
    }
}

/// The relay settings of a course (`RelaySettings`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RelaySettings {
    /// Number of the first team (`firstTeamNumber`).
    pub first_team_number: i32,
    /// Number of teams for the relay (`relayTeams`).
    pub relay_teams: i32,
    /// Number of legs for the relay (`relayLegs`).
    pub relay_legs: i32,
    /// For a relay, the branch assignments (`relayBranchAssignments`).
    pub relay_branch_assignments: FixedBranchAssignments,
}

impl RelaySettings {
    /// Creates the settings with all the values (constructor with `firstTeamNumber`, `relayTeams`, `relayLegs`
    /// and `relayBranchAssignments`).
    pub fn new(
        first_team_number: i32,
        relay_teams: i32,
        relay_legs: i32,
        relay_branch_assignments: FixedBranchAssignments,
    ) -> RelaySettings {
        RelaySettings { first_team_number, relay_teams, relay_legs, relay_branch_assignments }
    }

    /// Creates the settings with the first team number 1 and branch assignments (constructor with `relayTeams`,
    /// `relayLegs` and `relayBranchAssignments`).
    pub fn with_assignments(
        relay_teams: i32,
        relay_legs: i32,
        relay_branch_assignments: FixedBranchAssignments,
    ) -> RelaySettings {
        RelaySettings::new(1, relay_teams, relay_legs, relay_branch_assignments)
    }

    /// Creates the settings with a first team number and no branch assignments (constructor with
    /// `firstTeamNumber`, `relayTeams` and `relayLegs`).
    pub fn with_first_team(first_team_number: i32, relay_teams: i32, relay_legs: i32) -> RelaySettings {
        RelaySettings::new(first_team_number, relay_teams, relay_legs, FixedBranchAssignments::new())
    }

    /// Creates the settings with the first team number 1 and no branch assignments (constructor with
    /// `relayTeams` and `relayLegs`).
    pub fn with_teams_and_legs(relay_teams: i32, relay_legs: i32) -> RelaySettings {
        RelaySettings::new(1, relay_teams, relay_legs, FixedBranchAssignments::new())
    }
}

impl Default for RelaySettings {
    /// No teams, one leg, first team number 1 (the C# default constructor).
    fn default() -> Self {
        RelaySettings::new(1, 0, 1, FixedBranchAssignments::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `FixedBranchAssignmentsEquals` of `EventDBTests`, with clone and enumeration order.
    #[test]
    fn fixed_branch_assignments_equals() {
        let mut a = FixedBranchAssignments::new();
        a.add_branch_assignment('A', 1);
        a.add_branch_assignment('B', 2);
        a.add_branch_assignment('B', 3);
        let other = a.clone();
        assert_eq!(a, other);
        assert_eq!(a.all_assignments(), vec![('A', 1), ('B', 2), ('B', 3)]);

        let mut other = FixedBranchAssignments::new();
        other.add_branch_assignment('A', 1);
        assert_ne!(other, a);
        assert_ne!(a, other);
        assert_eq!(a.fixed_legs_for_branch('B'), Some(&[2, 3][..]));
        assert!(!a.branch_is_fixed('C'));
    }

    /// Relay settings compare their branch assignments.
    #[test]
    fn relay_settings_equality() {
        let mut fixed = FixedBranchAssignments::new();
        fixed.add_branch_assignment('B', 1);
        let s = RelaySettings::new(10, 5, 6, fixed);
        assert_eq!(s, s.clone());
        assert_ne!(s, RelaySettings::with_first_team(10, 5, 6));
        assert_eq!(RelaySettings::default(), RelaySettings::with_teams_and_legs(0, 1));
    }
}
