//! Moving, resizing and turning items as in a drawing program (not in the C# Purple Pen):
//!
//! - **Live preview.** While an item of the event is dragged, resized or turned, the item itself (its colours,
//!   its image, its text) follows the pointer, and the item at its old place is hidden until the mouse button is
//!   released. The C# shows only an outline.
//! - **Smart guides.** While dragging, an edge or the centre of the moved items is drawn to the edges and centres
//!   of the other items and of the print area when it comes within a few pixels; dashed lines show the edges that
//!   meet. Holding Alt drags freely.
//! - **Size badge.** Next to the pointer, the size of a resized item, or the angle of a turned item.
//!
//! Only the items of the event are moved; the map itself is never touched.

use super::{Controller, PrintAreaKind};
use crate::course_layout::CourseLayout;
use crate::course_obj::CourseObj;
use crate::event_db::Special;
use crate::geometry::{PointF, RectangleF};
use crate::highlights::MapViewerHighlight;
use crate::matrix::Matrix;
use crate::object_store::Id;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_map::map::Map;
use pp_map::render_options::RenderOptions;
use std::sync::Arc;

/// How close, in pixels of the screen, an edge or a centre must come to a guide to be drawn to it.
pub const SNAP_PIXELS: f32 = 6.0;

/// The colour of the guides: the magenta of drawing programs, opaque.
const GUIDE_RGBA: [f32; 4] = [0.93, 0.11, 0.62, 1.0];

/// The width of the guides, in pixels.
const GUIDE_WIDTH: f32 = 1.0;

/// The length of the dashes and of the gaps of the guides, in pixels.
const DASH_PIXELS: f32 = 5.0;

/// The course shown with some items hidden, and what it was made from.
#[derive(Debug, Clone)]
pub struct DisplayLayout {
    /// The full course.
    source: Arc<CourseLayout>,
    /// The hidden items.
    hidden: Vec<Id<Special>>,
    /// The course without them.
    result: Arc<CourseLayout>,
}

/// A guide: a vertical line at `x == position` (or horizontal at `y == position`) from `from` to `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guide {
    /// The line is vertical (a constant x); otherwise horizontal.
    pub vertical: bool,
    /// The x of a vertical line, the y of a horizontal one.
    pub position: f32,
    /// Where the line begins, along it.
    pub from: f32,
    /// Where the line ends, along it.
    pub to: f32,
}

/// A line that can be snapped to: its place along one axis and the box it belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    /// The x of a vertical line, the y of a horizontal one.
    position: f32,
    /// The box of the item or page that the line belongs to.
    owner: RectangleF,
}

/// The lines that moved items can be drawn to: the edges and centres of other items and of the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SnapTargets {
    /// The vertical lines (left edges, centres, right edges).
    xs: Vec<Line>,
    /// The horizontal lines (bottom edges, middles, top edges).
    ys: Vec<Line>,
}

/// The three vertical lines of a box: left, centre, right.
fn x_lines(r: RectangleF) -> [f32; 3] {
    [r.left(), (r.left() + r.right()) / 2.0, r.right()]
}

/// The three horizontal lines of a box: top, middle, bottom (in increasing y).
fn y_lines(r: RectangleF) -> [f32; 3] {
    [r.top(), (r.top() + r.bottom()) / 2.0, r.bottom()]
}

impl SnapTargets {
    /// The lines of some boxes.
    pub fn new(boxes: &[RectangleF]) -> SnapTargets {
        let mut targets = SnapTargets::default();
        for &owner in boxes {
            targets.add(owner);
        }
        targets
    }

    /// Adds the lines of a box.
    pub fn add(&mut self, owner: RectangleF) {
        self.xs.extend(x_lines(owner).map(|position| Line { position, owner }));
        self.ys.extend(y_lines(owner).map(|position| Line { position, owner }));
    }

    /// No lines.
    pub fn is_empty(&self) -> bool {
        self.xs.is_empty() && self.ys.is_empty()
    }
}

/// The smallest shift (within `tolerance`) that puts one of the `moving` values on one of the lines, if any.
fn best_shift(moving: &[f32], lines: &[Line], tolerance: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for &m in moving {
        for line in lines {
            let shift = line.position - m;
            if shift.abs() <= tolerance && best.is_none_or(|b| shift.abs() < b.abs()) {
                best = Some(shift);
            }
        }
    }
    best
}

