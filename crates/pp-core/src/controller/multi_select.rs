//! Several items of the event selected at once (not in the C# Purple Pen): Shift and a click adds an item to the
//! selection or takes it out, Shift and a drag over an empty part of the map selects the items inside a rectangle;
//! the items are then highlighted together, dragged together and deleted together. Only the items of the event
//! (lines, rectangles, ellipses, texts, images and the other specials) can be selected this way; the map itself is
//! never touched.
//!
//! The selection of the C# keeps one object: the first selected item. The others are kept here, and count only
//! while that first item is still the selection, so that any other selection (a description line, Escape, a click
//! without Shift) ends the multiple selection by itself.

use super::smart_guides::{DragThreshold, Snapper, bounds_of};
use super::{CommandMode, Controller, ControllerResult, DragAction, Pane, command_name_text};
use crate::change_event;
use crate::course_layout::CourseLayout;
use crate::course_obj::{CourseLayer, CourseObj, MousePointerShape, draw_bordered_rectangle, highlight_brush};
use crate::event_db::Special;
use crate::geometry::{PointF, RectangleF, rect_from_points};
use crate::highlights::MapViewerHighlight;
use crate::matrix::Matrix;
use crate::object_store::Id;
use crate::selection_info::SelectionKind;
use crate::status_bar_text;
use pp_graphics::graphics_target::{GraphicsResult, GraphicsTarget};
use std::sync::Arc;

/// The undo cookie of moving several items.
const MOVE_COOKIE: i32 = 9401;
/// The undo cookie of deleting several items.
const DELETE_COOKIE: i32 = 9402;

/// The items selected with the first one.
#[derive(Debug, Clone, Default)]
pub struct MultiSelection {
    /// The first item, which is also the selection of the selection manager.
    anchor: Id<Special>,
    /// The other items, in the order they were selected.
    others: Vec<Id<Special>>,
}

/// The highlight of one of several selected items: the item without its handles, as the items are moved together
/// and their handles would resize only one of them.
#[derive(Debug, Clone)]
pub struct ItemHighlight(pub CourseObj);

impl MapViewerHighlight for ItemHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        self.0.item_bounds()
    }

    fn get_border_pixels(&self, _layout_scale: f64) -> i32 {
        0
    }

    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, xform: &Matrix, _layout_scale: f64) -> GraphicsResult<()> {
        let brush = highlight_brush(g)?;
        self.0.highlight(g, xform, brush, false)
    }

    fn as_course_obj(&self) -> Option<&CourseObj> {
        Some(&self.0)
    }
}

/// The highlights of several items.
fn item_highlights(objects: impl IntoIterator<Item = CourseObj>) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
    Some(objects.into_iter().map(|o| Arc::new(ItemHighlight(o)) as Arc<dyn MapViewerHighlight>).collect())
}

impl Controller {
    /// Tells whether the Shift key is held, before the mouse events that follow (the user interface knows it).
    pub fn set_shift_held(&mut self, held: bool) {
        self.shift_held = held;
    }

    /// The Shift key is held.
    pub fn shift_held(&self) -> bool {
        self.shift_held
    }

    /// The selected items, the first one first, when there are at least two; empty otherwise. Items deleted
    /// since (by an undo, for example) are left out.
    pub fn selected_specials(&mut self) -> Vec<Id<Special>> {
        let Some(multi) = self.multi_selection.clone() else { return Vec::new() };
        let current = self.selection().ok().filter(|s| s.selection_kind == SelectionKind::Special);
        if current.is_none_or(|s| s.selected_special != multi.anchor) || !self.is_default_mode() {
            return Vec::new();
        }
        let ids: Vec<_> = std::iter::once(multi.anchor)
            .chain(multi.others)
            .filter(|&id| self.event_db().is_special_present(id))
            .collect();
        if ids.len() >= 2 { ids } else { Vec::new() }
    }

    /// Selects some items: the first becomes the selection, the others are selected with it.
    pub fn select_specials(&mut self, ids: &[Id<Special>]) -> ControllerResult<()> {
        let mut unique: Vec<Id<Special>> = Vec::new();
        for &id in ids {
            if !unique.contains(&id) {
                unique.push(id);
            }
        }
        let Some((&anchor, others)) = unique.split_first() else {
            self.multi_selection = None;
            self.clear_selection();
            return Ok(());
        };
        self.selection_mgr().select_special(anchor)?;
        self.multi_selection = Some(MultiSelection { anchor, others: others.to_vec() });
        self.selection_mgr().force_change_update();
        Ok(())
    }

    /// Adds an item to the selection, or takes it out if it is already selected (Shift and a click).
    pub fn toggle_special_in_selection(&mut self, id: Id<Special>) -> ControllerResult<()> {
        let mut ids = self.selected_specials();
        if ids.is_empty() {
            // One item or none selected: the selected item, if it is one, stays.
            if let Ok(s) = self.selection()
                && s.selection_kind == SelectionKind::Special
            {
                ids.push(s.selected_special);
            }
        }
        if let Some(i) = ids.iter().position(|&x| x == id) {
            ids.remove(i);
        } else {
            ids.push(id);
        }
        self.select_specials(&ids)
    }

