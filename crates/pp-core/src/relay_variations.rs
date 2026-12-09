//! The relay variations (`RelayVariations.cs`), batch 4 part B: the assignment of the variations of a forked
//! course to the teams and legs of a relay, the warnings about uneven branches, the validation of the fixed
//! branches and the CSV export (`CsvWriter`).
//!
//! The assignment is pseudo-random with a fixed seed, so the calls to the generator happen in exactly the same
//! order as in C# ([`DotNetRandom`] reproduces `System.Random` bit for bit). The forks are kept in an arena in
//! the order of the C# list `allForks`; the C# dictionary keyed by `Fork` is only looked up, never enumerated,
//! so it becomes a vector indexed by the position of the fork in that arena.

use crate::event_db::{Course, CourseControl, CourseDesignator, EventDB, FixedBranchAssignments, RelaySettings};
use crate::event_db::{VariationInfo, VariationPath};
use crate::object_store::{Id, ObjectStoreError};
use crate::query_event::{self, QueryError};
use crate::util::{self, NameStyle};
use pp_dotnet::dictionary::Dictionary;
use pp_dotnet::random::DotNetRandom;
use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

/// The seed of the generator, so that the randomness is deterministic (`new Random(8713527)`).
const RANDOM_SEED: i32 = 8_713_527;

/// `MiscText.BadLegNumber`: `{0}` is the leg number, `{1}` the branch code.
pub const BAD_LEG_NUMBER: &str = "'{0}' is not a valid leg number for branch '{1}'";
/// `MiscText.LegUsedTwice`: `{0}` is the leg number, `{1}` and `{2}` the branch codes.
pub const LEG_USED_TWICE: &str = "Leg {0} is assigned to both branch '{1}' and branch '{2}'";
/// `MiscText.LegAssignedOuterBranch`: `{0}` is the leg number, `{1}` the branch code.
pub const LEG_ASSIGNED_OUTER_BRANCH: &str =
    "Leg {0} never reaches branch '{1}': it was assigned to go a different way in a containing fork.";
/// `MiscText.LegNotAssigned`: `{0}` is the leg number, `{1}` the list of branch codes.
pub const LEG_NOT_ASSIGNED: &str = "Leg {0} should be assigned to one of branches {1}";

/// The errors of the relay variations.
#[derive(Debug, Clone, PartialEq)]
pub enum RelayVariationsError {
    /// An object of the event database was not found.
    Store(ObjectStoreError),
    /// A query on the event database failed.
    Query(Box<QueryError>),
    /// A team or leg number out of range, or an index out of range (`ArgumentOutOfRangeException`).
    ArgumentOutOfRange(String),
    /// A .NET argument exception (duplicate variation code in `ToDictionary`).
    Argument(String),
    /// A key is not in a dictionary (`KeyNotFoundException`).
    KeyNotFound(String),
    /// An integer division by zero (`DivideByZeroException`).
    DivideByZero,
    /// A split course control without alternatives (`NullReferenceException` in C#).
    NullReference(String),
    /// The C# code would loop forever: an unfixed leg reaches a fork whose branches are all fixed.
    NoFreeBranch,
    /// Writing the CSV file failed (`IOException`).
    Io(String),
}

impl fmt::Display for RelayVariationsError {
    /// Writes a short description.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelayVariationsError::Store(e) => write!(f, "{e}"),
            RelayVariationsError::Query(e) => write!(f, "{e}"),
            RelayVariationsError::ArgumentOutOfRange(s) => write!(f, "argument out of range: {s}"),
            RelayVariationsError::Argument(s) => write!(f, "invalid argument: {s}"),
            RelayVariationsError::KeyNotFound(s) => write!(f, "key not found: {s}"),
            RelayVariationsError::DivideByZero => write!(f, "attempted to divide by zero"),
            RelayVariationsError::NullReference(s) => write!(f, "missing object: {s}"),
            RelayVariationsError::NoFreeBranch => write!(f, "an unfixed leg reaches a fork with only fixed branches"),
            RelayVariationsError::Io(s) => write!(f, "input or output error: {s}"),
        }
    }
}

impl std::error::Error for RelayVariationsError {}

impl From<ObjectStoreError> for RelayVariationsError {
    /// Wraps a store error.
    fn from(e: ObjectStoreError) -> Self {
        RelayVariationsError::Store(e)
    }
}

impl From<QueryError> for RelayVariationsError {
    /// Wraps a query error.
    fn from(e: QueryError) -> Self {
        RelayVariationsError::Query(Box::new(e))
    }
}

/// The result of an operation of the relay variations.
type RelayResult<T> = Result<T, RelayVariationsError>;

/// An `int` division with the C# `DivideByZeroException` as an error and the wrap-around of unchecked C#.
fn int_div(a: i32, b: i32) -> RelayResult<i32> {
    if b == 0 { Err(RelayVariationsError::DivideByZero) } else { Ok(a.wrapping_div(b)) }
}

/// `(int)Util.Factorial(n)` for a number of branches: the `long` factorial truncated to an `int`.
fn int_factorial(n: usize) -> i32 {
    util::factorial(i32::try_from(n).unwrap_or(i32::MAX)) as i32
}

/// A count as a C# `int` (`List.Count`, `Array.Length`).
fn int_len(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Represents a fork or loop (`RelayVariations.Fork`).
#[derive(Debug, Clone)]
struct Fork {
    /// Control code at the start of the fork (`controlCode`).
    control_code: String,
    /// Is it a loop (`loop`)?
    loop_: bool,
    /// Number of legs that reach the start of this fork (`numLegsHere`).
    num_legs_here: i32,
    /// Number of branches or loops in this fork (`numBranches`).
    num_branches: usize,
    /// Number of branches that are not fixed; same as `num_branches` unless some are fixed
    /// (`numNonFixedBranches`).
    num_non_fixed_branches: i32,
    /// Codes of the branches (`codes`).
    codes: Vec<char>,
    /// If a leg is fixed to a branch, `fixed_legs[leg]` is that branch, else `None` (`fixedLegs`, with -1 in C#);
    /// the whole vector is `None` while no branch of the fork is fixed (null in C#).
    fixed_legs: Option<Vec<Option<usize>>>,
    /// For each branch, is it fixed to one or more legs (`fixedBranches`)? `None` while no branch is fixed.
    fixed_branches: Option<Vec<bool>>,
    /// Next fork, after the join point (`next`), as an index in the arena.
    next: Option<usize>,
    /// First fork along each branch (`subForks`), as indices in the arena.
    sub_forks: Vec<Option<usize>>,
}

impl Fork {
    /// The branch that a leg is fixed to, if any (`fixedLegs != null && fixedLegs[leg] >= 0`).
    fn fixed_branch_of_leg(&self, leg: usize) -> Option<usize> {
        self.fixed_legs.as_ref().and_then(|legs| legs.get(leg).copied().flatten())
    }

    /// Is the branch fixed to one or more legs (`fixedBranches != null && fixedBranches[branch]`)?
    fn branch_is_fixed(&self, branch: usize) -> bool {
        self.fixed_branches.as_ref().is_some_and(|fixed| fixed.get(branch).copied().unwrap_or(false))
    }
}

/// Represents a warning about an uneven branch (`RelayVariations.BranchWarning`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchWarning {
    /// Control code at the start of the fork (`ControlCode`).
    pub control_code: String,
    /// Number of legs on the branches that get more legs (`numMore`).
    pub num_more: i32,
    /// Codes of the branches that get more legs (`codeMore`).
    pub code_more: Vec<char>,
    /// Number of legs on the branches that get fewer legs (`numLess`).
    pub num_less: i32,
    /// Codes of the branches that get fewer legs (`codeLess`).
    pub code_less: Vec<char>,
}

