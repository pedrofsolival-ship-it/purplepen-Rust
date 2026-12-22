//! The mouse of the viewer: the pointer events of `PanAndZoom` (panning with a held button, the basic events) and
//! their conversion by `MapViewer` into "fancy" events (down, move, drag, up, drag end, click, drag cancel, hover,
//! middle double click), then the routing of the fancy events to the controller through the main window
//! (`MainWindow.MapViewer_MouseActivity` and `TopologyViewer_MouseActivity`).
//!
//! The state machine does not know egui: the viewer feeds it pointer events with times in milliseconds, so that the
//! tests can replay gestures.

use super::geom::PointD;
use super::pan_zoom::PanZoom;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::controller::{DragAction, Pane};

/// Minimum distance in pixels to start a drag or a delayed pan (`MinDragDistance`).
pub const MIN_DRAG_DISTANCE: f32 = 2.8;
/// Maximum distance in pixels of a click (`MaxClickDistance`).
pub const MAX_CLICK_DISTANCE: f32 = 1.7;
/// Maximum time in milliseconds of a click (`MaxClickTime`).
pub const MAX_CLICK_TIME: u64 = 300;
/// Milliseconds of stillness before a hover (`HoverDelayMs`).
pub const HOVER_DELAY_MS: u64 = 350;
/// Longest time between the two presses of a middle double click (`MiddleDoubleClickTime`).
pub const MIDDLE_DOUBLE_CLICK_TIME: u64 = 700;
/// Farthest distance in logical pixels between them (`MiddleDoubleClickDistance`).
pub const MIDDLE_DOUBLE_CLICK_DISTANCE: f64 = 12.0;

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseButton {
    /// No button (moves, hovers).
    #[default]
    None,
    /// Left.
    Left,
    /// Right.
    Right,
    /// Middle (wheel).
    Middle,
}

impl MouseButton {
    /// The code used by [`PanZoom::begin_panning`].
    fn code(self) -> u8 {
        match self {
            MouseButton::None => 0,
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 3,
        }
    }

    fn from_code(code: u8) -> MouseButton {
        match code {
            1 => MouseButton::Left,
            2 => MouseButton::Right,
            3 => MouseButton::Middle,
            _ => MouseButton::None,
        }
    }
}

/// The fancy mouse actions (`MapViewer.FancyMouseAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FancyMouseAction {
    /// A button went down.
    Down,
    /// The mouse moved.
    Move,
    /// The mouse moved with a dragging button down (after the move).
    Drag,
    /// A button was released, without drag or click.
    Up,
    /// A button was released at the end of a drag.
    DragEnd,
    /// A short press and release in place.
    Click,
    /// A drag was abandoned.
    DragCancel,
    /// The mouse stayed still.
    Hover,
    /// The middle button was pressed twice quickly at about the same place.
    DoubleClick,
}

/// The answer to a mouse down (`MapViewer.MouseDownResult`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseDownResult {
    /// No special handling: a click or an up follows.
    #[default]
    None,
    /// No click; an up follows.
    SuppressClick,
    /// Pan at once.
    ImmediatePan,
    /// Pan if the mouse moves far enough, otherwise a click.
    DelayedPan,
    /// Drag at once.
    ImmediateDrag,
    /// Drag if the mouse moves far enough, otherwise a click.
    DelayedDrag,
}

/// A fancy mouse event (`FancyMouseEventArgs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FancyMouseEvent {
    /// The button (not used for a move).
    pub button: MouseButton,
    /// The action.
    pub action: FancyMouseAction,
    /// Where, in world coordinates.
    pub world_location: PointD,
    /// For a drag, where it began.
    pub world_drag_start: PointD,
}

/// Receives the fancy events (the handler of `FancyMouseActivity`); answers a down with a [`MouseDownResult`].
pub trait FancyMouseSink {
    /// Handles one event; `pixel_size` is the pixel size of the viewer.
    fn fancy_mouse(&mut self, event: &FancyMouseEvent, pixel_size: f32) -> MouseDownResult;
}

/// The state of one tracked button (`ButtonState`).
#[derive(Debug, Clone, Copy, Default)]
struct ButtonState {
    is_down: bool,
    is_dragging: bool,
    can_drag: bool,
    can_pan: bool,
    suppress_click: bool,
    down_position: PointD,
    down_pixel_position: PointD,
    down_time: u64,
}

