//! The position and size of the selected item, typed as numbers (not in the C# Purple Pen): the left and top
//! edges, the width and the height of the box around the item, in millimeters on the map, and the angle of the
//! items that can turn (around the center of their box, which stays the unturned one). Only the items of the event change (lines, rectangles, ellipses, texts, images and the
//! other specials); the map itself is never touched.
//!
//! A new position moves the whole item; a new width or height stretches it from its top left corner, each point
//! keeping its place in the box. Points (first aid, water, crossing point...) have no size, and the descriptions
//! are only moved, as their size comes from their columns and lines.

use super::{Controller, ControllerResult, command_name_text};
use crate::change_event;
use crate::event_db::{EmbeddedImage, Special, SpecialKind};
use crate::geometry::{Matrix, PointF};
use crate::object_store::Id;
use crate::selection_info::SelectionKind;
use std::sync::Arc;

/// The undo cookie of a change of position, size or angle.
const GEOMETRY_COOKIE: i32 = 9302;

/// The undo cookie of the crop of an image.
const CROP_COOKIE: i32 = 9304;

/// The undo cookie of a turn with the rotation handle.
const TURN_COOKIE: i32 = 9303;

/// The smallest width or height that can be given, in millimeters.
pub const MIN_SIZE: f32 = 0.1;

/// The position and size of an item, as shown in the selection panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemGeometry {
    /// The item.
    pub special_id: Id<Special>,
    /// Its kind.
    pub kind: SpecialKind,
    /// The left edge of its box, in millimeters on the map.
    pub left: f32,
    /// The top edge of its box (the map coordinates grow upwards).
    pub top: f32,
    /// The width of its box.
    pub width: f32,
    /// The height of its box.
    pub height: f32,
    /// The width can be changed (the item is not a point, nor the descriptions, nor a vertical line).
    pub can_change_width: bool,
    /// The height can be changed.
    pub can_change_height: bool,
    /// The angle in degrees, counterclockwise, for the items that can turn (crossing points, rectangles,
    /// ellipses, texts and images).
    pub angle: Option<f32>,
    /// The proportions are kept: always for images, else as the «Keep proportions» box says.
    pub keep_proportions: bool,
}

