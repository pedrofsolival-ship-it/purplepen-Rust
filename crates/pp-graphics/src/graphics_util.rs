//! `GraphicsUtil` of `MapModel/GraphicsUtil.cs`: the pen parameters of the solid line styles.
//!
//! The C# methods call `IGraphicsTarget.CreatePen`; [`solid_pen_parameters`] is the mapping from a
//! [`LineStyle`] to the cap, join and miter limit is returned, and the batch 3 code passes it to the target.
//! `LineStyle` belongs to `SymDef.cs` (batch 4) and is defined here until then.

use crate::cmyk_color::CmykColor;
use crate::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use crate::line_cap::LineCapMode;
use crate::line_join::LineJoinMode;

/// The miter limit of every solid pen (`GraphicsUtil.MITER_LIMIT`).
pub const MITER_LIMIT: f32 = 5.0;

/// How the ends and corners of a line are drawn (`LineStyle` of `SymDef.cs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineStyle {
    /// Round ends and corners.
    #[default]
    Rounded,
    /// Flat ends, mitered corners.
    Mitered,
    /// Flat ends, bevel corners.
    Beveled,
    /// Flat ends, round corners (not used directly for symbols, but for parts of symbols).
    FlatRounded,
}

/// The cap, join and miter limit that `GraphicsUtil.CreateSolidPen` passes to `CreatePen` for a style.
pub fn solid_pen_parameters(style: LineStyle) -> (LineCapMode, LineJoinMode, f32) {
    match style {
        LineStyle::Rounded => (LineCapMode::Round, LineJoinMode::Round, MITER_LIMIT),
        LineStyle::Beveled => (LineCapMode::Flat, LineJoinMode::Bevel, MITER_LIMIT),
        LineStyle::Mitered => (LineCapMode::Flat, LineJoinMode::Miter, MITER_LIMIT),
        LineStyle::FlatRounded => (LineCapMode::Flat, LineJoinMode::Round, MITER_LIMIT),
    }
}

/// Creates a pen of a solid color with the cap, join and miter limit of a style (`GraphicsUtil.CreateSolidPen`
/// with a color).
pub fn create_solid_pen(
    g: &mut dyn GraphicsTarget,
    pen_key: GraphicsKey,
    color: CmykColor,
    thickness: f32,
    style: LineStyle,
) -> GraphicsResult<()> {
    let (caps, join, miter_limit) = solid_pen_parameters(style);
    g.create_pen(pen_key, color, thickness, caps, join, miter_limit)
}

/// Creates a pen from a brush with the cap, join and miter limit of a style (`GraphicsUtil.CreateSolidPen` with a
/// brush key).
pub fn create_solid_pen_brush(
    g: &mut dyn GraphicsTarget,
    pen_key: GraphicsKey,
    brush_key: GraphicsKey,
    thickness: f32,
    style: LineStyle,
) -> GraphicsResult<()> {
    let (caps, join, miter_limit) = solid_pen_parameters(style);
    g.create_pen_brush(pen_key, brush_key, thickness, caps, join, miter_limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All four styles map as in the C# switch.
    #[test]
    fn pen_parameters() {
        assert_eq!(solid_pen_parameters(LineStyle::Rounded), (LineCapMode::Round, LineJoinMode::Round, 5.0));
        assert_eq!(solid_pen_parameters(LineStyle::Beveled), (LineCapMode::Flat, LineJoinMode::Bevel, 5.0));
        assert_eq!(solid_pen_parameters(LineStyle::Mitered), (LineCapMode::Flat, LineJoinMode::Miter, 5.0));
        assert_eq!(solid_pen_parameters(LineStyle::FlatRounded), (LineCapMode::Flat, LineJoinMode::Round, 5.0));
    }
}
