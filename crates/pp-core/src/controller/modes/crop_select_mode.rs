//! The mode that edits the crop of the map (not in the C# Purple Pen). A rectangular crop has the eight handles of
//! the print area; a polygonal crop has a handle on each corner and a smaller one in the middle of each side.
//! Dragging a corner moves it, dragging a middle handle adds a corner there, and dropping a corner on one of its
//! neighbours removes it (a polygon keeps at least three corners). Dragging inside the crop moves all of it.

use super::rectangle_select_mode::SelectingRectangleCourseObj;
use crate::controller::{CommandMode, Controller, DragAction, Pane, PrintAreaKind};
use crate::course_obj::{MousePointerShape, draw_handles, highlight_brush, rect_handles};
use crate::event_db::map_crop::{bounds_of, polygon_contains, rectangle_points};
use crate::event_db::{MapCrop, MapCropShape};
use crate::geometry::{self, PointF, RectangleF, transform_point};
use crate::highlights::MapViewerHighlight;
use crate::matrix::Matrix;
use crate::status_bar_text;
use crate::sym_path::SymPath;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use std::sync::Arc;

/// The distance in pixels within which a handle is hit.
const HANDLE_HIT_PIXELS: f64 = 4.0;

/// The outline and the handles of the crop being edited.
#[derive(Debug, Clone)]
struct CropHighlight {
    /// The corners of the crop.
    points: Vec<PointF>,
    /// The handles to draw.
    handles: Vec<PointF>,
    /// The brush of the handles.
    blue_brush_key: GraphicsKey,
}

impl MapViewerHighlight for CropHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        bounds_of(&self.points)
    }

    fn get_border_pixels(&self, layout_scale: f64) -> i32 {
        crate::course_obj::handle_size(layout_scale) / 2 + 2
    }

    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        layout_scale: f64,
    ) -> GraphicsResult<()> {
        let brush = highlight_brush(g)?;
        let mut pixels: Vec<PointF> = self.points.iter().map(|p| transform_point(*p, xform_world_to_pixel)).collect();
        if let Some(first) = pixels.first().copied() {
            pixels.push(first);
        }
        let pen = GraphicsKey::new();
        g.create_pen_brush(pen, brush, 2.0, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
        g.draw_polyline(pen, &pixels)?;
        draw_handles(g, xform_world_to_pixel, layout_scale, Some(&self.handles), self.blue_brush_key)
    }
}

/// What is being dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// Nothing.
    None,
    /// The whole crop, from the location where the drag started.
    Whole { start: PointF },
    /// A handle of the rectangle, at its location when the drag started.
    RectHandle { start: PointF, handle: PointF },
    /// A corner of the polygon.
    Corner { start: PointF, index: usize },
}

/// The mode that edits the crop of the map; [`Controller::end_edit_map_crop`] saves it.
pub struct CropSelectMode {
    /// Which crop is edited: of the event, of the course or of the part.
    kind: PrintAreaKind,
    /// The shape.
    shape: MapCropShape,
    /// The corners; for a rectangle, the four corners of `rect`.
    points: Vec<PointF>,
    /// The corners when the drag started.
    drag_start_points: Vec<PointF>,
    /// The drag in progress.
    drag: Drag,
    /// The brush of the handles.
    blue_brush_key: GraphicsKey,
}

impl std::fmt::Debug for CropSelectMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CropSelectMode")
            .field("kind", &self.kind)
            .field("shape", &self.shape)
            .field("points", &self.points)
            .finish_non_exhaustive()
    }
}

impl CropSelectMode {
    /// Edits a crop of a shape, starting from the corners given (for a rectangle, their bounds).
    pub fn new(kind: PrintAreaKind, shape: MapCropShape, points: Vec<PointF>) -> CropSelectMode {
        let points = match shape {
            MapCropShape::Rectangle => rectangle_points(bounds_of(&points)),
            MapCropShape::Polygon => points,
        };
        CropSelectMode {
            kind,
            shape,
            drag_start_points: points.clone(),
            points,
            drag: Drag::None,
            blue_brush_key: GraphicsKey::new(),
        }
    }

    /// Which crop is edited.
    pub fn kind(&self) -> PrintAreaKind {
        self.kind
    }

    /// The crop as edited so far, applied.
    pub fn crop(&self) -> MapCrop {
        MapCrop { enabled: true, shape: self.shape, points: self.points.clone() }
    }

