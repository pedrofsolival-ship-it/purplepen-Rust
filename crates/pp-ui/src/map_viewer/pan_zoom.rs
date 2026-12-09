//! The pan and zoom state of the viewer (`AvUtil/PanAndZoom.cs`) without the control: the world to pixel
//! transforms, the viewport, the zoom limits, the constrained scrolling of `MapViewer`
//! (`panAndZoom_ViewportChanging`), the scroll bar model, the wheel and the panning by a held button.
//!
//! World coordinates are map millimetres with y up; logical pixels have y down. The zoom factor 1 is about real size:
//! `pixelPerMm` is 96 / 25.4. As in C#, the zoom is a `float` and everything else a `double`; every change of the
//! center, the zoom, the drawing or the drawing area runs [`PanZoom::viewport_has_changed`], which applies the
//! constraint and recomputes the transforms.

use super::geom::{MatrixD, PointD, RectD};

/// The fraction of the viewport that a small scroll (arrow, key, wheel notch) moves (`SmallScrollFraction`).
pub const SMALL_SCROLL_FRACTION: f64 = 0.1;
/// The fraction of the viewport that a large scroll (page, track click) moves (`LargeScrollFraction`).
pub const LARGE_SCROLL_FRACTION: f64 = 0.8;
/// How far a touchpad two-finger pan moves the drawing per wheel notch, in logical pixels
/// (`TouchpadPanPixelsPerNotch`).
pub const TOUCHPAD_PAN_PIXELS_PER_NOTCH: f64 = 40.0;
/// The zoom change of one wheel notch: the fourth root of 2 (`zoomChange` of `ZoomWithWheel`).
pub const WHEEL_ZOOM_CHANGE: f64 = 1.1892;

/// How scrolling is constrained relative to the drawing (`MapViewer.ConstrainedScrollingMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConstrainedScrolling {
    /// No constraint.
    #[default]
    None,
    /// A tenth of the viewport always shows some of the drawing.
    KeepSome,
    /// The drawing stays inside the viewport, or the viewport inside the drawing.
    KeepAll,
    /// A drawing smaller than the viewport is pinned to the top, and centered horizontally.
    PinTop,
    /// A drawing smaller than the viewport is centered.
    PinCenter,
}

/// What the mouse wheel does (`PanAndZoom.WheelAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WheelAction {
    /// Nothing.
    None,
    /// Zoom around the pointer.
    #[default]
    Zoom,
    /// Scroll vertically, a small change per notch.
    Scroll,
}

/// When a scroll bar is shown (`ScrollBarVisibility`; `Disabled` is not allowed by the C# control).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollBarVisibility {
    /// Shown when the viewport is smaller than the drawing in that direction.
    #[default]
    Auto,
    /// Always shown.
    Visible,
    /// Never shown.
    Hidden,
}

/// The range, thumb and steps of one scroll bar (the properties set by `SetScrollBar`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollBarModel {
    /// `Minimum`.
    pub minimum: f64,
    /// `Maximum`.
    pub maximum: f64,
    /// `ViewportSize` (the thumb).
    pub viewport_size: f64,
    /// `Value`.
    pub value: f64,
    /// `SmallChange`.
    pub small_change: f64,
    /// `LargeChange`.
    pub large_change: f64,
}

impl ScrollBarModel {
    /// `SetScrollBar`: a maximum within 1e-6 of the minimum becomes the minimum, and the value is clamped.
    pub fn new(
        minimum: f64,
        maximum: f64,
        viewport_size: f64,
        value: f64,
        small_change: f64,
        large_change: f64,
    ) -> ScrollBarModel {
        let maximum = if maximum - minimum < 1e-6 { minimum } else { maximum };
        ScrollBarModel {
            minimum,
            maximum,
            viewport_size,
            value: value.clamp(minimum, maximum),
            small_change,
            large_change,
        }
    }
}

