//! The octree color quantizer of ImageSharp 2.1 (`OctreeQuantizer` without dithering), which the C# code uses to
//! write GIF files (`BitmapIO.CreateEncoder`, decision D27, 2026-11-20).
//!
//! The octree has 8 levels (256 colors); every pixel (its RGB, alpha ignored) is added; the tree is then reduced,
//! the most recently created reducible node of the deepest level first, until it has at most 255 leaves (one
//! palette entry stays free, transparent); each leaf gives a palette color, the average of its pixels (single
//! precision division, truncated). A pixel maps to the leaf it falls in (`Octree.GetPaletteIndex`); the fully
//! transparent black pixel (`default(TPixel)`) maps to the closest palette entry, which is the free transparent
//! entry.

/// `Mask` of the octree: the bit of each level.
const MASK: [u8; 8] = [0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01];

/// A node of the octree (`OctreeNode`), in an arena.
#[derive(Debug, Clone)]
struct Node {
    leaf: bool,
    // 64-bit sums (batch 4.4): a PDF map converted at 600 dpi has tens of millions of pixels, whose sums overflow a
    // 32-bit integer; the C# GIF of `OcadCreation10` and its baseline keep the white of such a map, so the C#
    // quantizer does not wrap them.
    pixel_count: i64,
    red: i64,
    green: i64,
    blue: i64,
    palette_index: usize,
    children: [Option<usize>; 8],
    next_reducible: Option<usize>,
}

/// The octree (`Octree`).
#[derive(Debug)]
struct Octree {
    nodes: Vec<Node>,
    leaves: usize,
    reducible: [Option<usize>; 9],
    max_color_bits: usize,
}

impl Octree {
    /// `new Octree(maxColorBits)`.
    fn new(max_color_bits: usize) -> Octree {
        let mut tree = Octree { nodes: Vec::new(), leaves: 0, reducible: [None; 9], max_color_bits };
        tree.new_node(0);
        tree
    }

    /// `new OctreeNode(level, colorBits, octree)`.
    fn new_node(&mut self, level: usize) -> usize {
        let index = self.nodes.len();
        let leaf = level == self.max_color_bits;
        let next_reducible = if leaf { None } else { self.reducible[level] };
        self.nodes.push(Node {
            leaf,
            pixel_count: 0,
            red: 0,
            green: 0,
            blue: 0,
            palette_index: 0,
            children: [None; 8],
            next_reducible,
        });
        if leaf {
            self.leaves += 1;
        } else {
            self.reducible[level] = Some(index);
        }
        index
    }

    /// `OctreeNode.GetColorIndex`.
    fn color_index(rgb: [u8; 3], level: usize) -> usize {
        let shift = 7 - level;
        let mask = MASK[level];
        (usize::from((rgb[0] & mask) >> shift) << 2)
            | (usize::from((rgb[1] & mask) >> shift) << 1)
            | usize::from((rgb[2] & mask) >> shift)
    }

    /// `Octree.AddColor` (the cache of the previous node gives the same result as a new descent).
    fn add_color(&mut self, rgb: [u8; 3]) {
        let mut node = 0;
        let mut level = 0;
        while !self.nodes[node].leaf {
            let child_index = Octree::color_index(rgb, level);
            node = match self.nodes[node].children[child_index] {
                Some(child) => child,
                None => {
                    let child = self.new_node(level + 1);
                    self.nodes[node].children[child_index] = Some(child);
                    child
                }
            };
            level += 1;
        }
        let n = &mut self.nodes[node];
        n.pixel_count += 1;
        n.red += i64::from(rgb[0]);
        n.green += i64::from(rgb[1]);
        n.blue += i64::from(rgb[2]);
    }