    /// The rectangle of a rectangular crop.
    fn rect(&self) -> RectangleF {
        bounds_of(&self.points)
    }

    /// The middle of each side of the polygon, after the corner with the same index.
    fn side_middles(&self) -> Vec<PointF> {
        let n = self.points.len();
        (0..n)
            .map(|i| {
                let (a, b) = (self.points[i], self.points[(i + 1) % n]);
                PointF::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
            })
            .collect()
    }

    /// All the handles to draw.
    fn handles(&self) -> Vec<PointF> {
        match self.shape {
            MapCropShape::Rectangle => rect_handles(self.rect()),
            MapCropShape::Polygon => {
                let mut handles = self.points.clone();
                handles.extend(self.side_middles());
                handles
            }
        }
    }

    /// A handle near a location: true for a corner (or a rectangle handle), false for a middle of a side, with its
    /// index among the corners or the sides.
    fn hit_handle(&self, location: PointF, pixel_size: f32) -> Option<(bool, usize, PointF)> {
        let near = |p: PointF| geometry::distance(location, p) / f64::from(pixel_size) <= HANDLE_HIT_PIXELS;
        match self.shape {
            MapCropShape::Rectangle => {
                rect_handles(self.rect()).into_iter().enumerate().find(|(_, h)| near(*h)).map(|(i, h)| (true, i, h))
            }
            MapCropShape::Polygon => {
                if let Some((i, p)) = self.points.iter().enumerate().find(|(_, p)| near(**p)) {
                    return Some((true, i, *p));
                }
                self.side_middles().into_iter().enumerate().find(|(_, h)| near(*h)).map(|(i, h)| (false, i, h))
            }
        }
    }

    /// The location is inside the crop or close to its outline.
    fn hit_inside(&self, location: PointF, pixel_size: f32) -> bool {
        if polygon_contains(&self.points, location) {
            return true;
        }
        let mut closed = self.points.clone();
        if let Some(first) = closed.first().copied() {
            closed.push(first);
        }
        SymPath::new(&closed).is_ok_and(|path| path.distance_from_point(location).0 < pixel_size * 3.0)
    }

    /// Updates the corners for the mouse at a location during a drag.
    fn drag_to(&mut self, location: PointF) {
        match self.drag {
            Drag::None => {}
            Drag::Whole { start } => {
                let (dx, dy) = (location.x - start.x, location.y - start.y);
                self.points = self.drag_start_points.iter().map(|p| PointF::new(p.x + dx, p.y + dy)).collect();
            }
            Drag::RectHandle { start, handle } => {
                let mut rect = SelectingRectangleCourseObj::new(bounds_of(&self.drag_start_points));
                let new_handle = PointF::new(handle.x + location.x - start.x, handle.y + location.y - start.y);
                rect.move_handle(handle, new_handle);
                self.points = rectangle_points(rect.rect);
            }
            Drag::Corner { start, index } => {
                let original = self.drag_start_points[index];
                self.points = self.drag_start_points.clone();
                self.points[index] = PointF::new(original.x + location.x - start.x, original.y + location.y - start.y);
            }
        }
    }

    /// At the end of the drag of a corner, removes it if it was dropped on a neighbour.
    fn remove_dropped_corner(&mut self, index: usize, pixel_size: f32) {
        let n = self.points.len();
        if n <= 3 {
            return;
        }
        let corner = self.points[index];
        let neighbours = [self.points[(index + n - 1) % n], self.points[(index + 1) % n]];
        if neighbours.iter().any(|p| geometry::distance(corner, *p) / f64::from(pixel_size) <= HANDLE_HIT_PIXELS) {
            self.points.remove(index);
        }
    }
}