/// Represents one assignment of a team to the legs on each fork (`RelayVariations.TeamAssignment`).
#[derive(Debug, Clone)]
struct TeamAssignment {
    /// For each fork (by arena index) and each leg, the branch indices taken: one for a fork, all in order for a
    /// loop, none when the leg does not reach the fork (`legAssignForFork[fork].branchForLeg[leg]`).
    leg_assign_for_fork: Vec<Vec<Vec<usize>>>,
    /// Total score for all forks (`totalScore`).
    total_score: i32,
}

impl TeamAssignment {
    /// Creates an empty assignment for a number of forks.
    fn new(fork_count: usize) -> TeamAssignment {
        TeamAssignment { leg_assign_for_fork: vec![Vec::new(); fork_count], total_score: 0 }
    }

    /// Do two teams have the same branches on every fork and leg (`Equals`)? The score is not compared.
    fn equals(&self, other: &TeamAssignment) -> bool {
        self.leg_assign_for_fork == other.leg_assign_for_fork
    }

    /// Is a leg of this team equal on one fork to a leg of another team (`LegEqualForFork`)?
    fn leg_equal_for_fork(&self, fork: usize, leg: usize, other: &TeamAssignment, other_leg: usize) -> bool {
        self.leg_assign_for_fork[fork][leg] == other.leg_assign_for_fork[fork][other_leg]
    }

    /// Is a leg of this team equal on all forks to a leg of another team (`LegEquals`)?
    fn leg_equals(&self, leg: usize, other: &TeamAssignment, other_leg: usize) -> bool {
        (0..self.leg_assign_for_fork.len()).all(|fork| self.leg_equal_for_fork(fork, leg, other, other_leg))
    }

    /// The variation code string of a leg (`GetVariationStringForLeg`).
    fn get_variation_string_for_leg(&self, forks: &[Fork], first_fork: Option<usize>, leg: usize) -> String {
        let mut builder = String::new();
        self.add_fork_to_string_builder(forks, first_fork, &mut builder, leg);
        builder
    }

    /// Appends the codes of a fork, its sub-forks and the following forks (`AddForkToStringBuilder`).
    fn add_fork_to_string_builder(&self, forks: &[Fork], fork: Option<usize>, builder: &mut String, leg: usize) {
        let Some(fork_index) = fork else {
            return;
        };
        let fork = &forks[fork_index];
        for &branch in &self.leg_assign_for_fork[fork_index][leg] {
            builder.push(fork.codes[branch]);
            self.add_fork_to_string_builder(forks, fork.sub_forks[branch], builder, leg);
        }
        self.add_fork_to_string_builder(forks, fork.next, builder, leg);
    }
}

/// The assignment of variations to relay teams and legs (`RelayVariations`).
///
/// The forks are scanned when the object is created (`ScanAllForks`); the teams are generated on the first call
/// of [`RelayVariations::get_variation`] (`GenerateAllTeams`).
#[derive(Debug, Clone)]
pub struct RelayVariations {
    /// Number of the first team (`firstTeamNumber`).
    first_team_number: i32,
    /// Number of teams (`numberTeams`).
    number_teams: i32,
    /// Number of legs (`numberLegs`).
    number_legs: i32,
    /// The legs fixed to branches, after validation (`fixedBranchAssignments`).
    fixed_branch_assignments: FixedBranchAssignments,
    /// The path of every variation by code string (`variationPaths`), or the error of building it, which C#
    /// throws when the teams are generated.
    variation_paths: Result<HashMap<String, Option<VariationPath>>, RelayVariationsError>,
    /// The first fork of the course (`firstForkInCourse`).
    first_fork_in_course: Option<usize>,
    /// All the forks, in the order they were found (`allForks`).
    all_forks: Vec<Fork>,
    /// Number of ways through the forks (`totalPossiblePaths`).
    total_possible_paths: i32,
    /// Minimum number of unique ways, given a particular leg (`minUniquePathsByLeg`).
    min_unique_paths_by_leg: Vec<i32>,
    /// The teams, each with the branches of every leg (`results`), generated on first use.
    results: OnceLock<Result<Vec<TeamAssignment>, RelayVariationsError>>,
    /// The warnings about uneven branches (`branchWarnings`).
    branch_warnings: Vec<BranchWarning>,
}

impl RelayVariations {
    /// Creates the assignment for a course (`new RelayVariations(eventDB, courseId, relaySettings)`).
    ///
    /// The forks are found and scanned here, and the paths of the variations are queried here, because the
    /// object keeps no reference to the event database. A negative number of teams or legs is an error (in C#
    /// the allocation of the arrays throws on first use).
    pub fn new(
        event_db: &EventDB,
        course_id: Id<Course>,
        settings: &RelaySettings,
    ) -> Result<RelayVariations, RelayVariationsError> {
        if settings.relay_legs < 0 || settings.relay_teams < 0 {
            return Err(RelayVariationsError::ArgumentOutOfRange("negative number of teams or legs".to_string()));
        }

        let mut relay_variations = RelayVariations {
            first_team_number: settings.first_team_number,
            number_teams: settings.relay_teams,
            number_legs: settings.relay_legs,
            fixed_branch_assignments: FixedBranchAssignments::new(),
            variation_paths: Ok(HashMap::new()),
            first_fork_in_course: None,
            all_forks: Vec::new(),
            total_possible_paths: 0,
            min_unique_paths_by_leg: Vec::new(),
            results: OnceLock::new(),
            branch_warnings: Vec::new(),
        };

        relay_variations.find_forks(event_db, course_id)?;

        // The validation only reads the topology of the forks, so it does not need the scan that C# runs first.
        relay_variations.fixed_branch_assignments = if settings.relay_branch_assignments.is_empty() {
            settings.relay_branch_assignments.clone()
        } else {
            relay_variations.validate_fixed_branches(&settings.relay_branch_assignments)
        };

        relay_variations.scan_all_forks();
        relay_variations.variation_paths = Self::query_variation_paths(event_db, course_id);
        Ok(relay_variations)
    }

    /// The paths of all the variations by code string
    /// (`QueryEvent.GetAllVariations(...).ToDictionary(vi => vi.CodeString, vi => vi.Path)`).
    fn query_variation_paths(
        event_db: &EventDB,
        course_id: Id<Course>,
    ) -> RelayResult<HashMap<String, Option<VariationPath>>> {
        let mut paths = HashMap::new();
        for variation in query_event::get_all_variations(event_db, course_id)? {
            if paths.contains_key(&variation.code_string) {
                return Err(RelayVariationsError::Argument(format!(
                    "An item with the same key has already been added. Key: {}",
                    variation.code_string
                )));
            }
            paths.insert(variation.code_string, variation.path);
        }
        Ok(paths)
    }

