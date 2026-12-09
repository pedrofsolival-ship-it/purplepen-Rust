//! `RectangleSymDef`: the definition of a rectangle symbol, with rounded corners and an optional numbered grid.

use super::{CopyToMapContext, SymDef, SymDefBase, SymDefHandle, color_value, map_color};
use crate::render_options::RenderOptions;
use crate::sym_path::SymPath;
use crate::symbol::MapRef;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{Matrix, PointF, RectangleF, SizeF, bounds_of_rotated_rectangle};
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget, TextEffects};
use pp_graphics::graphics_util::{LineStyle, create_solid_pen};
use pp_graphics::sym_color::SymColor;
use std::sync::Arc;

/// The width of the grid lines (`gridWidth`).
const GRID_WIDTH: f32 = 0.15;
/// The font of the cell numbers (`fontName`).
const FONT_NAME: &str = "Arial";

/// The definition of a rectangle symbol (`RectangleSymDef`).
#[derive(Debug)]
pub struct RectangleSymDef {
    /// The common data.
    base: SymDefBase,
    /// The color of the outside and the grid, `None` for none (`lineColor`).
    line_color: Option<Arc<SymColor>>,
    /// The thickness of the outside (`thickness`).
    thickness: f32,
    /// The radius of the corners (`cornerRadius`).
    corner_radius: f32,
    /// The grid flags: 1 grid, 2 numbered cells, 4 numbered from the bottom (`gridFlags`).
    grid_flags: u16,
    /// The nominal width of a cell (`cellWidth`).
    cell_width: f32,
    /// The nominal height of a cell (`cellHeight`).
    cell_height: f32,
    /// The size of the cell numbers (`textSize`).
    text_size: f32,
    /// The number of unnumbered cells, at the end (`unnumberedCells`).
    unnumbered_cells: i32,
    /// The text of the unnumbered cells (`unnumberedText`).
    unnumbered_text: Option<String>,
    /// The pen of the outside (`mainPen`).
    main_pen: GraphicsKey,
    /// The pen of the grid (`gridPen`).
    grid_pen: GraphicsKey,
    /// The font of the cell numbers (`font`).
    font: GraphicsKey,
    /// The brush of the cell numbers (`brush`).
    brush: GraphicsKey,
}

