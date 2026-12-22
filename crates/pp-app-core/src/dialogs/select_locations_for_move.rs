//! `SelectLocationsForMoveDialogViewModel`: the owned window that picks the locations of "move all controls".
//!
//! The state that the controller callbacks change lives in an `Arc<Mutex<..>>` shared with them. The callbacks
//! (`ControlSelected`, `LocationSelected`) receive the controller from the mode that calls them, with its lock
//! held, so they never lock the controller. The commands that start from the window (`start`, `back`, `confirm`,
//! `handle_closing`) lock the controller first and the state second, the same order as the callbacks; they must
//! be called by the interface from its events, never inside `show_dialog` or `close` of the dialog service. The
//! variants `*_with` take a controller that the caller already holds.

use crate::{SharedController, lock_controller};
use pp_core::controller::Controller;
use pp_core::event_db::{ControlPoint, Special};
use pp_core::geometry::PointF;
use pp_core::move_all_computations::{MoveAllComputations, MoveAllControlsAction};
use pp_core::object_store::Id;
use pp_core::util::display_number;
use pp_dotnet::custom_format::{format_f32, format_f64};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The stages of the dialog (`DialogStage`), in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum DialogStage {
    /// The introduction.
    #[default]
    Begin,
    /// Selecting the first control.
    SelectFirstControl,
    /// Moving the first control.
    MoveFirstControl,
    /// Selecting the second control.
    SelectSecondControl,
    /// Moving the second control.
    MoveSecondControl,
    /// Waiting for the confirmation.
    Confirm,
}

impl DialogStage {
    fn previous(self) -> DialogStage {
        match self {
            DialogStage::Confirm => DialogStage::MoveSecondControl,
            DialogStage::MoveSecondControl => DialogStage::SelectSecondControl,
            DialogStage::SelectSecondControl => DialogStage::MoveFirstControl,
            DialogStage::MoveFirstControl => DialogStage::SelectFirstControl,
            DialogStage::SelectFirstControl | DialogStage::Begin => DialogStage::Begin,
        }
    }
}

/// What the interface shows at each frame: the stage, the flags of its controls and the texts.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectLocationsView {
    /// `Stage`.
    pub stage: DialogStage,
    /// `ShowSecondControlRows`.
    pub show_second_control_rows: bool,
    /// `ShowOffsets`.
    pub show_offsets: bool,
    /// `ShowScale`.
    pub show_scale: bool,
    /// `ShowRotation`.
    pub show_rotation: bool,
    /// `ShowConfirmButton`.
    pub show_confirm_button: bool,
    /// `ShowBackButton`.
    pub show_back_button: bool,
    /// `ConfirmIsDefault`.
    pub confirm_is_default: bool,
    /// `BackIsDefault`.
    pub back_is_default: bool,
    /// `XOffsetText`.
    pub x_offset_text: String,
    /// `YOffsetText`.
    pub y_offset_text: String,
    /// `ScaleText`.
    pub scale_text: String,
    /// `RotationText`.
    pub rotation_text: String,
}

#[derive(Debug)]
struct State {
    action: MoveAllControlsAction,
    stage: DialogStage,
    first_control_point: Id<ControlPoint>,
    second_control_point: Id<ControlPoint>,
    first_special: Id<Special>,
    second_special: Id<Special>,
    locations: [PointF; 4],
    map_updated: bool,
    finished: bool,
    x_offset_text: String,
    y_offset_text: String,
    scale_text: String,
    rotation_text: String,
}

type Shared = Arc<Mutex<State>>;

fn lock_state(state: &Shared) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn is_confirm_stage(&self) -> bool {
        self.stage == DialogStage::Confirm
    }

    fn show_back_button(&self) -> bool {
        self.stage >= DialogStage::MoveFirstControl
    }

    fn show_scale(&self) -> bool {
        self.stage >= DialogStage::MoveSecondControl
            && matches!(self.action, MoveAllControlsAction::MoveScale | MoveAllControlsAction::MoveRotateScale)
    }

    fn show_rotation(&self) -> bool {
        self.stage >= DialogStage::MoveSecondControl
            && matches!(self.action, MoveAllControlsAction::MoveRotate | MoveAllControlsAction::MoveRotateScale)
    }

    /// `UpdateMoveValues`.
    fn update_move_values(&mut self) {
        if self.stage >= DialogStage::MoveSecondControl {
            let compute = MoveAllComputations::new(self.action, &self.locations);
            self.x_offset_text = display_number(&format_f32(compute.x_offset(), 0, 2));
            self.y_offset_text = display_number(&format_f32(compute.y_offset(), 0, 2));
            self.scale_text = display_number(&format_f64(compute.scale(), 0, 4));
            self.rotation_text = display_number(&format_f64(compute.rotation(), 0, 2));
        } else if self.stage >= DialogStage::MoveFirstControl {
            let compute = MoveAllComputations::new(MoveAllControlsAction::Move, &self.locations);
            self.x_offset_text = display_number(&format_f32(compute.x_offset(), 0, 2));
            self.y_offset_text = display_number(&format_f32(compute.y_offset(), 0, 2));
        }
    }
}