    /// The variation that a team runs on a leg; teams are numbered from the first team number and legs from 1
    /// (`GetVariation(team, leg)`).
    pub fn get_variation(&self, team: i32, leg: i32) -> Result<VariationInfo, RelayVariationsError> {
        let results = self.generate_all_teams()?;

        let end_team = self.first_team_number.wrapping_add(self.number_teams);
        if team < self.first_team_number || team >= end_team {
            return Err(RelayVariationsError::ArgumentOutOfRange(format!(
                "team numbers are from {} to {}",
                self.first_team_number,
                end_team.wrapping_sub(1)
            )));
        }
        if leg < 1 || leg > self.number_legs {
            return Err(RelayVariationsError::ArgumentOutOfRange(
                "leg numbers are from 1 to number of legs".to_string(),
            ));
        }

        let team_index = usize::try_from(team.wrapping_sub(self.first_team_number)).unwrap_or(usize::MAX);
        let leg_index = usize::try_from(leg - 1).unwrap_or(usize::MAX);
        let team_assignment = results
            .get(team_index)
            .ok_or_else(|| RelayVariationsError::ArgumentOutOfRange("Index was out of range".to_string()))?;
        let variation_string =
            team_assignment.get_variation_string_for_leg(&self.all_forks, self.first_fork_in_course, leg_index);
        let paths = self.variation_paths.as_ref().map_err(Clone::clone)?;
        let path =
            paths.get(&variation_string).ok_or_else(|| RelayVariationsError::KeyNotFound(variation_string.clone()))?;
        Ok(VariationInfo::with_team_leg(&variation_string, path.clone(), Some(team), Some(leg)))
    }

    /// The number of the first team (`FirstTeamNumber`).
    pub fn first_team_number(&self) -> i32 {
        self.first_team_number
    }

    /// The number of the last team (`LastTeamNumber`).
    pub fn last_team_number(&self) -> i32 {
        self.first_team_number.wrapping_add(self.number_teams).wrapping_sub(1)
    }

    /// The number of teams (`NumberOfTeams`).
    pub fn number_of_teams(&self) -> i32 {
        self.number_teams
    }

    /// The number of legs of the relay (`NumberOfLegs`).
    pub fn number_of_legs(&self) -> i32 {
        self.number_legs
    }

    /// The number of legs as an index bound.
    fn leg_count(&self) -> usize {
        usize::try_from(self.number_legs).unwrap_or(0)
    }

    /// The sets of branches that can be fixed to specific legs: the codes of every fork that is not a loop
    /// (`GetPossibleFixedBranches`).
    pub fn get_possible_fixed_branches(&self) -> Vec<Vec<char>> {
        self.all_forks.iter().filter(|fork| !fork.loop_).map(|fork| fork.codes.clone()).collect()
    }

    /// Validates the fixed branches and creates new assignments without the errors
    /// (`ValidateFixedBranches(assignments)`).
    pub fn validate_fixed_branches(&self, assignments: &FixedBranchAssignments) -> FixedBranchAssignments {
        self.validate_fixed_branches_with_errors(assignments).0
    }

    /// Validates the fixed branches; returns the assignments without the errors and the error messages
    /// (`ValidateFixedBranches(assignments, out errors)`).
    pub fn validate_fixed_branches_with_errors(
        &self,
        assignments: &FixedBranchAssignments,
    ) -> (FixedBranchAssignments, Vec<String>) {
        let mut result = FixedBranchAssignments::new();
        let mut errors = Vec::new();

        // All legs reach the first fork.
        let legs_reaching_here = vec![true; self.leg_count()];
        self.validate_fixed_branches_for_fork(
            assignments,
            self.first_fork_in_course,
            &legs_reaching_here,
            &mut result,
            &mut errors,
        );

        (result, errors)
    }

    /// Validates the fixed branches for a fork, its sub-forks and the following forks
    /// (`ValidateFixedBranchesForFork`).
    fn validate_fixed_branches_for_fork(
        &self,
        assignments: &FixedBranchAssignments,
        fork: Option<usize>,
        legs_reaching_here: &[bool],
        result: &mut FixedBranchAssignments,
        errors: &mut Vec<String>,
    ) {
        let Some(fork_index) = fork else {
            return;
        };
        let fork = &self.all_forks[fork_index];
        let number_legs = self.leg_count();

        if fork.loop_ {
            // Loops can't have fixed branches. Just validate sub-forks.
            for &sub_fork in &fork.sub_forks {
                self.validate_fixed_branches_for_fork(assignments, sub_fork, legs_reaching_here, result, errors);
            }
        } else {
            let mut code_for_leg: Vec<Option<char>> = vec![None; number_legs];

            for &code in &fork.codes {
                for &leg in assignments.fixed_legs_for_branch(code).unwrap_or(&[]) {
                    let leg_number = leg.wrapping_add(1).to_string();
                    let code_text = code.to_string();
                    let leg_index = usize::try_from(leg).ok().filter(|&l| l < number_legs);
                    let Some(leg_index) = leg_index else {
                        errors.push(format_text(BAD_LEG_NUMBER, &[&leg_number, &code_text]));
                        continue;
                    };
                    if let Some(other_code) = code_for_leg[leg_index] {
                        errors.push(format_text(LEG_USED_TWICE, &[&leg_number, &other_code.to_string(), &code_text]));
                    } else if !legs_reaching_here[leg_index] {
                        // This leg can't be assigned, because it doesn't ever reach here.
                        errors.push(format_text(LEG_ASSIGNED_OUTER_BRANCH, &[&leg_number, &code_text]));
                    } else {
                        code_for_leg[leg_index] = Some(code);
                    }
                }
            }

            // Are all legs that could reach here assigned to a branch?
            let all_legs_assigned =
                (0..number_legs).all(|leg| !(legs_reaching_here[leg] && code_for_leg[leg].is_none()));
            // Are all branches assigned one or more legs?
            let all_branches_assigned = fork.codes.iter().all(|&c| assignments.branch_is_fixed(c));

            if all_branches_assigned && !all_legs_assigned {
                let all_codes = fork.codes.iter().map(char::to_string).collect::<Vec<String>>().join(", ");
                for leg in 0..number_legs {
                    if legs_reaching_here[leg] && code_for_leg[leg].is_none() {
                        errors.push(format_text(LEG_NOT_ASSIGNED, &[&(leg + 1).to_string(), &all_codes]));
                    }
                }
            } else {
                for leg in 0..number_legs {
                    if let (true, Some(code)) = (legs_reaching_here[leg], code_for_leg[leg]) {
                        result.add_branch_assignment(code, int_len(leg));
                    }
                }
            }

            // Validate sub-forks, updating the legs reaching them based on any fixed branches.
            for (branch, &sub_fork) in fork.sub_forks.iter().enumerate() {
                let code = fork.codes[branch];
                let mut legs_reaching_sub_fork = legs_reaching_here.to_vec();
                if let Some(fixed_legs) = result.fixed_legs_for_branch(code) {
                    // Only allow legs that are fixed to this branch.
                    for (leg, reaching) in legs_reaching_sub_fork.iter_mut().enumerate() {
                        *reaching &= fixed_legs.contains(&int_len(leg));
                    }
                } else {
                    // Only allow legs that are NOT fixed to another branch.
                    for &other_code in &fork.codes {
                        if other_code == code {
                            continue;
                        }
                        if let Some(fixed_legs) = result.fixed_legs_for_branch(other_code) {
                            for (leg, reaching) in legs_reaching_sub_fork.iter_mut().enumerate() {
                                *reaching &= !fixed_legs.contains(&int_len(leg));
                            }
                        }
                    }
                }

                self.validate_fixed_branches_for_fork(assignments, sub_fork, &legs_reaching_sub_fork, result, errors);
            }
        }

        // Validate the next fork.
        self.validate_fixed_branches_for_fork(assignments, fork.next, legs_reaching_here, result, errors);
    }