/// The guides of the lines met by the values of a box once moved: for each line met, a line along it from the
/// box to the owner of the line.
fn guides_met(moved: RectangleF, lines: &[Line], vertical: bool) -> Vec<Guide> {
    const EPSILON: f32 = 1e-3;
    let values = if vertical { x_lines(moved) } else { y_lines(moved) };
    let mut guides: Vec<Guide> = Vec::new();
    for line in lines {
        if !values.iter().any(|v| (v - line.position).abs() <= EPSILON) {
            continue;
        }
        let (from, to) = if vertical {
            (moved.top().min(line.owner.top()), moved.bottom().max(line.owner.bottom()))
        } else {
            (moved.left().min(line.owner.left()), moved.right().max(line.owner.right()))
        };
        // One guide per place, as long as all the boxes on it.
        match guides.iter_mut().find(|g| (g.position - line.position).abs() <= EPSILON) {
            Some(g) => {
                g.from = g.from.min(from);
                g.to = g.to.max(to);
            }
            None => guides.push(Guide { vertical, position: line.position, from, to }),
        }
    }
    guides
}

/// Snaps a moved box: the shift to add to the move so that its edges or centres meet the nearest lines within
/// `tolerance`, and the guides of the lines met.
pub fn snap_box(moved: RectangleF, targets: &SnapTargets, tolerance: f32) -> (f32, f32, Vec<Guide>) {
    let dx = best_shift(&x_lines(moved), &targets.xs, tolerance).unwrap_or(0.0);
    let dy = best_shift(&y_lines(moved), &targets.ys, tolerance).unwrap_or(0.0);
    let snapped = RectangleF::from_ltrb(moved.left() + dx, moved.top() + dy, moved.right() + dx, moved.bottom() + dy);
    let mut guides = guides_met(snapped, &targets.xs, true);
    guides.extend(guides_met(snapped, &targets.ys, false));
    (dx, dy, guides)
}

/// Snaps a dragged point (a corner or an edge of a box being resized): the point moved onto the nearest lines
/// within `tolerance`, and the guides of the lines met, along the box after the move.
pub fn snap_point(point: PointF, targets: &SnapTargets, tolerance: f32) -> (PointF, Vec<Guide>) {
    let dx = best_shift(&[point.x], &targets.xs, tolerance).unwrap_or(0.0);
    let dy = best_shift(&[point.y], &targets.ys, tolerance).unwrap_or(0.0);
    let snapped = PointF::new(point.x + dx, point.y + dy);
    let dot = RectangleF::from_ltrb(snapped.x, snapped.y, snapped.x, snapped.y);
    let mut guides = if dx != 0.0 || best_shift(&[point.x], &targets.xs, 0.0).is_some() {
        guides_met(dot, &targets.xs, true)
    } else {
        Vec::new()
    };
    if dy != 0.0 || best_shift(&[point.y], &targets.ys, 0.0).is_some() {
        guides.extend(guides_met(dot, &targets.ys, false));
    }
    // A point meets only the lines at its own place, not the three lines of a box.
    guides.retain(|g| {
        if g.vertical { (g.position - snapped.x).abs() < 1e-3 } else { (g.position - snapped.y).abs() < 1e-3 }
    });
    (snapped, guides)
}

/// The union of the boxes of some objects as shown on the map.
pub fn bounds_of(objects: &[CourseObj]) -> Option<RectangleF> {
    objects.iter().map(CourseObj::snap_bounds).reduce(RectangleF::union)
}

/// The dashed guide lines, drawn over the map.
#[derive(Debug, Clone)]
pub struct GuidesHighlight(pub Vec<Guide>);

