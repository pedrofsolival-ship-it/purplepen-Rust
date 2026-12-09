//! `DistanceClimbViewModel.cs` (phase 5, batch 5.2c-1): the Distance/Climb view of the left column, with the
//! legs of the current course, their distance and climb, and the route options of the selected leg.
//!
//! As in the other view models of this crate, the controller is passed to each call, the observable properties
//! are fields read by the interface, and the setters run the reactions of C# (`OnSelectedLegChanged`,
//! `OnClimbChanged`) only when the value changes. The callbacks that a route row receives in C# (`setClimb`,
//! `resetClimb`) are methods of [`DistanceClimbViewModel`] that take the index of the route.

use pp_core::climb_source::TerrainModelState;
use pp_core::controller::{CommandStatus, Controller, ControllerResult};
use pp_core::distance_climb_report::{ClimbOrigin, DistanceClimbReport, LegDistanceMeasure, LegRouteMeasure};
use pp_core::event_db::ControlPointKind;

/// The colors of the routes that are not the best one, in turn (`otherColors`).
const OTHER_COLORS: [&str; 6] = ["#FF8C00", "#1F78F2", "#D933A6", "#00B3CC", "#996633", "#E63333"];
/// The color of the best route (`BestColor`).
const BEST_COLOR: &str = "#33FF00";

/// A distance in whole meters with thousands separators, "1,234 m" (`FormatMeters`). C# rounds with
/// `Math.Round` (ties to even) and formats with "#,##0" in the current culture; the separator here is the one
/// of the cultures of the baseline (en-US and en-GB), the other cultures being part of the localization batch.
pub fn format_meters(meters: f32) -> String {
    let rounded = f64::from(meters).round_ties_even();
    let digits = format!("{:.0}", rounded.abs());
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if rounded < 0.0 { "-" } else { "" };
    format!("{sign}{grouped} m")
}

/// Rounds to one decimal, ties to even, as `Math.Round(double, 1)` before the conversion to `decimal`.
fn round_one_decimal(value: f32) -> f64 {
    (f64::from(value) * 10.0).round_ties_even() / 10.0
}

/// One leg of the table (`DistanceClimbLegRow`).
#[derive(Debug, Clone, PartialEq)]
pub struct DistanceClimbLegRow {
    /// The measure of the leg (`Leg`).
    pub leg: LegDistanceMeasure,
    /// "S → 31" (`Label`).
    pub label: String,
    /// The distance (`DistanceText`).
    pub distance_text: String,
    /// The climb, "≈ " before a computed one; empty without climb (`ClimbText`).
    pub climb_text: String,
    /// The climb was computed from the terrain model (`IsClimbComputed`).
    pub is_climb_computed: bool,
}

impl DistanceClimbLegRow {
    /// The row of a leg.
    pub fn new(leg: LegDistanceMeasure) -> DistanceClimbLegRow {
        let label = format!("{} → {}", control_label(leg.kind1, &leg.label1), control_label(leg.kind2, &leg.label2));
        let distance_text = format_meters(leg.distance);
        let is_climb_computed = leg.climb_origin == ClimbOrigin::Computed;
        let climb_text = if leg.climb_origin == ClimbOrigin::None {
            String::new()
        } else {
            format!("{}{}", if is_climb_computed { "≈ " } else { "" }, format_meters(leg.climb))
        };
        DistanceClimbLegRow { leg, label, distance_text, climb_text, is_climb_computed }
    }

    /// The number of route options (`RouteCount`).
    pub fn route_count(&self) -> usize {
        self.leg.routes.len()
    }

    /// The leg has no route option (`HasNoRoutes`).
    pub fn has_no_routes(&self) -> bool {
        !self.leg.has_routes()
    }

    /// The row shows the same leg with the same texts (`SameAs`).
    pub fn same_as(&self, other: &DistanceClimbLegRow) -> bool {
        other.leg.control_id1 == self.leg.control_id1
            && other.leg.control_id2 == self.leg.control_id2
            && other.leg.course_control_id1 == self.leg.course_control_id1
            && other.leg.course_control_id2 == self.leg.course_control_id2
            && other.label == self.label
            && other.distance_text == self.distance_text
            && other.climb_text == self.climb_text
            && other.route_count() == self.route_count()
    }
}

