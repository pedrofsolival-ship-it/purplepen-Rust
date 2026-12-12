//! Aligning and distributing the items selected together (not in the C# Purple Pen). The boxes are those the items
//! show on the map (turned with them); the items are aligned on the box around them all, and distributed with
//! equal gaps between the first and the last. Each alignment or distribution is one command that can be undone;
//! the items stay selected. The map itself is never touched.

use super::{Controller, ControllerResult, command_name_text};
use crate::change_event;
use crate::event_db::Special;
use crate::geometry::{PointF, RectangleF};
use crate::object_store::Id;

/// The undo cookie of an alignment.
const ALIGN_COOKIE: i32 = 9501;
/// The undo cookie of a distribution.
const DISTRIBUTE_COOKIE: i32 = 9502;

/// How the items are aligned. «Top» and «bottom» are as seen on the map (the map coordinates grow upwards).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignKind {
    /// Left edges.
    Left,
    /// Centers, horizontally.
    Center,
    /// Right edges.
    Right,
    /// Top edges.
    Top,
    /// Centers, vertically.
    Middle,
    /// Bottom edges.
    Bottom,
}

impl AlignKind {
    /// The kind of a command parameter: left, center, right, top, middle or bottom.
    pub fn parse(text: &str) -> Option<AlignKind> {
        Some(match text {
            "left" => AlignKind::Left,
            "center" => AlignKind::Center,
            "right" => AlignKind::Right,
            "top" => AlignKind::Top,
            "middle" => AlignKind::Middle,
            "bottom" => AlignKind::Bottom,
            _ => return None,
        })
    }
}

/// The union of two rectangles.
fn union(a: RectangleF, b: RectangleF) -> RectangleF {
    RectangleF::from_ltrb(
        a.left().min(b.left()),
        a.top().min(b.top()),
        a.right().max(b.right()),
        a.bottom().max(b.bottom()),
    )
}

/// The translation of each box to align them (in the order of the boxes).
pub fn align_offsets(boxes: &[RectangleF], kind: AlignKind) -> Vec<(f32, f32)> {
    let Some(all) = boxes.iter().copied().reduce(union) else { return Vec::new() };
    boxes
        .iter()
        .map(|b| match kind {
            AlignKind::Left => (all.left() - b.left(), 0.0),
            AlignKind::Center => ((all.left() + all.right()) / 2.0 - (b.left() + b.right()) / 2.0, 0.0),
            AlignKind::Right => (all.right() - b.right(), 0.0),
            // The top on the map is the largest y.
            AlignKind::Top => (0.0, all.bottom() - b.bottom()),
            AlignKind::Middle => (0.0, (all.top() + all.bottom()) / 2.0 - (b.top() + b.bottom()) / 2.0),
            AlignKind::Bottom => (0.0, all.top() - b.top()),
        })
        .collect()
}

/// The translation of each box to distribute them with equal gaps, horizontally or vertically: the first and the
/// last (by their centers) stay; the others are placed in between, in the order of their centers.
pub fn distribute_offsets(boxes: &[RectangleF], horizontal: bool) -> Vec<(f32, f32)> {
    let n = boxes.len();
    let mut offsets = vec![(0.0, 0.0); n];
    if n < 3 {
        return offsets;
    }
    let lo = |b: &RectangleF| if horizontal { b.left() } else { b.top() };
    let len = |b: &RectangleF| if horizontal { b.width } else { b.height };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| (lo(&boxes[i]) + len(&boxes[i]) / 2.0).total_cmp(&(lo(&boxes[j]) + len(&boxes[j]) / 2.0)));
    let (first, last) = (&boxes[order[0]], &boxes[order[n - 1]]);
    let span = lo(last) + len(last) - lo(first);
    let total: f32 = boxes.iter().map(len).sum();
    let gap = (span - total) / (n - 1) as f32;
    let mut at = lo(first);
    for &i in &order {
        let shift = at - lo(&boxes[i]);
        offsets[i] = if horizontal { (shift, 0.0) } else { (0.0, shift) };
        at += len(&boxes[i]) + gap;
    }
    offsets
}

impl Controller {
    /// Several items are selected together, so they can be aligned.
    pub fn can_align_items(&mut self) -> bool {
        self.selected_specials().len() >= 2
    }

    /// Three items or more are selected together, so they can be distributed.
    pub fn can_distribute_items(&mut self) -> bool {
        self.selected_specials().len() >= 3
    }