    /// The warnings about branches that are used unevenly (`GetBranchWarnings`).
    pub fn get_branch_warnings(&self) -> &[BranchWarning] {
        &self.branch_warnings
    }

    /// The total number of different possible variations (`GetTotalPossiblePaths`).
    pub fn get_total_possible_paths(&self) -> i32 {
        self.total_possible_paths
    }

    /// Scans the forks: the legs at each fork, the warnings, the number of paths and the minimum number of unique
    /// paths per leg (`ScanAllForks`, after `FindForks`).
    fn scan_all_forks(&mut self) {
        self.branch_warnings = Vec::new();

        // Initial traverse of all forks to get the number of runners and the warnings at each branch.
        self.total_possible_paths = self.scan_fork(self.first_fork_in_course, self.number_legs, 1);

        // Determine minimum unique paths, per leg.
        self.min_unique_paths_by_leg =
            (0..self.leg_count()).map(|leg| self.calc_min_unique_paths(self.first_fork_in_course, leg, 1)).collect();
    }

    /// Generates all the teams on first use and returns them (`GenerateAllTeams`).
    fn generate_all_teams(&self) -> RelayResult<&[TeamAssignment]> {
        let results = self.results.get_or_init(|| {
            let paths = self.variation_paths.as_ref().map_err(Clone::clone)?;
            debug_assert_eq!(self.total_possible_paths, int_len(paths.len()));

            let mut generator = TeamGenerator {
                relay_variations: self,
                random: DotNetRandom::new(RANDOM_SEED),
                results: Vec::with_capacity(usize::try_from(self.number_teams).unwrap_or(0)),
            };
            for _ in 0..self.number_teams {
                let team = generator.generate_team()?;
                generator.results.push(team);
            }
            Ok(generator.results)
        });
        match results {
            Ok(teams) => Ok(teams.as_slice()),
            Err(e) => Err(e.clone()),
        }
    }

    /// Finds all the forks of the course (`FindForks`).
    fn find_forks(&mut self, event_db: &EventDB, course_id: Id<Course>) -> RelayResult<()> {
        let variation_mapping = query_event::get_variant_code_mapping(event_db, &CourseDesignator::new(course_id))?;

        self.all_forks = Vec::new();
        let first_course_control_id = event_db.get_course(course_id)?.first_course_control;
        self.first_fork_in_course =
            self.find_forks_to_join(event_db, &variation_mapping, first_course_control_id, Id::none())?;
        Ok(())
    }

    /// Scans the forks starting at a fork, updating the number of legs and generating warnings as needed; returns
    /// the number of paths through (`ScanFork`).
    fn scan_fork(
        &mut self,
        start_fork: Option<usize>,
        num_legs_on_this_fork: i32,
        total_paths_to_this_point: i32,
    ) -> i32 {
        let Some(fork_index) = start_fork else {
            return total_paths_to_this_point;
        };

        self.all_forks[fork_index].num_legs_here = num_legs_on_this_fork;
        let num_branches = self.all_forks[fork_index].num_branches;
        let sub_forks = self.all_forks[fork_index].sub_forks.clone();
        let next = self.all_forks[fork_index].next;

        if self.all_forks[fork_index].loop_ {
            let mut ways_through_loops = total_paths_to_this_point;

            for &sub_fork in &sub_forks {
                ways_through_loops =
                    ways_through_loops.wrapping_mul(self.scan_fork(sub_fork, num_legs_on_this_fork, 1));
            }

            ways_through_loops = ways_through_loops.wrapping_mul(int_factorial(num_branches));

            self.scan_fork(next, num_legs_on_this_fork, ways_through_loops)
        } else {
            // If there are fixed branches for this fork, put information about this into the fork.
            let number_legs = self.leg_count();
            let codes = self.all_forks[fork_index].codes.clone();
            let mut num_unfixed_legs_on_this_fork = num_legs_on_this_fork; // may be reduced below.
            let mut num_non_fixed_branches = int_len(num_branches); // may be reduced below.
            let mut non_fixed_codes = codes.clone();
            let mut fixed_branches: Option<Vec<bool>> = None;
            let mut fixed_legs: Option<Vec<Option<usize>>> = None;

            for (i, &code) in codes.iter().enumerate() {
                if let Some(legs) = self.fixed_branch_assignments.fixed_legs_for_branch(code) {
                    if let Some(position) = non_fixed_codes.iter().position(|&c| c == code) {
                        non_fixed_codes.remove(position);
                    }

                    fixed_branches.get_or_insert_with(|| vec![false; num_branches])[i] = true;

                    let fixed_legs = fixed_legs.get_or_insert_with(|| vec![None; number_legs]);
                    for &leg in legs {
                        if let Some(slot) = usize::try_from(leg).ok().and_then(|l| fixed_legs.get_mut(l)) {
                            *slot = Some(i);
                            num_unfixed_legs_on_this_fork = num_unfixed_legs_on_this_fork.wrapping_sub(1);
                        }
                    }

                    num_non_fixed_branches -= 1;
                }
            }

            {
                let fork = &mut self.all_forks[fork_index];
                fork.num_non_fixed_branches = num_non_fixed_branches;
                fork.fixed_branches = fixed_branches;
                fork.fixed_legs = fixed_legs;
            }

            let mut branches_more = 0;
            let mut legs_per_branch = 0;
            if num_non_fixed_branches != 0 {
                // Figure out how many legs per branch. May not be even.
                branches_more = num_unfixed_legs_on_this_fork.wrapping_rem(num_non_fixed_branches);
                legs_per_branch = num_unfixed_legs_on_this_fork.wrapping_div(num_non_fixed_branches);
            }

            if branches_more != 0 {
                // The number of branches doesn't evenly divide the number of legs that start here: warn.
                let split = usize::try_from(branches_more).unwrap_or(0).min(non_fixed_codes.len());
                self.branch_warnings.push(BranchWarning {
                    control_code: self.all_forks[fork_index].control_code.clone(),
                    num_more: legs_per_branch.wrapping_add(1),
                    code_more: non_fixed_codes[..split].to_vec(),
                    num_less: legs_per_branch,
                    code_less: non_fixed_codes[split..].to_vec(),
                });
            }

            let mut ways_through_branches: i32 = 0;

            for (i, &code) in codes.iter().enumerate() {
                let legs_this_branch = if self.all_forks[fork_index].branch_is_fixed(i) {
                    int_len(self.fixed_branch_assignments.fixed_legs_for_branch(code).map_or(0, <[i32]>::len))
                } else {
                    let index_of_code = non_fixed_codes.iter().position(|&c| c == code).map_or(-1, int_len);
                    if index_of_code < branches_more { legs_per_branch.wrapping_add(1) } else { legs_per_branch }
                };

                ways_through_branches = ways_through_branches.wrapping_add(self.scan_fork(
                    sub_forks[i],
                    legs_this_branch,
                    total_paths_to_this_point,
                ));
            }

            self.scan_fork(next, num_legs_on_this_fork, ways_through_branches)
        }
    }

