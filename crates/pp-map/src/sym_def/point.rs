//! `PointSymDef`: the definition of a point symbol, a glyph drawn at a location.

use super::{
    CopyToMapContext, SymDef, SymDefBase, SymDefHandle, check_glyph, copy_glyph_to_map, glyph_bounds, glyph_radius,
};
use crate::glyph::Glyph;
use crate::render_options::{HighlightOptions, HighlightStyle, RenderOptions};
use crate::symbol::MapRef;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{PointF, RectangleF, bounds_of_rotated_rectangle};
use pp_graphics::graphics_target::{GraphicsResult, GraphicsTarget};
use pp_graphics::sym_color::SymColor;
use std::sync::Arc;

/// The definition of a point symbol (`PointSymDef`).
#[derive(Debug)]
pub struct PointSymDef {
    /// The common data.
    base: SymDefBase,
    /// The glyph drawn at the location (`glyph`).
    glyph: Glyph,
    /// Whether the glyph rotates with the symbol and the map, or keeps its orientation (`allowRotation`).
    allow_rotation: bool,
}

impl PointSymDef {
    /// A point definition (`PointSymDef(name, symbolId, glyph, allowRotation)`); an error for an incomplete glyph.
    pub fn new(
        name: &str,
        symbol_id: &str,
        glyph: Glyph,
        allow_rotation: bool,
    ) -> Result<PointSymDef, MapUsageException> {
        check_glyph(&glyph)?;
        Ok(PointSymDef { base: SymDefBase::new(name, symbol_id), glyph, allow_rotation })
    }

    /// The glyph (`Glyph`).
    pub fn glyph(&self) -> &Glyph {
        &self.glyph
    }

    /// Whether the glyph rotates with the symbol and the map (`AllowRotation`).
    pub fn allow_rotation(&self) -> bool {
        self.allow_rotation
    }

    /// The radius of the glyph (`Radius`).
    pub fn radius(&self) -> f32 {
        glyph_radius(&self.glyph)
    }

    /// Draws the glyph at a point with an angle, one color only (`Draw`, `internal` in C#).
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        pt: PointF,
        angle: f32,
        gaps: Option<&[f32]>,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.glyph.draw(g, pt, angle, None, gaps, color, None, render_opts)
    }

    /// Draws the highlight: a dim bubble around a small glyph in high fidelity, then the glyph in the highlight
    /// color (`DrawHighlight`, `internal` in C#).
    pub fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        location: PointF,
        rotation: f32,
        gaps: Option<&[f32]>,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        if options.style == HighlightStyle::HighFidelity && f64::from(self.radius()) < 4.0 * options.logical_pixel_size
        {
            // Draw bubble.
            let radius = (6.0 * options.logical_pixel_size) as f32;
            let brush = map.get_dim_highlight_brush(g)?;
            g.fill_ellipse(brush, location, radius, radius)?;
        }

        let brush = map.get_highlight_brush(g)?;
        self.glyph.draw_highlight(g, location, rotation, None, gaps, brush)
    }

    /// The bounds of the highlight (`HighlightBounds`, `internal` in C#).
    pub fn highlight_bounds(&self, location: PointF, options: &HighlightOptions) -> RectangleF {
        let mut radius = self.radius();
        if options.style == HighlightStyle::HighFidelity && f64::from(radius) < 4.0 * options.logical_pixel_size {
            // Draw bubble.
            radius = (6.0 * options.logical_pixel_size) as f32;
        }
        RectangleF::new(location.x - radius, location.y - radius, radius * 2.0, radius * 2.0)
    }

    /// The bounds of the glyph at a point and angle, limited to its radius (`CalcBounds`, `internal` in C#).
    pub fn calc_bounds(&self, pt: PointF, angle: f32) -> RectangleF {
        let mut box1 = glyph_bounds(&self.glyph);
        if angle != 0.0 {
            box1 = bounds_of_rotated_rectangle(box1, PointF::default(), angle);
        }
        box1.offset(pt.x, pt.y);

        let radius = self.radius();
        let box2 = RectangleF::new(pt.x - radius, pt.y - radius, radius * 2.0, radius * 2.0);
        RectangleF::intersect(box1, box2)
    }
}

impl SymDef for PointSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Sets the map and checks the colors of the glyph (`SetMap`).
    fn set_map(&self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        let map_id = new_map.as_ref().map(|m| m.map_id());
        self.base.set_map(new_map)?;
        if let Some(map_id) = map_id {
            self.glyph.check_colors(map_id)?;
        }
        Ok(())
    }

    /// Whether the glyph has the color; never for a special layer (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        if color.is_special_layer() {
            return false;
        }
        self.glyph.has_color(color)
    }

    /// Frees the cached objects of the glyph (`FreeGdiObjects`).
    fn free_gdi_objects(&self) {
        self.glyph.free_gdi_objects();
    }

    /// A copy with the glyph colors of another map (`CopyToMap`).
    fn copy_to_map(&self, map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        let new_symdef =
            PointSymDef::new(self.name(), self.symbol_id(), copy_glyph_to_map(&self.glyph, map), self.allow_rotation)?;
        Ok(SymDefHandle::Point(Arc::new(new_symdef)))
    }
}
