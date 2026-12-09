//! Polygonization of noded line work into faces with holes (the role of NTS `Polygonizer` in
//! `ContourNetwork.Polygonize`). Batch A (Fable); written from scratch.
//!
//! The noded segments form a planar graph. The boundary of every face of the graph is traced with half
//! edges (the face is on the left of its half edges). Segments with the same face on both sides (dangles
//! and cut edges) bound nothing and are removed, and the boundaries are traced again. A boundary that
//! passes more than once through a node is cut there into simple rings, as the minimal edge rings of NTS.
//! Counterclockwise rings are shells and clockwise rings are holes; each hole goes to the smallest shell
//! that contains it, and the holes without a shell (the outside of the line work) are dropped.
//!
//! All tests are done in integer grid units and are exact.

use std::cmp::Ordering;
use std::collections::HashMap;

use geo::{LineString, Polygon};

use crate::noding::{GridPoint, GridSegment, cross};

/// Marks a half edge or a node that has no ring or no place yet.
const NONE: usize = usize::MAX;

/// Where a point is relative to a ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Location {
    /// Strictly inside the ring.
    Inside,
    /// On the ring.
    Boundary,
    /// Strictly outside the ring.
    Outside,
}

/// A simple ring of grid points (the first point is not repeated at the end) with its measures.
#[derive(Debug, Clone)]
struct Ring {
    /// The vertices, without repetition of the first.
    points: Vec<GridPoint>,
    /// Twice the signed area: positive if counterclockwise.
    area2: i128,
    /// Smallest corner of the bounding box.
    min: GridPoint,
    /// Largest corner of the bounding box.
    max: GridPoint,
}

impl Ring {
    /// Builds a ring from its vertices, or none if it has fewer than three vertices or no area.
    fn new(points: Vec<GridPoint>) -> Option<Ring> {
        let first = *points.first()?;
        if points.len() < 3 {
            return None;
        }
        let mut area2: i128 = 0;
        let (mut min, mut max) = (first, first);
        for (index, a) in points.iter().enumerate() {
            let b = points.get(index + 1).unwrap_or(&first);
            area2 += i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y);
            min = GridPoint { x: min.x.min(a.x), y: min.y.min(a.y) };
            max = GridPoint { x: max.x.max(a.x), y: max.y.max(a.y) };
        }
        if area2 == 0 {
            return None;
        }
        Some(Ring { points, area2, min, max })
    }

    /// True if the bounding box of this ring contains the bounding box of another.
    fn box_contains(&self, other: &Ring) -> bool {
        self.min.x <= other.min.x && self.min.y <= other.min.y && self.max.x >= other.max.x && self.max.y >= other.max.y
    }

    /// Locates a point given in doubled grid units (so that middles of edges can be tested exactly).
    fn locate_doubled(&self, point: GridPoint) -> Location {
        let Some(last) = self.points.last() else { return Location::Outside };
        let mut inside = false;
        let mut a = GridPoint { x: 2 * last.x, y: 2 * last.y };
        for vertex in &self.points {
            let b = GridPoint { x: 2 * vertex.x, y: 2 * vertex.y };
            let in_box = point.x >= a.x.min(b.x)
                && point.x <= a.x.max(b.x)
                && point.y >= a.y.min(b.y)
                && point.y <= a.y.max(b.y);
            if in_box || (a.y > point.y) != (b.y > point.y) {
                let side = cross(a, b, point);
                if side == 0 && in_box {
                    return Location::Boundary;
                }
                if (a.y > point.y) != (b.y > point.y) && (b.y > a.y) == (side > 0) {
                    inside = !inside;
                }
            }
            a = b;
        }
        if inside { Location::Inside } else { Location::Outside }
    }

    /// True if this ring (a shell) contains another ring (a hole) of the same planar graph. Rings of a
    /// planar graph do not cross, so one point of the hole that is not on the shell decides.
    fn contains_ring(&self, hole: &Ring) -> bool {
        let Some(last) = hole.points.last() else { return false };
        for vertex in &hole.points {
            match self.locate_doubled(GridPoint { x: 2 * vertex.x, y: 2 * vertex.y }) {
                Location::Inside => return true,
                Location::Outside => return false,
                Location::Boundary => {}
            }
        }
        let mut a = *last;
        for b in &hole.points {
            match self.locate_doubled(GridPoint { x: a.x + b.x, y: a.y + b.y }) {
                Location::Inside => return true,
                Location::Outside => return false,
                Location::Boundary => {}
            }
            a = *b;
        }
        false
    }

    /// The ring as a closed line string with coordinates `grid / scale`.
    fn to_line_string(&self, scale: f64) -> LineString<f64> {
        let mut coords: Vec<geo::Coord<f64>> = self.points.iter().map(|point| point.to_coord(scale)).collect();
        if let Some(first) = coords.first().copied() {
            coords.push(first);
        }
        LineString::new(coords)
    }
}