    /// `Octree.Reduce`: merges the children of the most recent reducible node of the deepest level.
    fn reduce(&mut self) {
        let mut index = self.max_color_bits - 1;
        while index > 0 && self.reducible[index].is_none() {
            index -= 1;
        }
        let Some(node) = self.reducible[index] else {
            return;
        };
        self.reducible[index] = self.nodes[node].next_reducible;
        let (mut red, mut green, mut blue, mut count, mut child_nodes) = (0, 0, 0, 0, 0usize);
        for i in 0..8 {
            if let Some(child) = self.nodes[node].children[i].take() {
                let c = &self.nodes[child];
                red += c.red;
                green += c.green;
                blue += c.blue;
                count += c.pixel_count;
                child_nodes += 1;
            }
        }
        let n = &mut self.nodes[node];
        n.red = red;
        n.green = green;
        n.blue = blue;
        n.pixel_count += count;
        n.leaf = true;
        self.leaves -= child_nodes.saturating_sub(1);
    }

    /// `OctreeNode.ConstructPalette`.
    fn construct_palette(&mut self, node: usize, palette: &mut Vec<[u8; 3]>) {
        if self.nodes[node].leaf {
            let n = &self.nodes[node];
            let count = n.pixel_count as f32;
            let channel = |sum: i64| (sum as f32 / count).clamp(0.0, 255.0) as u8;
            palette.push([channel(n.red), channel(n.green), channel(n.blue)]);
            self.nodes[node].palette_index = palette.len() - 1;
        } else {
            for i in 0..8 {
                if let Some(child) = self.nodes[node].children[i] {
                    self.construct_palette(child, palette);
                }
            }
        }
    }

    /// `OctreeNode.GetPaletteIndex`.
    fn palette_index(&self, node: usize, rgb: [u8; 3], level: usize) -> Option<usize> {
        let n = &self.nodes[node];
        if n.leaf {
            return Some(n.palette_index);
        }
        match n.children[Octree::color_index(rgb, level)] {
            Some(child) => self.palette_index(child, rgb, level + 1),
            None => n.children.iter().flatten().find_map(|&child| self.palette_index(child, rgb, level + 1)),
        }
    }
}

/// Quantizes straight RGBA pixels as ImageSharp's `OctreeQuantizer` (256 colors, no dithering): every pixel
/// becomes its palette color, opaque; a fully transparent black pixel stays fully transparent.
pub(crate) fn quantize_octree(rgba: &mut [u8]) {
    let mut tree = Octree::new(8);
    for p in rgba.as_chunks::<4>().0 {
        tree.add_color([p[0], p[1], p[2]]);
    }
    // `Palletize(palette, maxColors = 256)`: at most 255 leaves.
    while tree.leaves > 255 {
        tree.reduce();
    }
    let mut palette = Vec::with_capacity(256);
    tree.construct_palette(0, &mut palette);
    for p in rgba.as_chunks_mut::<4>().0 {
        if *p == [0, 0, 0, 0] {
            continue;
        }
        let index = tree.palette_index(0, [p[0], p[1], p[2]], 0).unwrap_or(0);
        let c = palette.get(index).copied().unwrap_or([0, 0, 0]);
        *p = [c[0], c[1], c[2], 255];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn few_colors_are_kept_exactly() {
        let mut pixels = vec![10, 20, 30, 255, 200, 100, 50, 128, 0, 0, 0, 0, 10, 20, 30, 255];
        quantize_octree(&mut pixels);
        assert_eq!(pixels, vec![10, 20, 30, 255, 200, 100, 50, 255, 0, 0, 0, 0, 10, 20, 30, 255]);
    }

    #[test]
    fn many_colors_reduce_to_255() {
        let mut pixels: Vec<u8> =
            (0..4096u32).flat_map(|i| [(i % 256) as u8, (i / 16) as u8, (i * 7 % 256) as u8, 255]).collect();
        quantize_octree(&mut pixels);
        let colors: std::collections::HashSet<&[u8; 4]> = pixels.as_chunks::<4>().0.iter().collect();
        assert!(colors.len() <= 255, "{} colors", colors.len());
    }
}