    /// Scans the forks starting at a fork, returning the smallest number of unique paths for a leg
    /// (`CalcMinUniquePaths`).
    fn calc_min_unique_paths(&self, start_fork: Option<usize>, leg: usize, smallest_paths_to_this_point: i32) -> i32 {
        let Some(fork_index) = start_fork else {
            return smallest_paths_to_this_point;
        };
        let fork = &self.all_forks[fork_index];

        if fork.loop_ {
            let mut ways_through_loops = smallest_paths_to_this_point;

            for &sub_fork in &fork.sub_forks {
                ways_through_loops = ways_through_loops.wrapping_mul(self.calc_min_unique_paths(sub_fork, leg, 1));
            }

            ways_through_loops = ways_through_loops.wrapping_mul(int_factorial(fork.num_branches));

            self.calc_min_unique_paths(fork.next, leg, ways_through_loops)
        } else if let Some(branch) = fork.fixed_branch_of_leg(leg) {
            // Fixed leg.
            let ways = self.calc_min_unique_paths(fork.sub_forks[branch], leg, smallest_paths_to_this_point);
            self.calc_min_unique_paths(fork.next, leg, ways)
        } else {
            let mut min_ways_through_branches = i32::MAX;

            for (i, &sub_fork) in fork.sub_forks.iter().enumerate() {
                if !fork.branch_is_fixed(i) {
                    min_ways_through_branches = min_ways_through_branches.min(self.calc_min_unique_paths(
                        sub_fork,
                        leg,
                        smallest_paths_to_this_point,
                    ));
                }
            }
            min_ways_through_branches = min_ways_through_branches.wrapping_mul(fork.num_non_fixed_branches);

            self.calc_min_unique_paths(fork.next, leg, min_ways_through_branches)
        }
    }

    /// Finds the forks from a course control up to a join point, linking them; returns the first one
    /// (`FindForksToJoin`).
    fn find_forks_to_join(
        &mut self,
        event_db: &EventDB,
        variation_mapping: &Dictionary<Id<CourseControl>, char>,
        begin: Id<CourseControl>,
        join: Id<CourseControl>,
    ) -> RelayResult<Option<usize>> {
        let mut next_course_control_id = begin;
        let mut first_fork: Option<usize> = None;
        let mut last_fork: Option<usize> = None;

        // Traverse the course control links.
        while next_course_control_id.is_not_none() && next_course_control_id != join {
            let course_ctl = event_db.get_course_control(next_course_control_id)?;

            if course_ctl.split {
                let split_course_controls = course_ctl.split_course_controls.as_deref().ok_or_else(|| {
                    RelayVariationsError::NullReference("split course control without alternatives".to_string())
                })?;

                // Record information about the fork, and link it in.
                let num_branches = if course_ctl.loop_ {
                    split_course_controls.len().saturating_sub(1)
                } else {
                    split_course_controls.len()
                };
                let current_fork = self.all_forks.len();
                self.all_forks.push(Fork {
                    control_code: util::control_point_name(event_db, course_ctl.control, NameStyle::Medium)?,
                    loop_: course_ctl.loop_,
                    num_legs_here: 0,
                    num_branches,
                    num_non_fixed_branches: 0,
                    codes: vec!['\0'; num_branches],
                    fixed_legs: None,
                    fixed_branches: None,
                    next: None,
                    sub_forks: vec![None; num_branches],
                });

                if first_fork.is_none() {
                    first_fork = Some(current_fork);
                }
                if let Some(last) = last_fork {
                    self.all_forks[last].next = Some(current_fork);
                }
                last_fork = Some(current_fork);

                // Follow all of the alternate paths.
                let mut j = 0;
                for (i, &fork_start) in split_course_controls.iter().enumerate() {
                    if !(course_ctl.loop_ && i == 0) {
                        let code = *variation_mapping
                            .get(&fork_start)
                            .ok_or_else(|| RelayVariationsError::KeyNotFound(fork_start.id.to_string()))?;
                        self.all_forks[current_fork].codes[j] = code;
                        let sub_fork = self.find_forks_to_join(
                            event_db,
                            variation_mapping,
                            event_db.get_course_control(fork_start)?.next_course_control,
                            course_ctl.split_end,
                        )?;
                        self.all_forks[current_fork].sub_forks[j] = sub_fork;
                        j += 1;
                    }
                }

                next_course_control_id =
                    if course_ctl.loop_ { course_ctl.next_course_control } else { course_ctl.split_end };
            } else {
                next_course_control_id = course_ctl.next_course_control;
            }
        }

        Ok(first_fork)
    }
}

/// Replaces the placeholders `{0}`, `{1}`, ... of a text (`string.Format` with plain placeholders).
fn format_text(format: &str, args: &[&str]) -> String {
    let mut result = format.to_string();
    for (i, arg) in args.iter().enumerate() {
        result = result.replace(&format!("{{{i}}}"), arg);
    }
    result
}

/// The state of the generation of the teams: the generator and the teams made so far (`random` and `results`
/// of the C# class).
struct TeamGenerator<'a> {
    /// The scanned forks and settings.
    relay_variations: &'a RelayVariations,
    /// The deterministic generator (`random`).
    random: DotNetRandom,
    /// The teams generated so far (`results`).
    results: Vec<TeamAssignment>,
}