/// What the viewer should do after an event (the tooltip of `HoverTimer_Tick` and `DisableHoverTimer`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MouseOutcome {
    /// A hover fired: show the tooltip at this logical pixel.
    pub show_tooltip_at: Option<PointD>,
    /// Hide the tooltip.
    pub hide_tooltip: bool,
}

/// The fancy mouse conversion of `MapViewer` with the pointer handling of `PanAndZoom`.
#[derive(Debug, Clone)]
pub struct MouseTracker {
    buttons: [ButtonState; 2],
    /// The hover timer: the time it fires, if running (`hoverTimer`).
    hover_deadline: Option<u64>,
    /// `lastHoverLocation` (`None` is the `NaN` sentinel).
    last_hover_location: Option<PointD>,
    last_mouse_world: PointD,
    last_mouse_pixel: PointD,
    /// `MouseLocation`.
    mouse_location: Option<PointD>,
    last_middle_down_time: u64,
    last_middle_down_pixel: Option<PointD>,
    outcome: MouseOutcome,
}

impl Default for MouseTracker {
    fn default() -> MouseTracker {
        MouseTracker::new()
    }
}

const LEFT: usize = 0;
const RIGHT: usize = 1;

fn button_index(button: MouseButton) -> Option<usize> {
    match button {
        MouseButton::Left => Some(LEFT),
        MouseButton::Right => Some(RIGHT),
        _ => None,
    }
}

fn button_for_index(index: usize) -> MouseButton {
    if index == LEFT { MouseButton::Left } else { MouseButton::Right }
}

fn world_distance(a: PointD, b: PointD) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    (dx * dx + dy * dy).sqrt() as f32
}

impl MouseTracker {
    /// A tracker with no button down.
    pub fn new() -> MouseTracker {
        MouseTracker {
            buttons: [ButtonState::default(); 2],
            hover_deadline: None,
            last_hover_location: None,
            last_mouse_world: PointD::default(),
            last_mouse_pixel: PointD::default(),
            mouse_location: None,
            last_middle_down_time: 0,
            last_middle_down_pixel: None,
            outcome: MouseOutcome::default(),
        }
    }

    /// `MouseLocation`: the mouse in world coordinates, `None` outside the viewer.
    pub fn mouse_location(&self) -> Option<PointD> {
        self.mouse_location
    }

    /// The time the hover timer fires, if it runs.
    pub fn hover_deadline(&self) -> Option<u64> {
        self.hover_deadline
    }

    /// True while a button drags.
    pub fn is_dragging(&self) -> bool {
        self.buttons.iter().any(|b| b.is_dragging)
    }

    /// Takes what the viewer should do with the tooltip since the last call.
    pub fn take_outcome(&mut self) -> MouseOutcome {
        std::mem::take(&mut self.outcome)
    }

    fn raise(
        sink: &mut dyn FancyMouseSink,
        pz: &PanZoom,
        button: MouseButton,
        action: FancyMouseAction,
        world: PointD,
        drag_start: PointD,
    ) -> MouseDownResult {
        let event = FancyMouseEvent { button, action, world_location: world, world_drag_start: drag_start };
        sink.fancy_mouse(&event, pz.pixel_size())
    }

    /// `DisableHoverTimer`: hides the tooltip; the next move starts the timer again.
    pub fn disable_hover_timer(&mut self) {
        self.hover_deadline = None;
        self.last_hover_location = None;
        self.outcome.hide_tooltip = true;
    }

    /// `ResetHoverTimer`.
    fn reset_hover_timer(&mut self, world: PointD, now: u64) {
        if self.last_hover_location != Some(world) {
            self.hover_deadline = Some(now + HOVER_DELAY_MS);
            self.last_hover_location = Some(world);
            self.outcome.hide_tooltip = true;
        }
    }

