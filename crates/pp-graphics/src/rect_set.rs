//! `RectSet` of `Graphics2D/RectSet.cs`: a set of disjoint rectangles with add and subtract.

use crate::geometry::RectangleF;
use pp_dotnet::round_trip::format_f32;

/// Maintains a set of rectangles that are disjoint. Allows adding and removing rectangles, maintaining the
/// disjointness. When adding, no attempt is made to merge adjacent rectangles.
#[derive(Debug, Clone, PartialEq)]
pub struct RectSet {
    /// The disjoint rectangles.
    rectangles: Vec<RectangleF>,
    /// The maximum number of disjoint rectangles kept (the public field `maxSize`, default 32). Beyond this
    /// limit the rectangles are combined into their union.
    pub max_size: usize,
}

impl Default for RectSet {
    /// An empty set (`new RectSet()`).
    fn default() -> Self {
        RectSet::new()
    }
}

/// True when the rectangle has non-negative width and height (the `Debug.Assert` of the C# code).
fn is_sane(rect: &RectangleF) -> bool {
    rect.left() <= rect.right() && rect.top() <= rect.bottom()
}

impl RectSet {
    /// An empty set (`new RectSet()`).
    pub fn new() -> RectSet {
        RectSet { rectangles: Vec::new(), max_size: 32 }
    }

    /// A set holding one rectangle, even an empty one (`new RectSet(RectangleF)`).
    pub fn from_rect(rect: RectangleF) -> RectSet {
        debug_assert!(is_sane(&rect));
        RectSet { rectangles: vec![rect], max_size: 32 }
    }

    /// The rectangles of the set (`Rectangles`).
    pub fn rectangles(&self) -> &[RectangleF] {
        &self.rectangles
    }

    /// True when the set holds no rectangle (`IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.rectangles.is_empty()
    }

    /// The maximum number of disjoint rectangles (`MaxSize` getter).
    pub fn max_size(&self) -> usize {
        self.max_size
    }

    /// Sets the maximum number of rectangles; values of 1 or less are ignored (`MaxSize` setter).
    pub fn set_max_size(&mut self, value: usize) {
        if value > 1 {
            self.max_size = value;
        }
    }

    /// Adds a rectangle, keeping the set disjoint (`Add(RectangleF)`). An empty rectangle, or one already
    /// contained in a rectangle of the set, changes nothing.
    pub fn add(&mut self, rect: RectangleF) {
        debug_assert!(is_sane(&rect));
        if rect.is_empty() {
            return;
        }
        if self.rectangles.iter().any(|r| r.contains_rect(rect)) {
            return;
        }
        // Remove all parts (could be whole rectangles) contained inside rect, so the list stays disjoint.
        self.subtract(rect);
        self.rectangles.push(rect);
        self.check_max_size();
    }

    /// Adds all rectangles of another set (`Add(RectSet)`).
    pub fn add_set(&mut self, rect_set: &RectSet) {
        for r in rect_set.rectangles() {
            self.add(*r);
        }
    }

    /// Subtracts a rectangle from the set (`Subtract(RectangleF)`).
    pub fn subtract(&mut self, rect: RectangleF) {
        debug_assert!(is_sane(&rect));
        let mut new_list = Vec::new();
        for r in &self.rectangles {
            subtract_rect_and_insert_new(*r, rect, &mut new_list);
        }
        self.rectangles = new_list;
        self.check_max_size();
    }

    /// Subtracts all rectangles of another set (`Subtract(RectSet)`).
    pub fn subtract_set(&mut self, rect_set: &RectSet) {
        for r in rect_set.rectangles() {
            self.subtract(*r);
        }
    }

    /// If there are more than `max_size` rectangles, keeps only the union of all of them. This prevents bad
    /// worst case performance.
    fn check_max_size(&mut self) {
        if self.rectangles.len() > self.max_size {
            let mut union = self.rectangles[0];
            for r in &self.rectangles[1..] {
                union = RectangleF::union(union, *r);
            }
            self.rectangles.clear();
            self.rectangles.push(union);
        }
    }
}