impl TeamGenerator<'_> {
    /// The forks, in the order of `allForks`.
    fn forks(&self) -> &[Fork] {
        &self.relay_variations.all_forks
    }

    /// Returns a potential team that doesn't duplicate previous teams or, failing that, with the minimum number
    /// of duplicates (`GenerateTeam`).
    fn generate_team(&mut self) -> RelayResult<TeamAssignment> {
        let mut min_dup_count = i32::MAX;
        let mut min_total_score = i32::MAX;
        let mut min_team: Option<TeamAssignment> = None;

        // Try 100 teams, first prioritizing number of complete duplicates, then prioritizing total score.
        for i in 0..100 {
            let team = self.generate_potential_team()?;
            let count_dups = int_len(self.results.iter().filter(|existing| existing.equals(&team)).count());
            let total_score = team.total_score;

            if count_dups < min_dup_count {
                // Duplicates take priority always.
                min_dup_count = count_dups;
                min_total_score = total_score;
                min_team = Some(team.clone());
            } else if count_dups == min_dup_count && total_score <= min_total_score {
                // If the number of duplicates is the same, then prioritize by score.
                if total_score == min_total_score && i >= 10 {
                    return Ok(team);
                }
                min_total_score = total_score;
                min_team = Some(team.clone());
            }

            if count_dups == 0 && total_score == 0 {
                return Ok(team); // can't be better than 0 on both measures.
            }
            if count_dups == 0 && i > 25 {
                break;
            }
        }

        min_team.ok_or_else(|| RelayVariationsError::NullReference("no team was generated".to_string()))
    }

    /// Generates one candidate team, leg by leg (`GeneratePotentialTeam`).
    fn generate_potential_team(&mut self) -> RelayResult<TeamAssignment> {
        let mut team_assignment = TeamAssignment::new(self.forks().len());

        for leg in 0..self.relay_variations.leg_count() {
            let score = self.add_leg_to_team_assignment(leg, &mut team_assignment)?;
            team_assignment.total_score = team_assignment.total_score.wrapping_add(score);
        }

        Ok(team_assignment)
    }

    /// Adds a leg with a low score to the assignment and returns the score of that leg
    /// (`AddLegToTeamAssignment`).
    fn add_leg_to_team_assignment(&mut self, leg: usize, team_assignment: &mut TeamAssignment) -> RelayResult<i32> {
        let mut min_score = i32::MAX;
        let mut count = 0;

        loop {
            self.add_fork_to_team_assignment(self.relay_variations.first_fork_in_course, leg, team_assignment)?;

            // Add an empty branch for forks that are not hit in this leg.
            for branch_for_leg in &mut team_assignment.leg_assign_for_fork {
                if branch_for_leg.len() == leg {
                    branch_for_leg.push(Vec::new());
                }
            }

            let score = self.score_leg_assignment(leg, team_assignment)?;

            if score == 0 {
                return Ok(score); // perfect enough to return.
            }
            if score <= min_score && count > 20 {
                return Ok(score); // good enough; as good as all previous and more than 20 considered.
            }
            if score <= min_score.wrapping_mul(4) / 3 && count > 50 {
                return Ok(score);
            }
            if score <= min_score.wrapping_mul(2) && count > 75 {
                return Ok(score);
            }
            if count > 100 {
                return Ok(score);
            }

            min_score = min_score.min(score);

            // RemoveForkFromTeamAssignment for every fork.
            for branch_for_leg in &mut team_assignment.leg_assign_for_fork {
                branch_for_leg.pop();
            }
            count += 1;
        }
    }

    /// Chooses the branches of a leg on a fork, the sub-forks that the leg reaches and the following forks
    /// (`AddForkToTeamAssignment`).
    fn add_fork_to_team_assignment(
        &mut self,
        fork: Option<usize>,
        leg: usize,
        team_assignment: &mut TeamAssignment,
    ) -> RelayResult<()> {
        let Some(fork_index) = fork else {
            return Ok(());
        };
        let relay_variations = self.relay_variations;
        let fork = &relay_variations.all_forks[fork_index];

        if fork.loop_ {
            let mut count = 0;
            let mut selected_loop;
            loop {
                selected_loop = self.random_loop(fork.num_branches);
                count += 1;
                if !(count < 200 && !validate_loop_assignment(&selected_loop, fork, fork_index, leg, team_assignment)?)
                {
                    break;
                }
            }

            team_assignment.leg_assign_for_fork[fork_index].push(selected_loop);

            // All subforks are reached.
            for &sub_fork in &fork.sub_forks {
                self.add_fork_to_team_assignment(sub_fork, leg, team_assignment)?;
            }
        } else {
            let selected_branch = if let Some(branch) = fork.fixed_branch_of_leg(leg) {
                // This is a fixed leg.
                branch
            } else {
                // Get the branches remaining to be used for this team.
                let mut possible_branches = get_possible_branches(fork)?;
                let branch_for_leg = &team_assignment.leg_assign_for_fork[fork_index];
                for (i, earlier) in branch_for_leg.iter().enumerate().take(leg) {
                    if fork.fixed_branch_of_leg(i).is_none()
                        && let Some(&used) = earlier.first()
                        && let Some(position) = possible_branches.iter().position(|&b| b == used)
                    {
                        possible_branches.remove(position);
                    }
                }
                // Pick a random one.
                let pick = self.random.next(int_len(possible_branches.len()));
                usize::try_from(pick)
                    .ok()
                    .and_then(|p| possible_branches.get(p).copied())
                    .ok_or_else(|| RelayVariationsError::ArgumentOutOfRange("Index was out of range".to_string()))?
            };

            // Store it.
            team_assignment.leg_assign_for_fork[fork_index].push(vec![selected_branch]);

            // Only visit the selected subfork.
            let sub_fork = fork
                .sub_forks
                .get(selected_branch)
                .copied()
                .ok_or_else(|| RelayVariationsError::ArgumentOutOfRange("Index was out of range".to_string()))?;
            self.add_fork_to_team_assignment(sub_fork, leg, team_assignment)?;
        }

        self.add_fork_to_team_assignment(fork.next, leg, team_assignment)
    }

    /// Checks how much the leg assignment duplicates previous legs of this team or the same leg of previous
    /// teams; 0 is perfect, higher is worse (`ScoreLegAssignment`).
    fn score_leg_assignment(&self, leg: usize, team_assignment: &TeamAssignment) -> RelayResult<i32> {
        let relay_variations = self.relay_variations;
        let results_count = int_len(self.results.len());
        let mut score: i32 = 0;

        // Check 1: check against previous teams on the same leg, add a penalty if too many are on the same
        // branch. Boost the penalty for the first leg and the first fork.
        let mut first_fork = true;
        for (fork_index, fork) in self.forks().iter().enumerate() {
            if fork.fixed_branch_of_leg(leg).is_some() {
                continue; // This is a fixed branch; nothing to score.
            }

            // The conversion of infinity or NaN saturates, as in .NET 9 and later.
            let allowed_similar_branches =
                (1.17 * (f64::from(results_count) / f64::from(fork.num_non_fixed_branches))).floor() as i32;
            let similar_branches = int_len(
                self.results
                    .iter()
                    .filter(|team| team.leg_equal_for_fork(fork_index, leg, team_assignment, leg))
                    .count(),
            );
            let mut penalty = similar_branches.wrapping_sub(allowed_similar_branches).max(0);
            if first_fork {
                penalty = penalty.wrapping_mul(3);
            }
            if leg == 0 {
                penalty = penalty.wrapping_mul(3);
            }
            score = score.wrapping_add(penalty);
            first_fork = false;
        }

        // Check 2: check against previous teams on the same leg.
        let min_unique_paths = relay_variations.min_unique_paths_by_leg[leg];
        let mut allowed_duplicates = int_div(results_count, min_unique_paths)?;
        if allowed_duplicates >= 1 {
            // Allow some slop after all options are used once.
            allowed_duplicates += (f64::from(allowed_duplicates) / 3.0).ceil() as i32;
        }
        let duplicates = int_len(self.results.iter().filter(|team| team.leg_equals(leg, team_assignment, leg)).count());

        score = score.wrapping_add(10_i32.wrapping_mul(duplicates.wrapping_sub(allowed_duplicates).max(0)));

        if relay_variations.number_legs <= min_unique_paths {
            // Check 3: check against previous legs on the same team, if they should be unique.
            for other_leg in 0..leg {
                if team_assignment.leg_equals(leg, team_assignment, other_leg) {
                    score = score.wrapping_add(100);
                }
            }
        }

        Ok(score)
    }

    /// A random order of the loops of a loop fork (`RandomLoop`).
    fn random_loop(&mut self, num_loops: usize) -> Vec<usize> {
        let mut loop_: Vec<usize> = (0..num_loops).collect();

        for i in (1..loop_.len()).rev() {
            // Pick a random number 0 through i inclusive.
            let j = usize::try_from(self.random.next(int_len(i + 1))).unwrap_or(0);
            loop_.swap(i, j);
        }

        loop_
    }
}