    /// The boxes of some items as they show on the map, in the active course.
    fn item_boxes(&mut self, ids: &[Id<Special>]) -> ControllerResult<Vec<RectangleF>> {
        let objects = self.course_objects_of_specials(ids)?;
        Ok(ids
            .iter()
            .map(|&id| {
                objects.iter().filter(|o| o.special_id == id).map(|o| o.item_bounds()).reduce(union).unwrap_or_default()
            })
            .collect())
    }

    /// Moves items by translations, in one command named `name`; the items stay selected.
    fn shift_items(
        &mut self,
        ids: &[Id<Special>],
        offsets: &[(f32, f32)],
        cookie: i32,
        name: &str,
    ) -> ControllerResult<()> {
        let mut moves = Vec::new();
        for (&id, &(dx, dy)) in ids.iter().zip(offsets) {
            if dx != 0.0 || dy != 0.0 {
                let locations: Vec<PointF> = self
                    .event_db()
                    .get_special(id)?
                    .locations
                    .iter()
                    .map(|p| PointF::new(p.x + dx, p.y + dy))
                    .collect();
                moves.push((id, locations));
            }
        }
        if moves.is_empty() {
            return Ok(());
        }
        self.command(cookie, name, |db| {
            for (id, locations) in &moves {
                change_event::change_special_locations(db, *id, locations)?;
            }
            Ok(())
        })?;
        self.select_specials(ids)
    }

    /// Aligns the items selected together.
    pub fn align_items(&mut self, kind: AlignKind) -> ControllerResult<()> {
        let ids = self.selected_specials();
        if ids.len() < 2 {
            return Ok(());
        }
        let boxes = self.item_boxes(&ids)?;
        let offsets = align_offsets(&boxes, kind);
        self.shift_items(&ids, &offsets, ALIGN_COOKIE, command_name_text::ALIGN())
    }

    /// Distributes the items selected together with equal gaps, horizontally or vertically.
    pub fn distribute_items(&mut self, horizontal: bool) -> ControllerResult<()> {
        let ids = self.selected_specials();
        if ids.len() < 3 {
            return Ok(());
        }
        let boxes = self.item_boxes(&ids)?;
        let offsets = distribute_offsets(&boxes, horizontal);
        self.shift_items(&ids, &offsets, DISTRIBUTE_COOKIE, command_name_text::DISTRIBUTE())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4
    }

    #[test]
    fn boxes_are_aligned_on_the_box_around_them() {
        // Two boxes: x 0..10, y 0..10 and x 20..24, y 30..32.
        let boxes = [RectangleF::new(0.0, 0.0, 10.0, 10.0), RectangleF::new(20.0, 30.0, 4.0, 2.0)];
        let o = align_offsets(&boxes, AlignKind::Left);
        assert!(close(o[0], (0.0, 0.0)) && close(o[1], (-20.0, 0.0)));
        let o = align_offsets(&boxes, AlignKind::Right);
        assert!(close(o[0], (14.0, 0.0)) && close(o[1], (0.0, 0.0)));
        let o = align_offsets(&boxes, AlignKind::Center);
        assert!(close(o[0], (7.0, 0.0)) && close(o[1], (-10.0, 0.0)));
        // The top on the map is the largest y (32).
        let o = align_offsets(&boxes, AlignKind::Top);
        assert!(close(o[0], (0.0, 22.0)) && close(o[1], (0.0, 0.0)));
        let o = align_offsets(&boxes, AlignKind::Bottom);
        assert!(close(o[0], (0.0, 0.0)) && close(o[1], (0.0, -30.0)));
        let o = align_offsets(&boxes, AlignKind::Middle);
        assert!(close(o[0], (0.0, 11.0)) && close(o[1], (0.0, -15.0)));
    }

    #[test]
    fn boxes_are_distributed_with_equal_gaps() {
        // Widths 10, 2 and 4; from x 0 to x 40: the gaps are (40 - 16) / 2 = 12.
        let boxes = [
            RectangleF::new(36.0, 0.0, 4.0, 1.0),
            RectangleF::new(0.0, 5.0, 10.0, 1.0),
            RectangleF::new(11.0, 9.0, 2.0, 1.0),
        ];
        let o = distribute_offsets(&boxes, true);
        assert!(close(o[1], (0.0, 0.0)), "the first stays");
        assert!(close(o[0], (0.0, 0.0)), "the last stays");
        assert!(close(o[2], (11.0, 0.0)), "{:?}", o[2]);
        // Fewer than three boxes do not move.
        assert!(distribute_offsets(&boxes[..2], false).iter().all(|&d| close(d, (0.0, 0.0))));
    }
}