/// Adds the rectangle to the list unless it is empty.
fn add_if_not_empty(list: &mut Vec<RectangleF>, rect: RectangleF) {
    debug_assert!(is_sane(&rect));
    if rect.is_empty() {
        return;
    }
    list.push(rect);
}

/// Subtracts rectangle `subtract` from rectangle `orig` and adds all remaining rectangles to `list`.
fn subtract_rect_and_insert_new(orig: RectangleF, subtract: RectangleF, list: &mut Vec<RectangleF>) {
    if !orig.intersects_with(subtract) {
        // Does not intersect; just keep the original rectangle.
        add_if_not_empty(list, orig);
        return;
    }

    let ltrb = RectangleF::from_ltrb;
    if subtract.left() <= orig.left() {
        if subtract.right() < orig.right() {
            add_if_not_empty(list, ltrb(subtract.right(), orig.top(), orig.right(), orig.bottom()));
            if subtract.bottom() < orig.bottom() {
                add_if_not_empty(list, ltrb(orig.left(), subtract.bottom(), subtract.right(), orig.bottom()));
            }
            if subtract.top() > orig.top() {
                add_if_not_empty(list, ltrb(orig.left(), orig.top(), subtract.right(), subtract.top()));
            }
        } else {
            // subtract.Right >= orig.Right
            if subtract.bottom() < orig.bottom() {
                add_if_not_empty(list, ltrb(orig.left(), subtract.bottom(), orig.right(), orig.bottom()));
            }
            if subtract.top() > orig.top() {
                add_if_not_empty(list, ltrb(orig.left(), orig.top(), orig.right(), subtract.top()));
            }
        }
    } else {
        // subtract.Left > orig.Left
        add_if_not_empty(list, ltrb(orig.left(), orig.top(), subtract.left(), orig.bottom()));

        if subtract.right() < orig.right() {
            add_if_not_empty(list, ltrb(subtract.right(), orig.top(), orig.right(), orig.bottom()));
            if subtract.bottom() < orig.bottom() {
                add_if_not_empty(list, ltrb(subtract.left(), subtract.bottom(), subtract.right(), orig.bottom()));
            }
            if subtract.top() > orig.top() {
                add_if_not_empty(list, ltrb(subtract.left(), orig.top(), subtract.right(), subtract.top()));
            }
        } else {
            // subtract.Right >= orig.Right
            if subtract.bottom() < orig.bottom() {
                add_if_not_empty(list, ltrb(subtract.left(), subtract.bottom(), orig.right(), orig.bottom()));
            }
            if subtract.top() > orig.top() {
                add_if_not_empty(list, ltrb(subtract.left(), orig.top(), orig.right(), subtract.top()));
            }
        }
    }
}

