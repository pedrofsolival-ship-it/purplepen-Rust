//! `SelectVariationsDialogViewModel`: the variations, teams or combined view to print. C# keeps the `EventDB`
//! as a property; here the event is a parameter of [`SelectVariationsDialogViewModel::set_course_id`], the only
//! place that reads it, so that the view model does not hold the controller.

use pp_core::event_db::{Course, EventDB, VariationChoices, VariationChoicesKind};
use pp_core::object_store::Id;
use pp_core::query_event::get_all_variations;

/// A variation that can be checked (`VariationItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariationItem {
    /// `CodeString`.
    pub code_string: String,
    /// `IsChecked`.
    pub is_checked: bool,
}

impl VariationItem {
    /// `new VariationItem(codeString, isChecked)`.
    pub fn new(code_string: &str, is_checked: bool) -> VariationItem {
        VariationItem { code_string: code_string.to_string(), is_checked }
    }
}

/// `SelectVariationsDialogViewModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectVariationsDialogViewModel {
    /// `CourseId` (set with [`SelectVariationsDialogViewModel::set_course_id`]).
    course_id: Id<Course>,
    /// `SelectedModeIndex`: 0 separate variations, 1 by leg (teams), 2 all variations together.
    pub selected_mode_index: i32,
    /// `UseIndividualVariations`.
    pub use_individual_variations: bool,
    /// `AvailableVariations`.
    pub available_variations: Vec<VariationItem>,
    /// `FirstTeam`.
    pub first_team: i32,
    /// `LastTeam`.
    pub last_team: i32,
    /// `FirstTeamNumber`.
    first_team_number: i32,
    /// `LastTeamNumber`.
    last_team_number: i32,
    course_has_relay_teams: bool,
}

impl Default for SelectVariationsDialogViewModel {
    fn default() -> Self {
        SelectVariationsDialogViewModel {
            course_id: Id::default(),
            selected_mode_index: 0,
            use_individual_variations: false,
            available_variations: Vec::new(),
            first_team: 1,
            last_team: 1,
            first_team_number: 1,
            last_team_number: 1,
            course_has_relay_teams: false,
        }
    }
}

impl SelectVariationsDialogViewModel {
    /// `CourseId` (get).
    pub fn course_id(&self) -> Id<Course> {
        self.course_id
    }

    /// `FirstTeamNumber`.
    pub fn first_team_number(&self) -> i32 {
        self.first_team_number
    }

    /// `LastTeamNumber`.
    pub fn last_team_number(&self) -> i32 {
        self.last_team_number
    }

    /// `HasTeams`.
    pub fn has_teams(&self) -> bool {
        self.last_team_number >= self.first_team_number && self.first_team_number >= 1 && self.course_has_relay_teams
    }

    /// `NumberOfTeams`.
    pub fn number_of_teams(&self) -> i32 {
        if self.has_teams() { self.last_team_number - self.first_team_number + 1 } else { 0 }
    }

    /// `ShowAllVariationsLabel`.
    pub fn show_all_variations_label(&self) -> bool {
        self.selected_mode_index == 2
    }

    /// `ShowSeparateVariationsLabel`.
    pub fn show_separate_variations_label(&self) -> bool {
        self.selected_mode_index == 0
    }

    /// `ShowByLegLabel`.
    pub fn show_by_leg_label(&self) -> bool {
        self.selected_mode_index == 1 && self.has_teams()
    }

    /// `ShowByLegNotAvailableLabel`.
    pub fn show_by_leg_not_available_label(&self) -> bool {
        self.selected_mode_index == 1 && !self.has_teams()
    }

    /// `ShowVariationPanel`.
    pub fn show_variation_panel(&self) -> bool {
        self.selected_mode_index == 0
    }

    /// `ShowTeamPanel`.
    pub fn show_team_panel(&self) -> bool {
        self.selected_mode_index == 1 && self.has_teams()
    }

    /// `ShowIndividualVariationList`.
    pub fn show_individual_variation_list(&self) -> bool {
        self.use_individual_variations
    }

    /// Sets `CourseId` and reads its variations and relay teams from the event (`OnCourseIdChanged`).
    pub fn set_course_id(&mut self, event_db: &EventDB, value: Id<Course>) {
        self.course_id = value;
        self.available_variations = get_all_variations(event_db, value)
            .unwrap_or_default()
            .into_iter()
            .map(|vi| VariationItem::new(&vi.code_string, false))
            .collect();
        match event_db.get_course(value) {
            Ok(course) if course.relay_settings.relay_teams > 0 => {
                self.first_team_number = course.relay_settings.first_team_number;
                self.last_team_number = self.first_team_number + course.relay_settings.relay_teams - 1;
                self.course_has_relay_teams = true;
                self.first_team = self.first_team_number;
                self.last_team = self.last_team_number;
            }
            _ => {
                self.first_team_number = 1;
                self.last_team_number = 1;
                self.course_has_relay_teams = false;
            }
        }
    }

    /// `VariationChoices` (get).
    pub fn variation_choices(&self) -> VariationChoices {
        let mut result = VariationChoices::default();
        match self.selected_mode_index {
            0 => {
                if self.use_individual_variations {
                    result.kind = VariationChoicesKind::ChosenVariations;
                    result.chosen_variations = Some(
                        self.available_variations
                            .iter()
                            .filter(|v| v.is_checked)
                            .map(|v| v.code_string.clone())
                            .collect(),
                    );
                } else {
                    result.kind = VariationChoicesKind::AllVariations;
                }
            }
            1 => {
                if self.has_teams() {
                    result.kind = VariationChoicesKind::ChosenTeams;
                    result.first_team = self.first_team;
                    result.last_team = if self.last_team < self.first_team { self.first_team } else { self.last_team };
                } else {
                    result.kind = VariationChoicesKind::AllVariations;
                }
            }
            2 => result.kind = VariationChoicesKind::Combined,
            _ => {}
        }
        result
    }

    /// `VariationChoices` (set).
    pub fn set_variation_choices(&mut self, value: &VariationChoices) {
        match value.kind {
            VariationChoicesKind::Combined => self.selected_mode_index = 2,
            VariationChoicesKind::AllVariations => {
                self.selected_mode_index = 0;
                self.use_individual_variations = false;
            }
            VariationChoicesKind::ChosenVariations => {
                self.selected_mode_index = 0;
                self.use_individual_variations = true;
                let chosen = value.chosen_variations.clone().unwrap_or_default();
                for item in &mut self.available_variations {
                    item.is_checked = chosen.contains(&item.code_string);
                }
            }
            VariationChoicesKind::ChosenTeams => {
                self.selected_mode_index = 1;
                if self.has_teams() {
                    self.first_team = value.first_team;
                    self.last_team = value.last_team;
                }
            }
        }
    }
}