/// The planar graph of the noded segments. Segment `e` has the half edges `2 * e` (from its first to its
/// second point) and `2 * e + 1` (the opposite direction).
struct Graph {
    /// The nodes.
    nodes: Vec<GridPoint>,
    /// Node where each half edge starts.
    origin: Vec<usize>,
}

impl Graph {
    /// Builds the graph of a set of noded segments.
    fn new(segments: &[GridSegment]) -> Graph {
        let mut ids: HashMap<GridPoint, usize> = HashMap::with_capacity(segments.len());
        let mut nodes = Vec::new();
        let mut origin = Vec::with_capacity(segments.len() * 2);
        for segment in segments {
            for point in segment {
                let id = *ids.entry(*point).or_insert_with(|| {
                    nodes.push(*point);
                    nodes.len() - 1
                });
                origin.push(id);
            }
        }
        Graph { nodes, origin }
    }

    /// The direction of a half edge, as a vector in grid units.
    fn direction(&self, half_edge: usize) -> (i64, i64) {
        let from = self.origin.get(half_edge).and_then(|&node| self.nodes.get(node));
        let to = self.origin.get(half_edge ^ 1).and_then(|&node| self.nodes.get(node));
        match (from, to) {
            (Some(from), Some(to)) => (to.x - from.x, to.y - from.y),
            _ => (0, 0),
        }
    }

    /// Traces the boundaries of the faces using only the segments that are alive. Returns, for each half
    /// edge, the number of its boundary (or `NONE`), and the boundaries as sequences of nodes.
    fn trace(&self, alive: &[bool]) -> (Vec<usize>, Vec<Vec<usize>>) {
        let half_edges = self.origin.len();

        // Half edges leaving each node, counterclockwise by direction.
        let mut leaving: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for half_edge in 0..half_edges {
            if alive.get(half_edge / 2).copied().unwrap_or(false)
                && let Some(list) = self.origin.get(half_edge).and_then(|&node| leaving.get_mut(node))
            {
                list.push(half_edge);
            }
        }
        let mut place = vec![NONE; half_edges];
        for list in &mut leaving {
            list.sort_by(|&a, &b| compare_directions(self.direction(a), self.direction(b)));
            for (index, &half_edge) in list.iter().enumerate() {
                if let Some(slot) = place.get_mut(half_edge) {
                    *slot = index;
                }
            }
        }

        // The half edge that follows another along the boundary of the face on its left: at the node where
        // it arrives, the first half edge clockwise from its opposite.
        let next = |half_edge: usize| -> Option<usize> {
            let twin = half_edge ^ 1;
            let list = leaving.get(*self.origin.get(twin)?)?;
            let index = *place.get(twin)?;
            if index == NONE || list.is_empty() {
                return None;
            }
            list.get((index + list.len() - 1) % list.len()).copied()
        };

        let mut ring_of = vec![NONE; half_edges];
        let mut rings: Vec<Vec<usize>> = Vec::new();
        for start in 0..half_edges {
            if !alive.get(start / 2).copied().unwrap_or(false) || ring_of.get(start).copied() != Some(NONE) {
                continue;
            }
            let id = rings.len();
            let mut nodes = Vec::new();
            let mut current = start;
            loop {
                match ring_of.get_mut(current) {
                    Some(slot) if *slot == NONE => *slot = id,
                    _ => break,
                }
                if let Some(&node) = self.origin.get(current) {
                    nodes.push(node);
                }
                match next(current) {
                    Some(following) => current = following,
                    None => break,
                }
            }
            rings.push(nodes);
        }
        (ring_of, rings)
    }
}