impl RectangleSymDef {
    /// A rectangle definition (`RectangleSymDef(name, symbolId, lineColor, thickness, cornerRadius, gridFlags,
    /// cellWidth, cellHeight, textSize, unnumberedCells, unnumberedText)`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &str,
        symbol_id: &str,
        line_color: Option<Arc<SymColor>>,
        thickness: f32,
        corner_radius: f32,
        grid_flags: u16,
        cell_width: f32,
        cell_height: f32,
        text_size: f32,
        unnumbered_cells: i32,
        unnumbered_text: Option<String>,
    ) -> RectangleSymDef {
        RectangleSymDef {
            base: SymDefBase::new(name, symbol_id),
            line_color,
            thickness,
            corner_radius,
            grid_flags,
            cell_width,
            cell_height,
            text_size,
            unnumbered_cells,
            unnumbered_text,
            main_pen: GraphicsKey::new(),
            grid_pen: GraphicsKey::new(),
            font: GraphicsKey::new(),
            brush: GraphicsKey::new(),
        }
    }

    /// The color (`LineColor`).
    pub fn line_color(&self) -> Option<&Arc<SymColor>> {
        self.line_color.as_ref()
    }

    /// The thickness of the outside (`LineThickness`).
    pub fn line_thickness(&self) -> f32 {
        self.thickness
    }

    /// The grid flags (`GridFlags`).
    pub fn grid_flags(&self) -> u16 {
        self.grid_flags
    }

    /// The nominal width of a cell (`CellWidth`).
    pub fn cell_width(&self) -> f32 {
        self.cell_width
    }

    /// The nominal height of a cell (`CellHeight`).
    pub fn cell_height(&self) -> f32 {
        self.cell_height
    }

    /// The radius of the corners (`CornerRadius`).
    pub fn corner_radius(&self) -> f32 {
        self.corner_radius
    }

    /// The number of unnumbered cells (`UnnumberedCells`).
    pub fn unnumbered_cells(&self) -> i32 {
        self.unnumbered_cells
    }

    /// The text of the unnumbered cells (`UnnnumberedText`).
    pub fn unnumbered_text(&self) -> Option<&str> {
        self.unnumbered_text.as_deref()
    }

    /// The size of the cell numbers (`TextSize`).
    pub fn text_size(&self) -> f32 {
        self.text_size
    }

    /// Creates the pens, font and brush that are not on the target yet (`CreateObjects`). The C# code also reads
    /// the ascent of the font from the text metrics of the map into a field that is never read; that query is
    /// left out (it has no effect: the cell numbers are placed with fixed fractions of the text size).
    fn create_objects(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        let Some(line_color) = &self.line_color else {
            return Ok(());
        };

        if self.thickness > 0.0 && !g.has_pen(self.main_pen)? {
            let style = if self.corner_radius > 0.0 { LineStyle::Rounded } else { LineStyle::Mitered };
            create_solid_pen(g, self.main_pen, color_value(line_color)?, self.thickness, style)?;
        }

        if (self.grid_flags & 1) != 0 && !g.has_pen(self.grid_pen)? {
            create_solid_pen(g, self.grid_pen, color_value(line_color)?, GRID_WIDTH, LineStyle::Beveled)?;
        }

        if (self.grid_flags & 1) != 0 && (self.grid_flags & 2) != 0 {
            if !g.has_font(self.font)? {
                g.create_font(self.font, FONT_NAME, self.text_size, TextEffects::BOLD)?;
            }
            if !g.has_brush(self.brush)? {
                g.create_solid_brush(self.brush, color_value(line_color)?)?;
            }
        }
        Ok(())
    }

    /// Draws one color of the rectangle: the outside, then the grid (`Draw`, `internal` in C#).
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        location: PointF,
        size: SizeF,
        rotation: f32,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if size.width == 0.0 && size.height == 0.0 {
            return Ok(());
        }

        self.create_objects(g)?;

        let is_line_color = self.line_color.as_ref().is_some_and(|c| Arc::ptr_eq(c, color));

        // Draw the outside.
        if is_line_color && self.thickness > 0.0 {
            self.get_path(location, size, rotation).draw(g, self.main_pen)?;
        }

        if (self.grid_flags & 1) != 0 {
            // We have a grid.
            let mut matrix = Matrix::new();
            matrix.translate(location.x, location.y);
            matrix.rotate(rotation);

            g.push_transform(&matrix)?;
            let result = self.draw_grid(g, size, is_line_color, render_opts);
            let popped = g.pop_transform();
            result.and(popped)?;
        }
        Ok(())
    }

    /// Draws the grid lines and the cell numbers, in the color of the rectangle only (`DrawGrid`).
    fn draw_grid(
        &self,
        g: &mut dyn GraphicsTarget,
        size: SizeF,
        is_line_color: bool,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if is_line_color && size.width > 0.0 && size.height > 0.0 {
            let mut cx_cells = f64::from(size.width / self.cell_width).round_ties_even() as i32;
            if cx_cells < 1 {
                cx_cells = 1;
            }
            let mut cy_cells = f64::from(size.height / self.cell_height).round_ties_even() as i32;
            if cy_cells < 1 {
                cy_cells = 1;
            }

            let width = size.width / cx_cells as f32;
            let height = size.height / cy_cells as f32;

            self.draw_grid_lines(g, size, cx_cells, cy_cells, width, height)?;
            if (self.grid_flags & 2) != 0 {
                self.draw_grid_text(g, cx_cells, cy_cells, width, height)?;
            }
        }
        Ok(())
    }

    /// Draws the inner lines of the grid (`DrawGridLines`).
    fn draw_grid_lines(
        &self,
        g: &mut dyn GraphicsTarget,
        size: SizeF,
        cx_cells: i32,
        cy_cells: i32,
        width: f32,
        height: f32,
    ) -> GraphicsResult<()> {
        for x in 1..cx_cells {
            let pt1 = PointF::new(x as f32 * width, 0.0);
            let pt2 = PointF::new(x as f32 * width, size.height);
            g.draw_line(self.grid_pen, pt1, pt2)?;
        }

        for y in 1..cy_cells {
            let pt1 = PointF::new(0.0, y as f32 * height);
            let pt2 = PointF::new(size.width, y as f32 * height);
            g.draw_line(self.grid_pen, pt1, pt2)?;
        }
        Ok(())
    }

    /// Draws the number of each cell, flipped so that the text reads the right way up (`DrawGridText`).
    fn draw_grid_text(
        &self,
        g: &mut dyn GraphicsTarget,
        cx_cells: i32,
        cy_cells: i32,
        width: f32,
        height: f32,
    ) -> GraphicsResult<()> {
        for y in 0..cy_cells {
            for x in 0..cx_cells {
                let cell_num = if (self.grid_flags & 4) != 0 {
                    // number from bottom
                    y * cx_cells + x + 1
                } else {
                    (cy_cells - 1 - y) * cx_cells + x + 1
                };

                let cell_text = if cell_num > cx_cells * cy_cells - self.unnumbered_cells {
                    self.unnumbered_text.clone().unwrap_or_default()
                } else {
                    cell_num.to_string()
                };

                let mut pt = PointF::new(x as f32 * width, (y + 1) as f32 * height);
                pt.y -= self.text_size * 0.17;
                pt.x += self.text_size * 0.28;

                let mut flip_matrix = Matrix::new();
                flip_matrix.translate(pt.x, pt.y);
                flip_matrix.scale(1.0, -1.0); // Reverse Y direction so text is correct way around.
                g.push_transform(&flip_matrix)?;

                let drawn = g.draw_text(&cell_text, self.font, self.brush, PointF::default());

                let popped = g.pop_transform();
                drawn.and(popped)?;
            }
        }
        Ok(())
    }

    /// The path of the outside of the rectangle, with the rounded corners (`GetPath`, `internal` in C#).
    pub fn get_path(&self, location: PointF, size: SizeF, rotation: f32) -> SymPath {
        let mut path = SymPath::create_rounded_rectangle(
            RectangleF::new(location.x, location.y, size.width, size.height),
            self.corner_radius,
        );
        if rotation != 0.0 {
            let mut mat = Matrix::new();
            mat.rotate_at(rotation, location);
            path = path.transform(&mat);
        }
        path
    }

    /// The bounds of the rectangle with half the line thickness, rotated (`CalcBounds`, `internal` in C#).
    pub fn calc_bounds(&self, location: PointF, size: SizeF, rotation: f32) -> RectangleF {
        let mut box_ = RectangleF::new(location.x, location.y, size.width, size.height);
        box_.inflate(self.thickness / 2.0, self.thickness / 2.0);
        if rotation != 0.0 {
            box_ = bounds_of_rotated_rectangle(box_, location, rotation);
        }
        box_
    }
}

impl SymDef for RectangleSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Sets the map and checks the color (`SetMap`).
    fn set_map(&self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        let in_map = new_map.is_some();
        self.base.set_map(new_map)?;
        if in_map {
            // check colors.
            self.base.check_color(self.line_color.as_ref())?;
        }
        Ok(())
    }

    /// Whether the color is the color of the rectangle; never for a special layer (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        if color.is_special_layer() {
            return false;
        }
        self.line_color.as_ref().is_some_and(|c| Arc::ptr_eq(c, color))
    }

    /// A copy with the color of another map (`CopyToMap`).
    fn copy_to_map(&self, map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        let new_symdef = RectangleSymDef::new(
            self.name(),
            self.symbol_id(),
            map_color(map, self.line_color.as_ref()),
            self.thickness,
            self.corner_radius,
            self.grid_flags,
            self.cell_width,
            self.cell_height,
            self.text_size,
            self.unnumbered_cells,
            self.unnumbered_text.clone(),
        );
        Ok(SymDefHandle::Rectangle(Arc::new(new_symdef)))
    }
}