/// The state of the pan and zoom of one viewer (`PanAndZoom`).
#[derive(Debug, Clone)]
pub struct PanZoom {
    /// Pixels per millimetre at zoom 1 (`pixelPerMm`, 96 / 25.4 as a `float`).
    pixel_per_mm: f32,
    /// The size of the drawing area in logical pixels, without the scroll bars (`drawingAreaSize`).
    drawing_area: (f64, f64),
    /// The ratio between physical and logical pixels (`layoutScale`).
    layout_scale: f64,
    /// The center of the view in world coordinates (`centerPoint`).
    center: PointD,
    /// The zoom factor (`zoom`).
    zoom: f32,
    /// `MinZoom`.
    min_zoom: f32,
    /// `MaxZoom`.
    max_zoom: f32,
    /// The visible rectangle in world coordinates (`viewport`).
    viewport: RectD,
    /// World to logical pixel (`xformWorldToLogPixel`).
    world_to_log: MatrixD,
    /// Logical pixel to world (`xformLogPixelToWorld`).
    log_to_world: MatrixD,
    /// World to physical pixel (`xformWorldToPhysPixel`).
    world_to_phys: MatrixD,
    /// The bounds of the drawing, `None` without a drawing (`drawing?.Bounds`).
    drawing_bounds: Option<RectD>,
    /// `ConstrainedScrolling` of the owning `MapViewer`.
    constrained: ConstrainedScrolling,
    /// `MouseWheelAction`.
    wheel_action: WheelAction,
    /// `HorizontalScrollBarVisibility`.
    horizontal_visibility: ScrollBarVisibility,
    /// `VerticalScrollBarVisibility`.
    vertical_visibility: ScrollBarVisibility,
    /// The horizontal scroll bar is shown (`horizontalScrollBarShown`).
    horizontal_shown: bool,
    /// The vertical scroll bar is shown (`verticalScrollBarShown`).
    vertical_shown: bool,
    /// The horizontal scroll bar.
    horizontal_bar: ScrollBarModel,
    /// The vertical scroll bar.
    vertical_bar: ScrollBarModel,
    /// Panning with a held button: the button that ends it and the last point, in logical pixels
    /// (`panningInProgress`, `endPanningButton`, `lastPanScrollPoint`).
    panning: Option<(u8, PointD)>,
    /// Counts the `ViewportChanged` events (the owner compares it to see a change).
    changes: u64,
}

impl Default for PanZoom {
    fn default() -> PanZoom {
        PanZoom::new()
    }
}

impl PanZoom {
    /// A pan and zoom with the defaults of the control: center (0, 0), zoom 1, limits 0.1 to 100, no drawing and an
    /// empty drawing area.
    pub fn new() -> PanZoom {
        let mut p = PanZoom {
            pixel_per_mm: 96.0 / 25.4_f32,
            drawing_area: (0.0, 0.0),
            layout_scale: 1.0,
            center: PointD::default(),
            zoom: 1.0,
            min_zoom: 0.1,
            max_zoom: 100.0,
            viewport: RectD::default(),
            world_to_log: MatrixD::IDENTITY,
            log_to_world: MatrixD::IDENTITY,
            world_to_phys: MatrixD::IDENTITY,
            drawing_bounds: None,
            constrained: ConstrainedScrolling::None,
            wheel_action: WheelAction::Zoom,
            horizontal_visibility: ScrollBarVisibility::Auto,
            vertical_visibility: ScrollBarVisibility::Auto,
            horizontal_shown: false,
            vertical_shown: false,
            horizontal_bar: ScrollBarModel::default(),
            vertical_bar: ScrollBarModel::default(),
            panning: None,
            changes: 0,
        };
        p.calculate_world_transform();
        p
    }

    // -----------------------------------------------------------------------------------------------------------
    // Properties
    // -----------------------------------------------------------------------------------------------------------

    /// `CenterPoint`.
    pub fn center(&self) -> PointD {
        self.center
    }

    /// Sets `CenterPoint`; a different value pans the view.
    pub fn set_center(&mut self, value: PointD) {
        if self.center != value {
            self.center = value;
            self.viewport_has_changed();
        }
    }

    /// `ZoomFactor`.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Sets `ZoomFactor`, clamped to the limits; a different value zooms around the center.
    pub fn set_zoom(&mut self, value: f32) {
        let mut value = value;
        if value < self.min_zoom {
            value = self.min_zoom;
        }
        if value > self.max_zoom {
            value = self.max_zoom;
        }
        if self.zoom != value {
            self.zoom = value;
            self.viewport_has_changed();
        }
    }

    /// `MinZoom`.
    pub fn min_zoom(&self) -> f32 {
        self.min_zoom
    }

    /// `MaxZoom`.
    pub fn max_zoom(&self) -> f32 {
        self.max_zoom
    }