fn control_label(kind: ControlPointKind, label: &str) -> String {
    DistanceClimbReport::leg_end_label(kind, label)
}

/// One route option of the selected leg (`DistanceClimbRouteRow`).
#[derive(Debug, Clone, PartialEq)]
pub struct DistanceClimbRouteRow {
    /// The index of the route in the leg (`RouteIndex`).
    pub route_index: usize,
    /// The shortest route (`IsBest`).
    pub is_best: bool,
    /// The color of the route on the map (`Color`).
    pub color: String,
    /// The length (`DistanceText`).
    pub distance_text: String,
    /// The climb in meters, one decimal (`Climb`, a decimal in C#).
    pub climb: Option<f64>,
    /// The climb was entered by hand (`IsManual`).
    pub is_manual: bool,
    /// The climb was computed (`IsComputed`).
    pub is_computed: bool,
    /// "± 3 m" for a computed climb (`UncertaintyText`).
    pub uncertainty_text: String,
}

impl DistanceClimbRouteRow {
    /// An empty row for a route index.
    pub fn new(route_index: usize) -> DistanceClimbRouteRow {
        DistanceClimbRouteRow {
            route_index,
            is_best: false,
            color: BEST_COLOR.to_string(),
            distance_text: String::new(),
            climb: None,
            is_manual: false,
            is_computed: false,
            uncertainty_text: String::new(),
        }
    }

    /// The number shown, from 1 (`Number`).
    pub fn number(&self) -> usize {
        self.route_index + 1
    }

    /// Shows a route; `color_index` counts the routes that are not the best one (`Update`). Setting the climb
    /// here does not change the event (the `updating` guard of C#).
    pub fn update(&mut self, route: &LegRouteMeasure, color_index: usize) {
        self.is_best = route.is_best;
        self.color = if route.is_best {
            BEST_COLOR.to_string()
        } else {
            OTHER_COLORS[color_index % OTHER_COLORS.len()].to_string()
        };
        self.distance_text = format_meters(route.length);
        let new_climb = round_one_decimal(route.climb);
        if self.climb != Some(new_climb) {
            self.climb = Some(new_climb);
        }
        self.is_manual = route.climb_origin == ClimbOrigin::Manual;
        self.is_computed = route.climb_origin == ClimbOrigin::Computed;
        self.uncertainty_text =
            if self.is_computed { format!("± {}", format_meters(route.climb_uncertainty)) } else { String::new() };
    }
}

/// The Distance/Climb view (`DistanceClimbViewModel`).
#[derive(Debug, Clone, PartialEq)]
pub struct DistanceClimbViewModel {
    /// The legs of the current course (`Legs`).
    pub legs: Vec<DistanceClimbLegRow>,
    /// The route options of the selected leg (`Routes`).
    pub routes: Vec<DistanceClimbRouteRow>,
    /// The index in `legs` of the selected leg (`SelectedLeg`).
    pub selected_leg: Option<usize>,
    /// There are legs (`HasLegs`).
    pub has_legs: bool,
    /// `TotalDistanceText`.
    pub total_distance_text: String,
    /// `TotalClimbText`.
    pub total_climb_text: String,
    /// `TotalClimbUncertaintyText`.
    pub total_climb_uncertainty_text: String,
    /// The state of the terrain model (`TerrainState`).
    pub terrain_state: TerrainModelState,
    /// Contours whose level is ambiguous or unknown (`UncertainContours`).
    pub uncertain_contours: usize,
    /// Legs without route options (`LegsWithoutRoutes`).
    pub legs_without_routes: i32,
    /// The course has a leg from the map issue point (`HasMapIssueLeg`).
    pub has_map_issue_leg: bool,
    /// `MapIssueDistanceText`.
    pub map_issue_distance_text: String,
    /// A route is being drawn (`IsDrawingRoute`).
    pub is_drawing_route: bool,
    /// `ApplyClimbToCourseCommand.CanExecute`, updated by [`DistanceClimbViewModel::update`].
    pub can_apply_climb_to_course: bool,
    /// `DrawRouteCommand.CanExecute`, updated by `update` and by the selection of a leg.
    pub can_draw_route: bool,
    /// `SaveRouteCommand.CanExecute`, updated by `update`.
    pub can_save_route: bool,
}

