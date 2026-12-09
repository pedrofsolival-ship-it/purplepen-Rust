//! The definitions without drawing of their own: `HoleSymDef`, `GraphicsSymDef` and `ImageSymDef`.

use super::{CopyToMapContext, SymDef, SymDefBase, SymDefHandle};
use pp_graphics::errors::MapUsageException;
use pp_graphics::graphics_target::TextEffects;
use pp_graphics::sym_color::{SymColor, SymLayer};
use std::sync::{Arc, LazyLock};

/// The definition of the holes of area symbols; there is a single one (`HoleSymDef`).
#[derive(Debug)]
pub struct HoleSymDef {
    /// The common data.
    base: SymDefBase,
}

/// The single hole definition (`HoleSymDef.Singleton`).
static HOLE_SYMDEF: LazyLock<HoleSymDef> = LazyLock::new(|| HoleSymDef { base: SymDefBase::new("Hole", "hole") });

impl HoleSymDef {
    /// The single hole definition (`Singleton`); a [`SymDefHandle::Hole`] refers to it.
    pub fn singleton() -> &'static HoleSymDef {
        &HOLE_SYMDEF
    }
}

impl SymDef for HoleSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Never (`HasColor`).
    fn has_color(&self, _color: &Arc<SymColor>) -> bool {
        false
    }

    /// The definition itself (`CopyToMap`).
    fn copy_to_map(&self, _map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        Ok(SymDefHandle::Hole)
    }
}

/// The definition of graphics objects, made by a "To Graphics" operation in OCAD: the objects have their own
/// color and shape, so one definition serves them all (`GraphicsSymDef`).
#[derive(Debug)]
pub struct GraphicsSymDef {
    /// The common data.
    base: SymDefBase,
}

impl Default for GraphicsSymDef {
    /// The same as [`GraphicsSymDef::new`].
    fn default() -> GraphicsSymDef {
        GraphicsSymDef::new()
    }
}

impl GraphicsSymDef {
    /// The graphics definition, named "Graphics object" with number "-2" (`GraphicsSymDef()`).
    pub fn new() -> GraphicsSymDef {
        GraphicsSymDef { base: SymDefBase::new("Graphics object", "-2") }
    }
}

impl SymDef for GraphicsSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Every color except those of the special layers: graphics objects can have any color (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        !color.is_special_layer()
    }

    /// A new graphics definition (`CopyToMap`).
    fn copy_to_map(&self, _map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        Ok(SymDefHandle::Graphics(Arc::new(GraphicsSymDef::new())))
    }
}

/// The definition of image objects (imported images, below all colors) or layout objects (above all colors);
/// one definition serves all the objects of its layer (`ImageSymDef`).
#[derive(Debug)]
pub struct ImageSymDef {
    /// The common data.
    base: SymDefBase,
    /// The layer, image or layout (`layer`).
    layer: SymLayer,
}

impl ImageSymDef {
    /// The definition of a special layer (`ImageSymDef(layer)`): "Image object" with number "-3" for the image
    /// layer, otherwise "Layout object" with number "-4".
    pub fn new(layer: SymLayer) -> ImageSymDef {
        debug_assert!(layer != SymLayer::Normal);
        let (name, symbol_id) = if layer == SymLayer::Image { ("Image object", "-3") } else { ("Layout object", "-4") };
        ImageSymDef { base: SymDefBase::new(name, symbol_id), layer }
    }

    /// The layer (`Layer`).
    pub fn layer(&self) -> SymLayer {
        self.layer
    }

    /// The vertical adjustment of the location of an OCAD text of the layout layer, formatted or not
    /// (`GetOcadTopAdjustment`): the metrics of the font come from the map of the definition (the fallback of
    /// [`super::FallbackTextFaceMetrics`] when there are none).
    pub fn get_ocad_top_adjustment(&self, font_name: &str, font_size: f32, formatted: bool) -> f32 {
        let map = self.base.containing_map();
        let m = super::map_face_metrics_or_fallback(map.as_ref(), font_name, font_size, TextEffects::REGULAR);
        if formatted {
            // OCAD adds an extra internal leading (incorrectly).
            m.em_height() - (m.ascent() + m.descent())
        } else {
            m.ascent()
        }
    }
}

impl SymDef for ImageSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// Only the colors of its own layer (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        color.layer() == self.layer
    }

    /// True: image and layout objects keep a sort order (`SortSymbolsForDrawing`).
    fn sort_symbols_for_drawing(&self) -> bool {
        true
    }

    /// A new definition of the same layer (`CopyToMap`).
    fn copy_to_map(&self, _map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        Ok(SymDefHandle::Image(Arc::new(ImageSymDef::new(self.layer))))
    }
}
