//! The option types of `Map.cs` that the drawing and hit testing of symbols take: `RenderOptions`,
//! `RenderTemplateOption`, `HighlightOptions`, `HighlightStyle` and `MapHitTestOptions`.
//!
//! They are ported here because `Symbol` and `Glyph` (batch 3) need them; `Map` (batch 7) uses them from here.

use pp_graphics::geometry::{PointF, RectangleF};

/// How templates are displayed (`RenderTemplateOption`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RenderTemplateOption {
    /// Only the map.
    #[default]
    MapOnly,
    /// Only the templates.
    TemplatesOnly,
    /// The map and the templates.
    MapAndTemplates,
}

/// Options that control rendering (`RenderOptions`). The C# fields are public fields here too.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RenderOptions {
    /// The minimum size of a feature to render, typically the pixel size (`minResolution`).
    pub min_resolution: f32,
    /// If true, always use bitmap glyphs to render area patterns; if false, use direct drawing and clipping
    /// (`usePatternBitmaps`).
    pub use_pattern_bitmaps: bool,
    /// How templates (OCAD or bitmap) are displayed; applies recursively to OCAD templates
    /// (`renderTemplates`).
    pub render_templates: RenderTemplateOption,
    /// If true, colors with the overprint flag are blended with `BlendMode::Darken`; if false the flag is
    /// ignored (`blendOverprintedColors`).
    pub blend_overprinted_colors: bool,
    /// If `None`, start drawing at the bottom, otherwise after this color (`colorBeginDrawExclusive`).
    pub color_begin_draw_exclusive: Option<i32>,
    /// If `None`, draw to the top, otherwise end after drawing this color (`colorEndDrawInclusive`).
    pub color_end_draw_inclusive: Option<i32>,
    /// Debug option: show the bounds of symbols (`showSymbolBounds`).
    pub show_symbol_bounds: bool,
    /// The zone of the map being drawn in map coordinates, set by `Map.Draw` on its own copy of the options;
    /// lets area patterns and hatching skip the parts of large areas outside it. Empty means no limit
    /// (`drawRect`, `internal` in C#).
    pub draw_rect: RectangleF,
}

/// How a highlight is drawn (`HighlightStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HighlightStyle {
    /// Fully matches normal drawing.
    #[default]
    HighFidelity,
    /// Reduced fidelity, mostly for use with large amounts of multi-select present.
    LowFidelity,
}

/// Options that describe highlighting (`HighlightOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HighlightOptions {
    /// The size of physical pixels (`minResolution`).
    pub min_resolution: f64,
    /// The size of logical pixels (`logicalPixelSize`).
    pub logical_pixel_size: f64,
    /// The origin of pixels, for positioning pixels (`pixelOrigin`).
    pub pixel_origin: PointF,
    /// The highlight style (`style`).
    pub style: HighlightStyle,
}

/// Options of the hit test of a map (`MapHitTestOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapHitTestOptions {
    /// Hit test against the borders of area symbols only (`AreaBordersOnly`).
    pub area_borders_only: bool,
    /// Hit test against area holes also (`AreaIncludeHoles`).
    pub area_include_holes: bool,
    /// Hit test against the interiors of area holes also (`AreaIncludeHoleInteriors`).
    pub area_include_hole_interiors: bool,
}
