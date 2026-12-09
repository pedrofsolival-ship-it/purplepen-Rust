//! `AreaComboSymDef`: several area and line definitions drawn as one area (for OpenMapper support).

use super::{AreaLikeSymDef, CopyToMapContext, LineLikeSymDef, SymDef, SymDefBase, SymDefHandle};
use crate::render_options::{HighlightOptions, HighlightStyle, RenderOptions};
use crate::sym_path::{SymPathWithHoles, dotnet_max_f32};
use crate::symbol::symbol_helpers;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{PointF, RectangleF};
use pp_graphics::graphics_target::{GraphicsResult, GraphicsTarget};
use pp_graphics::sym_color::SymColor;
use std::sync::Arc;

/// A component of a combination of area definitions: a line definition (drawn along the outside and the holes)
/// or an area definition. The C# array holds any `SymDef` and casts it to one of these two kinds when drawing.
#[derive(Debug, Clone)]
pub enum AreaComboComponent {
    /// A line definition.
    Line(Arc<dyn LineLikeSymDef>),
    /// An area definition.
    Area(Arc<dyn AreaLikeSymDef>),
}

impl AreaComboComponent {
    /// The component as a [`SymDef`].
    fn sym_def(&self) -> &dyn SymDef {
        match self {
            AreaComboComponent::Line(line) => line.as_ref(),
            AreaComboComponent::Area(area) => area.as_ref(),
        }
    }
}

/// A combination of definitions that acts like one area definition (`AreaComboSymDef`).
#[derive(Debug)]
pub struct AreaComboSymDef {
    /// The common data.
    base: SymDefBase,
    /// The components, drawn in order (`components`).
    components: Vec<AreaComboComponent>,
}

impl AreaComboSymDef {
    /// A combination of definitions (`AreaComboSymDef(name, symbolId, components)`).
    pub fn new(name: &str, symbol_id: &str, components: Vec<AreaComboComponent>) -> AreaComboSymDef {
        AreaComboSymDef { base: SymDefBase::new(name, symbol_id), components }
    }

    /// The components (`Components`).
    pub fn components(&self) -> &[AreaComboComponent] {
        &self.components
    }
}

impl SymDef for AreaComboSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Whether a component has the color (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        self.components.iter().any(|c| c.sym_def().has_color(color))
    }

    /// Not implemented, as in C# (`CopyToMap` throws `NotImplementedException`).
    fn copy_to_map(&self, _map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        Err(MapUsageException::new("CopyToMap is not implemented for a combination of area symbols"))
    }
}

impl AreaLikeSymDef for AreaComboSymDef {
    /// The identities of the components (the components of `AreaComboSymDef`).
    fn combo_component_ids(&self) -> Option<Vec<super::SymDefId>> {
        Some(self.components.iter().map(|c| c.sym_def().id()).collect())
    }

    /// The largest highlight thickness of the line components, at least 0 (`BorderHighlightThickness`). The C#
    /// code casts every component to a line definition and fails with a `NullReferenceException` on an area
    /// component; here area components are skipped.
    fn border_highlight_thickness(&self) -> f32 {
        let mut max = 0.0f32;
        for component in &self.components {
            if let AreaComboComponent::Line(line) = component {
                max = dotnet_max_f32(max, line.highlight_thickness());
            }
        }
        max
    }

    /// Whether a line component has dashes (`HasDashes`).
    fn has_dashes(&self) -> bool {
        self.components.iter().any(|c| matches!(c, AreaComboComponent::Line(line) if line.has_dashes()))
    }

    /// The union of the bounds of the components; an empty rectangle for no component (`CalcBounds`).
    fn calc_bounds(&self, path: &SymPathWithHoles) -> RectangleF {
        let mut bounds = RectangleF::default();
        let mut first = true;
        for component in &self.components {
            let component_bounds = match component {
                AreaComboComponent::Line(line) => line.calc_bounds(path.main_path()),
                AreaComboComponent::Area(area) => area.calc_bounds(path),
            };
            bounds = if first { component_bounds } else { RectangleF::union(bounds, component_bounds) };
            first = false;
        }
        bounds
    }

    /// Draws each component in order: a line along the outside and the holes, an area as itself (`Draw`).
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        color: &Arc<SymColor>,
        angle: f32,
        rotation_center: PointF,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        for component in &self.components {
            match component {
                AreaComboComponent::Line(line_sym_def) => {
                    // Draw main part of border.
                    line_sym_def.draw(g, path.main_path(), color, render_opts)?;

                    // Draw the holes.
                    if let Some(holes) = path.holes() {
                        for hole in holes {
                            line_sym_def.draw(g, hole, color, render_opts)?;
                        }
                    }
                }
                AreaComboComponent::Area(area) => {
                    area.draw(g, path, color, angle, rotation_center, render_opts)?;
                }
            }
        }
        Ok(())
    }

    /// Highlights each component in high fidelity, otherwise the area highlight (`DrawHighlight`). As in C#, every
    /// area component is highlighted (the C# flag meant to highlight only one is reset for each component).
    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        if options.style == HighlightStyle::HighFidelity {
            for component in &self.components {
                match component {
                    AreaComboComponent::Line(line_sym_def) => {
                        // Draw main part of border.
                        line_sym_def.draw_highlight(g, path.main_path(), options)?;

                        // Draw the holes.
                        if let Some(holes) = path.holes() {
                            for hole in holes {
                                line_sym_def.draw_highlight(g, hole, options)?;
                            }
                        }
                    }
                    AreaComboComponent::Area(area) => {
                        area.draw_highlight(g, path, options)?;
                    }
                }
            }
            Ok(())
        } else {
            let map = self.base.require_map()?;
            symbol_helpers::draw_area_highlight(g, map.as_ref(), path, options)
        }
    }

    /// The bounding box when the border is thick enough to highlight, otherwise the area highlight bounds
    /// (`HighlightBounds`).
    fn highlight_bounds(
        &self,
        path: &SymPathWithHoles,
        bounding_box: RectangleF,
        options: &HighlightOptions,
    ) -> RectangleF {
        if options.style == HighlightStyle::HighFidelity
            && self.border_highlight_thickness() > symbol_helpers::minimum_line_width(options)
        {
            bounding_box
        } else {
            symbol_helpers::area_highlight_bounds(path, options)
        }
    }
}
