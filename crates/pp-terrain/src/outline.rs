//! The outline of a triangulation: its triangles peeled from the outside, as a concave hull is made, and the nearest
//! point of a segment. Not in the C# code.
//!
//! The terrain viewer leaves out the triangles of the surface that only bridge the concave parts of the outline of the
//! contours; the contour network joins the ends of contours that stop against a cliff to their nearest neighbour.

use std::collections::HashMap;

use spade::{DelaunayTriangulation, Point2, PositionInTriangulation, Triangulation};

use crate::geom::Coord;

/// A triangle as its three corners, x and y.
pub type Triangle = [[f64; 2]; 3];

/// The triangles that are peeled from the outside (true for each one peeled, in the order given): a triangle on the
/// outer edge is peeled when its outer edge is its longest edge and is longer than `max_edge`; the triangles behind
/// it are then on the outer edge and are looked at in turn. The triangles must form a triangulation: two triangles
/// that share an edge have the same two corners, to the bit.
pub fn peel(triangles: &[Triangle], max_edge: f64) -> Vec<bool> {
    let vertex = |t: &Triangle, k: usize| (t[k][0].to_bits(), t[k][1].to_bits());
    let edge_key = |t: &Triangle, k: usize| {
        let (a, b) = (vertex(t, k), vertex(t, (k + 1) % 3));
        if a <= b { (a, b) } else { (b, a) }
    };
    let length = |t: &Triangle, k: usize| {
        let j = (k + 1) % 3;
        (t[j][0] - t[k][0]).hypot(t[j][1] - t[k][1])
    };
    // The triangles on each edge (one or two).
    let mut edges: HashMap<_, Vec<usize>> = HashMap::with_capacity(triangles.len() * 2);
    for (i, t) in triangles.iter().enumerate() {
        for k in 0..3 {
            edges.entry(edge_key(t, k)).or_default().push(i);
        }
    }
    let mut removed = vec![false; triangles.len()];
    let is_outer = |removed: &[bool], i: usize, k: usize| -> bool {
        edges.get(&edge_key(&triangles[i], k)).is_none_or(|on| on.iter().filter(|&&j| !removed[j]).count() <= 1)
    };
    let mut queue: Vec<usize> = (0..triangles.len()).filter(|&i| (0..3).any(|k| is_outer(&removed, i, k))).collect();
    while let Some(i) = queue.pop() {
        if removed[i] {
            continue;
        }
        let t = &triangles[i];
        let longest = (0..3).max_by(|&a, &b| length(t, a).total_cmp(&length(t, b))).unwrap_or(0);
        if !(length(t, longest) > max_edge && is_outer(&removed, i, longest)) {
            continue;
        }
        removed[i] = true;
        for k in 0..3 {
            if let Some(on) = edges.get(&edge_key(t, k)) {
                queue.extend(on.iter().copied().filter(|&j| !removed[j]));
            }
        }
    }
    removed
}

/// The area covered by some points: their Delaunay triangulation peeled with [`peel`].
pub struct Region {
    /// The triangulation of the points.
    triangulation: DelaunayTriangulation<Point2<f64>>,
    /// For each face of the triangulation (by the index of its handle), true if it was peeled or is the outer face.
    outside: Vec<bool>,
}

impl Region {
    /// The region covered by some points, with triangles peeled while their outer edge is longer than `max_edge`.
    /// Points that are not finite are ignored.
    pub fn new(points: &[Coord], max_edge: f64) -> Region {
        let vertices: Vec<Point2<f64>> =
            points.iter().filter(|p| p.x.is_finite() && p.y.is_finite()).map(|p| Point2::new(p.x, p.y)).collect();
        let triangulation = DelaunayTriangulation::<Point2<f64>>::bulk_load_stable(vertices).unwrap_or_default();
        let faces: Vec<_> = triangulation.inner_faces().collect();
        let triangles: Vec<Triangle> =
            faces.iter().map(|face| face.vertices().map(|v| [v.data().x, v.data().y])).collect();
        let removed = peel(&triangles, max_edge);
        let mut outside = vec![true; triangulation.num_all_faces()];
        for (face, gone) in faces.iter().zip(removed) {
            if let Some(slot) = outside.get_mut(face.fix().index()) {
                *slot = gone;
            }
        }
        Region { triangulation, outside }
    }

    /// True if a point is strictly inside a kept triangle.
    pub fn contains(&self, p: Coord) -> bool {
        if !(p.x.is_finite() && p.y.is_finite()) {
            return false;
        }
        match self.triangulation.locate(Point2::new(p.x, p.y)) {
            PositionInTriangulation::OnFace(face) => !self.outside.get(face.index()).copied().unwrap_or(true),
            _ => false,
        }
    }
}

/// The nearest point to `p` on a segment.
pub fn nearest_on_segment(p: Coord, a: Coord, b: Coord) -> Coord {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= 0.0 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length_squared).clamp(0.0, 1.0)
    };
    Coord { x: a.x + t * dx, y: a.y + t * dy }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A dense square with one point far away: the long thin triangles that join the far point to the square are
    /// peeled, the triangles of the square are kept.
    #[test]
    #[allow(clippy::unwrap_used)]
    fn peel_removes_the_bridges() {
        let mut points = Vec::new();
        for i in 0..=10 {
            for j in 0..=10 {
                points.push(Point2::new(f64::from(i), f64::from(j)));
            }
        }
        points.push(Point2::new(5.0, 40.0));
        let triangulation = DelaunayTriangulation::<Point2<f64>>::bulk_load_stable(points).unwrap();
        let triangles: Vec<Triangle> =
            triangulation.inner_faces().map(|face| face.vertices().map(|v| [v.data().x, v.data().y])).collect();
        let removed = peel(&triangles, 5.0);
        for (t, gone) in triangles.iter().zip(&removed) {
            assert_eq!(*gone, t.iter().any(|p| p[1] > 20.0), "{t:?}");
        }
        assert_eq!(removed.iter().filter(|gone| !**gone).count(), 200);
    }

    /// The region of the points of an L does not cover its inner corner.
    #[test]
    fn region_of_an_l_leaves_out_the_corner() {
        let mut points = Vec::new();
        for i in 0..=20 {
            for j in 0..=20 {
                if i <= 5 || j <= 5 {
                    points.push(Coord { x: f64::from(i), y: f64::from(j) });
                }
            }
        }
        let region = Region::new(&points, 2.0);
        assert!(region.contains(Coord { x: 2.5, y: 15.3 }));
        assert!(region.contains(Coord { x: 15.3, y: 2.5 }));
        assert!(!region.contains(Coord { x: 12.3, y: 12.7 }));
        assert!(!region.contains(Coord { x: 30.0, y: 2.5 }));
        assert!(!Region::new(&points, f64::INFINITY).contains(Coord { x: 30.0, y: 2.5 }));
        assert!(Region::new(&points, f64::INFINITY).contains(Coord { x: 10.2, y: 10.3 }));
    }

    #[test]
    fn nearest_on_segment_clamps() {
        let (a, b) = (Coord { x: 0.0, y: 0.0 }, Coord { x: 10.0, y: 0.0 });
        assert_eq!(nearest_on_segment(Coord { x: 3.0, y: 4.0 }, a, b), Coord { x: 3.0, y: 0.0 });
        assert_eq!(nearest_on_segment(Coord { x: -3.0, y: 4.0 }, a, b), a);
    }
}