    /// Sets `MinZoom` and `MaxZoom`; the current zoom is clamped again (`OnPropertyChanged`).
    pub fn set_zoom_limits(&mut self, min_zoom: f32, max_zoom: f32) {
        self.min_zoom = min_zoom;
        self.max_zoom = max_zoom;
        let zoom = self.zoom;
        self.set_zoom(zoom);
    }

    /// `ConstrainedScrolling` (a property of `MapViewer`, read on every change of the viewport).
    pub fn set_constrained_scrolling(&mut self, mode: ConstrainedScrolling) {
        self.constrained = mode;
    }

    /// `ConstrainedScrolling`.
    pub fn constrained_scrolling(&self) -> ConstrainedScrolling {
        self.constrained
    }

    /// `MouseWheelAction`.
    pub fn set_wheel_action(&mut self, action: WheelAction) {
        self.wheel_action = action;
    }

    /// `MouseWheelAction`.
    pub fn wheel_action(&self) -> WheelAction {
        self.wheel_action
    }

    /// `HorizontalScrollBarVisibility` and `VerticalScrollBarVisibility`.
    pub fn set_scroll_bar_visibility(&mut self, horizontal: ScrollBarVisibility, vertical: ScrollBarVisibility) {
        self.horizontal_visibility = horizontal;
        self.vertical_visibility = vertical;
        self.update_scroll_bar_visibility();
    }

    /// Sets the drawing, by its bounds (`Drawing`); `None` removes it. Always runs the viewport change, as the C#
    /// setter does for a new drawing.
    pub fn set_drawing(&mut self, bounds: Option<RectD>) {
        self.drawing_bounds = bounds;
        self.viewport_has_changed();
    }

    /// Updates the bounds of the drawing without a viewport change (a drawing whose bounds change only redraws; the
    /// new bounds are used at the next change, as `drawing.Bounds` is read then in C#).
    pub fn update_drawing_bounds(&mut self, bounds: Option<RectD>) {
        self.drawing_bounds = bounds;
    }

    /// The bounds of the drawing.
    pub fn drawing_bounds(&self) -> Option<RectD> {
        self.drawing_bounds
    }

    /// The visible rectangle in world coordinates (`Viewport`).
    pub fn viewport(&self) -> RectD {
        self.viewport
    }

    /// The size of a logical pixel in world units (`PixelSize`, `PixelToWorldDistance(1)`).
    pub fn pixel_size(&self) -> f32 {
        self.pixel_to_world_distance(1.0)
    }

    /// The size of the drawing area in logical pixels.
    pub fn drawing_area(&self) -> (f64, f64) {
        self.drawing_area
    }

    /// The ratio between physical and logical pixels.
    pub fn layout_scale(&self) -> f64 {
        self.layout_scale
    }

    /// The size in physical pixels of the drawing area (`pixelWidth`, `pixelHeight` of `Render`).
    pub fn pixel_area(&self) -> (i32, i32) {
        (
            (self.drawing_area.0 * self.layout_scale).ceil() as i32,
            (self.drawing_area.1 * self.layout_scale).ceil() as i32,
        )
    }

    /// World to logical pixel.
    pub fn world_to_log(&self) -> MatrixD {
        self.world_to_log
    }

    /// Logical pixel to world.
    pub fn log_to_world(&self) -> MatrixD {
        self.log_to_world
    }

    /// World to physical pixel (`xformWorldToPhysPixel`).
    pub fn world_to_phys(&self) -> MatrixD {
        self.world_to_phys
    }

    /// The horizontal scroll bar is shown, and its model.
    pub fn horizontal_scroll_bar(&self) -> (bool, ScrollBarModel) {
        (self.horizontal_shown, self.horizontal_bar)
    }

    /// The vertical scroll bar is shown, and its model.
    pub fn vertical_scroll_bar(&self) -> (bool, ScrollBarModel) {
        (self.vertical_shown, self.vertical_bar)
    }