impl Default for DistanceClimbViewModel {
    fn default() -> Self {
        DistanceClimbViewModel {
            legs: Vec::new(),
            routes: Vec::new(),
            selected_leg: None,
            has_legs: false,
            total_distance_text: String::new(),
            total_climb_text: String::new(),
            total_climb_uncertainty_text: String::new(),
            terrain_state: TerrainModelState::NoOcadMap,
            uncertain_contours: 0,
            legs_without_routes: 0,
            has_map_issue_leg: false,
            map_issue_distance_text: String::new(),
            is_drawing_route: false,
            can_apply_climb_to_course: false,
            can_draw_route: false,
            can_save_route: false,
        }
    }
}

impl DistanceClimbViewModel {
    /// The selected leg row (`SelectedLeg`).
    pub fn selected_leg_row(&self) -> Option<&DistanceClimbLegRow> {
        self.selected_leg.and_then(|i| self.legs.get(i))
    }

    /// A leg is selected (`HasSelectedLeg`).
    pub fn has_selected_leg(&self) -> bool {
        self.selected_leg_row().is_some()
    }

    /// `IsTerrainNotConfigured`.
    pub fn is_terrain_not_configured(&self) -> bool {
        self.terrain_state == TerrainModelState::NotConfigured
    }

    /// `IsTerrainBuilding`.
    pub fn is_terrain_building(&self) -> bool {
        self.terrain_state == TerrainModelState::Building
    }

    /// `IsTerrainUnavailable`.
    pub fn is_terrain_unavailable(&self) -> bool {
        self.terrain_state == TerrainModelState::NoContours || self.terrain_state == TerrainModelState::Failed
    }

    /// `IsTerrainReady`.
    pub fn is_terrain_ready(&self) -> bool {
        self.terrain_state == TerrainModelState::Ready
    }

    /// `CanConfigureTerrain`.
    pub fn can_configure_terrain(&self) -> bool {
        self.terrain_state != TerrainModelState::NoOcadMap
    }

    /// `HasUncertainContours`.
    pub fn has_uncertain_contours(&self) -> bool {
        self.uncertain_contours > 0
    }

    /// `HasLegsWithoutRoutes`.
    pub fn has_legs_without_routes(&self) -> bool {
        self.legs_without_routes > 0
    }

    /// Refreshes the view from the report of the controller and returns the report, whose routes the main window
    /// draws over the course (`Update`).
    pub fn update(&mut self, controller: &mut Controller) -> ControllerResult<DistanceClimbReport> {
        let report = controller.get_distance_climb_report()?;

        // Rebuilding the rows would clear the selection of the table: only rebuild when the rows changed.
        let new_rows: Vec<DistanceClimbLegRow> = report.legs.iter().cloned().map(DistanceClimbLegRow::new).collect();
        let same = new_rows.len() == self.legs.len() && new_rows.iter().zip(&self.legs).all(|(a, b)| a.same_as(b));
        if !same {
            self.legs = new_rows;
            self.selected_leg = None;
        }

        self.has_legs = !self.legs.is_empty();
        self.total_distance_text = format_meters(report.total_distance);
        self.total_climb_text = format_meters(report.total_climb);
        self.total_climb_uncertainty_text = if report.legs_with_computed_climb > 0 {
            format!("± {}", format_meters(report.total_climb_uncertainty))
        } else {
            String::new()
        };
        self.terrain_state = controller.terrain_model_state();
        self.uncertain_contours = controller
            .terrain_model()
            .map_or(0, |terrain| terrain.model.ambiguous_contours() + terrain.model.unlevelled_contours());
        self.can_apply_climb_to_course = self.has_legs;
        self.legs_without_routes = report.legs_without_routes;
        self.has_map_issue_leg = report.map_issue_leg.is_some();
        self.map_issue_distance_text =
            report.map_issue_leg.as_ref().map(|leg| format_meters(leg.distance)).unwrap_or_default();

        // Follow the leg selected on the map, without selecting it again in the controller.
        let selected = controller.get_selected_leg()?.and_then(|(control_id1, control_id2)| {
            self.legs.iter().position(|row| row.leg.control_id1 == control_id1 && row.leg.control_id2 == control_id2)
        });
        if selected != self.selected_leg {
            self.selected_leg = selected;
        }
        self.update_routes();

        self.is_drawing_route = controller.is_drawing_leg_route();
        self.can_draw_route = self.compute_can_draw_route(controller)?;
        self.can_save_route = controller.is_drawing_leg_route();
        Ok(report)
    }