/// Orders two directions counterclockwise, starting from the positive X axis. Exact.
fn compare_directions(a: (i64, i64), b: (i64, i64)) -> Ordering {
    let half = |d: (i64, i64)| if d.1 > 0 || (d.1 == 0 && d.0 > 0) { 0 } else { 1 };
    half(a).cmp(&half(b)).then_with(|| {
        let turn = i128::from(a.0) * i128::from(b.1) - i128::from(a.1) * i128::from(b.0);
        0.cmp(&turn)
    })
}

/// Cuts a boundary (a closed sequence of nodes) into simple rings at the nodes it passes more than once.
/// `place` is a scratch array with one entry per node, all `NONE` on entry and on exit.
fn simple_rings(boundary: &[usize], place: &mut [usize], out: &mut Vec<Vec<usize>>) {
    let mut stack: Vec<usize> = Vec::with_capacity(boundary.len());
    for &node in boundary {
        let seen = place.get(node).copied().unwrap_or(NONE);
        if seen != NONE && seen < stack.len() {
            let cycle = stack.split_off(seen);
            for &member in &cycle {
                if let Some(slot) = place.get_mut(member) {
                    *slot = NONE;
                }
            }
            out.push(cycle);
        }
        if let Some(slot) = place.get_mut(node) {
            *slot = stack.len();
        }
        stack.push(node);
    }
    for &member in &stack {
        if let Some(slot) = place.get_mut(member) {
            *slot = NONE;
        }
    }
    out.push(stack);
}