    /// The number of viewport changes so far.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Lays out the control (`ArrangeOverride`): the drawing area is the size less the scroll bars shown, of the
    /// given thickness. A new area or layout scale runs the viewport change.
    pub fn arrange(&mut self, width: f64, height: f64, scroll_bar_thickness: f64, layout_scale: f64) {
        let v_scroll_width = if self.vertical_shown { scroll_bar_thickness } else { 0.0 };
        let h_scroll_height = if self.horizontal_shown { scroll_bar_thickness } else { 0.0 };
        let area = ((width - v_scroll_width).max(0.0), (height - h_scroll_height).max(0.0));
        if area != self.drawing_area || layout_scale != self.layout_scale {
            self.drawing_area = area;
            self.layout_scale = layout_scale;
            self.viewport_has_changed();
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Transforms
    // -----------------------------------------------------------------------------------------------------------

    /// `ScaleFactor`: logical pixels per world unit, as a `float`.
    fn scale_factor(&self) -> f32 {
        self.pixel_per_mm * self.zoom
    }

    /// `CalculateWorldTransform`.
    fn calculate_world_transform(&mut self) {
        let (width, height) = self.drawing_area;
        let midpoint = PointD::new(width / 2.0, height / 2.0);
        let scale_factor = f64::from(self.scale_factor());
        self.world_to_log = MatrixD::multiply(
            &MatrixD::multiply(
                &MatrixD::translation(-self.center.x, -self.center.y),
                &MatrixD::scale(scale_factor, -scale_factor),
            ),
            &MatrixD::translation(midpoint.x, midpoint.y),
        );
        self.log_to_world = self.world_to_log.invert();
        let ls = self.layout_scale;
        self.world_to_phys = MatrixD::multiply(
            &MatrixD::multiply(
                &MatrixD::translation(-self.center.x, -self.center.y),
                &MatrixD::scale(scale_factor * ls, -scale_factor * ls),
            ),
            &MatrixD::translation(midpoint.x * ls, midpoint.y * ls),
        );
        let pt0 = self.log_to_world.transform(PointD::new(0.0, height));
        let pt1 = self.log_to_world.transform(PointD::new(width, 0.0));
        self.viewport = RectD::new(pt0.x, pt0.y, pt1.x - pt0.x, pt1.y - pt0.y);
    }

    /// `WorldToPixel(Rect)`.
    pub fn world_to_pixel_rect(&self, r: RectD) -> RectD {
        let pt0 = self.world_to_log.transform(PointD::new(r.left(), r.top()));
        let pt1 = self.world_to_log.transform(PointD::new(r.right(), r.bottom()));
        RectD::new(pt0.x, pt1.y, pt1.x - pt0.x, pt0.y - pt1.y)
    }

    /// `PixelToWorld(Rect)`.
    pub fn pixel_to_world_rect(&self, r: RectD) -> RectD {
        let pt0 = self.log_to_world.transform(PointD::new(r.left(), r.top()));
        let pt1 = self.log_to_world.transform(PointD::new(r.right(), r.bottom()));
        RectD::new(pt0.x, pt1.y, pt1.x - pt0.x, pt0.y - pt1.y)
    }

    /// `WorldToPixel(Point)`.
    pub fn world_to_pixel(&self, p: PointD) -> PointD {
        self.world_to_log.transform(p)
    }

    /// `PixelToWorld(Point)`.
    pub fn pixel_to_world(&self, p: PointD) -> PointD {
        self.log_to_world.transform(p)
    }

    /// `WorldToPixelDistance`.
    pub fn world_to_pixel_distance(&self, dist_world: f32) -> f32 {
        (f64::from(dist_world) * self.world_to_log.m11) as f32
    }

    /// `PixelToWorldDistance`.
    pub fn pixel_to_world_distance(&self, dist_pixel: f32) -> f32 {
        (f64::from(dist_pixel) * self.log_to_world.m11) as f32
    }

    // -----------------------------------------------------------------------------------------------------------
    // Changes of the view
    // -----------------------------------------------------------------------------------------------------------

    /// `ZoomAroundPoint`: zooms keeping a world point at the same pixel. The zoom and then the center are set, each
    /// with its own viewport change, as in C#.
    pub fn zoom_around_point(&mut self, zoom_pt_world: PointD, new_zoom: f32) {
        let zoom_pt_pixel = self.world_to_pixel(zoom_pt_world);
        self.set_zoom(new_zoom);
        let zoom_pt_world_new = self.pixel_to_world(zoom_pt_pixel);
        let center = PointD::new(
            self.center.x + (zoom_pt_world.x - zoom_pt_world_new.x),
            self.center.y + (zoom_pt_world.y - zoom_pt_world_new.y),
        );
        self.set_center(center);
    }

    /// `FitRectangle`: the largest zoom at which the rectangle is entirely visible, centered on it; an empty
    /// rectangle only recenters.
    pub fn fit_rectangle(&mut self, world_rect: RectD) {
        let center = world_rect.center();
        if world_rect.width > 0.0 && world_rect.height > 0.0 {
            let (w, h) = self.drawing_area;
            if w > 0.0 && h > 0.0 {
                let scale = (w / world_rect.width).min(h / world_rect.height);
                self.set_zoom((scale / f64::from(self.pixel_per_mm)) as f32);
            }
        }
        self.set_center(center);
    }

    /// `ScrollRectangleIntoView`: pans the least needed to show the rectangle.
    pub fn scroll_rectangle_into_view(&mut self, world_rect: RectD) {
        let vp = self.viewport;
        if vp.width <= 0.0 || vp.height <= 0.0 {
            return;
        }
        let dx = move_to_show(world_rect.left(), world_rect.right(), vp.left(), vp.right());
        let dy = move_to_show(world_rect.top(), world_rect.bottom(), vp.top(), vp.bottom());
        if dx != 0.0 || dy != 0.0 {
            self.set_center(PointD::new(self.center.x + dx, self.center.y + dy));
        }
    }

    /// `ScrollBySmallIncrements`: positive steps scroll right and down. Nothing without a drawing.
    pub fn scroll_by_small_increments(&mut self, horizontal_steps: i32, vertical_steps: i32) {
        if self.drawing_bounds.is_none() || (horizontal_steps == 0 && vertical_steps == 0) {
            return;
        }
        let new_x = self.center.x + f64::from(horizontal_steps) * self.viewport.width * SMALL_SCROLL_FRACTION;
        let new_y = self.center.y - f64::from(vertical_steps) * self.viewport.height * SMALL_SCROLL_FRACTION;
        self.set_center(PointD::new(new_x, new_y));
    }

    /// `ZoomWithWheel`: zooms around a pixel by `1.1892^|delta|`, in for a positive delta (wheel up).
    pub fn zoom_with_wheel(&mut self, zoom_pt_pixel: PointD, delta: f64) {
        let zoom_pt_world = self.pixel_to_world(zoom_pt_pixel);
        let zoom_amount = WHEEL_ZOOM_CHANGE.powf(delta.abs());
        let new_zoom = if delta > 0.0 { self.zoom * zoom_amount as f32 } else { self.zoom / zoom_amount as f32 };
        self.zoom_around_point(zoom_pt_world, new_zoom);
    }

    /// `ScrollWithWheel`: a positive delta (wheel up) scrolls up by a small change per notch.
    pub fn scroll_with_wheel(&mut self, delta: f64) {
        let new_y = self.center.y + self.viewport.height * SMALL_SCROLL_FRACTION * delta;
        self.set_center(PointD::new(self.center.x, new_y));
    }

    /// `PanWithTouchpad`: moves the drawing by logical pixels (positive: right and down).
    pub fn pan_with_touchpad(&mut self, dx: f64, dy: f64) {
        if self.drawing_bounds.is_none() || (dx == 0.0 && dy == 0.0) {
            return;
        }
        let scale = f64::from(self.scale_factor());
        self.set_center(PointD::new(self.center.x - dx / scale, self.center.y + dy / scale));
    }

    /// A trackpad pinch (`OnTouchPadMagnify`): `magnification` is the relative change; only when the wheel zooms.
    pub fn magnify(&mut self, pt_pixel: PointD, magnification: f64) -> bool {
        if self.wheel_action != WheelAction::Zoom || !self.in_drawing_area(pt_pixel) || magnification == 0.0 {
            return false;
        }
        let new_zoom = self.zoom * (1.0 + magnification) as f32;
        self.zoom_around_point(self.pixel_to_world(pt_pixel), new_zoom);
        true
    }

    /// True when a logical pixel is in the drawing area (`ICustomHitTest.HitTest`, and the wheel check).
    pub fn in_drawing_area(&self, p: PointD) -> bool {
        RectD::new(0.0, 0.0, self.drawing_area.0, self.drawing_area.1).contains_point(p)
    }

    /// A wheel event (`OnPointerWheelChanged`) at a logical pixel: `delta` is in notches (positive: wheel up),
    /// `trackpad` tells a touchpad from a mouse wheel (`WheelInputSource`), `zoom_modifier` is Ctrl (or Cmd on
    /// macOS) and `precise` the exact pixel distance of a touchpad pan when the platform reports it. Returns true when
    /// the event was used (`Handled`).
    pub fn wheel(
        &mut self,
        pt: PointD,
        delta: (f64, f64),
        trackpad: bool,
        zoom_modifier: bool,
        precise: Option<(f64, f64)>,
    ) -> bool {
        if self.wheel_action == WheelAction::None || !self.in_drawing_area(pt) {
            return false;
        }
        if trackpad {
            if zoom_modifier {
                if self.wheel_action != WheelAction::Zoom {
                    return false;
                }
                self.zoom_with_wheel(pt, delta.1);
            } else {
                let (dx, dy) = precise
                    .unwrap_or((delta.0 * TOUCHPAD_PAN_PIXELS_PER_NOTCH, delta.1 * TOUCHPAD_PAN_PIXELS_PER_NOTCH));
                self.pan_with_touchpad(dx, dy);
            }
            return true;
        }
        match self.wheel_action {
            WheelAction::Zoom => self.zoom_with_wheel(pt, delta.1),
            WheelAction::Scroll => self.scroll_with_wheel(delta.1),
            WheelAction::None => {}
        }
        true
    }

    /// `BeginPanning`: pans with the pointer until `ending_button` is released.
    pub fn begin_panning(&mut self, logical_position: PointD, ending_button: u8) {
        self.panning = Some((ending_button, logical_position));
    }

    /// `EndPanning`.
    pub fn end_panning(&mut self) {
        self.panning = None;
    }

    /// The button that ends the panning in progress, if any (`panningInProgress`, `endPanningButton`).
    pub fn panning_button(&self) -> Option<u8> {
        self.panning.map(|(button, _)| button)
    }

    /// `PanMove`: the pointer moved to a logical pixel while panning.
    pub fn pan_move(&mut self, pt: PointD) {
        let Some((button, last)) = self.panning else {
            return;
        };
        let world_last = self.pixel_to_world(last);
        let world_current = self.pixel_to_world(pt);
        let center =
            PointD::new(self.center.x + world_last.x - world_current.x, self.center.y + world_last.y - world_current.y);
        self.set_center(center);
        self.panning = Some((button, pt));
    }

    /// The user moved the horizontal scroll bar to a value (`HorizontalScrollBar_Scroll`, not a small step).
    pub fn horizontal_scroll_to(&mut self, new_value: f64) {
        if self.drawing_bounds.is_none() {
            return;
        }
        self.set_center(PointD::new(new_value + self.viewport.width / 2.0, self.center.y));
    }

    /// The user moved the vertical scroll bar to a value (`VerticalScrollBar_Scroll`, not a small step).
    pub fn vertical_scroll_to(&mut self, new_value: f64) {
        let Some(bounds) = self.drawing_bounds else {
            return;
        };
        let vp = self.viewport;
        let content_top_y = bounds.bottom().max(vp.bottom());
        let new_top_y = content_top_y - new_value;
        self.set_center(PointD::new(self.center.x, new_top_y - vp.height / 2.0));
    }

    /// `ViewportHasChanged`: recomputes the transforms, applies the constraint of the viewer to the center
    /// (`ViewportChanging`, not raised again), then updates the scroll bars and counts the change
    /// (`ViewportChanged`).
    pub fn viewport_has_changed(&mut self) {
        self.calculate_world_transform();
        let drawing_bounds = self.drawing_bounds.unwrap_or_default();
        let old_center = self.center;
        let new_center = constrain_center(self.constrained, old_center, drawing_bounds, self.viewport);
        if new_center != old_center {
            self.center = new_center;
            self.calculate_world_transform();
        }
        self.update_scroll_bar_visibility();
        self.update_scroll_bars();
        self.changes += 1;
    }

    /// `UpdateScrollBarVisibility`.
    fn update_scroll_bar_visibility(&mut self) {
        self.vertical_shown = self.resolve_scroll_bar_shown(self.vertical_visibility, false);
        self.horizontal_shown = self.resolve_scroll_bar_shown(self.horizontal_visibility, true);
    }

    /// `ResolveScrollBarShown`.
    fn resolve_scroll_bar_shown(&self, visibility: ScrollBarVisibility, horizontal: bool) -> bool {
        match visibility {
            ScrollBarVisibility::Visible => true,
            ScrollBarVisibility::Hidden => false,
            ScrollBarVisibility::Auto => match self.drawing_bounds {
                None => false,
                Some(b) => {
                    if horizontal {
                        self.viewport.width < b.width
                    } else {
                        self.viewport.height < b.height
                    }
                }
            },
        }
    }

    /// `UpdateScrollBars`: the content is the union of the drawing and the viewport.
    fn update_scroll_bars(&mut self) {
        let vp = self.viewport;
        let Some(bounds) = self.drawing_bounds else {
            self.horizontal_bar = ScrollBarModel::new(0.0, 0.0, 1.0, 0.0, 1.0, 1.0);
            self.vertical_bar = ScrollBarModel::new(0.0, 0.0, 1.0, 0.0, 1.0, 1.0);
            return;
        };
        let content_left = bounds.left().min(vp.left());
        let content_right = bounds.right().max(vp.right());
        self.horizontal_bar = ScrollBarModel::new(
            content_left,
            content_left.max(content_right - vp.width),
            vp.width,
            vp.left(),
            vp.width * SMALL_SCROLL_FRACTION,
            vp.width * LARGE_SCROLL_FRACTION,
        );
        let content_bottom_y = bounds.top().min(vp.top());
        let content_top_y = bounds.bottom().max(vp.bottom());
        self.vertical_bar = ScrollBarModel::new(
            0.0,
            ((content_top_y - content_bottom_y) - vp.height).max(0.0),
            vp.height,
            content_top_y - vp.bottom(),
            vp.height * SMALL_SCROLL_FRACTION,
            vp.height * LARGE_SCROLL_FRACTION,
        );
    }
}

/// `MoveToShow`: how far to move the viewport `[v_min, v_max]` to show `[r_min, r_max]` with the least movement.
pub fn move_to_show(r_min: f64, r_max: f64, v_min: f64, v_max: f64) -> f64 {
    if r_max - r_min <= v_max - v_min {
        if r_min < v_min {
            return r_min - v_min;
        }
        if r_max > v_max {
            return r_max - v_max;
        }
        0.0
    } else {
        if r_min > v_min {
            return r_min - v_min;
        }
        if r_max < v_max {
            return r_max - v_max;
        }
        0.0
    }
}

/// The constraint of `MapViewer.panAndZoom_ViewportChanging`: the new center for a mode, the drawing bounds and
/// the viewport, all in world coordinates (the `float` literals of the C# code are exact in `double`).
pub fn constrain_center(mode: ConstrainedScrolling, center: PointD, scroll_bounds: RectD, viewport: RectD) -> PointD {
    use ConstrainedScrolling as M;
    let (vw, vh) = (viewport.width, viewport.height);
    if mode == M::None || (scroll_bounds.width == 0.0 && scroll_bounds.height == 0.0) || (vw == 0.0 && vh == 0.0) {
        return center;
    }
    let sb = scroll_bounds;
    let mut c = center;
    if sb.width < vw {
        if mode == M::PinCenter || mode == M::PinTop {
            c.x = (sb.left() + sb.right()) / 2.0;
        } else if mode == M::KeepSome {
            c.x = c.x.min(sb.right() + vw / 2.0 - vw / 10.0);
            c.x = c.x.max(sb.left() - vw / 2.0 + vw / 10.0);
        } else {
            c.x = c.x.min(sb.left() + vw / 2.0);
            c.x = c.x.max(sb.right() - vw / 2.0);
        }
    } else if mode == M::KeepSome {
        c.x = c.x.min(sb.right() + vw / 2.0 - vw / 10.0);
        c.x = c.x.max(sb.left() - vw / 2.0 + vw / 10.0);
    } else {
        c.x = c.x.max(sb.left() + vw / 2.0);
        c.x = c.x.min(sb.right() - vw / 2.0);
    }

    if sb.height < vh {
        if mode == M::PinCenter {
            c.y = (sb.top() + sb.bottom()) / 2.0;
        } else if mode == M::PinTop {
            c.y = sb.bottom() - vh / 2.0;
        } else if mode == M::KeepSome {
            c.y = c.y.min(sb.bottom() + vh / 2.0 - vh / 10.0);
            c.y = c.y.max(sb.top() - vh / 2.0 + vh / 10.0);
        } else {
            c.y = c.y.min(sb.top() + vh / 2.0);
            c.y = c.y.max(sb.bottom() - vh / 2.0);
        }
    } else if mode == M::KeepSome {
        c.y = c.y.min(sb.bottom() + vh / 2.0 - vh / 10.0);
        c.y = c.y.max(sb.top() - vh / 2.0 + vh / 10.0);
    } else {
        c.y = c.y.max(sb.top() + vh / 2.0);
        c.y = c.y.min(sb.bottom() - vh / 2.0);
    }
    c
}
