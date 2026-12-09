//! Symbol definitions of `MapModel/SymDef.cs` (phase 3, batches 4a and 11b): what a symbol of a map looks like.
//!
//! Ported here (all of the C# file):
//!
//! - the base [`SymDef`] (a trait) with its data [`SymDefBase`];
//! - [`PointSymDef`];
//! - the line-like definitions: the trait [`LineLikeSymDef`], [`LineComboSymDef`] and [`LineSymDef`] (dashes,
//!   double lines, glyphs along lines, shortening and pointy ends);
//! - the area-like definitions: the trait [`AreaLikeSymDef`], [`AreaComboSymDef`] and [`AreaSymDef`] (fill,
//!   hatching, patterns and borders);
//! - [`HoleSymDef`], [`GraphicsSymDef`], [`ImageSymDef`] and [`RectangleSymDef`];
//! - `LineStyle`, which is defined in `pp_graphics::graphics_util` (the graphics crate needs it and cannot
//!   depend on this one) and re-exported here;
//! - the text part (batch 11b, formerly 4b): [`TextSymDef`], [`TextCoord`], [`TextCoordMapper`] and the text
//!   alignment enums (C# lines 2630 to 4358, module `text`), and `ImageSymDef.GetOcadTopAdjustment`.
//!
//! Left out: the `fontAscent` query of `RectangleSymDef.CreateObjects` (the value is never read in C#).
//!
//! Decisions and differences from the C# classes:
//!
//! - the abstract classes are traits ([`SymDef`], [`LineLikeSymDef`], [`AreaLikeSymDef`]); the concrete
//!   classes are structs that hold a [`SymDefBase`]. A reference to a definition of any kind is a
//!   [`SymDefHandle`] (an enum of `Arc`s); everything is `Send + Sync` (decision D13);
//! - colors are `Arc<SymColor>` and are compared by identity (`Arc::ptr_eq`), as the C# reference comparison;
//! - the pens, brushes and fonts that a definition caches on a graphics target (`new object()` keys) are
//!   [`GraphicsKey`]s created with the definition; the per-color pattern brush keys are created on first use
//!   under a lock, as in C#;
//! - the mutable relations of a definition with its map (the map, the symbols, the dependent definitions, the
//!   values computed by `SetMap`) use interior mutability, so that a map can hold definitions in `Arc`s. The
//!   setters (`SetDashInfo`, `AddHatching`, ...) take `&mut self` and still refuse changes once the definition is
//!   in a map (`CheckModifiable`);
//! - the symbols of a definition and its dependent definitions are kept as [`SymbolId`]s and [`SymDefId`]s;
//!   the map (batch 7) resolves them;
//! - `CopyToMap` takes a [`CopyToMapContext`] (the part of the destination map that it uses) and returns the
//!   new definition; the caller adds it to the map (the C# code calls `map.AddSymdef` itself). A color with no
//!   match in the destination map keeps the original color where the C# code would store `null`;
//! - a glyph given to a definition must be complete (`ConstructionComplete` called): the constructors and
//!   setters refuse an incomplete glyph, where the C# code fails later, on first use of its radius or bounds;
//! - drawing that needs the map (`map.MapDistanceMetric`, the highlight pens and brushes, `map.colors`) returns
//!   an error when the definition is not in a map (a `NullReferenceException` in C#).

mod area;
mod area_combo;
mod dashes;
mod line;
mod line_combo;
mod point;
mod rectangle;
mod special;
#[cfg(test)]
mod tests;
mod text;

pub use area::{AreaSymDef, HatchInfo, PatternFillMode, PatternInfo, RotateMode};
pub use area_combo::{AreaComboComponent, AreaComboSymDef};
pub use line::{DashInfo, DoubleLineInfo, GlyphInfo, GlyphLocation, LineSymDef, ShortenInfo, SpacingMethod};
pub use line_combo::LineComboSymDef;
pub use point::PointSymDef;
pub use pp_graphics::graphics_util::LineStyle;
pub use rectangle::RectangleSymDef;
pub use special::{GraphicsSymDef, HoleSymDef, ImageSymDef};
pub(crate) use text::map_face_metrics_or_fallback;
pub use text::{
    FallbackTextFaceMetrics, Framing, FramingStyle, InsertionPointLocation, PARAGRAPH_MARK, PreferredSymbolKind,
    TextBlock, TextCoord, TextCoordMapper, TextFont, TextSymDef, TextSymDefHorizAlignment, TextSymDefVertAlignment,
    Underlining, WrapTextProperties, WrappedText, break_lines, break_unwrapped_lines, get_next_text_segment,
    line_width, next_text_element, utf16_len, width_of_text_segment,
};