    /// The hover timer at a time (`HoverTimer_Tick`): raises a hover and asks for the tooltip when it fires.
    pub fn tick(&mut self, now: u64, pz: &PanZoom, sink: &mut dyn FancyMouseSink) {
        if let Some(deadline) = self.hover_deadline
            && now >= deadline
        {
            self.hover_deadline = None;
            let world = self.last_mouse_world;
            MouseTracker::raise(sink, pz, MouseButton::None, FancyMouseAction::Hover, world, PointD::default());
            self.outcome.show_tooltip_at = Some(self.last_mouse_pixel);
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // Pointer events (PanAndZoom)
    // ---------------------------------------------------------------------------------------------------------

    /// `OnPointerPressed` at a logical pixel.
    pub fn pointer_pressed(
        &mut self,
        pz: &mut PanZoom,
        sink: &mut dyn FancyMouseSink,
        button: MouseButton,
        pixel: PointD,
        now: u64,
    ) {
        let world = pz.pixel_to_world(pixel);
        self.basic(pz, sink, button, BasicAction::Down, pixel, world, now, (false, false));
    }

    /// `OnPointerReleased`.
    pub fn pointer_released(
        &mut self,
        pz: &mut PanZoom,
        sink: &mut dyn FancyMouseSink,
        button: MouseButton,
        pixel: PointD,
        now: u64,
    ) {
        if pz.panning_button() == Some(button.code()) {
            pz.end_panning();
            return;
        }
        let world = pz.pixel_to_world(pixel);
        self.basic(pz, sink, button, BasicAction::Up, pixel, world, now, (false, false));
    }

    /// `OnPointerMoved`, with the buttons actually held down (left, right, middle).
    pub fn pointer_moved(
        &mut self,
        pz: &mut PanZoom,
        sink: &mut dyn FancyMouseSink,
        pixel: PointD,
        now: u64,
        pressed: (bool, bool, bool),
    ) {
        if let Some(code) = pz.panning_button() {
            let held = match MouseButton::from_code(code) {
                MouseButton::Left => pressed.0,
                MouseButton::Right => pressed.1,
                MouseButton::Middle => pressed.2,
                MouseButton::None => false,
            };
            if !held {
                pz.end_panning();
            }
        }
        if pz.panning_button().is_some() {
            pz.pan_move(pixel);
        } else {
            let world = pz.pixel_to_world(pixel);
            self.basic(pz, sink, MouseButton::None, BasicAction::Move, pixel, world, now, (pressed.0, pressed.1));
        }
    }

    /// `OnPointerEntered`.
    pub fn pointer_entered(&mut self, pz: &mut PanZoom, sink: &mut dyn FancyMouseSink, pixel: PointD, now: u64) {
        let world = pz.pixel_to_world(pixel);
        self.basic(pz, sink, MouseButton::None, BasicAction::Enter, pixel, world, now, (false, false));
    }

    /// `OnPointerExited`.
    pub fn pointer_exited(&mut self, pz: &mut PanZoom, sink: &mut dyn FancyMouseSink, now: u64) {
        self.basic(
            pz,
            sink,
            MouseButton::None,
            BasicAction::Leave,
            PointD::default(),
            PointD::default(),
            now,
            (false, false),
        );
    }

    // ---------------------------------------------------------------------------------------------------------
    // Basic to fancy (MapViewer)
    // ---------------------------------------------------------------------------------------------------------

    /// `panAndZoom_MouseActivity`.
    #[allow(clippy::too_many_arguments)]
    fn basic(
        &mut self,
        pz: &mut PanZoom,
        sink: &mut dyn FancyMouseSink,
        button: MouseButton,
        action: BasicAction,
        pixel: PointD,
        world: PointD,
        now: u64,
        pressed: (bool, bool),
    ) {
        if action == BasicAction::Down && button == MouseButton::Middle {
            self.detect_middle_double_click(pz, sink, pixel, world, now);
        }
        if action == BasicAction::Down && (button == MouseButton::Right || button == MouseButton::Middle) {
            self.begin_panning(pz, pixel, button);
            return;
        }
        match action {
            BasicAction::Down => self.handle_mouse_down(pz, sink, button, pixel, world, now),
            BasicAction::Move => self.handle_mouse_move(pz, sink, button, pixel, world, now, pressed),
            BasicAction::Up => self.handle_mouse_up(pz, sink, button, world, now),
            BasicAction::Enter => self.mouse_location = Some(world),
            BasicAction::Leave => {
                self.mouse_location = None;
                self.disable_hover_timer();
            }
        }
    }

    /// `DetectMiddleDoubleClick`.
    fn detect_middle_double_click(
        &mut self,
        pz: &PanZoom,
        sink: &mut dyn FancyMouseSink,
        pixel: PointD,
        world: PointD,
        now: u64,
    ) {
        if let Some(last) = self.last_middle_down_pixel
            && now.wrapping_sub(self.last_middle_down_time) <= MIDDLE_DOUBLE_CLICK_TIME
            && pixel.distance(last) <= MIDDLE_DOUBLE_CLICK_DISTANCE
        {
            self.last_middle_down_pixel = None;
            MouseTracker::raise(sink, pz, MouseButton::Middle, FancyMouseAction::DoubleClick, world, world);
        } else {
            self.last_middle_down_time = now;
            self.last_middle_down_pixel = Some(pixel);
        }
    }

    /// `BeginPanning`.
    fn begin_panning(&mut self, pz: &mut PanZoom, pixel: PointD, ending_button: MouseButton) {
        self.disable_hover_timer();
        pz.begin_panning(pixel, ending_button.code());
    }

    /// `HandleMouseDown`.
    fn handle_mouse_down(
        &mut self,
        pz: &mut PanZoom,
        sink: &mut dyn FancyMouseSink,
        button: MouseButton,
        pixel: PointD,
        world: PointD,
        now: u64,
    ) {
        let Some(i) = button_index(button) else { return };
        self.buttons[i] = ButtonState {
            is_down: true,
            is_dragging: false,
            can_drag: false,
            can_pan: false,
            suppress_click: false,
            down_position: world,
            down_pixel_position: pixel,
            down_time: now,
        };
        self.raise_down(pz, sink, i);
    }

    /// Raises the down of a button recorded as down, and does what the answer says.
    fn raise_down(&mut self, pz: &mut PanZoom, sink: &mut dyn FancyMouseSink, i: usize) {
        let button = button_for_index(i);
        let ButtonState { down_position: world, down_pixel_position: pixel, .. } = self.buttons[i];
        match MouseTracker::raise(sink, pz, button, FancyMouseAction::Down, world, world) {
            MouseDownResult::ImmediateDrag => {
                self.buttons[i].can_drag = true;
                self.buttons[i].is_dragging = true;
                self.disable_hover_timer();
            }
            MouseDownResult::DelayedDrag => self.buttons[i].can_drag = true,
            MouseDownResult::ImmediatePan => self.begin_panning(pz, pixel, button),
            MouseDownResult::DelayedPan => self.buttons[i].can_pan = true,
            MouseDownResult::SuppressClick => self.buttons[i].suppress_click = true,
            MouseDownResult::None => {}
        }
    }

    /// True while the left button is down, as far as the viewer knows.
    pub fn left_button_down(&self) -> bool {
        self.buttons[LEFT].is_down
    }

    /// Raises again, where the button went down, a down of the left button dropped because the program was busy
    /// (not in the C#, where the events wait).
    pub fn repeat_left_down(&mut self, pz: &mut PanZoom, sink: &mut dyn FancyMouseSink) {
        if self.buttons[LEFT].is_down && !self.buttons[LEFT].is_dragging {
            self.raise_down(pz, sink, LEFT);
        }
    }

    /// `HandleMouseMove`.
    #[allow(clippy::too_many_arguments)]
    fn handle_mouse_move(
        &mut self,
        pz: &mut PanZoom,
        sink: &mut dyn FancyMouseSink,
        button: MouseButton,
        pixel: PointD,
        world: PointD,
        now: u64,
        pressed: (bool, bool),
    ) {
        self.cancel_button_if_released(pz, sink, LEFT, pressed.0);
        self.cancel_button_if_released(pz, sink, RIGHT, pressed.1);
        self.last_mouse_world = world;
        self.last_mouse_pixel = pixel;
        self.mouse_location = Some(world);
        MouseTracker::raise(sink, pz, button, FancyMouseAction::Move, world, PointD::default());
        self.reset_hover_timer(world, now);

        for i in 0..2 {
            let b = self.buttons[i];
            if b.is_down && !b.is_dragging && b.can_drag {
                let pixel_distance = pz.world_to_pixel_distance(world_distance(world, b.down_position));
                if pixel_distance >= MIN_DRAG_DISTANCE {
                    self.buttons[i].is_dragging = true;
                    self.disable_hover_timer();
                }
            }
            let b = self.buttons[i];
            if b.is_down && b.can_pan {
                let pixel_distance = pz.world_to_pixel_distance(world_distance(world, b.down_position));
                if pixel_distance >= MIN_DRAG_DISTANCE {
                    self.buttons[i].is_down = false;
                    self.buttons[i].can_pan = false;
                    self.begin_panning(pz, b.down_pixel_position, button_for_index(i));
                }
            }
            let b = self.buttons[i];
            if b.is_down && b.is_dragging {
                MouseTracker::raise(sink, pz, button_for_index(i), FancyMouseAction::Drag, world, b.down_position);
                self.disable_hover_timer();
            }
        }
    }

    /// `HandleMouseUp`.
    fn handle_mouse_up(
        &mut self,
        pz: &PanZoom,
        sink: &mut dyn FancyMouseSink,
        button: MouseButton,
        world: PointD,
        now: u64,
    ) {
        let Some(i) = button_index(button) else { return };
        let b = self.buttons[i];
        let was_click = b.is_down
            && !b.is_dragging
            && !b.suppress_click
            && pz.world_to_pixel_distance(world_distance(world, b.down_position)) <= MAX_CLICK_DISTANCE
            && now.wrapping_sub(b.down_time) <= MAX_CLICK_TIME;
        self.buttons[i].is_down = false;
        self.buttons[i].is_dragging = false;
        self.buttons[i].suppress_click = false;
        if b.is_dragging {
            MouseTracker::raise(sink, pz, button, FancyMouseAction::DragEnd, world, b.down_position);
        } else if was_click {
            MouseTracker::raise(sink, pz, button, FancyMouseAction::Click, b.down_position, b.down_position);
        } else if b.is_down {
            MouseTracker::raise(sink, pz, button, FancyMouseAction::Up, world, b.down_position);
        }
    }

    /// `CancelButtonIfReleased`: a button recorded as down that is not held any more (its release was missed).
    fn cancel_button_if_released(&mut self, pz: &PanZoom, sink: &mut dyn FancyMouseSink, i: usize, is_pressed: bool) {
        let b = self.buttons[i];
        if !b.is_down || is_pressed {
            return;
        }
        self.buttons[i] = ButtonState { down_position: b.down_position, ..ButtonState::default() };
        if b.is_dragging {
            let p = b.down_position;
            MouseTracker::raise(sink, pz, button_for_index(i), FancyMouseAction::DragCancel, p, p);
        }
    }

    /// `CancelAllDrags`: every drag in progress ends with a drag cancel.
    pub fn cancel_all_drags(&mut self, pz: &PanZoom, sink: &mut dyn FancyMouseSink) {
        for i in 0..2 {
            let b = self.buttons[i];
            self.buttons[i].is_down = false;
            if b.is_dragging {
                self.buttons[i].is_dragging = false;
                let p = b.down_position;
                MouseTracker::raise(sink, pz, button_for_index(i), FancyMouseAction::DragCancel, p, p);
            }
        }
    }

    /// `ScrollBySmallIncrements` of the viewer: hides the tooltip, then scrolls.
    pub fn scroll_by_small_increments(&mut self, pz: &mut PanZoom, horizontal: i32, vertical: i32) {
        self.disable_hover_timer();
        pz.scroll_by_small_increments(horizontal, vertical);
    }
}

/// The basic actions (`BasicMouseAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BasicAction {
    Down,
    Move,
    Up,
    Enter,
    Leave,
}

/// A function that takes the fancy events which may open a dialog (up, drag end, click, drag cancel, middle double
/// click), and the drags and moves while the main window is busy, to route them later with [`route_fancy_event`]
/// (batch 5.5a: the application runs them on its worker thread, which may wait for a dialog of the interface).
pub type Deferral<'a> = &'a dyn Fn(Pane, &FancyMouseEvent, f32);

/// The routing of the fancy events of a viewer to the controller, through the main window
/// (`MainWindow.MapViewer_MouseActivity` for [`Pane::Map`], `TopologyViewer_MouseActivity` for
/// [`Pane::Topology`]).
///
/// The view model locks the controller for every call. A dialog opened by the controller runs with that lock held
/// on the same thread, so an event that arrives then would wait for ever: the lock is probed first, and the event is
/// dropped (a down gets [`MouseDownResult::None`]) while the controller is busy. With a [`Deferral`] (batch 5.5a),
/// the events that may open a dialog are handed to it instead of being routed here, and without a view model (the
/// main window is busy) the drags are deferred too, the moves dropped and a down gets [`MouseDownResult::None`].
pub struct ControllerRouter<'a> {
    /// The main window, if it is free.
    pub view_model: Option<&'a mut MainWindowViewModel>,
    /// The pane of the viewer.
    pub pane: Pane,
    /// Events dropped because the controller (or the main window) was busy.
    pub dropped: u32,
    /// Where the events that may open a dialog go, if anywhere.
    pub defer: Option<Deferral<'a>>,
    /// The Shift and Alt keys at the time of the event, given to the main window before the events routed here; `None`
    /// leaves what the main window has.
    pub modifiers: Option<(bool, bool)>,
}