    /// There are items in the active course to select (in the default mode).
    pub fn can_select_all_items(&mut self) -> ControllerResult<bool> {
        Ok(self.is_default_mode() && !self.all_item_ids()?.is_empty())
    }

    /// Selects all the items of the active course but the descriptions.
    pub fn select_all_items(&mut self) -> ControllerResult<()> {
        let ids = self.all_item_ids()?;
        self.select_specials(&ids)
    }

    /// The items of the active course but the descriptions, in the order of the layout.
    fn all_item_ids(&mut self) -> ControllerResult<Vec<Id<Special>>> {
        let layout = self.get_course_layout()?;
        let mut ids: Vec<Id<Special>> = Vec::new();
        for o in layout.iter() {
            if o.special_id.is_not_none() && o.layer == CourseLayer::MAIN_COURSE && !ids.contains(&o.special_id) {
                ids.push(o.special_id);
            }
        }
        let db = self.event_db();
        ids.retain(|&id| db.get_special(id).is_ok_and(|s| s.kind != crate::event_db::SpecialKind::Descriptions));
        Ok(ids)
    }

    /// Ends the selection of several items (the first one stays selected).
    pub fn clear_multi_selection(&mut self) {
        if self.multi_selection.take().is_some() {
            self.selection_mgr().force_change_update();
        }
    }

    /// The objects of the active course of some items.
    pub fn course_objects_of_specials(&mut self, ids: &[Id<Special>]) -> ControllerResult<Vec<CourseObj>> {
        let layout = self.get_course_layout()?;
        Ok(layout
            .iter()
            .filter(|o| o.special_id.is_not_none() && ids.contains(&o.special_id))
            .filter(|o| o.layer == CourseLayer::MAIN_COURSE || o.layer == CourseLayer::DESCRIPTIONS)
            .cloned()
            .collect())
    }

    /// The items of the active course that lie entirely inside a rectangle of the map.
    pub fn specials_in_rect(&mut self, rect: RectangleF) -> ControllerResult<Vec<Id<Special>>> {
        let layout = self.get_course_layout()?;
        let mut ids = Vec::new();
        for o in layout.iter() {
            if o.special_id.is_none() || ids.contains(&o.special_id) {
                continue;
            }
            if o.layer != CourseLayer::MAIN_COURSE && o.layer != CourseLayer::DESCRIPTIONS {
                continue;
            }
            let b = o.item_bounds();
            if b.left() >= rect.left()
                && b.right() <= rect.right()
                && b.top() >= rect.top()
                && b.bottom() <= rect.bottom()
            {
                ids.push(o.special_id);
            }
        }
        Ok(ids)
    }

    /// Moves several items by a translation, in one command.
    pub fn move_specials_delta(&mut self, ids: &[Id<Special>], dx: f32, dy: f32) -> ControllerResult<()> {
        if ids.is_empty() || (dx == 0.0 && dy == 0.0) {
            return Ok(());
        }
        let mut moves = Vec::new();
        for &id in ids {
            let locations: Vec<PointF> =
                self.event_db().get_special(id)?.locations.iter().map(|p| PointF::new(p.x + dx, p.y + dy)).collect();
            moves.push((id, locations));
        }
        self.command(MOVE_COOKIE, command_name_text::MOVE_OBJECT(), |db| {
            for (id, locations) in &moves {
                change_event::change_special_locations(db, *id, locations)?;
            }
            Ok(())
        })
    }

    /// Deletes several items, in one command; nothing stays selected.
    pub fn delete_specials(&mut self, ids: &[Id<Special>]) -> ControllerResult<()> {
        self.multi_selection = None;
        self.command(DELETE_COOKIE, command_name_text::DELETE_OBJECT(), |db| {
            for &id in ids {
                change_event::delete_special(db, id)?;
            }
            Ok(())
        })?;
        self.clear_selection();
        Ok(())
    }

    /// The highlights of the selected items when there are several (for the default mode).
    pub(crate) fn multi_selection_highlights(&mut self) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        let ids = self.selected_specials();
        if ids.is_empty() {
            return None;
        }
        item_highlights(self.course_objects_of_specials(&ids).ok()?)
    }
}

/// The mode while several selected items are dragged together.
#[derive(Debug)]
pub struct DragItemsMode {
    /// The items.
    ids: Vec<Id<Special>>,
    /// Their objects when the drag began.
    start_objects: Vec<CourseObj>,
    /// Their objects, moved.
    objects: Vec<CourseObj>,
    /// How far they are moved.
    delta: (f32, f32),
    /// Where the drag began.
    start: PointF,
    /// The guides met.
    snapper: Snapper,
    /// The distance before which nothing moves.
    threshold: DragThreshold,
}