    /// Ends the route being drawn (`SaveRoute`).
    pub fn save_route(&mut self, controller: &mut Controller) {
        controller.finish_leg_route();
    }

    /// `CanSaveRoute`.
    pub fn compute_can_save_route(&self, controller: &Controller) -> bool {
        controller.is_drawing_leg_route()
    }

    fn update_routes(&mut self) {
        let routes: Vec<LegRouteMeasure> =
            self.selected_leg_row().map(|row| row.leg.routes.clone()).unwrap_or_default();
        self.routes.truncate(routes.len());
        while self.routes.len() < routes.len() {
            self.routes.push(DistanceClimbRouteRow::new(self.routes.len()));
        }
        let mut color_index = 0;
        for (row, route) in self.routes.iter_mut().zip(&routes) {
            let index = if route.is_best {
                0
            } else {
                color_index += 1;
                color_index - 1
            };
            row.update(route, index);
        }
    }

    /// The user selected a leg in the table: selects it in the controller (`OnSelectedLegChanged`).
    pub fn set_selected_leg(&mut self, controller: &mut Controller, value: Option<usize>) -> ControllerResult<()> {
        if self.selected_leg == value {
            return Ok(());
        }
        self.selected_leg = value;
        if let Some(row) = self.selected_leg_row() {
            let (cc1, cc2) = (row.leg.course_control_id1, row.leg.course_control_id2);
            controller.select_leg(cc1, cc2)?;
        }
        self.update_routes();
        self.can_draw_route = self.compute_can_draw_route(controller)?;
        Ok(())
    }

    /// The user changed the climb of a route (`OnClimbChanged` of the row, then `SetClimb`).
    pub fn set_route_climb(
        &mut self,
        controller: &mut Controller,
        route_index: usize,
        value: Option<f64>,
    ) -> ControllerResult<()> {
        let Some(row) = self.routes.get_mut(route_index) else {
            return Ok(());
        };
        if row.climb == value {
            return Ok(());
        }
        row.climb = value;
        let Some(leg) = self.selected_leg_row() else {
            return Ok(());
        };
        let (id1, id2) = (leg.leg.control_id1, leg.leg.control_id2);
        controller.set_leg_route_climb(id1, id2, route_index as i32, value.unwrap_or(0.0) as f32)
    }

    /// The reset button of a route: the climb is computed again (`ResetClimbCommand` of the row, `ResetClimb`).
    pub fn reset_climb(&mut self, controller: &mut Controller, route_index: usize) -> ControllerResult<()> {
        let Some(leg) = self.selected_leg_row() else {
            return Ok(());
        };
        let (id1, id2) = (leg.leg.control_id1, leg.leg.control_id2);
        controller.reset_leg_route_climb_to_auto(id1, id2, route_index as i32)
    }

    /// Copies the measured climb into the course (`ApplyClimbToCourse`).
    pub fn apply_climb_to_course(&mut self, controller: &mut Controller) -> ControllerResult<()> {
        controller.apply_measured_climb_to_course()?;
        Ok(())
    }

    /// Starts drawing a route for the selected leg (`DrawRoute`).
    pub fn draw_route(&mut self, controller: &mut Controller) -> ControllerResult<()> {
        controller.begin_add_leg_route()
    }

    /// `CanDrawRoute`.
    pub fn compute_can_draw_route(&self, controller: &mut Controller) -> ControllerResult<bool> {
        Ok(self.selected_leg_row().is_some() && controller.can_add_leg_route()? == CommandStatus::Enabled)
    }

    /// Deletes a route of the selected leg (`DeleteRoute`).
    pub fn delete_route(&mut self, controller: &mut Controller, route_index: usize) -> ControllerResult<()> {
        let Some(leg) = self.selected_leg_row() else {
            return Ok(());
        };
        if route_index >= self.routes.len() {
            return Ok(());
        }
        let (id1, id2) = (leg.leg.control_id1, leg.leg.control_id2);
        controller.remove_leg_route(id1, id2, route_index as i32)
    }
}