use crate::glyph::Glyph;
use crate::render_options::{HighlightOptions, RenderOptions};
use crate::sym_path::{SymPath, SymPathWithHoles};
use crate::symbol::{MapRef, SymbolId};
use crate::toolbox_icon::ToolboxIcon;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_target::{GraphicsError, GraphicsResult, GraphicsTarget};
use pp_graphics::sym_color::SymColor;
use std::fmt::Debug;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

/// The identity of a symbol definition (stands for the object reference of the C# class).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SymDefId(u64);

/// The next definition number.
static NEXT_SYMDEF_ID: AtomicU64 = AtomicU64::new(1);

impl SymDefId {
    /// A new identity, different from every other.
    pub fn new() -> SymDefId {
        SymDefId(NEXT_SYMDEF_ID.fetch_add(1, Ordering::Relaxed))
    }
}

impl Default for SymDefId {
    /// A new identity.
    fn default() -> SymDefId {
        SymDefId::new()
    }
}

/// An `f32` that can be read and written through a shared reference (a value computed by `SetMap`).
#[derive(Debug, Default)]
pub(crate) struct AtomicF32(AtomicU32);

impl AtomicF32 {
    /// The value.
    pub(crate) fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    /// Sets the value.
    pub(crate) fn store(&self, value: f32) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// Locks a mutex, ignoring poisoning (the data is still consistent: every critical section is a single step).
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The data that every symbol definition has (the fields of the C# base class `SymDef`).
#[derive(Debug)]
pub struct SymDefBase {
    /// The name (`Name`).
    name: String,
    /// The symbol number as text, such as "101.0" (`SymbolId`).
    symbol_id: String,
    /// The identity of the definition.
    id: SymDefId,
    /// The containing map (`map`).
    map: RwLock<Option<MapRef>>,
    /// The symbols of the map that use this definition (`symbols`).
    symbols: Mutex<Vec<SymbolId>>,
    /// The definitions that depend on this one, such as area definitions that use it as a border
    /// (`dependentSymdefs`).
    dependent_symdefs: Mutex<Vec<SymDefId>>,
    /// The icon of the symbol in the toolbox, created on first use (`toolboxIcon`).
    toolbox_icon: Mutex<Option<ToolboxIcon>>,
}

impl SymDefBase {
    /// The data of a new definition with a name and a symbol number, in no map (`SymDef(string, string)`).
    pub fn new(name: &str, symbol_id: &str) -> SymDefBase {
        SymDefBase {
            name: name.to_string(),
            symbol_id: symbol_id.to_string(),
            id: SymDefId::new(),
            map: RwLock::new(None),
            symbols: Mutex::new(Vec::new()),
            dependent_symdefs: Mutex::new(Vec::new()),
            toolbox_icon: Mutex::new(None),
        }
    }

    /// The name (`Name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The symbol number as text (`SymbolId`).
    pub fn symbol_id(&self) -> &str {
        &self.symbol_id
    }

    /// The identity of the definition.
    pub fn id(&self) -> SymDefId {
        self.id
    }

    /// The containing map (`ContainingMap`).
    pub fn containing_map(&self) -> Option<MapRef> {
        self.map.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Sets the containing map, or removes it with `None` (`SymDef.SetMap`). An error when the definition is
    /// already in another map.
    pub fn set_map(&self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        let mut map = self.map.write().unwrap_or_else(PoisonError::into_inner);
        if let (Some(old), Some(new)) = (map.as_ref(), new_map.as_ref())
            && !Arc::ptr_eq(old, new)
        {
            return Err(MapUsageException::new("Cannot add SyMDef to a map; it is already part of another map."));
        }
        *map = new_map;
        Ok(())
    }

    /// The symbols that use the definition (`Symbols`), by identity.
    pub fn symbols(&self) -> Vec<SymbolId> {
        lock(&self.symbols).clone()
    }

    /// Adds a symbol of the map that uses the definition (`AddSymbol`, `internal` in C#).
    pub fn add_symbol(&self, symbol: SymbolId) {
        lock(&self.symbols).push(symbol);
    }

    /// Removes a symbol that no longer uses the definition (`RemoveSymbol`, `internal` in C#): the first
    /// occurrence, as `List.Remove`.
    pub fn remove_symbol(&self, symbol: SymbolId) {
        let mut symbols = lock(&self.symbols);
        if let Some(index) = symbols.iter().position(|s| *s == symbol) {
            symbols.remove(index);
        }
    }

    /// The definitions that depend on this one (`DependentSymdefs`), by identity.
    pub fn dependent_symdefs(&self) -> Vec<SymDefId> {
        lock(&self.dependent_symdefs).clone()
    }

    /// Adds a dependent definition (`AddDependentSymdef`, `internal` in C#).
    pub fn add_dependent_symdef(&self, symdef: SymDefId) {
        lock(&self.dependent_symdefs).push(symdef);
    }

    /// Removes a dependent definition, the first occurrence (`RemoveDependentSymdef`, `internal` in C#).
    pub fn remove_dependent_symdef(&self, symdef: SymDefId) {
        let mut symdefs = lock(&self.dependent_symdefs);
        if let Some(index) = symdefs.iter().position(|s| *s == symdef) {
            symdefs.remove(index);
        }
    }

    /// The icon of the symbol in the toolbox, a transparent one when none was set (`ToolboxImage` getter). The
    /// C# getter returns the shared icon object; this returns a copy.
    pub fn toolbox_image(&self) -> ToolboxIcon {
        lock(&self.toolbox_icon).get_or_insert_with(ToolboxIcon::new).clone()
    }

    /// Sets the icon of the symbol in the toolbox (`ToolboxImage` setter); an error once in a map.
    pub fn set_toolbox_image(&self, icon: ToolboxIcon) -> Result<(), MapUsageException> {
        self.check_modifiable()?;
        *lock(&self.toolbox_icon) = Some(icon);
        Ok(())
    }

    /// An error when the definition is in a map (`CheckModifiable`).
    pub fn check_modifiable(&self) -> Result<(), MapUsageException> {
        if self.containing_map().is_some() {
            return Err(MapUsageException::new("Cannot modify a SymDef after it has been added to a map"));
        }
        Ok(())
    }

    /// An error when a color is not in the containing map (`CheckColor`); `None` is accepted.
    pub fn check_color(&self, color: Option<&Arc<SymColor>>) -> Result<(), MapUsageException> {
        if let Some(color) = color {
            let map_id = self.containing_map().map(|m| m.map_id());
            if color.containing_map() != map_id {
                return Err(MapUsageException::new("Color in SymDef is not part of the containing map"));
            }
        }
        Ok(())
    }

    /// The map, or an error for a definition that is not in a map (the C# code dereferences `null`).
    pub(crate) fn require_map(&self) -> GraphicsResult<MapRef> {
        self.containing_map()
            .ok_or_else(|| GraphicsError::InvalidOperation("The symbol definition is not in a map".to_string()))
    }
}

/// The part of the destination map that `CopyToMap` uses.
pub trait CopyToMapContext {
    /// The color of the map that matches a color of another map by OCAD number, name and value, or `None`
    /// (`SymColorFromSymColor`).
    fn sym_color_from_sym_color(&self, other: &Arc<SymColor>) -> Option<Arc<SymColor>>;
    /// The definition of the map with a symbol number, or `None` (`SymdefFromSymbolId`).
    fn symdef_from_symbol_id(&self, symbol_id: &str) -> Option<SymDefHandle>;
}

/// `SymColorFromSymColor` of an optional color (`null` stays `null`).
pub(crate) fn map_color(map: &dyn CopyToMapContext, color: Option<&Arc<SymColor>>) -> Option<Arc<SymColor>> {
    color.and_then(|c| map.sym_color_from_sym_color(c))
}

/// `SymColorFromSymColor` for a color that cannot be `None` (a glyph part, a hatching): the original color when
/// the map has no match (where C# would store `null`); `SetMap` then refuses it as a color of another map.
pub(crate) fn map_color_or_keep(map: &dyn CopyToMapContext, color: &Arc<SymColor>) -> Arc<SymColor> {
    map.sym_color_from_sym_color(color).unwrap_or_else(|| Arc::clone(color))
}

/// `Glyph.CopyToMap` with the colors of the destination map.
pub(crate) fn copy_glyph_to_map(glyph: &Glyph, map: &dyn CopyToMapContext) -> Glyph {
    glyph.copy_to_map(&|c: &Arc<SymColor>| map_color_or_keep(map, c))
}

/// Whether two optional colors are the same object (`==` on `SymColor` references; two nulls are equal).
pub(crate) fn same_color(a: Option<&Arc<SymColor>>, b: Option<&Arc<SymColor>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// The value of a color with the transformation of its map (`ColorValue`), or an error for a color of a special
/// layer (which has no value).
pub(crate) fn color_value(color: &SymColor) -> GraphicsResult<CmykColor> {
    color.transformed_color_value().ok_or_else(|| {
        GraphicsError::InvalidOperation("A color of a special layer has no value for drawing".to_string())
    })
}

/// An error when a glyph is not complete; used where a definition receives a glyph.
pub(crate) fn check_glyph(glyph: &Glyph) -> Result<(), MapUsageException> {
    glyph.check_constructed()
}

/// The radius of a complete glyph (`Glyph.Radius`); definitions only hold complete glyphs.
pub(crate) fn glyph_radius(glyph: &Glyph) -> f32 {
    glyph.radius().unwrap_or(0.0)
}

/// The bounding box of a complete glyph (`Glyph.BoundingBox`); definitions only hold complete glyphs.
pub(crate) fn glyph_bounds(glyph: &Glyph) -> RectangleF {
    glyph.bounding_box().unwrap_or_default()
}

/// Any symbol definition (the abstract class `SymDef`).
pub trait SymDef: Send + Sync + Debug {
    /// The common data.
    fn base(&self) -> &SymDefBase;

    /// The name (`Name`).
    fn name(&self) -> &str {
        self.base().name()
    }

    /// The symbol number as text (`SymbolId`).
    fn symbol_id(&self) -> &str {
        self.base().symbol_id()
    }

    /// The identity of the definition.
    fn id(&self) -> SymDefId {
        self.base().id()
    }

    /// The containing map (`ContainingMap`).
    fn containing_map(&self) -> Option<MapRef> {
        self.base().containing_map()
    }

    /// Sets the containing map (`SetMap`); the definitions check their colors and compute their sizes here.
    fn set_map(&self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base().set_map(new_map)
    }

    /// Whether the definition draws in a color, that is, in the layer being drawn (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool;

    /// The definition this one depends on, such as the border of an area (`DependsOnSymdef`).
    fn depends_on_symdef(&self) -> Option<SymDefHandle> {
        None
    }

    /// Frees cached brushes, pens and fonts; nothing to do (`FreeGdiObjects`).
    fn free_gdi_objects(&self) {}

    /// Whether the symbols must be sorted before drawing (`SortSymbolsForDrawing`).
    fn sort_symbols_for_drawing(&self) -> bool {
        false
    }

    /// A copy of the definition with the colors and definitions of another map (`CopyToMap`); the caller adds
    /// it to that map.
    fn copy_to_map(&self, map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException>;
}

/// A definition of a symbol that is drawn along a path (the abstract class `LineLikeSymDef`).
pub trait LineLikeSymDef: SymDef {
    /// The largest thickness, including glyphs (`MaxThickness`).
    fn max_thickness(&self) -> f32;
    /// The thickness used for hit testing and highlighting (`HighlightThickness`).
    fn highlight_thickness(&self) -> f32;
    /// Whether the line has dashes; used by the OpenMapper import (`HasDashes`, `internal` in C#).
    fn has_dashes(&self) -> bool;
    /// The bounds of the symbol along a path (`CalcBounds`).
    fn calc_bounds(&self, path: &SymPath) -> RectangleF;
    /// Draws one color of the symbol along a path (`Draw`).
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()>;
    /// Draws the highlight of the symbol along a path (`DrawHighlight`).
    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        options: &HighlightOptions,
    ) -> GraphicsResult<()>;
    /// The definition as a [`LineSymDef`], for the cast `(LineSymDef) symdef`; `None` for other kinds.
    fn into_line_sym_def(self: Arc<Self>) -> Option<Arc<LineSymDef>> {
        None
    }
    /// The identities of the components when the definition is a [`LineComboSymDef`], for the export of Open
    /// Orienteering Mapper files (the `is LineComboSymDef` test of `OpenMapperExport`); `None` for other kinds.
    fn combo_component_ids(&self) -> Option<Vec<SymDefId>> {
        None
    }
}

/// A definition of a symbol that fills an area (the abstract class `AreaLikeSymDef`).
pub trait AreaLikeSymDef: SymDef {
    /// The definition as an [`AreaSymDef`], for the cast `(AreaSymDef) symdef`; `None` for other kinds.
    fn into_area_sym_def(self: Arc<Self>) -> Option<Arc<AreaSymDef>> {
        None
    }

    /// The identities of the components when the definition is an [`AreaComboSymDef`], for the export of Open
    /// Orienteering Mapper files (the `is AreaComboSymDef` test of `OpenMapperExport`); `None` for other kinds.
    fn combo_component_ids(&self) -> Option<Vec<SymDefId>> {
        None
    }

    /// The thickness of the border for hit testing, 0 for none (`BorderHighlightThickness`).
    fn border_highlight_thickness(&self) -> f32;
    /// Whether the border has dashes (`HasDashes`, `internal` in C#).
    fn has_dashes(&self) -> bool;
    /// The bounds of the symbol for a path (`CalcBounds`).
    fn calc_bounds(&self, path: &SymPathWithHoles) -> RectangleF;
    /// Draws one color of the symbol (`Draw`); `angle` and `rotation_center` rotate the hatching and patterns.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        color: &Arc<SymColor>,
        angle: f32,
        rotation_center: pp_graphics::geometry::PointF,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()>;
    /// Draws the highlight of the symbol (`DrawHighlight`).
    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        options: &HighlightOptions,
    ) -> GraphicsResult<()>;
    /// The bounds of the highlight (`HighlightBounds`).
    fn highlight_bounds(
        &self,
        path: &SymPathWithHoles,
        bounding_box: RectangleF,
        options: &HighlightOptions,
    ) -> RectangleF;
}

/// A shared reference to a symbol definition of any kind (the `SymDef` reference of C#, with its downcasts).
#[derive(Debug, Clone)]
pub enum SymDefHandle {
    /// A point symbol definition.
    Point(Arc<PointSymDef>),
    /// A line symbol definition ([`LineSymDef`] or [`LineComboSymDef`]).
    Line(Arc<dyn LineLikeSymDef>),
    /// An area symbol definition ([`AreaSymDef`] or [`AreaComboSymDef`]).
    Area(Arc<dyn AreaLikeSymDef>),
    /// A rectangle symbol definition.
    Rectangle(Arc<RectangleSymDef>),
    /// A graphics symbol definition.
    Graphics(Arc<GraphicsSymDef>),
    /// An image or layout symbol definition.
    Image(Arc<ImageSymDef>),
    /// A text symbol definition.
    Text(Arc<TextSymDef>),
    /// The definition of holes (`HoleSymDef.Singleton`).
    Hole,
}

impl SymDefHandle {
    /// The definition as a [`SymDef`].
    pub fn sym_def(&self) -> &dyn SymDef {
        match self {
            SymDefHandle::Point(d) => d.as_ref(),
            SymDefHandle::Line(d) => d.as_ref(),
            SymDefHandle::Area(d) => d.as_ref(),
            SymDefHandle::Rectangle(d) => d.as_ref(),
            SymDefHandle::Graphics(d) => d.as_ref(),
            SymDefHandle::Image(d) => d.as_ref(),
            SymDefHandle::Text(d) => d.as_ref(),
            SymDefHandle::Hole => HoleSymDef::singleton(),
        }
    }

    /// Whether both handles refer to the same definition (reference equality in C#).
    pub fn same_as(&self, other: &SymDefHandle) -> bool {
        self.sym_def().id() == other.sym_def().id()
    }

    /// The name of the kind of definition, for messages.
    pub(crate) fn kind_name(&self) -> &'static str {
        match self {
            SymDefHandle::Point(_) => "point",
            SymDefHandle::Line(_) => "line",
            SymDefHandle::Area(_) => "area",
            SymDefHandle::Rectangle(_) => "rectangle",
            SymDefHandle::Graphics(_) => "graphics",
            SymDefHandle::Image(_) => "image",
            SymDefHandle::Text(_) => "text",
            SymDefHandle::Hole => "hole",
        }
    }

    /// The error for a definition of the wrong kind (`InvalidCastException` in C#).
    pub(crate) fn wrong_kind(&self, wanted: &str) -> MapUsageException {
        MapUsageException::new(format!("A {} symbol definition cannot be used for a {wanted} symbol", self.kind_name()))
    }
}