impl<'a> ControllerRouter<'a> {
    /// A router for a pane.
    pub fn new(view_model: &'a mut MainWindowViewModel, pane: Pane) -> ControllerRouter<'a> {
        ControllerRouter { view_model: Some(view_model), pane, dropped: 0, defer: None, modifiers: None }
    }

    /// A router that hands the events which may open a dialog to `defer` (batch 5.5a).
    pub fn with_deferral(
        view_model: Option<&'a mut MainWindowViewModel>,
        pane: Pane,
        defer: Option<Deferral<'a>>,
    ) -> ControllerRouter<'a> {
        ControllerRouter { view_model, pane, dropped: 0, defer, modifiers: None }
    }

    /// True when the controller is not locked (or there is none: the calls then do nothing).
    fn controller_free(&self) -> bool {
        match self.view_model.as_ref().and_then(|vm| vm.controller()) {
            Some(shared) => match shared.try_lock() {
                Ok(_) => true,
                Err(std::sync::TryLockError::Poisoned(_)) => true,
                Err(std::sync::TryLockError::WouldBlock) => false,
            },
            None => true,
        }
    }
}

/// `DragAction` to `MouseDownResult` (the switch at the end of `MapViewer_MouseActivity`).
pub fn mouse_down_result(drag_action: DragAction) -> MouseDownResult {
    match drag_action {
        DragAction::None => MouseDownResult::None,
        DragAction::SuppressClick => MouseDownResult::SuppressClick,
        DragAction::MapPan => MouseDownResult::ImmediatePan,
        DragAction::ImmediateDrag => MouseDownResult::ImmediateDrag,
        DragAction::DelayedDrag => MouseDownResult::DelayedDrag,
        DragAction::DelayedMapPan => MouseDownResult::DelayedPan,
    }
}

