//! The map viewer of the main window and of the topology view (batch 5.4): the egui port of `MapViewer`
//! (`AvPurplePen/Views/MapViewer.axaml.cs`) with its parts from `AvUtil`.
//!
//! - [`pan_zoom`]: the transforms, the zoom, the constrained scrolling and the scroll bars (`PanAndZoom`);
//! - [`cache`]: the renders in the background in three families (`CachedDrawing`);
//! - [`render`]: the map display and the highlights drawn with Skia (`CacheableMapDisplay`, `HighlightDrawing`);
//! - [`mouse`]: the fancy mouse events and their routing to the controller (`MapViewer`, `MainWindow`);
//! - [`tooltip`]: the delayed, fading tooltip (`FadingPopup`);
//! - [`geom`]: the double precision geometry of Avalonia.
//!
//! [`MapViewer`] puts them together in an egui widget. The map display is taken from the controller as a snapshot
//! ([`ControllerMapSource`]), so the render threads never touch the controller, and the interface never waits for it:
//! when the controller is locked (a dialog it opened is running), the viewer keeps the snapshot and drops the mouse
//! events.

pub mod cache;
pub mod geom;
pub mod mouse;
pub mod pan_zoom;
pub mod render;
pub mod tooltip;

use cache::{CachedDrawing, Clock, Executor, Family, Layer, SystemClock, ThreadExecutor};
use egui::{Color32, CursorIcon, PointerButton, Pos2, Rect, Sense, TextureHandle, TextureOptions, Vec2};
use geom::{PointD, RectD};
use mouse::{ControllerRouter, Deferral, MouseButton, MouseTracker};
use pan_zoom::{ConstrainedScrolling, PanZoom, ScrollBarVisibility, WheelAction};
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::controller::Pane;
use pp_core::course_obj::PredefinedMousePointerShape;
use pp_core::highlights::MapViewerHighlight;
use pp_core::map_display::MapDisplay;
use pp_core::map_viewport_controller::{MapAreaShowMode, MapViewportController};
use render::CacheableMapDisplay;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use tooltip::FadingPopup;

/// The settings of a viewer (the attributes of `MapViewer` in `MainWindow.axaml`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapViewerSettings {
    /// The pane of the controller.
    pub pane: Pane,
    /// `ConstrainedScrolling`.
    pub constrained: ConstrainedScrolling,
    /// `MouseWheelAction`.
    pub wheel_action: WheelAction,
    /// `HorizontalScrollBarVisibility`.
    pub horizontal_scroll_bar: ScrollBarVisibility,
    /// `VerticalScrollBarVisibility`.
    pub vertical_scroll_bar: ScrollBarVisibility,
    /// `MinZoom`.
    pub min_zoom: f32,
    /// `MaxZoom`.
    pub max_zoom: f32,
}

impl MapViewerSettings {
    /// The main map (`mapViewer`): keep some, wheel zooms, scroll bars always, zoom 0.1 to 100.
    pub const MAIN: MapViewerSettings = MapViewerSettings {
        pane: Pane::Map,
        constrained: ConstrainedScrolling::KeepSome,
        wheel_action: WheelAction::Zoom,
        horizontal_scroll_bar: ScrollBarVisibility::Visible,
        vertical_scroll_bar: ScrollBarVisibility::Visible,
        min_zoom: 0.1,
        max_zoom: 100.0,
    };

    /// The topology view (`mapViewerTopology`): pinned to the top, wheel scrolls, scroll bars when needed, zoom 0.4
    /// to 10.
    pub const TOPOLOGY: MapViewerSettings = MapViewerSettings {
        pane: Pane::Topology,
        constrained: ConstrainedScrolling::PinTop,
        wheel_action: WheelAction::Scroll,
        horizontal_scroll_bar: ScrollBarVisibility::Auto,
        vertical_scroll_bar: ScrollBarVisibility::Auto,
        min_zoom: 0.4,
        max_zoom: 10.0,
    };
}

/// A function that asks for a repaint, callable from any thread.
pub type Repaint = Arc<dyn Fn() + Send + Sync>;

/// Takes snapshots of a map display that changes: a listener of its `Changed` event counts the changes, and a new
/// snapshot (`Clone`, which shares the map) is taken when the count moved.
#[derive(Debug, Default)]
pub struct DisplaySnapshots {
    /// Bumped by the listener.
    changes: Arc<AtomicU64>,
    /// True once the listener is registered.
    registered: bool,
    /// The count of the last snapshot.
    taken: Option<u64>,
}

impl DisplaySnapshots {
    /// A new snapshot of `display` if it changed since the last one (or there was none); registers the listener on
    /// the first call. `repaint` is called by the listener.
    pub fn take(&mut self, display: &mut MapDisplay, repaint: Repaint) -> Option<Arc<MapDisplay>> {
        if !self.registered {
            let changes = Arc::clone(&self.changes);
            display.on_changed(Arc::new(move || {
                changes.fetch_add(1, Ordering::SeqCst);
                repaint();
            }));
            self.registered = true;
        }
        let now = self.changes.load(Ordering::SeqCst);
        if self.taken == Some(now) {
            return None;
        }
        self.taken = Some(now);
        Some(Arc::new(display.clone()))
    }
}

/// The map display of the controller of the main window, taken without waiting for the controller.
#[derive(Debug, Default)]
pub struct ControllerMapSource {
    snapshots: DisplaySnapshots,
}