/// The box around some points: left, top, width, height.
fn bounds(points: &[PointF]) -> Option<(f32, f32, f32, f32)> {
    let first = points.first()?;
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (first.x, first.x, first.y, first.y);
    for p in &points[1..] {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    Some((min_x, max_y, max_x - min_x, max_y - min_y))
}

/// The items that keep their size: the points, which have a symbol of fixed size, and the descriptions.
fn has_fixed_size(kind: SpecialKind) -> bool {
    matches!(
        kind,
        SpecialKind::FirstAid
            | SpecialKind::Water
            | SpecialKind::OptCrossing
            | SpecialKind::Forbidden
            | SpecialKind::RegMark
            | SpecialKind::Descriptions
    )
}

/// The position and size of an item.
pub fn geometry_of(special_id: Id<Special>, special: &Special) -> Option<ItemGeometry> {
    let (left, top, width, height) = bounds(&special.locations)?;
    let resizable = !has_fixed_size(special.kind);
    Some(ItemGeometry {
        special_id,
        kind: special.kind,
        left,
        top,
        width,
        height,
        can_change_width: resizable && width > 0.0,
        can_change_height: resizable && height > 0.0,
        angle: (special.kind == SpecialKind::OptCrossing || special.kind.can_turn()).then_some(special.orientation),
        keep_proportions: special.kind == SpecialKind::Image,
    })
}

/// The new points of an item given a new position and size: each point keeps its place in the box. A size that
/// cannot change (zero, or a fixed size item) is ignored; the sizes are at least [`MIN_SIZE`].
pub fn relocated(
    current: &ItemGeometry,
    points: &[PointF],
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) -> Vec<PointF> {
    let scale_x = if current.can_change_width { width.max(MIN_SIZE) / current.width } else { 1.0 };
    let scale_y = if current.can_change_height { height.max(MIN_SIZE) / current.height } else { 1.0 };
    points
        .iter()
        .map(|p| PointF::new(left + (p.x - current.left) * scale_x, top - (current.top - p.y) * scale_y))
        .collect()
}

/// The new points of an image whose picture is cropped: `crop` is the part of the picture taken away on each side
/// (left, top, right, bottom), as fractions of its width and height. The box shrinks with the picture, so that what
/// remains stays where it was on the map; a turned image keeps its angle, around the center of the new box.
pub fn cropped_locations(current: &ItemGeometry, points: &[PointF], crop: [f32; 4]) -> Vec<PointF> {
    let [l, t, r, b] = crop.map(|f| f.clamp(0.0, 1.0));
    let width = current.width * (1.0 - l - r).max(0.0);
    let height = current.height * (1.0 - t - b).max(0.0);
    let left = current.left + current.width * l;
    let top = current.top - current.height * t;
    let mut new_points = relocated(current, points, left, top, width, height);
    let angle = current.angle.unwrap_or(0.0);
    if angle != 0.0 {
        // The image turns around the center of its box: the new center goes where the turn puts it, and the new
        // box (unturned) is moved there.
        let old_center = PointF::new(current.left + current.width / 2.0, current.top - current.height / 2.0);
        let new_center = PointF::new(left + width / 2.0, top - height / 2.0);
        let mut m = Matrix::new();
        m.rotate_at(angle, old_center);
        let mut turned = [new_center];
        m.transform_points(&mut turned);
        let (dx, dy) = (turned[0].x - new_center.x, turned[0].y - new_center.y);
        for p in &mut new_points {
            p.x += dx;
            p.y += dy;
        }
    }
    new_points
}

impl Controller {
    /// Dragging a handle of a rectangle or ellipse keeps its proportions.
    pub fn keep_proportions(&self) -> bool {
        self.keep_proportions
    }

    /// Sets whether dragging a handle of a rectangle or ellipse keeps its proportions.
    pub fn set_keep_proportions(&mut self, keep: bool) {
        self.keep_proportions = keep;
    }

    /// Turns an item to an angle in degrees, counterclockwise, in one command (the rotation handle).
    pub fn turn_special(&mut self, special_id: Id<Special>, angle: f32) -> ControllerResult<()> {
        let angle = angle.rem_euclid(360.0);
        if self.event_db().get_special(special_id)?.orientation == angle {
            return Ok(());
        }
        self.command(TURN_COOKIE, command_name_text::ROTATE(), |db| {
            change_event::change_special_orientation(db, special_id, angle)
        })
    }

    /// The position and size of the selected item, when it is a special and the program is in the default mode.
    pub fn selected_item_geometry(&mut self) -> ControllerResult<Option<ItemGeometry>> {
        if !self.is_default_mode() {
            return Ok(None);
        }
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Special {
            return Ok(None);
        }
        let id = selection.selected_special;
        let keep = self.keep_proportions;
        Ok(geometry_of(id, &*self.event_db().get_special(id)?).map(|mut g| {
            g.keep_proportions |= keep;
            g
        }))
    }

    /// Crops an image (not in the C#): `image` is the cropped picture, and `crop` the part of the old picture taken
    /// away on each side (left, top, right, bottom), as fractions of its width and height. The picture and the box
    /// change in one command that can be undone.
    pub fn crop_image(
        &mut self,
        special_id: Id<Special>,
        image: EmbeddedImage,
        crop: [f32; 4],
    ) -> ControllerResult<()> {
        let special = self.event_db().get_special(special_id)?;
        if special.kind != SpecialKind::Image {
            return Ok(());
        }
        let Some(current) = geometry_of(special_id, &special) else { return Ok(()) };
        let locations = cropped_locations(&current, &special.locations, crop);
        let image = Arc::new(image);
        self.command(CROP_COOKIE, command_name_text::CROP_IMAGE(), |db| {
            change_event::change_special_locations(db, special_id, &locations)?;
            change_event::change_special_image(db, special_id, image)?;
            Ok(())
        })
    }

    /// Gives an item a new position, size and angle, in one command that can be undone. Nothing is done when
    /// nothing changes.
    pub fn set_item_geometry(
        &mut self,
        special_id: Id<Special>,
        left: f32,
        top: f32,
        width: f32,
        height: f32,
        angle: Option<f32>,
    ) -> ControllerResult<()> {
        let special = self.event_db().get_special(special_id)?;
        let Some(current) = geometry_of(special_id, &special) else { return Ok(()) };
        let locations = relocated(&current, &special.locations, left, top, width, height);
        let new_angle = angle.filter(|_| current.angle.is_some()).map(|a| a.rem_euclid(360.0));
        let moved = locations != special.locations;
        let turned = new_angle.is_some_and(|a| a != special.orientation);
        if !moved && !turned {
            return Ok(());
        }
        self.command(GEOMETRY_COOKIE, command_name_text::CHANGE_POSITION_AND_SIZE(), |db| {
            if moved {
                change_event::change_special_locations(db, special_id, &locations)?;
            }
            if let Some(a) = new_angle.filter(|_| turned) {
                change_event::change_special_orientation(db, special_id, a)?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(f32, f32)]) -> Special {
        let points: Vec<PointF> = points.iter().map(|&(x, y)| PointF::new(x, y)).collect();
        Special::new(SpecialKind::Line, &points)
    }

    #[test]
    fn a_line_is_stretched_from_its_top_left_corner() {
        let special = line(&[(0.0, 0.0), (10.0, 5.0), (20.0, 10.0)]);
        let g = geometry_of(Id::new(1), &special).unwrap();
        assert_eq!((g.left, g.top, g.width, g.height), (0.0, 10.0, 20.0, 10.0));
        assert!(g.can_change_width && g.can_change_height);
        let moved = relocated(&g, &special.locations, 100.0, 50.0, 40.0, 5.0);
        assert_eq!(moved, vec![PointF::new(100.0, 45.0), PointF::new(120.0, 47.5), PointF::new(140.0, 50.0)]);
    }

    #[test]
    fn a_flat_line_keeps_its_zero_height() {
        let special = line(&[(0.0, 3.0), (10.0, 3.0)]);
        let g = geometry_of(Id::new(1), &special).unwrap();
        assert!(g.can_change_width && !g.can_change_height);
        let moved = relocated(&g, &special.locations, 0.0, 3.0, 20.0, 8.0);
        assert_eq!(moved, vec![PointF::new(0.0, 3.0), PointF::new(20.0, 3.0)]);
    }

    #[test]
    fn a_cropped_image_keeps_what_remains_in_place() {
        let points = [PointF::new(10.0, 20.0), PointF::new(30.0, 10.0)];
        let mut sp = Special::new(SpecialKind::Image, &points);
        sp.orientation = 0.0;
        let g = geometry_of(Id::new(1), &sp).unwrap();
        let p = cropped_locations(&g, &points, [0.25, 0.5, 0.0, 0.0]);
        assert_eq!(p, vec![PointF::new(15.0, 15.0), PointF::new(30.0, 10.0)]);
    }

    #[test]
    fn a_turned_cropped_image_keeps_what_remains_in_place() {
        // Turned by 180 degrees around (20, 15): cropping the left half of the picture keeps the right half, which
        // is drawn on the left of the map.
        let points = [PointF::new(10.0, 20.0), PointF::new(30.0, 10.0)];
        let mut sp = Special::new(SpecialKind::Image, &points);
        sp.orientation = 180.0;
        let g = geometry_of(Id::new(1), &sp).unwrap();
        let p = cropped_locations(&g, &points, [0.5, 0.0, 0.0, 0.0]);
        let perto = |a: PointF, x: f32, y: f32| (a.x - x).abs() < 1e-4 && (a.y - y).abs() < 1e-4;
        assert!(perto(p[0], 10.0, 20.0) && perto(p[1], 20.0, 10.0), "{p:?}");
    }

    #[test]
    fn descriptions_and_points_are_only_moved() {
        let special = Special::new(SpecialKind::Descriptions, &[PointF::new(0.0, 10.0), PointF::new(6.0, 10.0)]);
        let g = geometry_of(Id::new(1), &special).unwrap();
        assert!(!g.can_change_width && !g.can_change_height);
        let moved = relocated(&g, &special.locations, 5.0, 20.0, 50.0, 50.0);
        assert_eq!(moved, vec![PointF::new(5.0, 20.0), PointF::new(11.0, 20.0)]);
        let image = Special::new(SpecialKind::Image, &[PointF::new(0.0, 0.0), PointF::new(4.0, 2.0)]);
        assert!(geometry_of(Id::new(2), &image).unwrap().keep_proportions);
    }
}