/// Polygonizes noded segments (the `segments` of the result of `noding::node_lines`) into faces.
///
/// The segments must meet only at their end points: if the noding did not converge
/// (`noding::Noding::converged` is false) the faces may be wrong.
///
/// Dangles and cut edges are ignored. Each face is a polygon with a counterclockwise shell and its
/// holes, with coordinates `grid / scale`. The order of the faces is the order in which their shells are
/// found and is not the order of NTS.
pub fn polygonize(segments: &[GridSegment], scale: f64) -> Vec<Polygon<f64>> {
    let graph = Graph::new(segments);
    let mut alive = vec![true; segments.len()];
    let (ring_of, mut boundaries) = graph.trace(&alive);

    // A segment with the same face on both sides is a dangle or a cut edge.
    let mut removed = false;
    for (edge, flag) in alive.iter_mut().enumerate() {
        if ring_of.get(2 * edge) == ring_of.get(2 * edge + 1) {
            *flag = false;
            removed = true;
        }
    }
    if removed {
        boundaries = graph.trace(&alive).1;
    }

    let mut place = vec![NONE; graph.nodes.len()];
    let mut cycles: Vec<Vec<usize>> = Vec::new();
    for boundary in &boundaries {
        simple_rings(boundary, &mut place, &mut cycles);
    }

    let mut shells: Vec<Ring> = Vec::new();
    let mut holes: Vec<Ring> = Vec::new();
    for cycle in cycles {
        let points: Vec<GridPoint> = cycle.iter().filter_map(|&node| graph.nodes.get(node).copied()).collect();
        if let Some(ring) = Ring::new(points) {
            if ring.area2 > 0 {
                shells.push(ring);
            } else {
                holes.push(ring);
            }
        }
    }

    // Each hole goes to the smallest shell that contains it.
    let mut holes_of: Vec<Vec<usize>> = vec![Vec::new(); shells.len()];
    for (hole_index, hole) in holes.iter().enumerate() {
        let mut best: Option<(usize, i128)> = None;
        for (shell_index, shell) in shells.iter().enumerate() {
            if shell.area2 <= -hole.area2 || !shell.box_contains(hole) {
                continue;
            }
            if best.is_some_and(|(_, area2)| area2 <= shell.area2) {
                continue;
            }
            if shell.contains_ring(hole) {
                best = Some((shell_index, shell.area2));
            }
        }
        if let Some(list) = best.and_then(|(shell_index, _)| holes_of.get_mut(shell_index)) {
            list.push(hole_index);
        }
    }

    shells
        .iter()
        .zip(&holes_of)
        .map(|(shell, hole_indices)| {
            let interiors: Vec<LineString<f64>> = hole_indices
                .iter()
                .filter_map(|&index| holes.get(index))
                .map(|hole| hole.to_line_string(scale))
                .collect();
            Polygon::new(shell.to_line_string(scale), interiors)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use geo::Area;

    use super::*;
    use crate::geom::Coord;
    use crate::noding::node_lines;

    /// Builds a line string from pairs of coordinates.
    fn line(points: &[(f64, f64)]) -> Vec<Coord> {
        points.iter().map(|&(x, y)| Coord { x, y }).collect()
    }

    /// A closed square from its lower left corner and its size.
    fn square(x: f64, y: f64, size: f64) -> Vec<Coord> {
        line(&[(x, y), (x + size, y), (x + size, y + size), (x, y + size), (x, y)])
    }

    /// Sorted areas of the faces.
    fn areas(faces: &[Polygon<f64>]) -> Vec<f64> {
        let mut areas: Vec<f64> = faces.iter().map(Area::unsigned_area).collect();
        areas.sort_by(f64::total_cmp);
        areas
    }

    /// A square inside a square gives a face with a hole and the face of the inner square.
    #[test]
    fn hole_is_assigned() {
        let faces = polygonize(&node_lines(&[square(0.0, 0.0, 10.0), square(2.0, 2.0, 3.0)], 1.0).segments, 1.0);
        assert_eq!(areas(&faces), vec![9.0, 91.0]);
        let with_hole = faces.iter().filter(|face| face.interiors().len() == 1).count();
        assert_eq!(with_hole, 1);
    }

    /// Dangles and cut edges make no faces; a line across a square makes two.
    #[test]
    fn dangles_and_cut_edges_are_dropped() {
        let lines = [
            square(0.0, 0.0, 4.0),
            square(10.0, 0.0, 4.0),
            line(&[(4.0, 2.0), (10.0, 2.0)]),
            line(&[(1.0, 1.0), (2.0, 2.0)]),
            line(&[(12.0, -1.0), (12.0, 5.0)]),
        ];
        let faces = polygonize(&node_lines(&lines, 1.0).segments, 1.0);
        assert_eq!(areas(&faces), vec![8.0, 8.0, 16.0]);
        assert!(faces.iter().all(|face| face.interiors().is_empty()));
    }

    /// Squares that touch at a corner inside a frame become two holes of the frame face, and a square
    /// that touches the frame from inside becomes a hole that touches the shell.
    #[test]
    fn touching_rings_are_cut_into_simple_rings() {
        let lines = [square(0.0, 0.0, 10.0), square(2.0, 2.0, 2.0), square(4.0, 4.0, 2.0)];
        let faces = polygonize(&node_lines(&lines, 1.0).segments, 1.0);
        assert_eq!(areas(&faces), vec![4.0, 4.0, 92.0]);
        assert_eq!(faces.iter().map(|face| face.interiors().len()).max(), Some(2));

        let diamond = line(&[(0.0, 5.0), (3.0, 3.0), (6.0, 5.0), (3.0, 7.0), (0.0, 5.0)]);
        let faces = polygonize(&node_lines(&[square(0.0, 0.0, 10.0), diamond], 1.0).segments, 1.0);
        assert_eq!(areas(&faces), vec![12.0, 88.0]);
        assert_eq!(faces.iter().map(|face| face.interiors().len()).max(), Some(1));
    }
}