impl MapViewerHighlight for GuidesHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        let mut bounds: Option<RectangleF> = None;
        for g in &self.0 {
            let r = if g.vertical {
                RectangleF::from_ltrb(g.position, g.from, g.position, g.to)
            } else {
                RectangleF::from_ltrb(g.from, g.position, g.to, g.position)
            };
            bounds = Some(bounds.map_or(r, |b| RectangleF::union(b, r)));
        }
        bounds.unwrap_or_default()
    }

    fn get_border_pixels(&self, layout_scale: f64) -> i32 {
        (2.0 * layout_scale).ceil() as i32 + 1
    }

    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, xform: &Matrix, layout_scale: f64) -> GraphicsResult<()> {
        let pen = GraphicsKey::new();
        let scale = layout_scale as f32;
        g.create_screen_pen(pen, GUIDE_RGBA, GUIDE_WIDTH * scale, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
        let dash = DASH_PIXELS * scale;
        for guide in &self.0 {
            let (a, b) = if guide.vertical {
                (PointF::new(guide.position, guide.from), PointF::new(guide.position, guide.to))
            } else {
                (PointF::new(guide.from, guide.position), PointF::new(guide.to, guide.position))
            };
            let (a, b) = (xform.transform_point(a), xform.transform_point(b));
            let length = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            if length <= 0.0 {
                continue;
            }
            let (ux, uy) = ((b.x - a.x) / length, (b.y - a.y) / length);
            let mut along = 0.0;
            while along < length {
                let end = (along + dash).min(length);
                let p = PointF::new(a.x + ux * along, a.y + uy * along);
                let q = PointF::new(a.x + ux * end, a.y + uy * end);
                g.draw_polyline(pen, &[p, q])?;
                along += 2.0 * dash;
            }
        }
        Ok(())
    }
}

/// The items being dragged drawn as they will be: their own symbols, rendered with the colours of the course.
#[derive(Debug)]
pub struct PreviewHighlight {
    /// The items rendered alone.
    map: Arc<Map>,
    /// Their bounds.
    bounds: RectangleF,
}

impl MapViewerHighlight for PreviewHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        self.bounds
    }

    fn get_border_pixels(&self, _layout_scale: f64) -> i32 {
        2
    }

    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, xform: &Matrix, _layout_scale: f64) -> GraphicsResult<()> {
        // The size of a pixel in map units, for the detail of the drawing.
        let mut v = [PointF::new(1.0, 0.0)];
        xform.transform_vectors(&mut v);
        let pixels_per_unit = (v[0].x * v[0].x + v[0].y * v[0].y).sqrt();
        let min_resolution = if pixels_per_unit > 0.0 { 1.0 / pixels_per_unit } else { 1.0 };
        let render_options =
            RenderOptions { min_resolution, blend_overprinted_colors: true, ..RenderOptions::default() };
        g.push_transform(xform)?;
        let result = self.map.draw(g, crate::geometry::inflate_rect(self.bounds, 1.0), &render_options, None);
        g.pop_transform()?;
        result
    }
}

impl Controller {
    /// Tells whether the Alt key is held, before the mouse events that follow: with it, dragging does not snap.
    pub fn set_alt_held(&mut self, held: bool) {
        self.alt_held = held;
    }

    /// Dragged items are drawn to the guides (the Alt key is not held).
    pub fn snapping_enabled(&self) -> bool {
        !self.alt_held
    }

    /// The course to show on the map: the course, without the items that the current mode shows elsewhere.
    pub fn get_display_course_layout(&mut self) -> super::ControllerResult<Arc<CourseLayout>> {
        let layout = self.get_course_layout()?;
        let hidden = self.modes.current.as_ref().map(|m| m.hidden_specials()).unwrap_or_default();
        if hidden.is_empty() {
            self.display_layout = None;
            return Ok(layout);
        }
        if let Some(cached) = &self.display_layout
            && Arc::ptr_eq(&cached.source, &layout)
            && cached.hidden == hidden
        {
            return Ok(cached.result.clone());
        }
        let result = Arc::new(layout.without_specials(&hidden));
        self.display_layout = Some(DisplayLayout { source: layout, hidden, result: result.clone() });
        Ok(result)
    }

    /// The text shown next to the pointer by the current mode, if any.
    pub fn drag_badge(&mut self) -> Option<String> {
        self.with_mode(None, |m, c| m.drag_badge(c))
    }