/// Is a loop order acceptable for a leg of a team (`ValidateLoopAssignment`)?
fn validate_loop_assignment(
    loop_: &[usize],
    fork: &Fork,
    fork_index: usize,
    leg: usize,
    team_assignment: &TeamAssignment,
) -> RelayResult<bool> {
    let branch_for_leg = &team_assignment.leg_assign_for_fork[fork_index];

    // Restriction 1: the first loop must be different for the first N legs (N is the number of loops).
    if leg < fork.num_branches {
        for other_branches in &branch_for_leg[..leg] {
            if !other_branches.is_empty() && other_branches.first() == loop_.first() {
                return Ok(false);
            }
        }
    }

    // Restriction 2: the entire loop must be as different as possible.
    let max_dups = int_div(int_len(leg), int_factorial(fork.num_branches))?;
    let dups = int_len(
        branch_for_leg.iter().filter(|branch| util::equal_arrays(Some(branch.as_slice()), Some(loop_))).count(),
    );
    Ok(dups <= max_dups)
}

/// The branches that the unfixed legs of a team use on a fork, each as often as legs take it
/// (`GetPossibleBranches`).
fn get_possible_branches(fork: &Fork) -> RelayResult<Vec<usize>> {
    let mut result = Vec::new();
    let mut branch = 0;
    for i in 0..usize::try_from(fork.num_legs_here).unwrap_or(0) {
        if fork.fixed_branch_of_leg(i).is_some() {
            continue;
        }
        if fork.num_branches == 0 {
            return Err(RelayVariationsError::DivideByZero);
        }

        // Skip any branches that are fixed to specific legs.
        if (0..fork.num_branches).all(|b| fork.branch_is_fixed(b)) {
            return Err(RelayVariationsError::NoFreeBranch);
        }
        while fork.branch_is_fixed(branch) {
            branch = (branch + 1) % fork.num_branches;
        }

        result.push(branch);

        branch = (branch + 1) % fork.num_branches;
    }
    Ok(result)
}

/// Writes the team assignments as a CSV file (`CsvWriter`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CsvWriter;

impl CsvWriter {
    /// Creates the writer.
    pub fn new() -> CsvWriter {
        CsvWriter
    }

    /// Writes the CSV file in ASCII with the line ends of Windows (`WriteCsv`).
    pub fn write_csv(&self, file_name: &str, relay_variations: &RelayVariations) -> Result<(), RelayVariationsError> {
        let text = self.csv_text(relay_variations)?;
        // Encoding.ASCII writes a question mark for every character outside ASCII.
        let bytes: Vec<u8> = text.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
        std::fs::write(file_name, bytes).map_err(|e| RelayVariationsError::Io(e.to_string()))
    }

    /// The text of the CSV file: the header line and one line per team (`WriteHeaderLine` and `WriteTeams`).
    pub fn csv_text(&self, relay_variations: &RelayVariations) -> Result<String, RelayVariationsError> {
        let mut text = String::from("Team");
        for leg_number in 1..=relay_variations.number_of_legs() {
            text.push_str(&format!(",Leg {leg_number}"));
        }
        text.push_str("\r\n");

        for team_number in relay_variations.first_team_number()..=relay_variations.last_team_number() {
            text.push_str(&team_number.to_string());
            for leg_number in 1..=relay_variations.number_of_legs() {
                text.push(',');
                text.push_str(&relay_variations.get_variation(team_number, leg_number)?.code_string);
            }
            text.push_str("\r\n");
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_map_util::NoMapProbe;
    use crate::undo::UndoMgr;

    /// A file of `rust/reference/corpus-fase2/TestFiles/relay` (read only).
    fn test_file(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../reference/corpus-fase2/TestFiles/relay")
            .join(name);
        path.to_string_lossy().into_owned()
    }

    /// Loads a relay test event with the culture "en-US" and no map reader.
    fn load(name: &str) -> EventDB {
        let mut event_db = EventDB::new(UndoMgr::new(5));
        event_db.load(&test_file(name), "en-US", &NoMapProbe).unwrap();
        event_db
    }

    /// The fixed branch assignments made of (code, leg) pairs.
    fn fixed(pairs: &[(char, i32)]) -> FixedBranchAssignments {
        let mut assignments = FixedBranchAssignments::new();
        for &(code, leg) in pairs {
            assignments.add_branch_assignment(code, leg);
        }
        assignments
    }

    /// The dump of the assignment in the format of `DumpAssignment` of `RelayVariationsTests`.
    fn dump_assignment(relay_assignment: &RelayVariations) -> String {
        let mut text = String::new();
        for team in relay_assignment.first_team_number()..=relay_assignment.last_team_number() {
            text.push_str(&format!("Team {team:>3}: \t"));
            for leg in 1..=relay_assignment.number_of_legs() {
                text.push('\t');
                text.push_str(&relay_assignment.get_variation(team, leg).unwrap().code_string);
            }
            text.push_str("\r\n");
        }
        text
    }

    /// Compares the dump of an assignment with a baseline, byte for byte (`ValidateRelayVariationsTest`).
    fn validate(file: &str, course: i32, settings: RelaySettings, baseline: &str) {
        let event_db = load(file);
        let relay_variations = RelayVariations::new(&event_db, Id::new(course), &settings).unwrap();
        let expected = std::fs::read(test_file(&format!("{baseline}.txt"))).unwrap();
        let actual = dump_assignment(&relay_variations).into_bytes();
        assert!(actual == expected, "the assignment differs from the baseline {baseline}.txt");
    }

    /// `PossiblePaths`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn possible_paths() {
        let event_db = load("relay.ppen");
        for (course, paths) in [(3, 2), (4, 6), (5, 6), (1, 37)] {
            let relays =
                RelayVariations::new(&event_db, Id::new(course), &RelaySettings::with_teams_and_legs(1, 6)).unwrap();
            assert_eq!(relays.get_total_possible_paths(), paths);
        }
    }

    /// `GenerateAssignment1` to `GenerateAssignment8`: the baselines without fixed branches.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn generate_assignments() {
        let teams_legs = RelaySettings::with_teams_and_legs;
        validate("relay.ppen", 3, teams_legs(64, 6), "twowayfork");
        validate("relay.ppen", 5, teams_legs(64, 6), "threeloop");
        validate("relay.ppen", 4, teams_legs(64, 6), "doublebranch");
        validate("relay.ppen", 6, teams_legs(64, 6), "loopwithbranches");
        validate("relay.ppen", 7, teams_legs(64, 5), "nestedbranches");
        validate("relay.ppen", 1, teams_legs(64, 5), "complexuneven");
        validate("harper.ppen", 2, RelaySettings::with_first_team(101, 10, 3), "harper1");
        validate("harper.ppen", 4, RelaySettings::with_first_team(201, 10, 3), "harper2");
    }

