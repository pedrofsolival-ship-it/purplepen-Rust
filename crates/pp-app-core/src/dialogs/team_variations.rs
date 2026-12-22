//! `TeamVariationsDialogViewModel`: the relay variations report. Its commands (`Calculate`, `AssignLegs`,
//! `Export`) run from the events of the dialog, never inside `show_dialog` or `close` of the dialog service, so
//! they may lock the controller.

use super::{FileSaveViewModel, LegAssignmentsDialogViewModel};
use crate::{SharedController, lock_controller, ui_text};
use pp_core::controller::VariationExportFileType;
use pp_core::event_db::{FixedBranchAssignments, RelaySettings};
use pp_core::reports::Reports;
use pp_core::services::DialogService;
use std::path::Path;
use std::sync::Arc;

/// The relay variations report (`TeamVariationsDialogViewModel`).
#[derive(Clone)]
pub struct TeamVariationsDialogViewModel {
    /// `Controller`.
    pub controller: Option<SharedController>,
    /// `FirstTeamNumber`.
    pub first_team_number: i32,
    /// `NumberOfTeams`.
    pub number_of_teams: i32,
    /// `NumberOfLegs`.
    pub number_of_legs: i32,
    /// `HideVariationsOnMap`.
    pub hide_variations_on_map: bool,
    /// `FixedBranchAssignments`.
    pub fixed_branch_assignments: FixedBranchAssignments,
    /// `DefaultExportFileName`.
    pub default_export_file_name: String,
    /// `ReportBody`.
    pub report_body: String,
    /// The culture of the program, for the report.
    pub culture: String,
}

impl Default for TeamVariationsDialogViewModel {
    fn default() -> Self {
        TeamVariationsDialogViewModel {
            controller: None,
            first_team_number: 1,
            number_of_teams: 0,
            number_of_legs: 1,
            hide_variations_on_map: false,
            fixed_branch_assignments: FixedBranchAssignments::new(),
            default_export_file_name: String::new(),
            report_body: String::new(),
            culture: "en-US".to_string(),
        }
    }
}

impl TeamVariationsDialogViewModel {
    /// `RelaySettings` (get).
    pub fn relay_settings(&self) -> RelaySettings {
        RelaySettings::new(
            self.first_team_number,
            self.number_of_teams,
            self.number_of_legs,
            self.fixed_branch_assignments.clone(),
        )
    }

    /// `RelaySettings` (set).
    pub fn set_relay_settings(&mut self, value: &RelaySettings) {
        self.first_team_number = value.first_team_number;
        self.number_of_teams = value.relay_teams;
        self.number_of_legs = value.relay_legs;
        self.fixed_branch_assignments = value.relay_branch_assignments.clone();
    }

    /// `RefreshReport`: recomputes the report of the variations.
    pub fn refresh_report(&mut self) {
        let Some(shared) = self.controller.clone() else {
            self.report_body.clear();
            return;
        };
        let settings = self.relay_settings();
        let mut reports = Reports::new(&self.culture);
        let body = if settings.relay_teams == 0 {
            reports.create_relay_variation_not_created()
        } else {
            match lock_controller(&shared).get_variation_report_data(&settings) {
                Ok(data) => reports.create_relay_variation_report(&data),
                Err(e) => {
                    self.report_body = e.to_string();
                    return;
                }
            }
        };
        self.report_body = body.unwrap_or_default();
    }

    /// `CalculateCommand`.
    pub fn calculate(&mut self) {
        self.refresh_report();
    }

    /// `AssignLegsCommand`: opens the dialog of the leg assignments and, if accepted, keeps them.
    pub fn assign_legs(&mut self, dialogs: &dyn DialogService) {
        let Some(shared) = self.controller.clone() else {
            return;
        };
        let mut leg_vm = LegAssignmentsDialogViewModel::default();
        leg_vm.set_branch_codes(lock_controller(&shared).get_leg_assignment_codes().unwrap_or_default());
        leg_vm.set_fixed_branch_assignments(&self.fixed_branch_assignments);
        let number_of_legs = self.number_of_legs;
        let validator = Arc::clone(&shared);
        leg_vm.validate_assignments = Some(Arc::new(move |assignments: &FixedBranchAssignments| {
            lock_controller(&validator).validate_fixed_branch_assignments(number_of_legs, assignments).ok().flatten()
        }));
        if dialogs.show_dialog(&mut leg_vm) {
            self.fixed_branch_assignments = leg_vm.fixed_branch_assignments();
            self.refresh_report();
        }
    }

    /// `ExportCommand`: asks for a file and exports the report as XML or CSV.
    pub fn export(&mut self, dialogs: &dyn DialogService) {
        let Some(shared) = self.controller.clone() else {
            return;
        };
        let path = Path::new(&self.default_export_file_name);
        let mut save_vm = FileSaveViewModel {
            file_filters: ui_text::RELAY_VARIATION_EXPORT_FILTER().to_string(),
            file_filter_index: 1,
            default_extension: "xml".to_string(),
            show_overwrite_prompt: true,
            suggested_file_name: path.file_name().map(|n| n.to_string_lossy().into_owned()),
            initial_directory: path.parent().map(|d| d.to_string_lossy().into_owned()),
            ..FileSaveViewModel::default()
        };
        if !dialogs.show_dialog(&mut save_vm) {
            return;
        }
        let Some(file) = save_vm.selected_file else {
            return;
        };
        // The extension of the file says its type (the file dialog of the system does not tell which filter was chosen);
        // the filter decides for any other extension.
        let extension = Path::new(&file).extension().map(|e| e.to_string_lossy().to_lowercase());
        let export_file_type = match extension.as_deref() {
            Some("csv") => VariationExportFileType::Csv,
            Some("xml") => VariationExportFileType::Xml,
            _ if save_vm.file_filter_index == 2 => VariationExportFileType::Csv,
            _ => VariationExportFileType::Xml,
        };
        lock_controller(&shared).export_relay_variations_report(&self.relay_settings(), export_file_type, &file);
    }
}