    /// The preview of objects drawn as they will be, `None` if they cannot be rendered.
    pub(crate) fn preview_highlight(&mut self, objects: &[CourseObj]) -> Option<Arc<dyn MapViewerHighlight>> {
        let bounds = objects.iter().map(CourseObj::get_highlight_bounds).reduce(RectangleF::union)?;
        let layout = self.get_course_layout().ok()?;
        let map = self.map_display().render_course_objects(&layout, objects.to_vec()).ok()?;
        Some(Arc::new(PreviewHighlight { map: Arc::new(map), bounds }))
    }

    /// The lines that dragged items can be drawn to: the edges and centres of the items of the course that are
    /// not dragged, and of the print area.
    pub(crate) fn snap_targets(&mut self, dragged: &[Id<Special>]) -> SnapTargets {
        let mut targets = SnapTargets::default();
        if let Ok(layout) = self.get_course_layout() {
            for o in layout.iter() {
                if o.special_id.is_not_none() && !dragged.contains(&o.special_id) {
                    targets.add(o.snap_bounds());
                }
            }
        }
        if let Ok(page) = self.get_current_print_area_rectangle_of_kind(PrintAreaKind::OnePart)
            && page.width > 0.0
            && page.height > 0.0
        {
            targets.add(page);
        }
        targets
    }
}

/// The distance from its start, in pixels, before which a drag does nothing: a click with a slight tremor on a selected
/// object must not move it (the C# moves it by the tremor; here the guides could also draw it farther away).
pub const MIN_DRAG_PIXELS: f32 = 3.0;

/// Whether a drag has begun to move the object: once it has gone [`MIN_DRAG_PIXELS`] away from its start, the object
/// follows the pointer, also back near the start.
#[derive(Debug, Clone, Copy, Default)]
pub struct DragThreshold {
    /// The drag has passed the distance.
    passed: bool,
}

impl DragThreshold {
    /// Takes a location of the drag into account; true when this or an earlier location is far enough from the start.
    pub fn passed(&mut self, start: PointF, location: PointF, pixel_size: f32) -> bool {
        self.passed |= (location.x - start.x).hypot(location.y - start.y) >= MIN_DRAG_PIXELS * pixel_size;
        self.passed
    }
}

/// The snapping of one drag: the lines found when the drag begins, the guides met and the last shift.
#[derive(Debug, Default)]
pub struct Snapper {
    /// The lines, found at the first move.
    targets: Option<SnapTargets>,
    /// The guides met by the last move.
    pub guides: Vec<Guide>,
    /// The shift added to the last move.
    pub shift: (f32, f32),
}

impl Snapper {
    /// The lines, found once.
    fn targets(&mut self, controller: &mut Controller, dragged: &[Id<Special>]) -> &SnapTargets {
        self.targets.get_or_insert_with(|| controller.snap_targets(dragged))
    }

    /// Snaps the move `(dx, dy)` of items whose box was `start_bounds`: the move with the shift added.
    pub fn snap_move(
        &mut self,
        controller: &mut Controller,
        dragged: &[Id<Special>],
        start_bounds: RectangleF,
        delta: (f32, f32),
        pixel_size: f32,
    ) -> (f32, f32) {
        self.guides.clear();
        self.shift = (0.0, 0.0);
        if !controller.snapping_enabled() {
            return delta;
        }
        let moved = RectangleF::from_ltrb(
            start_bounds.left() + delta.0,
            start_bounds.top() + delta.1,
            start_bounds.right() + delta.0,
            start_bounds.bottom() + delta.1,
        );
        let (sx, sy, guides) = snap_box(moved, self.targets(controller, dragged), SNAP_PIXELS * pixel_size);
        self.guides = guides;
        self.shift = (sx, sy);
        (delta.0 + sx, delta.1 + sy)
    }

    /// Snaps a dragged handle: the handle moved onto the guides.
    pub fn snap_handle(
        &mut self,
        controller: &mut Controller,
        dragged: &[Id<Special>],
        point: PointF,
        pixel_size: f32,
    ) -> PointF {
        self.guides.clear();
        self.shift = (0.0, 0.0);
        if !controller.snapping_enabled() {
            return point;
        }
        let (snapped, guides) = snap_point(point, self.targets(controller, dragged), SNAP_PIXELS * pixel_size);
        self.guides = guides;
        self.shift = (snapped.x - point.x, snapped.y - point.y);
        snapped
    }

