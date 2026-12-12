//! The nodes of a path for editing: each node with the Bezier control points of the segment to the next node, if
//! that segment is a curve. Moving a node moves the control points next to it; deleting a node joins the curves
//! around it; a new node in the middle of a curve splits it into two curves of the same shape (de Casteljau).

use pp_graphics::geometry::PointF;
use pp_map::sym_path::{PointKind, SymPath};

/// A node of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    /// The location.
    pub point: PointF,
    /// The kind: normal, corner or dash point.
    pub kind: PointKind,
    /// The two control points of the segment to the next node, if it is a curve.
    pub out: Option<(PointF, PointF)>,
}

/// A path as nodes; a closed path does not repeat its first node at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct EditPath {
    /// The nodes.
    pub nodes: Vec<Node>,
    /// The path is closed: the last node joins the first one.
    pub closed: bool,
}

fn lerp(a: PointF, b: PointF, t: f32) -> PointF {
    PointF::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn add(p: PointF, d: PointF) -> PointF {
    PointF::new(p.x + d.x, p.y + d.y)
}

impl EditPath {
    /// The nodes of a path. A path whose last point is its first one is closed when `closed` is asked (areas).
    pub fn from_points(points: &[PointF], kinds: &[PointKind], closed: bool) -> EditPath {
        let mut nodes: Vec<Node> = Vec::new();
        let mut i = 0;
        while i < points.len() {
            if kinds.get(i) == Some(&PointKind::BezierControl) && i + 1 < points.len() {
                if let Some(last) = nodes.last_mut() {
                    last.out = Some((points[i], points[i + 1]));
                }
                i += 2;
                continue;
            }
            nodes.push(Node { point: points[i], kind: kinds.get(i).copied().unwrap_or_default(), out: None });
            i += 1;
        }
        let closed = closed && nodes.len() >= 2 && nodes.first().map(|n| n.point) == nodes.last().map(|n| n.point);
        if closed {
            // The repeated first node goes; its incoming curve stays on the node before it.
            nodes.pop();
        }
        EditPath { nodes, closed }
    }

    /// The nodes of a path.
    pub fn from_sym_path(path: &SymPath, closed: bool) -> EditPath {
        EditPath::from_points(path.points(), path.point_kinds(), closed)
    }

    /// The points and their kinds; a closed path ends with its first node again.
    pub fn to_points(&self) -> (Vec<PointF>, Vec<PointKind>) {
        let (mut points, mut kinds) = (Vec::new(), Vec::new());
        let count = self.nodes.len();
        for (i, node) in self.nodes.iter().enumerate() {
            points.push(node.point);
            kinds.push(if node.kind == PointKind::BezierControl { PointKind::Normal } else { node.kind });
            let has_next = i + 1 < count || self.closed;
            if let Some((c1, c2)) = node.out.filter(|_| has_next) {
                points.extend([c1, c2]);
                kinds.extend([PointKind::BezierControl, PointKind::BezierControl]);
            }
        }
        if self.closed
            && let Some(first) = self.nodes.first()
        {
            points.push(first.point);
            kinds.push(first.kind);
        }
        (points, kinds)
    }

    /// The path; `None` when there are too few nodes (two for a line, three for a closed path).
    pub fn to_sym_path(&self) -> Option<SymPath> {
        if self.nodes.len() < self.min_nodes() {
            return None;
        }
        let (points, kinds) = self.to_points();
        SymPath::with_kinds(&points, &kinds).ok()
    }

    /// The fewest nodes the path can have.
    pub fn min_nodes(&self) -> usize {
        if self.closed { 3 } else { 2 }
    }

    /// The node before a node, if any.
    fn previous(&self, i: usize) -> Option<usize> {
        if i > 0 {
            Some(i - 1)
        } else if self.closed {
            self.nodes.len().checked_sub(1)
        } else {
            None
        }
    }

    /// The node after a node, if any.
    fn next(&self, i: usize) -> Option<usize> {
        if i + 1 < self.nodes.len() {
            Some(i + 1)
        } else if self.closed && !self.nodes.is_empty() {
            Some(0)
        } else {
            None
        }
    }

    /// Moves a node to a location; the control points next to it move with it.
    pub fn move_node(&mut self, i: usize, to: PointF) {
        let Some(node) = self.nodes.get(i).copied() else { return };
        let d = PointF::new(to.x - node.point.x, to.y - node.point.y);
        self.nodes[i].point = to;
        if let Some((c1, c2)) = node.out {
            self.nodes[i].out = Some((add(c1, d), c2));
        }
        if let Some(p) = self.previous(i)
            && let Some((c1, c2)) = self.nodes[p].out
        {
            self.nodes[p].out = Some((c1, add(c2, d)));
        }
    }

    /// Deletes a node, joining the segments around it; false when the path has too few nodes.
    pub fn delete_node(&mut self, i: usize) -> bool {
        if i >= self.nodes.len() || self.nodes.len() <= self.min_nodes() {
            return false;
        }
        let out = self.nodes[i].out;
        if let Some(p) = self.previous(i) {
            let joined = match (self.nodes[p].out, out) {
                (Some((c1, _)), Some((_, c4))) => Some((c1, c4)),
                _ => None,
            };
            // The last node of an open line keeps no outgoing curve.
            self.nodes[p].out = if self.next(i).is_some() { joined } else { None };
        }
        self.nodes.remove(i);
        true
    }

    /// The point in the middle of the segment from a node to the next one, if there is such a segment.
    pub fn segment_middle(&self, i: usize) -> Option<PointF> {
        let n = self.next(i)?;
        let (a, b) = (self.nodes[i].point, self.nodes[n].point);
        Some(match self.nodes[i].out {
            Some((c1, c2)) => {
                let (ab, bc, cd) = (lerp(a, c1, 0.5), lerp(c1, c2, 0.5), lerp(c2, b, 0.5));
                lerp(lerp(ab, bc, 0.5), lerp(bc, cd, 0.5), 0.5)
            }
            None => lerp(a, b, 0.5),
        })
    }

    /// The middles of all the segments, with the node each segment starts at.
    pub fn segment_middles(&self) -> Vec<(usize, PointF)> {
        (0..self.nodes.len()).filter_map(|i| self.segment_middle(i).map(|m| (i, m))).collect()
    }

    /// Adds a node in the middle of the segment from a node to the next one; a curve is split into two curves of
    /// the same shape. Gives the index of the new node.
    pub fn insert_node(&mut self, i: usize) -> Option<usize> {
        let n = self.next(i)?;
        let (a, b) = (self.nodes[i].point, self.nodes[n].point);
        let (middle, first, second) = match self.nodes[i].out {
            Some((c1, c2)) => {
                let (ab, bc, cd) = (lerp(a, c1, 0.5), lerp(c1, c2, 0.5), lerp(c2, b, 0.5));
                let (abc, bcd) = (lerp(ab, bc, 0.5), lerp(bc, cd, 0.5));
                let m = lerp(abc, bcd, 0.5);
                (m, Some((ab, abc)), Some((bcd, cd)))
            }
            None => (lerp(a, b, 0.5), None, None),
        };
        self.nodes[i].out = first;
        self.nodes.insert(i + 1, Node { point: middle, kind: PointKind::Normal, out: second });
        Some(i + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> PointF {
        PointF::new(x, y)
    }

    #[test]
    fn straight_line_nodes() {
        let mut path =
            EditPath::from_points(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], &[PointKind::Normal; 3], false);
        assert_eq!(path.nodes.len(), 3);
        assert_eq!(path.segment_middles(), vec![(0, p(5.0, 0.0)), (1, p(10.0, 5.0))]);
        assert_eq!(path.insert_node(0), Some(1));
        path.move_node(1, p(5.0, -3.0));
        assert!(path.delete_node(2));
        let (points, _) = path.to_points();
        assert_eq!(points, vec![p(0.0, 0.0), p(5.0, -3.0), p(10.0, 10.0)]);
        assert!(path.delete_node(1));
        assert!(!path.delete_node(0), "a line keeps two nodes");
    }

    #[test]
    fn closed_area_keeps_its_closing_node() {
        let pts = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, 0.0)];
        let mut path = EditPath::from_points(&pts, &[PointKind::Normal; 5], true);
        assert!(path.closed);
        assert_eq!(path.nodes.len(), 4);
        // The closing segment has a middle too.
        assert_eq!(path.segment_middle(3), Some(p(0.0, 5.0)));
        path.move_node(0, p(-1.0, -1.0));
        let (points, _) = path.to_points();
        assert_eq!(points.first(), points.last());
        assert_eq!(points[0], p(-1.0, -1.0));
        assert!(path.delete_node(3));
        assert!(!path.delete_node(0), "a closed path keeps three nodes");
        assert!(path.to_sym_path().is_some());
    }

    #[test]
    fn curves_are_split_moved_and_joined() {
        use PointKind::{BezierControl as C, Normal as N};
        let pts = [p(0.0, 0.0), p(0.0, 10.0), p(10.0, 10.0), p(10.0, 0.0)];
        let mut path = EditPath::from_points(&pts, &[N, C, C, N], false);
        assert_eq!(path.nodes.len(), 2);
        let middle = path.segment_middle(0).unwrap_or_default();
        assert!((middle.x - 5.0).abs() < 1e-4 && (middle.y - 7.5).abs() < 1e-4, "{middle:?}");
        // Split in two curves: the new node is on the curve.
        assert_eq!(path.insert_node(0), Some(1));
        assert_eq!(path.nodes[1].point, middle);
        let (points, kinds) = path.to_points();
        assert_eq!(kinds, vec![N, C, C, N, C, C, N]);
        assert_eq!(points.len(), 7);
        // Moving the end moves its control point.
        path.move_node(2, p(12.0, 0.0));
        assert_eq!(path.nodes[1].out.map(|o| o.1), Some(p(12.0, 5.0)));
        // Deleting the middle joins the outer control points again.
        assert!(path.delete_node(1));
        assert_eq!(path.nodes[0].out, Some((p(0.0, 5.0), p(12.0, 5.0))));
        assert!(path.to_sym_path().is_some());
    }
}
