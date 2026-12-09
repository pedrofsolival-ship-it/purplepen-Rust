//! `LineComboSymDef`: several line definitions drawn as one (for OpenMapper support).

use super::{CopyToMapContext, LineLikeSymDef, LineSymDef, SymDef, SymDefBase, SymDefHandle};
use crate::render_options::{HighlightOptions, RenderOptions};
use crate::sym_path::{SymPath, dotnet_max_f32};
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_target::{GraphicsResult, GraphicsTarget};
use pp_graphics::sym_color::SymColor;
use std::sync::Arc;

/// A combination of line definitions that acts like one line definition (`LineComboSymDef`).
#[derive(Debug)]
pub struct LineComboSymDef {
    /// The common data.
    base: SymDefBase,
    /// The line definitions, drawn in order (`components`).
    components: Vec<Arc<LineSymDef>>,
}

impl LineComboSymDef {
    /// A combination of line definitions (`LineComboSymDef(name, symbolId, components)`).
    pub fn new(name: &str, symbol_id: &str, components: Vec<Arc<LineSymDef>>) -> LineComboSymDef {
        LineComboSymDef { base: SymDefBase::new(name, symbol_id), components }
    }

    /// The line definitions (`Components`).
    pub fn components(&self) -> &[Arc<LineSymDef>] {
        &self.components
    }
}

impl SymDef for LineComboSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Whether a component has the color (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        self.components.iter().any(|c| c.has_color(color))
    }

    /// Not implemented, as in C# (`CopyToMap` throws `NotImplementedException`).
    fn copy_to_map(&self, _map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        Err(MapUsageException::new("CopyToMap is not implemented for a combination of line symbols"))
    }
}

impl LineLikeSymDef for LineComboSymDef {
    /// The identities of the components (the components of `LineComboSymDef`).
    fn combo_component_ids(&self) -> Option<Vec<super::SymDefId>> {
        Some(self.components.iter().map(|c| c.id()).collect())
    }

    /// The largest highlight thickness of the components, at least 0 (`HighlightThickness`).
    fn highlight_thickness(&self) -> f32 {
        self.components.iter().fold(0.0, |max, c| dotnet_max_f32(max, c.highlight_thickness()))
    }

    /// The largest thickness of the components, at least 0 (`MaxThickness`).
    fn max_thickness(&self) -> f32 {
        self.components.iter().fold(0.0, |max, c| dotnet_max_f32(max, c.max_thickness()))
    }

    /// Whether a component has dashes (`HasDashes`).
    fn has_dashes(&self) -> bool {
        self.components.iter().any(|c| c.has_dashes())
    }

    /// The union of the bounds of the components; an empty rectangle for no component (`CalcBounds`).
    fn calc_bounds(&self, path: &SymPath) -> RectangleF {
        let mut bounds = RectangleF::default();
        let mut first = true;
        for component in &self.components {
            let component_bounds = component.calc_bounds(path);
            bounds = if first { component_bounds } else { RectangleF::union(bounds, component_bounds) };
            first = false;
        }
        bounds
    }

    /// Draws each component in order (`Draw`).
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        for component in &self.components {
            component.draw(g, path, color, render_opts)?;
        }
        Ok(())
    }

    /// Draws the highlight of each component in order (`DrawHighlight`).
    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        for component in &self.components {
            component.draw_highlight(g, path, options)?;
        }
        Ok(())
    }
}