    /// `FixedBranches1` to `FixedBranches9`: the baselines with fixed branches.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn fixed_branches() {
        let with = |teams, legs, pairs: &[(char, i32)]| RelaySettings::with_assignments(teams, legs, fixed(pairs));
        validate("relay.ppen", 8, with(30, 5, &[('A', 3), ('A', 1)]), "twowayfixed");
        validate("relay.ppen", 7, with(30, 5, &[('A', 3), ('A', 1), ('B', 2), ('B', 0), ('A', 4)]), "nestedfixed");
        validate("relay.ppen", 7, with(30, 5, &[('A', 3), ('A', 1), ('A', 4)]), "nestedfixed2");
        validate("relay.ppen", 7, with(30, 5, &[('A', 3), ('A', 1), ('A', 4), ('A', 0)]), "nestedfixed3");
        validate("relay.ppen", 7, with(30, 5, &[('B', 0)]), "nestedfixed4");
        validate("relay.ppen", 9, with(30, 5, &[('B', 3)]), "fivewayfixed");
        validate("relay.ppen", 1, with(30, 7, &[('B', 6)]), "complexfixed");
        validate("relay.ppen", 1, with(30, 7, &[('B', 6), ('B', 0)]), "complexfixed2");
        validate("gaffle.ppen", 4, with(10, 3, &[('D', 0), ('H', 1), ('I', 2)]), "fixedinnnerbranch");
    }

    /// `BranchWarnings2` and `BranchWarnings3`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn branch_warnings() {
        let event_db = load("relay.ppen");
        let relays = RelayVariations::new(&event_db, Id::new(4), &RelaySettings::with_teams_and_legs(64, 5)).unwrap();
        let warnings = relays.get_branch_warnings();
        assert_eq!(warnings.len(), 2);
        assert_eq!((warnings[0].num_more, warnings[0].num_less), (3, 2));
        assert_eq!((warnings[0].code_more.clone(), warnings[0].code_less.clone()), (vec!['A'], vec!['B']));
        assert_eq!((warnings[1].num_more, warnings[1].num_less), (2, 1));
        assert_eq!((warnings[1].code_more.clone(), warnings[1].code_less.clone()), (vec!['C', 'D'], vec!['E']));

        let relays = RelayVariations::new(&event_db, Id::new(7), &RelaySettings::with_teams_and_legs(64, 4)).unwrap();
        let warnings = relays.get_branch_warnings();
        assert_eq!(warnings.len(), 1);
        assert_eq!((warnings[0].num_more, warnings[0].num_less), (1, 0));
        assert_eq!((warnings[0].code_more.clone(), warnings[0].code_less.clone()), (vec!['E', 'F'], vec!['G']));
    }

    /// `ValidateFixedBranches2`, `3`, `4` and `7`: the error messages and the cleaned assignments.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn validate_fixed_branches_errors() {
        let event_db = load("relay.ppen");
        let relays = RelayVariations::new(&event_db, Id::new(7), &RelaySettings::with_teams_and_legs(1, 4)).unwrap();
        let (result, errors) = relays.validate_fixed_branches_with_errors(&fixed(&[('A', -1), ('A', 4)]));
        assert_eq!(
            errors,
            vec![
                "'0' is not a valid leg number for branch 'A'".to_string(),
                "'5' is not a valid leg number for branch 'A'".to_string()
            ]
        );
        assert_eq!(result, FixedBranchAssignments::new());

        let relays = RelayVariations::new(&event_db, Id::new(4), &RelaySettings::with_teams_and_legs(1, 6)).unwrap();
        let (result, errors) =
            relays.validate_fixed_branches_with_errors(&fixed(&[('D', 1), ('D', 2), ('E', 2), ('E', 3)]));
        assert_eq!(errors, vec!["Leg 3 is assigned to both branch 'D' and branch 'E'".to_string()]);
        assert_eq!(result, fixed(&[('D', 1), ('D', 2), ('E', 3)]));

        let all = [('A', 0), ('A', 1), ('A', 2), ('B', 3), ('B', 4), ('B', 5)];
        let mut input = all.to_vec();
        input.extend([('C', 0), ('D', 3), ('D', 1), ('E', 5), ('E', 4)]);
        let (result, errors) = relays.validate_fixed_branches_with_errors(&fixed(&input));
        assert_eq!(errors, vec!["Leg 3 should be assigned to one of branches C, D, E".to_string()]);
        assert_eq!(result, fixed(&all));

        let event_db = load("gaffle.ppen");
        let relays = RelayVariations::new(&event_db, Id::new(4), &RelaySettings::with_teams_and_legs(10, 3)).unwrap();
        let good = fixed(&[('D', 0), ('H', 1), ('I', 2)]);
        let (result, errors) = relays.validate_fixed_branches_with_errors(&good);
        assert!(errors.is_empty());
        assert_eq!(result, good);
        let (_, errors) = relays.validate_fixed_branches_with_errors(&fixed(&[('D', 0), ('H', 1), ('I', 0), ('I', 2)]));
        assert_eq!(
            errors,
            vec![
                "Leg 1 never reaches branch 'I': it was assigned to go a different way in a containing fork."
                    .to_string()
            ]
        );
    }

    /// `ExportCsv` and `ExportCsv2`: the CSV export against its baselines, byte for byte.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn export_csv() {
        let event_db = load("relay.ppen");
        for (settings, baseline) in [
            (RelaySettings::with_teams_and_legs(143, 6), "doublebranch_baseline.csv"),
            (RelaySettings::with_first_team(101, 143, 6), "doublebranch_baseline2.csv"),
        ] {
            let relay_variations = RelayVariations::new(&event_db, Id::new(4), &settings).unwrap();
            let text = CsvWriter::new().csv_text(&relay_variations).unwrap();
            let expected = std::fs::read(test_file(baseline)).unwrap();
            assert!(text.into_bytes() == expected, "the CSV differs from the baseline {baseline}");
        }
    }

    /// Team and leg numbers out of range are errors, as the C# exceptions.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn get_variation_out_of_range() {
        let event_db = load("relay.ppen");
        let relays = RelayVariations::new(&event_db, Id::new(3), &RelaySettings::with_first_team(5, 2, 3)).unwrap();
        assert!(matches!(relays.get_variation(4, 1), Err(RelayVariationsError::ArgumentOutOfRange(_))));
        assert!(matches!(relays.get_variation(7, 1), Err(RelayVariationsError::ArgumentOutOfRange(_))));
        assert!(matches!(relays.get_variation(5, 4), Err(RelayVariationsError::ArgumentOutOfRange(_))));
        let variation = relays.get_variation(6, 3).unwrap();
        assert_eq!((variation.team, variation.leg), (Some(6), Some(3)));
        assert!(variation.path.is_some());
    }
}