    /// Applies the last shift to a location.
    pub fn shifted(&self, location: PointF) -> PointF {
        PointF::new(location.x + self.shift.0, location.y + self.shift.1)
    }
}

/// The highlights of a drag: the items drawn as they will be, their outlines (with their handles) and the
/// guides met.
pub(crate) fn drag_highlights(
    controller: &mut Controller,
    objects: &[CourseObj],
    outlines: Vec<Arc<dyn MapViewerHighlight>>,
    guides: &[Guide],
) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
    let mut all: Vec<Arc<dyn MapViewerHighlight>> = Vec::new();
    all.extend(controller.preview_highlight(objects));
    all.extend(outlines);
    if !guides.is_empty() {
        all.push(Arc::new(GuidesHighlight(guides.to_vec())));
    }
    Some(all)
}

/// The badge of the size of a box: width and height in millimetres, one decimal.
pub fn size_badge(width: f32, height: f32) -> String {
    let f = |v: f32| format!("{:.1}", v.abs()).replace('.', ",");
    format!("L: {} mm  A: {} mm", f(width), f(height))
}

/// The badge of an angle: whole degrees.
pub fn angle_badge(angle: f32) -> String {
    format!("{}°", angle.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(l: f32, t: f32, rr: f32, b: f32) -> RectangleF {
        RectangleF::from_ltrb(l, t, rr, b)
    }

    #[test]
    fn a_box_near_an_edge_is_drawn_to_it() {
        let targets = SnapTargets::new(&[r(0.0, 0.0, 10.0, 10.0)]);
        // The left edge of the moved box is 0.4 from the right edge of the other one.
        let (dx, dy, guides) = snap_box(r(10.4, 20.3, 15.4, 25.3), &targets, 0.5);
        assert!((dx + 0.4).abs() < 1e-5, "{dx}");
        assert_eq!(dy, 0.0);
        assert_eq!(guides.len(), 1);
        assert!(guides[0].vertical);
        assert_eq!(guides[0].position, 10.0);
        // From the other box to the moved one.
        assert_eq!((guides[0].from, guides[0].to), (0.0, 25.3));
    }

    #[test]
    fn centres_meet_centres() {
        let targets = SnapTargets::new(&[r(0.0, 0.0, 10.0, 10.0)]);
        let (dx, dy, guides) = snap_box(r(2.2, 30.0, 8.2, 34.0), &targets, 0.5);
        assert!((dx + 0.2).abs() < 1e-5);
        assert_eq!(dy, 0.0);
        assert_eq!(guides.iter().filter(|g| g.vertical).count(), 1);
        assert_eq!(guides[0].position, 5.0);
    }

    #[test]
    fn far_boxes_are_not_moved() {
        let targets = SnapTargets::new(&[r(0.0, 0.0, 10.0, 10.0)]);
        let (dx, dy, guides) = snap_box(r(13.0, 13.0, 14.0, 14.0), &targets, 0.5);
        assert_eq!((dx, dy), (0.0, 0.0));
        assert!(guides.is_empty());
    }

    #[test]
    fn the_nearest_line_wins() {
        let targets = SnapTargets::new(&[r(0.0, 0.0, 10.0, 10.0), r(10.3, 50.0, 12.0, 60.0)]);
        let (dx, _, _) = snap_box(r(10.2, 20.0, 11.0, 21.0), &targets, 0.5);
        assert!((dx - 0.1).abs() < 1e-5, "{dx}");
    }

    #[test]
    fn a_resized_corner_meets_an_edge() {
        let targets = SnapTargets::new(&[r(0.0, 0.0, 10.0, 10.0)]);
        let (p, guides) = snap_point(PointF::new(9.7, 40.0), &targets, 0.5);
        assert_eq!(p, PointF::new(10.0, 40.0));
        assert_eq!(guides.len(), 1);
        assert_eq!((guides[0].from, guides[0].to), (0.0, 40.0));
    }

    #[test]
    fn badges() {
        assert_eq!(size_badge(30.25, -12.0), "L: 30,2 mm  A: 12,0 mm");
        assert_eq!(angle_badge(44.6), "45°");
    }
}