impl ControllerMapSource {
    /// A new snapshot when the map display of the controller changed and the controller is free; `None` otherwise. A
    /// controller left poisoned by a panic is free (batch 5.7-2a), as in [`mouse::ControllerRouter`].
    pub fn poll(&mut self, vm: &MainWindowViewModel, repaint: Repaint) -> Option<Arc<MapDisplay>> {
        let shared = vm.controller()?;
        let mut controller = match shared.try_lock() {
            Ok(c) => c,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        };
        self.snapshots.take(controller.map_display_mut(), repaint)
    }
}

/// The statistics of a viewer, for the measurements.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewerStats {
    /// Milliseconds from the first frame with a map to the first frame with the exact detailed render (sharp).
    pub first_sharp_ms: Option<f64>,
    /// The last frame showed the exact detailed render.
    pub sharp: bool,
    /// Textures uploaded.
    pub uploads: u64,
    /// Highlight images drawn.
    pub highlight_renders: u64,
}

/// The cached image of the highlights.
struct HighlightImage {
    key: (u64, [i64; 6], (i32, i32)),
    texture: Option<TextureHandle>,
    /// The physical pixel rectangle of the image.
    rect: (i32, i32, i32, i32),
}

/// The map viewer widget (`MapViewer`).
pub struct MapViewer {
    settings: MapViewerSettings,
    /// The pan and zoom.
    pub pan_zoom: PanZoom,
    mouse: MouseTracker,
    cache: Option<CachedDrawing>,
    executor: Arc<dyn Executor>,
    clock: Arc<dyn Clock>,
    repaint: Arc<Mutex<Option<egui::Context>>>,
    textures: HashMap<u64, TextureHandle>,
    render_scale: f64,
    highlights: Vec<Arc<dyn MapViewerHighlight>>,
    highlights_version: u64,
    highlight_image: Option<HighlightImage>,
    inverting_texture: Option<TextureHandle>,
    tooltip: FadingPopup,
    tooltip_text: Option<(String, String)>,
    /// The size or angle of the item being resized or turned, shown next to the pointer.
    drag_badge: Option<String>,
    /// A button went down inside the viewer and is held (the implicit pointer capture of Avalonia).
    captured: bool,
    /// A press of the left button dropped because the program was busy: the Shift and Alt keys it had.
    missed_press: Option<(bool, bool)>,
    /// The pointer is inside the drawing area.
    inside: bool,
    /// The zoom last given to the main window (`ZoomFactor`, two-way with `MapZoomFactor`).
    synced_zoom: Option<f32>,
    /// The scroll bar thumb being dragged: horizontal or not, and where it was grabbed.
    thumb_drag: Option<(bool, f32)>,
    first_frame_ms: Option<f64>,
    stats: ViewerStats,
    source: ControllerMapSource,
    /// The mouse pointer of the view model, kept for the frames without it.
    pointer_shape: PredefinedMousePointerShape,
}

impl MapViewer {
    /// A viewer with its settings; the renders run on their own threads.
    pub fn new(settings: MapViewerSettings) -> MapViewer {
        MapViewer::with_executor(settings, Arc::new(ThreadExecutor), Arc::new(SystemClock::default()))
    }

    /// A viewer with an executor and a clock.
    pub fn with_executor(settings: MapViewerSettings, executor: Arc<dyn Executor>, clock: Arc<dyn Clock>) -> MapViewer {
        let mut pan_zoom = PanZoom::new();
        pan_zoom.set_constrained_scrolling(settings.constrained);
        pan_zoom.set_wheel_action(settings.wheel_action);
        pan_zoom.set_scroll_bar_visibility(settings.horizontal_scroll_bar, settings.vertical_scroll_bar);
        pan_zoom.set_zoom_limits(settings.min_zoom, settings.max_zoom);
        MapViewer {
            settings,
            pan_zoom,
            mouse: MouseTracker::new(),
            cache: None,
            executor,
            clock,
            repaint: Arc::new(Mutex::new(None)),
            textures: HashMap::new(),
            render_scale: 1.0,
            highlights: Vec::new(),
            highlights_version: 0,
            highlight_image: None,
            inverting_texture: None,
            tooltip: FadingPopup::new(),
            tooltip_text: None,
            drag_badge: None,
            captured: false,
            missed_press: None,
            inside: false,
            synced_zoom: None,
            thumb_drag: None,
            first_frame_ms: None,
            stats: ViewerStats::default(),
            source: ControllerMapSource::default(),
            pointer_shape: PredefinedMousePointerShape::Arrow,
        }
    }

    /// The statistics.
    pub fn stats(&self) -> &ViewerStats {
        &self.stats
    }

    /// The cache, if there is a map.
    pub fn cache_mut(&mut self) -> Option<&mut CachedDrawing> {
        self.cache.as_mut()
    }

    /// `MouseLocation`.
    pub fn mouse_location(&self) -> Option<PointD> {
        self.mouse.mouse_location()
    }