impl std::fmt::Display for RectSet {
    /// `ToString()`: `[n rects: (l,t)-(r,b), ...]` with the coordinates in the shortest round-trip format.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{} rects: ", self.rectangles.len())?;
        for (i, r) in self.rectangles.iter().enumerate() {
            if i != 0 {
                write!(f, ", ")?;
            }
            write!(
                f,
                "({},{})-({},{})",
                format_f32(r.left()),
                format_f32(r.top()),
                format_f32(r.right()),
                format_f32(r.bottom())
            )?;
        }
        write!(f, "]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shorthand for a rectangle from its edges.
    fn r(l: f32, t: f32, rr: f32, b: f32) -> RectangleF {
        RectangleF::from_ltrb(l, t, rr, b)
    }

    /// Total area of the rectangles of a set.
    fn area(s: &RectSet) -> f32 {
        s.rectangles().iter().map(|x| x.width * x.height).sum()
    }

    /// True when no two rectangles of the set overlap.
    fn disjoint(s: &RectSet) -> bool {
        let v = s.rectangles();
        (0..v.len()).all(|i| (i + 1..v.len()).all(|j| !v[i].intersects_with(v[j])))
    }

    /// An empty set, an empty rectangle and a contained rectangle change nothing.
    #[test]
    fn add_empty_and_contained() {
        let mut s = RectSet::new();
        assert!(s.is_empty());
        s.add(r(1.0, 1.0, 1.0, 5.0));
        assert!(s.is_empty());
        s.add(r(0.0, 0.0, 10.0, 10.0));
        s.add(r(2.0, 2.0, 4.0, 4.0));
        assert_eq!(s.rectangles(), &[r(0.0, 0.0, 10.0, 10.0)]);
        assert_eq!(RectSet::from_rect(r(0.0, 0.0, 1.0, 1.0)).rectangles().len(), 1);
    }

    /// Adding an overlapping rectangle keeps the set disjoint and the union area right.
    #[test]
    fn add_overlapping_stays_disjoint() {
        let mut s = RectSet::from_rect(r(0.0, 0.0, 10.0, 10.0));
        s.add(r(5.0, 5.0, 15.0, 15.0));
        assert!(disjoint(&s));
        assert_eq!(area(&s), 100.0 + 100.0 - 25.0);
        s.add(r(-5.0, 2.0, 20.0, 4.0));
        assert!(disjoint(&s));
        assert_eq!(area(&s), 205.0);
    }

    /// Subtracting a middle rectangle leaves four pieces; subtracting everything leaves nothing.
    #[test]
    fn subtract_pieces() {
        let mut s = RectSet::from_rect(r(0.0, 0.0, 10.0, 10.0));
        s.subtract(r(3.0, 3.0, 7.0, 7.0));
        assert_eq!(s.rectangles().len(), 4);
        assert_eq!(area(&s), 100.0 - 16.0);
        assert!(disjoint(&s));
        s.subtract(r(-1.0, -1.0, 11.0, 11.0));
        assert!(s.is_empty());
    }

    /// Subtracting a rectangle that does not intersect keeps the original.
    #[test]
    fn subtract_disjoint_and_sets() {
        let mut s = RectSet::from_rect(r(0.0, 0.0, 10.0, 10.0));
        s.subtract(r(20.0, 20.0, 30.0, 30.0));
        assert_eq!(s.rectangles(), &[r(0.0, 0.0, 10.0, 10.0)]);

        let other = RectSet::from_rect(r(0.0, 0.0, 5.0, 10.0));
        s.subtract_set(&other);
        assert_eq!(s.rectangles(), &[r(5.0, 0.0, 10.0, 10.0)]);
        s.add_set(&other);
        assert_eq!(area(&s), 100.0);
    }

    /// Beyond the maximum size the set collapses to the union; the setter ignores values of 1 or less.
    #[test]
    fn max_size_collapse() {
        let mut s = RectSet::new();
        s.set_max_size(1);
        assert_eq!(s.max_size(), 32);
        s.set_max_size(2);
        assert_eq!(s.max_size(), 2);
        s.add(r(0.0, 0.0, 1.0, 1.0));
        s.add(r(10.0, 10.0, 11.0, 11.0));
        assert_eq!(s.rectangles().len(), 2);
        s.add(r(20.0, 0.0, 21.0, 1.0));
        assert_eq!(s.rectangles(), &[r(0.0, 0.0, 21.0, 11.0)]);
    }

    /// The text of the set.
    #[test]
    fn display() {
        let mut s = RectSet::new();
        assert_eq!(s.to_string(), "[0 rects: ]");
        s.add(r(0.0, 0.5, 1.0, 2.0));
        s.add(r(5.0, 5.0, 6.0, 6.0));
        assert_eq!(s.to_string(), "[2 rects: (0,0.5)-(1,2), (5,5)-(6,6)]");
    }
}