/// True for the fancy events that may open a dialog of the controller (the `await` calls of
/// `MainWindow.MapViewer_MouseActivity`, and the up and cancel that end a drag).
pub fn may_open_dialog(action: FancyMouseAction) -> bool {
    matches!(
        action,
        FancyMouseAction::Up
            | FancyMouseAction::DragEnd
            | FancyMouseAction::Click
            | FancyMouseAction::DragCancel
            | FancyMouseAction::DoubleClick
    )
}

impl FancyMouseSink for ControllerRouter<'_> {
    fn fancy_mouse(&mut self, e: &FancyMouseEvent, pixel_size: f32) -> MouseDownResult {
        if let Some(defer) = self.defer
            && (may_open_dialog(e.action) || (self.view_model.is_none() && e.action == FancyMouseAction::Drag))
        {
            defer(self.pane, e, pixel_size);
            return MouseDownResult::None;
        }
        if !self.controller_free() {
            self.dropped += 1;
            return MouseDownResult::None;
        }
        let Some(vm) = self.view_model.as_deref_mut() else {
            if e.action != FancyMouseAction::Move {
                self.dropped += 1;
            }
            return MouseDownResult::None;
        };
        if let Some((shift, alt)) = self.modifiers {
            vm.set_shift_held(shift);
            vm.set_alt_held(alt);
        }
        route_fancy_event(vm, self.pane, e, pixel_size)
    }
}