impl DragItemsMode {
    /// Starts dragging items from a location.
    pub fn new(ids: Vec<Id<Special>>, objects: Vec<CourseObj>, start: PointF) -> DragItemsMode {
        DragItemsMode {
            ids,
            start_objects: objects.clone(),
            objects,
            delta: (0.0, 0.0),
            start,
            snapper: Snapper::default(),
            threshold: DragThreshold::default(),
        }
    }
}

impl CommandMode for DragItemsMode {
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let outlines = item_highlights(self.objects.iter().cloned()).unwrap_or_default();
        Some(self.snapper.move_highlights(controller, &self.start_objects, self.delta, outlines))
    }

    fn hidden_specials(&self) -> Vec<Id<Special>> {
        self.ids.clone()
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::DRAGGING_OBJECT().to_string()
    }

    fn get_mouse_cursor(&mut self, _c: &mut Controller, _pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        MousePointerShape::SIZE_ALL
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        DragAction::ImmediateDrag
    }

    fn left_button_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if !self.threshold.passed(self.start, location, pixel_size) {
            return;
        }
        let delta = (location.x - self.start.x, location.y - self.start.y);
        let (dx, dy) = match bounds_of(&self.start_objects) {
            Some(bounds) => self.snapper.snap_move(controller, &self.ids.clone(), bounds, delta, pixel_size),
            None => delta,
        };
        self.delta = (dx, dy);
        self.objects = self.start_objects.clone();
        for o in &mut self.objects {
            o.offset(dx, dy);
        }
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        let ids = self.ids.clone();
        if self.threshold.passed(self.start, location, pixel_size) {
            // The shift of the guides met by the last move.
            let location = self.snapper.shifted(location);
            let (dx, dy) = (location.x - self.start.x, location.y - self.start.y);
            let result = controller.move_specials_delta(&ids, dx, dy);
            super::modes::report(controller, result);
        }
        controller.default_command_mode();
        // The items stay selected together.
        let result = controller.select_specials(&ids);
        super::modes::report(controller, result);
        false
    }
}

/// The highlight of the rectangle dragged to select items: the rectangle with a light inside.
#[derive(Debug, Clone)]
struct SelectingRectangle(RectangleF);

impl MapViewerHighlight for SelectingRectangle {
    fn get_highlight_bounds(&self) -> RectangleF {
        self.0
    }

    fn get_border_pixels(&self, _layout_scale: f64) -> i32 {
        2
    }

    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, xform: &Matrix, _layout_scale: f64) -> GraphicsResult<()> {
        let brush = highlight_brush(g)?;
        draw_bordered_rectangle(g, xform, self.0, brush, false)
    }
}

/// The mode while a rectangle is dragged with Shift over the map to select the items inside it.
#[derive(Debug)]
pub struct SelectItemsMode {
    /// Where the drag began.
    start: PointF,
    /// The other corner.
    current: PointF,
}

impl SelectItemsMode {
    /// Starts the rectangle at a location.
    pub fn new(start: PointF) -> SelectItemsMode {
        SelectItemsMode { start, current: start }
    }

    /// The rectangle.
    fn rect(&self) -> RectangleF {
        rect_from_points(self.start.x, self.start.y, self.current.x, self.current.y)
    }
}

impl CommandMode for SelectItemsMode {
    fn get_highlights(&mut self, controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let mut list: Vec<Arc<dyn MapViewerHighlight>> = Vec::new();
        // The items inside the rectangle so far are highlighted with it.
        let rect = self.rect();
        if let Ok(ids) = controller.specials_in_rect(rect)
            && let Ok(objects) = controller.course_objects_of_specials(&ids)
        {
            list.extend(objects.into_iter().map(|o| Arc::new(ItemHighlight(o)) as Arc<dyn MapViewerHighlight>));
        }
        list.push(Arc::new(SelectingRectangle(rect)));
        Some(list)
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::SIZE_RECTANGLE().to_string()
    }

    fn get_mouse_cursor(&mut self, _c: &mut Controller, _pane: Pane, _l: PointF, _p: f32) -> MousePointerShape {
        MousePointerShape::CROSS
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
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
        self.current = location;
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
    ) -> bool {
        self.current = location;
        let rect = self.rect();
        // The items already selected stay selected; those inside the rectangle are added.
        let mut ids = controller.selected_specials();
        if ids.is_empty()
            && let Ok(s) = controller.selection()
            && s.selection_kind == SelectionKind::Special
        {
            ids.push(s.selected_special);
        }
        let found = controller.specials_in_rect(rect);
        if let Some(found) = super::modes::report(controller, found) {
            ids.extend(found);
        }
        controller.default_command_mode();
        let result = controller.select_specials(&ids);
        super::modes::report(controller, result);
        false
    }
}

/// The selected items under a location, when several are selected: the item hit.
pub(crate) fn hit_selected_item(objects: &[CourseObj], location: PointF, pixel_size: f32) -> bool {
    CourseLayout::hit_test_collection(objects, location, pixel_size, CourseLayer::ALL, None).is_some()
}