    /// Asks egui for a repaint, from any thread (the render threads and the map display listener).
    fn repaint_fn(&self) -> Repaint {
        let ctx = Arc::clone(&self.repaint);
        Arc::new(move || {
            if let Some(ctx) = ctx.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                ctx.request_repaint();
            }
        })
    }

    /// `MapDisplay`: a new snapshot of the display, or `None` for no map (`MapDisplayChanged`). The first display
    /// creates the cache; the next ones are changes of the drawing (a new version for the cache).
    pub fn set_map_display(&mut self, display: Option<Arc<MapDisplay>>) {
        match display {
            Some(display) => {
                let drawing = Arc::new(CacheableMapDisplay::new(display));
                let bounds = cache::ThreadsafeDrawing::bounds(drawing.as_ref());
                let merged = self.merged_bounds(bounds);
                match self.cache.as_mut() {
                    Some(cache) => {
                        cache.set_drawing(drawing);
                        self.pan_zoom.update_drawing_bounds(Some(merged));
                    }
                    None => {
                        let mut cache = CachedDrawing::new(
                            drawing,
                            Arc::clone(&self.executor),
                            Arc::clone(&self.clock),
                            self.repaint_fn(),
                        );
                        cache.set_render_scale(self.render_scale);
                        self.cache = Some(cache);
                        self.pan_zoom.set_drawing(Some(merged));
                    }
                }
            }
            None => {
                self.cache = None;
                self.textures.clear();
                self.pan_zoom.set_drawing(None);
            }
        }
    }

    /// The bounds of the merged drawing: the map and the highlights (`AvaloniaDrawingMerge.Bounds`).
    fn merged_bounds(&self, map_bounds: RectD) -> RectD {
        let mut bounds = RectD::default();
        for h in &self.highlights {
            bounds = bounds.union(&RectD::from_rectangle_f(h.get_highlight_bounds()));
        }
        map_bounds.union(&bounds)
    }

    /// `MapHighlights`: a new set redraws the highlights (`HighlightDrawing.SetHighlights`).
    pub fn set_highlights(&mut self, highlights: Option<&[Arc<dyn MapViewerHighlight>]>) {
        let new = highlights.unwrap_or(&[]);
        let same =
            new.len() == self.highlights.len() && new.iter().zip(&self.highlights).all(|(a, b)| Arc::ptr_eq(a, b));
        if same {
            return;
        }
        self.highlights = new.to_vec();
        self.highlights_version += 1;
        if let Some(bounds) = self.cache.as_ref().map(CachedDrawing::bounds) {
            let merged = self.merged_bounds(bounds);
            self.pan_zoom.update_drawing_bounds(Some(merged));
        }
    }

    /// `RenderScale`: the resolution of the renders as a fraction of the screen pixels (the map quality).
    pub fn set_render_scale(&mut self, value: f64) {
        if self.render_scale != value {
            self.render_scale = value;
            if let Some(cache) = self.cache.as_mut() {
                cache.set_render_scale(value);
            }
        }
    }

    /// The requests of a viewport controller (`ViewportController_ShowAreaRequested`).
    pub fn apply_viewport_requests(&mut self, controller: &MapViewportController) {
        for (mode, area) in controller.take_requests() {
            let rect = RectD::from_rectangle_f(area);
            match mode {
                MapAreaShowMode::FitRectangle => self.pan_zoom.fit_rectangle(rect),
                MapAreaShowMode::ScrollIntoView => self.pan_zoom.scroll_rectangle_into_view(rect),
            }
        }
    }

    /// `ScrollBySmallIncrements` (the arrow keys of the main window).
    pub fn scroll_by_small_increments(&mut self, horizontal: i32, vertical: i32) {
        self.tooltip.hide(self.clock.now_ms());
        self.mouse.scroll_by_small_increments(&mut self.pan_zoom, horizontal, vertical);
    }

    /// Shows the viewer in the space left in `ui`: takes the map display, the highlights, the tooltip, the render
    /// scale, the zoom and the viewport requests of the main window, routes the mouse to the controller and gives
    /// back the mouse location, the pixel size and the zoom (the bindings of `MainWindow.axaml`).
    pub fn show(&mut self, ui: &mut egui::Ui, vm: &mut MainWindowViewModel) -> egui::Response {
        self.show_with(ui, Some(vm), None)
    }

    /// [`MapViewer::show`] for the application of batch 5.5a: without a view model (the main window is busy, a
    /// dialog may be open) the viewer keeps its map, highlights and zoom and only paints; with a [`Deferral`], the
    /// mouse events that may open a dialog are handed to it (see [`ControllerRouter::with_deferral`]).
    pub fn show_with(
        &mut self,
        ui: &mut egui::Ui,
        mut vm: Option<&mut MainWindowViewModel>,
        defer: Option<Deferral<'_>>,
    ) -> egui::Response {
        *self.repaint.lock().unwrap_or_else(PoisonError::into_inner) = Some(ui.ctx().clone());
        let main = self.settings.pane == Pane::Map;
        if let Some(vm) = vm.as_deref_mut() {
            if main {
                if let Some(display) = self.source.poll(vm, self.repaint_fn()) {
                    self.set_map_display(Some(display));
                }
                let highlights = vm.map_highlights.clone();
                self.set_highlights(highlights.as_deref());
                self.set_render_scale(vm.menu.map_render_scale);
                self.tooltip_text = vm.map_viewer_tool_tip.as_ref().map(|t| (t.title.clone(), t.text.clone()));
                self.drag_badge = vm.map_drag_badge.clone();
            } else {
                let repaint = self.repaint_fn();
                if let Some(display) = vm.topology_map_display.as_mut()
                    && let Some(snapshot) = self.source.snapshots.take(display, repaint)
                {
                    self.set_map_display(Some(snapshot));
                }
                let highlights = vm.topology_highlights.clone();
                self.set_highlights(highlights.as_deref());
                self.tooltip_text = vm.topology_tool_tip.as_ref().map(|t| (t.title.clone(), t.text.clone()));
            }
        }

        let size = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let thickness = f64::from(crate::tema::metricas::BARRA_LARGURA);
        self.pan_zoom.arrange(f64::from(rect.width()), f64::from(rect.height()), thickness, ppp);

        if let Some(vm) = vm.as_deref_mut() {
            if main {
                if let Some(synced) = self.synced_zoom
                    && vm.map_zoom_factor != synced
                    && vm.map_zoom_factor > 0.0
                {
                    self.pan_zoom.set_zoom(vm.map_zoom_factor);
                }
                self.apply_viewport_requests(&vm.map_viewport);
            } else {
                self.apply_viewport_requests(&vm.topology_viewport);
            }
        }

        let now_ms = self.clock.now_ms();
        let mut router = ControllerRouter::with_deferral(vm.as_deref_mut(), self.settings.pane, defer);
        self.handle_input(ui, rect, &mut router, now_ms);
        self.paint(ui, rect, now_ms);

        if let Some(vm) = vm {
            if main {
                vm.set_mouse_location_in_map(self.mouse.mouse_location().map(PointD::to_point_f));
                vm.set_map_viewer_pixel_size(self.pan_zoom.pixel_size());
                vm.map_zoom_factor = self.pan_zoom.zoom();
                self.synced_zoom = Some(self.pan_zoom.zoom());
            }
            let shape = if main { vm.map_mouse_pointer_shape } else { vm.topology_mouse_pointer_shape };
            self.pointer_shape = shape.predefined_shape;
        }
        if self.inside && self.pan_zoom.panning_button().is_none() {
            ui.ctx().set_cursor_icon(cursor_icon(self.pointer_shape));
        }
        response
    }

    /// The logical pixel of a screen position.
    fn local(rect: Rect, pos: Pos2) -> PointD {
        PointD::new(f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y))
    }

    /// The input of the frame: scroll bars, pointer buttons and moves, wheel, pinch, Esc and the hover timer.
    fn handle_input(&mut self, ui: &mut egui::Ui, rect: Rect, router: &mut ControllerRouter<'_>, now_ms: f64) {
        let now = now_ms.max(0.0) as u64;
        let (area_w, area_h) = self.pan_zoom.drawing_area();
        let area = Rect::from_min_size(rect.min, Vec2::new(area_w as f32, area_h as f32));
        let events = ui.input(|i| i.events.clone());
        // Only the pointer over this widget counts, not over a menu, a window or a popup on top of it.
        let layer = ui.layer_id();
        let ctx = ui.ctx().clone();
        let ours = |p: Pos2| ctx.layer_id_at(p).is_none_or(|l| l == layer);
        let hover_pos = ui.input(|i| i.pointer.hover_pos()).filter(|p| ours(*p));
        let held = ui.input(|i| {
            (
                i.pointer.button_down(PointerButton::Primary),
                i.pointer.button_down(PointerButton::Secondary),
                i.pointer.button_down(PointerButton::Middle),
            )
        });
        let modifiers = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        // A press that came while the program was busy, with the button still down: it is raised now, so that the drag
        // that follows is not lost.
        if let Some(at_press) = self.missed_press.take_if(|_| router.view_model.is_some()) {
            router.modifiers = Some(at_press);
            let dropped = router.dropped;
            self.mouse.repeat_left_down(&mut self.pan_zoom, router);
            self.missed_press = (router.dropped > dropped).then_some(at_press);
        }
        router.modifiers = Some(modifiers);
        for event in &events {
            match event {
                egui::Event::PointerButton { pos, button, pressed, modifiers: at_event } => {
                    let button = match button {
                        PointerButton::Primary => MouseButton::Left,
                        PointerButton::Secondary => MouseButton::Right,
                        PointerButton::Middle => MouseButton::Middle,
                        _ => continue,
                    };
                    if *pressed {
                        if !ours(*pos) || self.scroll_bar_press(rect, area, *pos) || !area.contains(*pos) {
                            continue;
                        }
                        self.captured = true;
                        let p = Self::local(rect, *pos);
                        let at_press = (at_event.shift, at_event.alt);
                        router.modifiers = Some(at_press);
                        let dropped = router.dropped;
                        self.mouse.pointer_pressed(&mut self.pan_zoom, router, button, p, now);
                        router.modifiers = Some(modifiers);
                        if button == MouseButton::Left {
                            self.missed_press = (router.dropped > dropped).then_some(at_press);
                        }
                    } else {
                        if self.thumb_drag.take().is_some() || !self.captured {
                            continue;
                        }
                        let p = Self::local(rect, *pos);
                        self.mouse.pointer_released(&mut self.pan_zoom, router, button, p, now);
                        self.captured = held.0 || held.1 || held.2;
                    }
                }
                egui::Event::PointerMoved(pos) => {
                    if let Some((horizontal, grab)) = self.thumb_drag {
                        self.drag_thumb(rect, area, *pos, horizontal, grab);
                        continue;
                    }
                    let inside = area.contains(*pos) && ours(*pos);
                    let p = Self::local(rect, *pos);
                    if inside && !self.inside {
                        self.mouse.pointer_entered(&mut self.pan_zoom, router, p, now);
                    }
                    if inside || self.captured {
                        self.mouse.pointer_moved(&mut self.pan_zoom, router, p, now, held);
                    }
                    if !inside && self.inside && !self.captured {
                        self.mouse.pointer_exited(&mut self.pan_zoom, router, now);
                    }
                    self.inside = inside;
                }
                egui::Event::PointerGone => {
                    if self.inside {
                        self.mouse.pointer_exited(&mut self.pan_zoom, router, now);
                        self.inside = false;
                    }
                }
                egui::Event::MouseWheel { unit, delta, source, modifiers, .. } => {
                    let Some(pos) = hover_pos.filter(|p| area.contains(*p)) else { continue };
                    let pt = Self::local(rect, pos);
                    let trackpad = matches!(source, egui::MouseWheelSource::Trackpad);
                    let zoom_modifier = modifiers.command || modifiers.ctrl;
                    let (dx, dy) = (f64::from(delta.x), f64::from(delta.y));
                    if *unit == egui::MouseWheelUnit::Point {
                        // Exact distances in points: a touchpad pan (the precise deltas of macOS in C#), or a zoom
                        // with the modifier, in notches of 40 points.
                        self.pan_zoom.wheel(pt, (dx / 40.0, dy / 40.0), true, zoom_modifier, Some((dx, dy)));
                    } else {
                        self.pan_zoom.wheel(pt, (dx, dy), trackpad, zoom_modifier, None);
                    }
                    self.mouse.disable_hover_timer();
                }
                egui::Event::Zoom(factor) => {
                    if let Some(pos) = hover_pos {
                        self.pan_zoom.magnify(Self::local(rect, pos), f64::from(*factor) - 1.0);
                        self.mouse.disable_hover_timer();
                    }
                }
                _ => {}
            }
        }
        // Esc during a drag cancels it (deviation: Avalonia never calls CancelAllDrags; WinForms did when the capture
        // was lost). Otherwise Esc is left to the main window (EscapeKey).
        if self.mouse.is_dragging() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.mouse.cancel_all_drags(&self.pan_zoom, router);
        }
        self.mouse.tick(now, &self.pan_zoom, router);
        if !self.mouse.left_button_down() {
            self.missed_press = None;
        }

        let outcome = self.mouse.take_outcome();
        if outcome.hide_tooltip {
            self.tooltip.hide(now_ms);
        }
        if let Some(at) = outcome.show_tooltip_at
            && let Some((title, text)) = self.tooltip_text.clone()
        {
            self.tooltip.show(now_ms, at, title, text);
        }
        if let Some(deadline) = self.mouse.hover_deadline() {
            let wait = (deadline as f64 - now_ms).max(1.0);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(wait as u64));
        }
    }

    /// The screen rectangles of the scroll bars: (track, thumb) of the horizontal and of the vertical bar.
    fn scroll_bar_rects(&self, rect: Rect, area: Rect) -> [Option<(Rect, Rect)>; 2] {
        let t = crate::tema::metricas::BARRA_LARGURA;
        let min_len = crate::tema::metricas::BARRA_MINIMO;
        let place = |shown: bool, bar: pan_zoom::ScrollBarModel, track: Rect, horizontal: bool| {
            if !shown {
                return None;
            }
            let length = if horizontal { track.width() } else { track.height() };
            let total = bar.maximum - bar.minimum + bar.viewport_size;
            let (start, len) = if total <= 0.0 || bar.maximum <= bar.minimum {
                (0.0, length)
            } else {
                let len = ((bar.viewport_size / total) as f32 * length).clamp(min_len.min(length), length);
                let start = ((bar.value - bar.minimum) / (bar.maximum - bar.minimum)) as f32 * (length - len);
                (start, len)
            };
            let thumb = if horizontal {
                Rect::from_min_size(Pos2::new(track.min.x + start, track.min.y), Vec2::new(len, track.height()))
            } else {
                Rect::from_min_size(Pos2::new(track.min.x, track.min.y + start), Vec2::new(track.width(), len))
            };
            Some((track, thumb))
        };
        let (h_shown, h_bar) = self.pan_zoom.horizontal_scroll_bar();
        let (v_shown, v_bar) = self.pan_zoom.vertical_scroll_bar();
        let h_track = Rect::from_min_max(
            Pos2::new(area.min.x, area.max.y),
            Pos2::new(area.max.x, (area.max.y + t).min(rect.max.y)),
        );
        let v_track = Rect::from_min_max(
            Pos2::new(area.max.x, area.min.y),
            Pos2::new((area.max.x + t).min(rect.max.x), area.max.y),
        );
        [place(h_shown, h_bar, h_track, true), place(v_shown, v_bar, v_track, false)]
    }

    /// A press on a scroll bar: grabs the thumb, or pages towards the press (`LargeIncrement`, `LargeDecrement`).
    fn scroll_bar_press(&mut self, rect: Rect, area: Rect, pos: Pos2) -> bool {
        let bars = self.scroll_bar_rects(rect, area);
        for (i, bar) in bars.iter().enumerate() {
            let Some((track, thumb)) = bar else { continue };
            if !track.contains(pos) {
                continue;
            }
            let horizontal = i == 0;
            if thumb.contains(pos) {
                let grab = if horizontal { pos.x - thumb.min.x } else { pos.y - thumb.min.y };
                self.thumb_drag = Some((horizontal, grab));
            } else if self.cache.is_some() {
                let (model, after) = if horizontal {
                    (self.pan_zoom.horizontal_scroll_bar().1, pos.x > thumb.max.x)
                } else {
                    (self.pan_zoom.vertical_scroll_bar().1, pos.y > thumb.max.y)
                };
                let step = if after { model.large_change } else { -model.large_change };
                let value = (model.value + step).clamp(model.minimum, model.maximum);
                if horizontal {
                    self.pan_zoom.horizontal_scroll_to(value);
                } else {
                    self.pan_zoom.vertical_scroll_to(value);
                }
            }
            return true;
        }
        false
    }

    /// Moves a grabbed thumb (`ScrollEventType.ThumbTrack`).
    fn drag_thumb(&mut self, rect: Rect, area: Rect, pos: Pos2, horizontal: bool, grab: f32) {
        let bars = self.scroll_bar_rects(rect, area);
        let Some((track, thumb)) = bars[usize::from(!horizontal)] else { return };
        let bar =
            if horizontal { self.pan_zoom.horizontal_scroll_bar().1 } else { self.pan_zoom.vertical_scroll_bar().1 };
        let (free, offset) = if horizontal {
            (track.width() - thumb.width(), pos.x - grab - track.min.x)
        } else {
            (track.height() - thumb.height(), pos.y - grab - track.min.y)
        };
        if free <= 0.0 {
            return;
        }
        let value = bar.minimum + f64::from((offset / free).clamp(0.0, 1.0)) * (bar.maximum - bar.minimum);
        if horizontal {
            self.pan_zoom.horizontal_scroll_to(value);
        } else {
            self.pan_zoom.vertical_scroll_to(value);
        }
    }

    /// The screen rectangle of a world rectangle.
    fn screen_rect(&self, rect: Rect, world: RectD) -> Rect {
        let p0 = self.pan_zoom.world_to_pixel(PointD::new(world.left(), world.bottom()));
        let p1 = self.pan_zoom.world_to_pixel(PointD::new(world.right(), world.top()));
        Rect::from_min_max(
            Pos2::new(rect.min.x + p0.x as f32, rect.min.y + p0.y as f32),
            Pos2::new(rect.min.x + p1.x as f32, rect.min.y + p1.y as f32),
        )
    }

    /// The texture of a render, uploaded once.
    fn texture(&mut self, ctx: &egui::Context, id: u64, image: &cache::RenderedImage) -> egui::TextureId {
        if let Some(t) = self.textures.get(&id) {
            return t.id();
        }
        let size = [image.width as usize, image.height as usize];
        let color = egui::ColorImage::from_rgba_premultiplied(size, &image.rgba);
        let handle = ctx.load_texture(format!("map-render-{id}"), color, TextureOptions::LINEAR);
        self.stats.uploads += 1;
        let tid = handle.id();
        self.textures.insert(id, handle);
        tid
    }

    /// Paints the frame (`PanAndZoom.Render`, `AvaloniaDrawingMerge.Draw`).
    fn paint(&mut self, ui: &mut egui::Ui, rect: Rect, now_ms: f64) {
        let ctx = ui.ctx().clone();
        let dark = ui.visuals().dark_mode;
        let surround = crate::tema::token_cor(dark, "MapSurroundBackground");
        let (area_w, area_h) = self.pan_zoom.drawing_area();
        let area = Rect::from_min_size(rect.min, Vec2::new(area_w as f32, area_h as f32));
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, surround);

        if let Some(cache) = self.cache.as_mut() {
            if self.first_frame_ms.is_none() {
                self.first_frame_ms = Some(now_ms);
            }
            cache.poll();
            let viewport = self.pan_zoom.viewport();
            let pixel_area = self.pan_zoom.pixel_area();
            let layers = cache.draw(viewport, pixel_area);
            let live: Vec<u64> = [Family::Detailed, Family::Enclosing, Family::Full]
                .iter()
                .flat_map(|f| cache.renders(*f).iter().map(|r| r.id))
                .collect();
            self.textures.retain(|id, _| live.contains(id));

            self.stats.sharp = matches!(
                layers.as_slice(),
                [Layer::Image { family: Family::Detailed, rect, .. }] if *rect == viewport
            );
            if self.stats.sharp && self.stats.first_sharp_ms.is_none() {
                self.stats.first_sharp_ms = Some(now_ms - self.first_frame_ms.unwrap_or(now_ms));
            }

            let inverting: Vec<Arc<dyn MapViewerHighlight>> =
                self.highlights.iter().filter(|h| h.is_inverting()).cloned().collect();
            if inverting.is_empty() {
                self.inverting_texture = None;
                for layer in &layers {
                    match layer {
                        Layer::Paper(world) => {
                            painter.rect_filled(self.screen_rect(rect, *world), 0.0, Color32::WHITE);
                        }
                        Layer::Image { id, rect: world, image, .. } => {
                            let tid = self.texture(&ctx, *id, image);
                            let r = self.screen_rect(rect, *world);
                            // Row 0 of the bitmap is the smallest world y: flipped by the texture coordinates.
                            let uv = Rect::from_min_max(Pos2::new(0.0, 1.0), Pos2::new(1.0, 0.0));
                            painter.image(tid, r, uv, Color32::WHITE);
                        }
                    }
                }
                self.paint_highlights(&ctx, &painter, rect);
            } else {
                self.paint_inverting(&ctx, &painter, rect, &layers, &inverting, surround);
            }
        }
        self.paint_scroll_bars(ui, rect, area);
        self.paint_tooltip(&ctx, rect, now_ms, dark);
        self.paint_drag_badge(&ctx, area);
    }

    /// The size or angle of the item being resized or turned, in a dark label just below and to the right of
    /// the pointer, as drawing programs show it.
    fn paint_drag_badge(&self, ctx: &egui::Context, area: Rect) {
        let (Some(text), true) = (self.drag_badge.as_ref(), self.captured) else { return };
        let Some(pointer) = ctx.input(|i| i.pointer.latest_pos()) else { return };
        let pos = Pos2::new(
            (pointer.x + 16.0).min(area.max.x - 120.0).max(area.min.x),
            (pointer.y + 18.0).min(area.max.y - 28.0).max(area.min.y),
        );
        let id =
            egui::Id::unique(if self.settings.pane == Pane::Map { "map-drag-badge" } else { "topology-drag-badge" });
        egui::Area::new(id).order(egui::Order::Tooltip).fixed_pos(pos).interactable(false).show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(0x2b, 0x2b, 0x30))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    let texto = egui::RichText::new(text).font(crate::tema::fonte_negrito(13.0)).color(Color32::WHITE);
                    ui.add(egui::Label::new(texto).wrap_mode(egui::TextWrapMode::Extend));
                });
        });
    }

    /// Takes the error of a render of the map that failed, once.
    pub fn take_render_error(&mut self) -> Option<String> {
        self.cache.as_mut().and_then(CachedDrawing::take_error)
    }

    /// The normal highlights over the map, from an image of their bounds widened by 2 pixels (and their border),
    /// drawn again only when the highlights or the transform change.
    fn paint_highlights(&mut self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect) {
        let normal: Vec<&Arc<dyn MapViewerHighlight>> = self.highlights.iter().filter(|h| !h.is_inverting()).collect();
        if normal.is_empty() {
            self.highlight_image = None;
            return;
        }
        let xform = self.pan_zoom.world_to_phys();
        let pixel_area = self.pan_zoom.pixel_area();
        let key = (
            self.highlights_version,
            [xform.m11, xform.m12, xform.m21, xform.m22, xform.m31, xform.m32].map(|v| (v * 1024.0).round() as i64),
            pixel_area,
        );
        if self.highlight_image.as_ref().is_none_or(|h| h.key != key) {
            self.stats.highlight_renders += 1;
            let mut bounds = RectD::default();
            for h in &normal {
                bounds = bounds.union(&RectD::from_rectangle_f(h.get_highlight_bounds()));
            }
            let (l, t, r, b) = render::world_rect_to_pixels(&xform, bounds);
            let ls = self.pan_zoom.layout_scale();
            let border = normal.iter().map(|h| h.get_border_pixels(ls)).max().unwrap_or(0) as f32;
            let pad = 2.0 + border;
            let x0 = ((l - pad).floor() as i32).clamp(0, pixel_area.0);
            let y0 = ((t - pad).floor() as i32).clamp(0, pixel_area.1);
            let x1 = ((r + pad).ceil() as i32).clamp(0, pixel_area.0);
            let y1 = ((b + pad).ceil() as i32).clamp(0, pixel_area.1);
            // The texture of the last image is used again: a drag changes the highlights at each move.
            let last = self.highlight_image.take().and_then(|h| h.texture);
            let mut texture = None;
            if x1 > x0 && y1 > y0 {
                let mut shifted = xform;
                shifted.m31 -= f64::from(x0);
                shifted.m32 -= f64::from(y0);
                match render::render_highlights(&normal, (x1 - x0, y1 - y0), &shifted, ls) {
                    Ok(image) => {
                        let size = [image.width as usize, image.height as usize];
                        let color = egui::ColorImage::from_rgba_premultiplied(size, &image.rgba);
                        self.stats.uploads += 1;
                        texture = Some(match last {
                            Some(mut last) => {
                                last.set(color, TextureOptions::NEAREST);
                                last
                            }
                            None => ctx.load_texture("map-highlights", color, TextureOptions::NEAREST),
                        });
                    }
                    Err(e) => eprintln!("map viewer: highlights: {e}"),
                }
            }
            self.highlight_image = Some(HighlightImage { key, texture, rect: (x0, y0, x1, y1) });
        }
        if let Some(h) = &self.highlight_image
            && let Some(texture) = &h.texture
        {
            let ppp = self.pan_zoom.layout_scale() as f32;
            let (x0, y0, x1, y1) = h.rect;
            let r = Rect::from_min_max(
                Pos2::new(rect.min.x + x0 as f32 / ppp, rect.min.y + y0 as f32 / ppp),
                Pos2::new(rect.min.x + x1 as f32 / ppp, rect.min.y + y1 as f32 / ppp),
            );
            painter.image(texture.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    }

    /// The frame composed in memory when a highlight inverts the map (`BitmapBlendingMode.Difference`).
    fn paint_inverting(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: Rect,
        layers: &[Layer],
        inverting: &[Arc<dyn MapViewerHighlight>],
        surround: Color32,
    ) {
        let xform = self.pan_zoom.world_to_phys();
        let pixel_area = self.pan_zoom.pixel_area();
        let ls = self.pan_zoom.layout_scale();
        let normal: Vec<&Arc<dyn MapViewerHighlight>> = self.highlights.iter().filter(|h| !h.is_inverting()).collect();
        let inverting: Vec<&Arc<dyn MapViewerHighlight>> = inverting.iter().collect();
        let viewport = self.pan_zoom.viewport();
        let result = (|| {
            let normal_image = if normal.is_empty() {
                None
            } else {
                Some(render::render_highlights(&normal, pixel_area, &xform, ls)?)
            };
            let inverting_image = render::render_highlights(&inverting, pixel_area, &xform, ls)?;
            let c = surround.to_array();
            render::compose_inverting_frame(
                pixel_area,
                &xform,
                viewport,
                [c[0], c[1], c[2], c[3]],
                layers,
                normal_image.as_ref(),
                &inverting_image,
            )
        })();
        match result {
            Ok(image) => {
                let size = [image.width as usize, image.height as usize];
                let color = egui::ColorImage::from_rgba_premultiplied(size, &image.rgba);
                self.stats.uploads += 1;
                match self.inverting_texture.as_mut() {
                    Some(t) => t.set(color, TextureOptions::NEAREST),
                    None => {
                        self.inverting_texture =
                            Some(ctx.load_texture("map-inverting", color, TextureOptions::NEAREST));
                    }
                }
                if let Some(t) = &self.inverting_texture {
                    let ppp = ls as f32;
                    let size = Vec2::new(pixel_area.0 as f32 / ppp, pixel_area.1 as f32 / ppp);
                    let r = Rect::from_min_size(rect.min, size);
                    painter.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            }
            Err(e) => eprintln!("map viewer: inverting highlights: {e}"),
        }
    }

    /// The scroll bars: Semi thumbs on the right and bottom edges.
    fn paint_scroll_bars(&self, ui: &egui::Ui, rect: Rect, area: Rect) {
        let cores = crate::tema::Cores::do_ui(ui);
        let painter = ui.painter_at(rect);
        // The space of the scroll bars and the corner between them show the background of the window.
        let fill = ui.visuals().panel_fill;
        if area.max.x < rect.max.x {
            painter.rect_filled(Rect::from_min_max(Pos2::new(area.max.x, rect.min.y), rect.max), 0.0, fill);
        }
        if area.max.y < rect.max.y {
            painter.rect_filled(Rect::from_min_max(Pos2::new(rect.min.x, area.max.y), rect.max), 0.0, fill);
        }
        let hover = ui.input(|i| i.pointer.hover_pos());
        for (_track, thumb) in self.scroll_bar_rects(rect, area).into_iter().flatten() {
            let hovered = hover.is_some_and(|p| thumb.contains(p));
            let color =
                if hovered || self.thumb_drag.is_some() { cores.scroll_thumb_hover } else { cores.scroll_thumb };
            painter.rect_filled(thumb.shrink(1.0), crate::tema::metricas::RAIO_BARRA, color);
        }
    }

    /// The tooltip (`FadingPopup` with `CreateTooltipContent`): 20 pixels below the pointer, a bold 14 point header
    /// over a 13 point body, at most 400 pixels wide.
    fn paint_tooltip(&mut self, ctx: &egui::Context, rect: Rect, now_ms: f64, dark: bool) {
        let Some((at, opacity, title, text)) = self.tooltip.current(now_ms) else { return };
        if let Some(wait) = self.tooltip.next_change(now_ms) {
            ctx.request_repaint_after(std::time::Duration::from_millis(wait.max(1.0) as u64));
        }
        let cores = crate::tema::Cores::de(dark);
        let pos = Pos2::new(rect.min.x + at.x as f32, rect.min.y + at.y as f32 + tooltip::Y_OFFSET);
        let (px, py) = crate::tema::metricas::DICA_PREENCHIMENTO;
        egui::Area::new(egui::Id::unique(if self.settings.pane == Pane::Map {
            "map-viewer-tooltip"
        } else {
            "topology-viewer-tooltip"
        }))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_opacity(opacity);
            egui::Frame::new()
                .fill(cores.tooltip_bg)
                .stroke(egui::Stroke::new(1.0, cores.tooltip_border))
                .corner_radius(crate::tema::metricas::RAIO_CONTROLO)
                .inner_margin(egui::Margin::symmetric(px as i8, py as i8))
                .show(ui, |ui| {
                    ui.set_max_width(tooltip::MAX_WIDTH);
                    ui.label(egui::RichText::new(title).font(crate::tema::fonte_negrito(14.0)).color(cores.tooltip_fg));
                    ui.label(egui::RichText::new(text).font(crate::tema::fonte(13.0)).color(cores.tooltip_fg));
                });
        });
    }
}

/// The egui cursor of a mouse pointer shape (`Cursors.CursorFromMousePointerShape`).
pub fn cursor_icon(shape: PredefinedMousePointerShape) -> CursorIcon {
    use PredefinedMousePointerShape as S;
    match shape {
        S::None => CursorIcon::None,
        S::Arrow | S::UpArrow => CursorIcon::Default,
        S::Cross => CursorIcon::Crosshair,
        S::Hand => CursorIcon::PointingHand,
        S::HandDrag => CursorIcon::Grabbing,
        S::MoveHandle => CursorIcon::Move,
        S::DeleteHandle => CursorIcon::NotAllowed,
        S::Help => CursorIcon::Help,
        S::IBeam => CursorIcon::Text,
        S::No => CursorIcon::NotAllowed,
        S::SizeAll => CursorIcon::Move,
        S::SizeNESW => CursorIcon::ResizeNeSw,
        S::SizeNS => CursorIcon::ResizeVertical,
        S::SizeNWSE => CursorIcon::ResizeNwSe,
        S::SizeWE => CursorIcon::ResizeHorizontal,
        S::Wait => CursorIcon::Wait,
    }
}