impl CommandMode for CropSelectMode {
    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let highlight =
            CropHighlight { points: self.points.clone(), handles: self.handles(), blue_brush_key: self.blue_brush_key };
        Some(vec![Arc::new(highlight)])
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        match self.shape {
            MapCropShape::Rectangle => status_bar_text::CROP_RECTANGLE(),
            MapCropShape::Polygon => status_bar_text::CROP_POLYGON(),
        }
        .to_string()
    }

    fn get_mouse_cursor(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> MousePointerShape {
        if pane != Pane::Map {
            return MousePointerShape::ARROW;
        }
        match self.drag {
            Drag::Whole { .. } => MousePointerShape::SIZE_ALL,
            Drag::RectHandle { .. } | Drag::Corner { .. } => MousePointerShape::MOVE_HANDLE,
            Drag::None => {
                if self.hit_handle(location, pixel_size).is_some() {
                    MousePointerShape::MOVE_HANDLE
                } else if self.hit_inside(location, pixel_size) {
                    MousePointerShape::SIZE_ALL
                } else {
                    MousePointerShape::DEFAULT
                }
            }
        }
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        self.drag_start_points = self.points.clone();
        self.drag = match self.hit_handle(location, pixel_size) {
            Some((_, _, handle)) if self.shape == MapCropShape::Rectangle => {
                Drag::RectHandle { start: location, handle }
            }
            Some((true, index, _)) => Drag::Corner { start: location, index },
            Some((false, side, middle)) => {
                // A new corner in the middle of the side, dragged from there.
                self.points.insert(side + 1, middle);
                self.drag_start_points = self.points.clone();
                Drag::Corner { start: location, index: side + 1 }
            }
            None if self.hit_inside(location, pixel_size) => Drag::Whole { start: location },
            None => return DragAction::None,
        };
        *display_update_needed = true;
        DragAction::ImmediateDrag
    }

    fn left_button_drag(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        self.drag_to(location);
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        self.drag_to(location);
        if let Drag::Corner { index, .. } = self.drag {
            self.remove_dropped_corner(index, pixel_size);
        }
        self.drag = Drag::None;
        true
    }

    fn as_crop_select(&mut self) -> Option<&mut CropSelectMode> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<PointF> {
        rectangle_points(RectangleF::from_ltrb(0.0, 0.0, 100.0, 100.0))
    }

    #[test]
    fn polygon_corner_is_added_moved_and_removed() {
        let mut mode = CropSelectMode::new(PrintAreaKind::OneCourse, MapCropShape::Polygon, square());
        // The middle of the first side, (50, 0), is dragged out: a fifth corner.
        mode.drag_start_points = mode.points.clone();
        let hit = mode.hit_handle(PointF::new(50.0, 0.5), 1.0);
        assert_eq!(hit, Some((false, 0, PointF::new(50.0, 0.0))));
        mode.points.insert(1, PointF::new(50.0, 0.0));
        mode.drag_start_points = mode.points.clone();
        mode.drag = Drag::Corner { start: PointF::new(50.0, 0.0), index: 1 };
        mode.drag_to(PointF::new(50.0, -20.0));
        assert_eq!(mode.points.len(), 5);
        assert_eq!(mode.points[1], PointF::new(50.0, -20.0));

        // Dropped on its neighbour (0, 0), the corner goes away.
        mode.drag_start_points = mode.points.clone();
        mode.drag = Drag::Corner { start: PointF::new(50.0, -20.0), index: 1 };
        mode.drag_to(PointF::new(1.0, 1.0));
        mode.remove_dropped_corner(1, 1.0);
        assert_eq!(mode.points.len(), 4);
        // A polygon keeps three corners.
        let mut triangle = CropSelectMode::new(
            PrintAreaKind::OneCourse,
            MapCropShape::Polygon,
            vec![PointF::new(0.0, 0.0), PointF::new(1.0, 0.0), PointF::new(0.0, 1.0)],
        );
        triangle.remove_dropped_corner(1, 10.0);
        assert_eq!(triangle.points.len(), 3);
    }

    #[test]
    fn rectangle_handle_and_whole_drag() {
        let mut mode = CropSelectMode::new(PrintAreaKind::AllCourses, MapCropShape::Rectangle, square());
        mode.drag_start_points = mode.points.clone();
        // The right middle handle (100, 50) is dragged to x = 150.
        mode.drag = Drag::RectHandle { start: PointF::new(100.0, 50.0), handle: PointF::new(100.0, 50.0) };
        mode.drag_to(PointF::new(150.0, 70.0));
        assert_eq!(mode.rect(), RectangleF::from_ltrb(0.0, 0.0, 150.0, 100.0));

        mode.drag_start_points = mode.points.clone();
        mode.drag = Drag::Whole { start: PointF::new(10.0, 10.0) };
        mode.drag_to(PointF::new(20.0, 5.0));
        assert_eq!(mode.rect(), RectangleF::from_ltrb(10.0, -5.0, 160.0, 95.0));
        assert_eq!(mode.crop().shape, MapCropShape::Rectangle);
        assert!(mode.hit_inside(PointF::new(50.0, 50.0), 1.0));
        assert!(!mode.hit_inside(PointF::new(500.0, 50.0), 1.0));
    }
}