/// Changes the stage (`OnStageChanged`): updates the values, then tells the controller what to do.
fn set_stage(shared: &Shared, controller: Option<&mut Controller>, stage: DialogStage) {
    {
        let mut state = lock_state(shared);
        if state.stage == stage {
            return; // ObservableProperty: no change, no OnStageChanged
        }
        state.stage = stage;
        state.update_move_values();
    }
    if let Some(controller) = controller {
        enter_new_stage(shared, controller);
    }
}

/// `EnterNewStage`: puts the controller in the mode of the stage. Errors of the controller are not shown here
/// (the C# calls return nothing the dialog could use).
fn enter_new_stage(shared: &Shared, controller: &mut Controller) {
    let (stage, action, locations, map_updated, first, second) = {
        let state = lock_state(shared);
        (
            state.stage,
            state.action,
            state.locations,
            state.map_updated,
            (state.first_control_point, state.first_special),
            (state.second_control_point, state.second_special),
        )
    };
    let update = |controller: &mut Controller, update_action: MoveAllControlsAction| {
        let _ = controller.move_all_controls_update_movement(update_action, &locations, map_updated);
        lock_state(shared).map_updated = true;
    };
    match stage {
        DialogStage::Begin => {}
        DialogStage::SelectFirstControl => {
            update(controller, MoveAllControlsAction::None);
            let _ = controller.move_all_control_select_control(None, control_selected_callback(shared));
        }
        DialogStage::MoveFirstControl => {
            update(controller, MoveAllControlsAction::None);
            let _ = controller.move_all_controls_select_new_location(
                first.0,
                first.1,
                PointF::default(),
                PointF::default(),
                MoveAllControlsAction::Move,
                location_selected_callback(shared),
            );
        }
        DialogStage::SelectSecondControl => {
            update(controller, MoveAllControlsAction::Move);
            let _ = controller.move_all_control_select_control(Some(locations[1]), control_selected_callback(shared));
        }
        DialogStage::MoveSecondControl => {
            update(controller, MoveAllControlsAction::Move);
            let _ = controller.move_all_controls_select_new_location(
                second.0,
                second.1,
                locations[2],
                locations[1],
                action,
                location_selected_callback(shared),
            );
        }
        DialogStage::Confirm => {
            update(controller, action);
            controller.move_all_controls_waiting_for_confirmation();
        }
    }
}

fn control_selected_callback(shared: &Shared) -> pp_core::controller::modes::MoveAllControlSelected {
    let shared = Arc::clone(shared);
    Box::new(move |controller: &mut Controller, control_id, special_id, location| {
        let next = {
            let mut state = lock_state(&shared);
            if state.stage == DialogStage::SelectFirstControl {
                state.locations[0] = location;
                state.first_control_point = control_id;
                state.first_special = special_id;
                DialogStage::MoveFirstControl
            } else {
                state.locations[2] = location;
                state.second_control_point = control_id;
                state.second_special = special_id;
                DialogStage::MoveSecondControl
            }
        };
        set_stage(&shared, Some(controller), next);
    })
}

fn location_selected_callback(shared: &Shared) -> pp_core::controller::modes::MoveAllLocationSelected {
    let shared = Arc::clone(shared);
    Box::new(move |controller: &mut Controller, location, final_location| {
        let next = {
            let mut state = lock_state(&shared);
            let mut next = None;
            if state.stage == DialogStage::MoveFirstControl {
                state.locations[1] = location;
                if final_location {
                    next = Some(if state.action == MoveAllControlsAction::Move {
                        DialogStage::Confirm
                    } else {
                        DialogStage::SelectSecondControl
                    });
                }
            } else {
                state.locations[3] = location;
                if final_location {
                    next = Some(DialogStage::Confirm);
                }
            }
            if next.is_none() {
                state.update_move_values();
            }
            next
        };
        if let Some(stage) = next {
            set_stage(&shared, Some(controller), stage);
            lock_state(&shared).update_move_values();
        }
    })
}

/// The owned window of "move all controls" (`SelectLocationsForMoveDialogViewModel`).
#[derive(Clone)]
pub struct SelectLocationsForMoveDialogViewModel {
    /// `Controller`.
    pub controller: Option<SharedController>,
    state: Shared,
}

impl Default for SelectLocationsForMoveDialogViewModel {
    fn default() -> Self {
        SelectLocationsForMoveDialogViewModel::new(None, MoveAllControlsAction::Move)
    }
}