/// Routes one fancy event of a pane to the main window (the body of `MapViewer_MouseActivity` and
/// `TopologyViewer_MouseActivity`).
pub fn route_fancy_event(
    vm: &mut MainWindowViewModel,
    pane: Pane,
    e: &FancyMouseEvent,
    pixel_size: f32,
) -> MouseDownResult {
    let map = pane == Pane::Map;
    if e.action == FancyMouseAction::DoubleClick {
        if map && e.button == MouseButton::Middle {
            vm.map_viewer_middle_button_double_click(e.world_location.to_point_f(), pixel_size);
        }
        return MouseDownResult::None;
    }
    if e.button != MouseButton::Left && e.button != MouseButton::Right && e.action != FancyMouseAction::Move {
        return MouseDownResult::None;
    }
    let right = e.button == MouseButton::Right;
    let location = e.world_location.to_point_f();
    let start = e.world_drag_start.to_point_f();
    // The C# topology handler also reads the pixel size of the main map viewer (`mapViewer.PixelSize`).
    let pixel_size = if map { pixel_size } else { vm.map_viewer_pixel_size };
    let mut drag_action = DragAction::None;
    match (e.action, map, right) {
        (FancyMouseAction::Move, true, _) => vm.map_viewer_mouse_move(Some(location), pixel_size),
        (FancyMouseAction::Move, false, _) => vm.topology_viewer_mouse_move(Some(location), pixel_size),
        (FancyMouseAction::Down, true, false) => drag_action = vm.map_viewer_left_button_down(location, pixel_size),
        (FancyMouseAction::Down, true, true) => drag_action = vm.map_viewer_right_button_down(location, pixel_size),
        (FancyMouseAction::Down, false, false) => {
            drag_action = vm.topology_viewer_left_button_down(location, pixel_size);
        }
        (FancyMouseAction::Down, false, true) => {
            drag_action = vm.topology_viewer_right_button_down(location, pixel_size);
        }
        (FancyMouseAction::Drag, true, false) => vm.map_viewer_left_button_drag(location, start, pixel_size),
        (FancyMouseAction::Drag, true, true) => vm.map_viewer_right_button_drag(location, start, pixel_size),
        (FancyMouseAction::Drag, false, false) => vm.topology_viewer_left_button_drag(location, start, pixel_size),
        (FancyMouseAction::Drag, false, true) => vm.topology_viewer_right_button_drag(location, start, pixel_size),
        (FancyMouseAction::Up, true, false) => vm.map_viewer_left_button_up(location, pixel_size),
        (FancyMouseAction::Up, true, true) => vm.map_viewer_right_button_up(location, pixel_size),
        (FancyMouseAction::Up, false, false) => vm.topology_viewer_left_button_up(location, pixel_size),
        (FancyMouseAction::Up, false, true) => vm.topology_viewer_right_button_up(location, pixel_size),
        (FancyMouseAction::DragEnd, true, false) => vm.map_viewer_left_button_end_drag(location, start, pixel_size),
        (FancyMouseAction::DragEnd, true, true) => vm.map_viewer_right_button_end_drag(location, start, pixel_size),
        (FancyMouseAction::DragEnd, false, false) => {
            vm.topology_viewer_left_button_end_drag(location, start, pixel_size);
        }
        (FancyMouseAction::DragEnd, false, true) => {
            vm.topology_viewer_right_button_end_drag(location, start, pixel_size);
        }
        (FancyMouseAction::Click, true, false) => vm.map_viewer_left_button_click(location, pixel_size),
        (FancyMouseAction::Click, true, true) => vm.map_viewer_right_button_click(location, pixel_size),
        (FancyMouseAction::Click, false, false) => vm.topology_viewer_left_button_click(location, pixel_size),
        (FancyMouseAction::Click, false, true) => vm.topology_viewer_right_button_click(location, pixel_size),
        (FancyMouseAction::DragCancel, true, false) => vm.map_viewer_left_button_cancel_drag(),
        (FancyMouseAction::DragCancel, true, true) => vm.map_viewer_right_button_cancel_drag(),
        (FancyMouseAction::DragCancel, false, false) => vm.topology_viewer_left_button_cancel_drag(),
        (FancyMouseAction::DragCancel, false, true) => vm.topology_viewer_right_button_cancel_drag(),
        (FancyMouseAction::Hover | FancyMouseAction::DoubleClick, _, _) => {}
    }
    mouse_down_result(drag_action)
}