impl SelectLocationsForMoveDialogViewModel {
    /// A window for an action (`Controller` and `Action` of C#).
    pub fn new(controller: Option<SharedController>, action: MoveAllControlsAction) -> Self {
        SelectLocationsForMoveDialogViewModel {
            controller,
            state: Arc::new(Mutex::new(State {
                action,
                stage: DialogStage::Begin,
                first_control_point: Id::default(),
                second_control_point: Id::default(),
                first_special: Id::default(),
                second_special: Id::default(),
                locations: [PointF::default(); 4],
                map_updated: false,
                finished: false,
                x_offset_text: String::new(),
                y_offset_text: String::new(),
                scale_text: String::new(),
                rotation_text: String::new(),
            })),
        }
    }

    /// `Action` (get).
    pub fn action(&self) -> MoveAllControlsAction {
        lock_state(&self.state).action
    }

    /// `Action` (set).
    pub fn set_action(&self, action: MoveAllControlsAction) {
        lock_state(&self.state).action = action;
    }

    /// `Stage`.
    pub fn stage(&self) -> DialogStage {
        lock_state(&self.state).stage
    }

    /// `ShowSecondControlRows`.
    pub fn show_second_control_rows(&self) -> bool {
        lock_state(&self.state).action != MoveAllControlsAction::Move
    }

    /// The state to draw (the flags and texts of C#).
    pub fn view(&self) -> SelectLocationsView {
        let state = lock_state(&self.state);
        SelectLocationsView {
            stage: state.stage,
            show_second_control_rows: state.action != MoveAllControlsAction::Move,
            show_offsets: state.stage >= DialogStage::MoveFirstControl,
            show_scale: state.show_scale(),
            show_rotation: state.show_rotation(),
            show_confirm_button: state.is_confirm_stage(),
            show_back_button: state.show_back_button(),
            confirm_is_default: state.is_confirm_stage(),
            back_is_default: state.show_back_button() && !state.is_confirm_stage(),
            x_offset_text: state.x_offset_text.clone(),
            y_offset_text: state.y_offset_text.clone(),
            scale_text: state.scale_text.clone(),
            rotation_text: state.rotation_text.clone(),
        }
    }

    /// `Start`.
    pub fn start(&self) {
        match &self.controller {
            Some(shared) => self.start_with(Some(&mut lock_controller(shared))),
            None => self.start_with(None),
        }
    }

    /// `Start`, with a controller that the caller holds (or none).
    pub fn start_with(&self, controller: Option<&mut Controller>) {
        set_stage(&self.state, controller, DialogStage::SelectFirstControl);
    }

    /// `CanGoBack`.
    pub fn can_go_back(&self) -> bool {
        lock_state(&self.state).stage > DialogStage::SelectFirstControl
    }

    /// `BackCommand`.
    pub fn back(&self) {
        match &self.controller {
            Some(shared) => self.back_with(Some(&mut lock_controller(shared))),
            None => self.back_with(None),
        }
    }

    /// `BackCommand`, with a controller that the caller holds (or none).
    pub fn back_with(&self, controller: Option<&mut Controller>) {
        let target = {
            let state = lock_state(&self.state);
            if state.stage <= DialogStage::SelectFirstControl {
                return;
            }
            if state.action == MoveAllControlsAction::Move && state.is_confirm_stage() {
                DialogStage::MoveFirstControl
            } else {
                state.stage.previous()
            }
        };
        set_stage(&self.state, controller, target);
    }

    /// `Confirm`: finishes the move, keeping the changes.
    pub fn confirm(&self) {
        match &self.controller {
            Some(shared) => self.confirm_with(Some(&mut lock_controller(shared))),
            None => self.confirm_with(None),
        }
    }

    /// `Confirm`, with a controller that the caller holds (or none).
    pub fn confirm_with(&self, controller: Option<&mut Controller>) {
        {
            let mut state = lock_state(&self.state);
            if state.finished {
                return;
            }
            state.finished = true;
        }
        if let Some(controller) = controller {
            let _ = controller.finish_move_all_controls(false);
        }
    }

    /// `HandleClosing`: if the window closes without a confirmation, the move is undone.
    pub fn handle_closing(&self) {
        match &self.controller {
            Some(shared) => self.handle_closing_with(Some(&mut lock_controller(shared))),
            None => self.handle_closing_with(None),
        }
    }

    /// `HandleClosing`, with a controller that the caller holds (or none).
    pub fn handle_closing_with(&self, controller: Option<&mut Controller>) {
        let map_updated = {
            let mut state = lock_state(&self.state);
            if state.finished {
                return;
            }
            state.finished = true;
            state.map_updated
        };
        if let Some(controller) = controller {
            let _ = controller.finish_move_all_controls(map_updated);
        }
    }
}
