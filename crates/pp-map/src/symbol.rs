//! `Symbol` of `MapModel/Symbol.cs`: the objects of a map (instances of symbol definitions), and the
//! `SymbolHelpers` of that file.
//!
//! Ported here: the `Symbol` base ([`Symbol`], [`SymbolBase`]), the area-like, line-like and rect-like bases
//! ([`AreaLikeSymbol`], [`AreaLikeBase`], [`LineLikeSymbol`], [`RectLikeSymbol`]), and the symbols
//! [`PointSymbol`], [`LineSymbol`], [`AreaSymbol`], [`RectangleSymbol`], [`GraphicsAreaSymbol`],
//! [`GraphicsLineSymbol`], [`ImageAreaSymbol`], [`ImageLineSymbol`] and [`HoleSymbol`], and [`symbol_helpers`].
//!
//! The text and bitmap symbols (batch 11b, formerly 4b) are in the submodule `text`, re-exported here:
//! [`LineTextSymbol`], [`TextSymbol`], [`ImageTextSymbol`], [`ImageBitmapSymbol`], the `ITextLikeSymbol` interface
//! ([`TextLikeSymbol`]) and `SymbolHelpers.FindClosestInsertionPoint` ([`find_closest_insertion_point`]).
//!
//! The symbol definitions are those of [`crate::sym_def`] (batch 4a), re-exported here: [`SymDef`],
//! [`PointSymDef`], [`LineLikeSymDef`], [`AreaLikeSymDef`], [`RectangleSymDef`], [`GraphicsSymDef`],
//! [`ImageSymDef`] and [`SymDefHandle`] (the shared reference to a definition of any kind, the C# `SymDef`
//! reference with its downcasts); `HoleSymDef.Singleton` is [`SymDefHandle::Hole`].
//!
//! Placeholder that a later batch replaces, so that this file compiles without `Map.cs` (batch 7):
//!
//! - [`MapContext`] is the part of `Map` that the symbols and the definitions use: `TransformColor`, the
//!   identity of the map, the highlight color, pens and brushes (`GetHighlightPen` and its siblings), the
//!   distance metric and the colors. A symbol holds it as [`MapRef`] (`Arc`); batch 7 should give the symbols a
//!   small context object rather than the whole map, to avoid a reference cycle.
//!
//! Differences from the C# classes:
//!
//! - the abstract class hierarchy is the trait [`Symbol`] with a [`SymbolBase`] (map, bounding box, identity)
//!   inside each symbol; the intermediate classes are the traits [`AreaLikeSymbol`], [`LineLikeSymbol`] and
//!   [`RectLikeSymbol`];
//! - the identity of a symbol (reference equality in C#) is its [`SymbolId`]; a symbol is its own pen or brush
//!   key on a graphics target (`this`) through the [`KeyCell`] of its base;
//! - the `lock (this)` of the area-like symbols is exclusive access (`&mut self`); a hole is owned by its area
//!   symbol, and refers to it by [`SymbolId`];
//! - `HitTest` returns a [`HitTestResult`] instead of the `out` parameters;
//! - an invalid downcast of a definition (`(AreaSymDef)newSymdef`) is a `MapUsageException`.

use crate::render_options::{HighlightOptions, MapHitTestOptions, RenderOptions};
use crate::sym_path::{DistanceMetric, SymPath, SymPathWithHoles, bizzarro_distance, euclid_distance};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{Matrix, PointF, RectangleF, SizeF, transform_angle, transform_distance, transform_point};
use pp_graphics::graphics_target::{GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget, KeyCell, TextMetrics};
use pp_graphics::graphics_util::MITER_LIMIT;
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::{MapId, SymColor};
use std::fmt::Debug;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

mod text;

pub use text::{
    ImageBitmapSymbol, ImageTextSymbol, LineTextSymbol, TextLikeSymbol, TextSymbol, find_closest_insertion_point,
};

/// The identity of a symbol (stands for the object reference of the C# class).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SymbolId(u64);

/// The next symbol number.
static NEXT_SYMBOL_ID: AtomicU64 = AtomicU64::new(1);

impl SymbolId {
    /// A new identity, different from every other.
    pub fn new() -> SymbolId {
        SymbolId(NEXT_SYMBOL_ID.fetch_add(1, Ordering::Relaxed))
    }
}

impl Default for SymbolId {
    /// A new identity.
    fn default() -> SymbolId {
        SymbolId::new()
    }
}

/// The order in which symbols are returned by a hit test; the value is the percentage bonus of the hit
/// distance (`Map.SymbolHitOrder`, `internal` in C#).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SymbolHitOrder {
    /// A point symbol, 80.
    Point = 80,
    /// A line symbol, 60.
    Line = 60,
    /// A text symbol, 20.
    Text = 20,
    /// A bitmap symbol, 15.
    Bitmap = 15,
    /// An area symbol, 10.
    Area = 10,
    /// The hole of an area symbol, 0.
    AreaHole = 0,
}

/// The result of a hit test of a symbol (the return value and `out` parameters of `HitTest`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitTestResult {
    /// Whether the point is within the distance of the symbol.
    pub hit: bool,
    /// The actual distance (`f32::MAX` when there is no hit, except for hits that give 0).
    pub actual_distance: f32,
    /// The index of the hole that was hit, -1 for none.
    pub hole_index: i32,
}

impl HitTestResult {
    /// A hit test that found nothing.
    pub const MISS: HitTestResult = HitTestResult { hit: false, actual_distance: f32::MAX, hole_index: -1 };
}

/// The services of `Map` that the symbols use (placeholder for batch 7).
pub trait MapContext: Send + Sync + Debug {
    /// Transforms a color by the color matrix of the map (`TransformColor`).
    fn transform_color(&self, color: CmykColor) -> CmykColor;
    /// A cached pen for highlighting with a width (`GetHighlightPen`).
    fn get_highlight_pen(
        &self,
        g: &mut dyn GraphicsTarget,
        width: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> GraphicsResult<GraphicsKey>;
    /// A cached pen for highlighting holes with a width (`GetHoleHighlightPen`).
    fn get_hole_highlight_pen(&self, g: &mut dyn GraphicsTarget, width: f32) -> GraphicsResult<GraphicsKey>;
    /// The brush for the dim highlight of areas (`GetDimHighlightBrush`).
    fn get_dim_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey>;
    /// The brush for the dim highlight of holes (`GetDimHoleHighlightBrush`).
    fn get_dim_hole_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey>;
    /// The identity of the map, which its colors record (`SymColor.ContainingMap`).
    fn map_id(&self) -> MapId;
    /// The highlight color (`HighlightColor`, a constant red in C#).
    fn highlight_color(&self) -> CmykColor {
        CmykColor::from_rgba(1.0, 0.0, 0.0, 1.0)
    }
    /// The brush in the highlight color (`GetHighlightBrush`).
    fn get_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey>;
    /// Whether distances along lines use the Euclidean metric instead of the OCAD one (`UseEuclideanMetric`).
    fn use_euclidean_metric(&self) -> bool;
    /// The distance metric along lines (`MapDistanceMetric`).
    fn map_distance_metric(&self) -> DistanceMetric {
        if self.use_euclidean_metric() { euclid_distance } else { bizzarro_distance }
    }
    /// The colors of the map, in drawing order (`colors`).
    fn colors(&self) -> Vec<Arc<SymColor>>;
    /// The source of text metrics of the map (`TextMetricsProvider`); `None` by default (a context with no
    /// metrics: the text definitions then use [`crate::sym_def::FallbackTextFaceMetrics`]).
    fn text_metrics(&self) -> Option<Arc<dyn TextMetrics>> {
        None
    }
}

/// A shared reference to the map that contains a symbol.
pub type MapRef = Arc<dyn MapContext>;

/// The placeholder traits of batch 3 are replaced by the definitions of [`crate::sym_def`] (batch 4a); they are
/// re-exported here so that `symbol::SymDefHandle` and the definition types keep working.
pub use crate::sym_def::{
    AreaLikeSymDef, GraphicsSymDef, ImageSymDef, LineLikeSymDef, PointSymDef, RectangleSymDef, SymDef, SymDefHandle,
};

/// The data that every symbol has (the fields of the C# base class `Symbol`): the containing map, the bounding
/// box and the identity.
#[derive(Debug)]
pub struct SymbolBase {
    /// The identity of the symbol.
    id: SymbolId,
    /// The identity of the symbol as a key of a graphics target (`this` as a pen or brush key).
    key: KeyCell,
    /// The containing map.
    map: Option<MapRef>,
    /// A box guaranteed to bound the symbol; may be bigger than needed.
    bounding_box: RectangleF,
}

impl SymbolBase {
    /// A base with a new identity, in no map, with the given bounding box.
    pub fn new(bounding_box: RectangleF) -> SymbolBase {
        SymbolBase { id: SymbolId::new(), key: KeyCell::default(), map: None, bounding_box }
    }

    /// The identity of the symbol.
    pub fn id(&self) -> SymbolId {
        self.id
    }

    /// The key of the symbol as an object of a graphics target.
    pub fn key(&self) -> GraphicsKey {
        self.key.key()
    }

    /// The containing map (`ContainingMap`).
    pub fn containing_map(&self) -> Option<&MapRef> {
        self.map.as_ref()
    }

    /// Sets the containing map, or removes it with `None` (`SetMap`, `internal` in C#). An error when the symbol
    /// is in another map.
    pub fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        if let (Some(old), Some(new)) = (&self.map, &new_map)
            && !Arc::ptr_eq(old, new)
        {
            return Err(MapUsageException::new("Cannot add symbol to a map; it is already part of another map."));
        }
        self.map = new_map;
        Ok(())
    }

    /// An error when the symbol is in a map (`CheckModifiable`).
    pub fn check_modifiable(&self) -> Result<(), MapUsageException> {
        if self.map.is_some() {
            return Err(MapUsageException::new("Cannot modify a symbol after it has been added to a map"));
        }
        Ok(())
    }

    /// The bounding box (`BoundingBox`).
    pub fn bounding_box(&self) -> RectangleF {
        self.bounding_box
    }

    /// Sets the bounding box.
    pub fn set_bounding_box(&mut self, bounding_box: RectangleF) {
        self.bounding_box = bounding_box;
    }

    /// The map, or an error for a symbol that is not in a map (the C# code dereferences `null`).
    fn require_map(&self) -> GraphicsResult<&MapRef> {
        self.map.as_ref().ok_or_else(|| GraphicsError::InvalidOperation("The symbol is not in a map".to_string()))
    }
}

/// An object of a map (`Symbol`).
pub trait Symbol: Send + Sync + Debug {
    /// The identity of the symbol.
    fn id(&self) -> SymbolId;

    /// The definition of the symbol (`Definition`).
    fn definition(&self) -> SymDefHandle;

    /// The containing map (`ContainingMap`).
    fn containing_map(&self) -> Option<&MapRef>;

    /// Sets the containing map (`SetMap`, `internal` in C#). An error when the symbol is in another map.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException>;

    /// A box guaranteed to bound the symbol; may be bigger than needed (`BoundingBox`).
    fn bounding_box(&self) -> RectangleF;

    /// A copy of the symbol that is not in a map, with possibly another definition and transformed
    /// (`CloneDetached(SymDef, Matrix)`). `None` keeps the definition.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException>;

    /// Whether the point is within the distance of the symbol, accurately (`HitTest`).
    fn hit_test(&self, point_test: PointF, distance_test: f32, options: &MapHitTestOptions) -> HitTestResult;

    /// Whether the symbol might draw somewhere within the rectangle. False must be accurate; true can be
    /// inaccurate (`MayIntersectRect`).
    fn may_intersect_rect(&self, rect: RectangleF) -> bool;

    /// Draws one color of the symbol, if it uses the color (`Draw`).
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()>;

    /// Draws the highlight of the symbol (`DrawHighlight`).
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()>;

    /// The bounding box of the highlight that `draw_highlight` draws (`HighlightBounds`).
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF;

    /// The order of the symbol in hit testing (`HitOrder`, `internal` in C#).
    fn hit_order(&self) -> SymbolHitOrder;

    /// Whether the symbol is visible at all (`IsVisible`).
    fn is_visible(&self) -> bool {
        true
    }

    /// The sort order of the symbols of a sortable definition (`SortOrder`).
    fn sort_order(&self) -> i32 {
        0
    }

    /// The symbol as an area-like symbol, `None` for the others (`symbol as AreaLikeSymbol`).
    fn as_area_like(&self) -> Option<&dyn AreaLikeSymbol> {
        None
    }

    /// The symbol as an area-like symbol, mutable.
    fn as_area_like_mut(&mut self) -> Option<&mut dyn AreaLikeSymbol> {
        None
    }

    /// The symbol as a symbol that defines its own color, `None` for the others (`symbol as IGraphicsSymbol`).
    fn as_graphics_symbol(&self) -> Option<&dyn GraphicsSymbol> {
        None
    }

    /// The symbol as [`std::any::Any`], to test its concrete type as the C# code does with `symbol is TextSymbol`
    /// or `symbol as RectangleSymbol`; `None` for the types that do not offer it (only [`RectangleSymbol`] and the
    /// text placeholders do). Read only: used by the rendering test harness of `pp-skia`.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }

    /// The symbol as a text-like symbol, `None` for the others (`symbol as ITextLikeSymbol`).
    fn as_text_like(&self) -> Option<&dyn TextLikeSymbol> {
        None
    }

    /// For a hole, takes it out of this object (the object keeps a copy of the path); `None` for the other
    /// symbols. `Map::add_symbol` uses it to move a hole into its area symbol.
    fn take_hole(&mut self) -> Option<HoleSymbol> {
        None
    }

    /// A detached copy with the same definition and no transformation (`CloneDetached()`).
    fn clone_detached_same(&self) -> Result<Box<dyn Symbol>, MapUsageException> {
        self.clone_detached(None, &Matrix::new())
    }

    /// A detached copy with another definition (`CloneDetached(SymDef)`).
    fn clone_detached_with_def(&self, new_symdef: &SymDefHandle) -> Result<Box<dyn Symbol>, MapUsageException> {
        self.clone_detached(Some(new_symdef), &Matrix::new())
    }

    /// A detached copy transformed by a matrix (`CloneDetached(Matrix)`).
    fn clone_detached_with_transform(&self, transform: &Matrix) -> Result<Box<dyn Symbol>, MapUsageException> {
        self.clone_detached(None, transform)
    }
}

/// A symbol that is like a line (`LineLikeSymbol`).
pub trait LineLikeSymbol: Symbol {
    /// The path (`Path`).
    fn path(&self) -> &SymPath;

    /// A detached copy with another path (`CloneDetached(SymPath)`).
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn LineLikeSymbol>;
}

/// A symbol that is like a rectangle (`RectLikeSymbol`).
pub trait RectLikeSymbol: Symbol {
    /// The 5-point rectangle path, as created by `SymPath::create_rectangle_path` (`Path`).
    fn path(&self) -> SymPath;

    /// Whether the symbol can rotate (`CanRotate`).
    fn can_rotate(&self) -> bool;

    /// A detached copy with another rectangle path (`CloneDetached(SymPath)`).
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn RectLikeSymbol>;
}

/// The part of the area-like symbols that is the same for all of them (the fields of `AreaLikeSymbol`): the main
/// path and the holes.
#[derive(Debug)]
pub struct AreaLikeBase {
    /// The outer path.
    main_path: SymPath,
    /// The holes, `None` for none.
    holes: Option<Vec<HoleSymbol>>,
}

impl AreaLikeBase {
    /// The base of the area symbol with the given identity, with a hole symbol for each hole of the path.
    pub fn new(owner: SymbolId, path: &SymPathWithHoles) -> AreaLikeBase {
        let holes = match path.holes() {
            Some(h) if !h.is_empty() => Some(h.iter().map(|p| HoleSymbol::with_owner(owner, p.clone())).collect()),
            _ => None,
        };
        AreaLikeBase { main_path: path.main_path().clone(), holes }
    }

    /// The path of the area with its holes (`Path`).
    pub fn path(&self) -> SymPathWithHoles {
        match &self.holes {
            None => SymPathWithHoles::new(self.main_path.clone(), None),
            Some(holes) => SymPathWithHoles::new(
                self.main_path.clone(),
                Some(holes.iter().map(|h| h.hole_path().clone()).collect()),
            ),
        }
    }

    /// Sets the map of the holes (the second half of `SetMap` of `AreaLikeSymbol`).
    pub fn set_holes_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        if let Some(holes) = &mut self.holes {
            for hole in holes {
                hole.set_map(new_map.clone())?;
            }
        }
        Ok(())
    }

    /// The main path.
    pub fn main_path(&self) -> &SymPath {
        &self.main_path
    }
}

/// A symbol that is like an area (`AreaLikeSymbol`). The area-like symbols have holes; a hole is a symbol too.
pub trait AreaLikeSymbol: Symbol {
    /// The shared part of the area-like symbols.
    fn area_base(&self) -> &AreaLikeBase;

    /// The shared part, mutable.
    fn area_base_mut(&mut self) -> &mut AreaLikeBase;

    /// Called after the holes changed, to update the bounding box (`HolesChanged`).
    fn holes_changed(&mut self);

    /// A detached copy with another path (`CloneDetached(SymPathWithHoles)`).
    fn clone_detached_with_path(&self, new_path: &SymPathWithHoles) -> Box<dyn AreaLikeSymbol>;

    /// The path of the area with its holes (`Path`).
    fn path(&self) -> SymPathWithHoles {
        self.area_base().path()
    }

    /// Whether the hole is one of the holes of this symbol (`IsAttached`).
    fn is_attached(&self, hole: SymbolId) -> bool {
        self.area_base().holes.as_ref().is_some_and(|holes| holes.iter().any(|h| h.id() == hole))
    }

    /// The number of holes (`HoleCount`).
    fn hole_count(&self) -> usize {
        self.area_base().holes.as_ref().map_or(0, Vec::len)
    }

    /// A hole by index, `None` when out of range (`GetHole`).
    fn get_hole(&self, index: usize) -> Option<&HoleSymbol> {
        self.area_base().holes.as_ref().and_then(|holes| holes.get(index))
    }

    /// Adds a hole (`AddHole`, `internal` in C#).
    fn add_hole(&mut self, hole: HoleSymbol) {
        debug_assert!(hole.symbol_with_hole() == self.id());
        self.area_base_mut().holes.get_or_insert_with(Vec::new).push(hole);
        self.holes_changed();
    }

    /// Removes a hole by identity and returns it (`RemoveHole`, `internal` in C#).
    fn remove_hole(&mut self, hole: SymbolId) -> Option<HoleSymbol> {
        let holes = self.area_base_mut().holes.as_mut()?;
        let index = holes.iter().position(|h| h.id() == hole)?;
        let removed = holes.remove(index);
        self.holes_changed();
        Some(removed)
    }
}

/// Symbols that define their own color (`IGraphicsSymbol`).
pub trait GraphicsSymbol {
    /// Whether the symbol uses the color (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool;
}

/// The error for a symbol drawn without a map.
fn no_map() -> GraphicsError {
    GraphicsError::InvalidOperation("The symbol is not in a map".to_string())
}

/// A point symbol (`PointSymbol`).
#[derive(Debug)]
pub struct PointSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<PointSymDef>,
    /// The location.
    location: PointF,
    /// The angle in degrees that the symbol is rotated.
    rotation: f32,
    /// The sorted start/end angles of gaps in circles, `None` for none.
    gaps: Option<Vec<f32>>,
}

impl PointSymbol {
    /// A point symbol (`new PointSymbol(def, location, angle, gaps)`).
    pub fn new(def: Arc<PointSymDef>, location: PointF, angle: f32, gaps: Option<Vec<f32>>) -> PointSymbol {
        let bounds = def.calc_bounds(location, angle);
        PointSymbol { base: SymbolBase::new(bounds), def, location, rotation: angle, gaps }
    }

    /// The location (`Location`).
    pub fn location(&self) -> PointF {
        self.location
    }

    /// The rotation in degrees (`Rotation`).
    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    /// The gaps in circles (`Gaps`).
    pub fn gaps(&self) -> Option<&[f32]> {
        self.gaps.as_deref()
    }
}

impl Symbol for PointSymbol {
    /// The symbol itself, for the exporters (`symbol as PointSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The point definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Point(Arc::clone(&self.def))
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy at the transformed location; the rotation is transformed when the definition allows rotation.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Point(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("point")),
        };
        let mut new_rotation = self.rotation;
        if self.def.allow_rotation() {
            new_rotation = transform_angle(self.rotation, transform);
        }
        Ok(Box::new(PointSymbol::new(def, transform_point(self.location, transform), new_rotation, self.gaps.clone())))
    }

    /// Hit tests the glyph relative to the symbol; a glyph that is not constructed gives no hit.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let mut glyph_relative_point = PointF::new(point_test.x - self.location.x, point_test.y - self.location.y);

        if self.rotation != 0.0 {
            let mut transform = Matrix::new();
            transform.rotate_at(-self.rotation, PointF::new(0.0, 0.0));
            glyph_relative_point = transform_point(glyph_relative_point, &transform);
        }

        let (hit, actual_distance) =
            self.def.glyph().hit_test(glyph_relative_point, distance_test).unwrap_or((false, f32::MAX));
        HitTestResult { hit, actual_distance, hole_index: -1 }
    }

    /// Always true (a TODO in the C# code).
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws the color with the definition.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.def.draw(g, self.location, self.rotation, self.gaps.as_deref(), color, render_opts)
    }

    /// Draws the highlight with the definition.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        self.def.draw_highlight(g, self.location, self.rotation, self.gaps.as_deref(), options)
    }

    /// The highlight bounds of the definition.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        self.def.highlight_bounds(self.location, options)
    }

    /// `Point`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Point
    }
}

/// A line symbol (`LineSymbol`).
#[derive(Debug)]
pub struct LineSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<dyn LineLikeSymDef>,
    /// The path.
    path: SymPath,
}

impl LineSymbol {
    /// A line symbol (`new LineSymbol(def, path)`).
    pub fn new(def: Arc<dyn LineLikeSymDef>, path: SymPath) -> LineSymbol {
        path.check_constructed();
        let bounds = def.calc_bounds(&path);
        LineSymbol { base: SymbolBase::new(bounds), def, path }
    }
}

impl Symbol for LineSymbol {
    /// The symbol itself, for the exporters (`symbol as LineSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The line definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Line(Arc::clone(&self.def))
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed path.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Line(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("line")),
        };
        Ok(Box::new(LineSymbol::new(def, self.path.transform(transform))))
    }

    /// Hit tests the line with the highlight thickness.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance) =
            symbol_helpers::hit_test_line(&self.path, self.def.highlight_thickness(), point_test, distance_test);
        HitTestResult { hit, actual_distance, hole_index: -1 }
    }

    /// Tests the path inflated by the maximum thickness.
    fn may_intersect_rect(&self, rect: RectangleF) -> bool {
        symbol_helpers::line_may_intersect_rect(&self.path, self.def.max_thickness(), rect)
    }

    /// Draws the color with the definition.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.def.draw(g, &self.path, color, render_opts)
    }

    /// Draws the highlight with the definition.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        self.def.draw_highlight(g, &self.path, options)
    }

    /// The path box for a low fidelity or thin line, else the bounding box.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        if options.style == crate::render_options::HighlightStyle::LowFidelity
            || self.def.highlight_thickness() < symbol_helpers::minimum_line_width(options)
        {
            symbol_helpers::line_highlight_bounds(&self.path, self.def.highlight_thickness(), options)
        } else {
            self.base.bounding_box()
        }
    }

    /// `Line`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Line
    }
}

impl LineLikeSymbol for LineSymbol {
    /// The path.
    fn path(&self) -> &SymPath {
        &self.path
    }

    /// A copy with another path.
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn LineLikeSymbol> {
        Box::new(LineSymbol::new(Arc::clone(&self.def), new_path.clone()))
    }
}

/// An area symbol (`AreaSymbol`).
#[derive(Debug)]
pub struct AreaSymbol {
    /// The common data.
    base: SymbolBase,
    /// The area-like data.
    area: AreaLikeBase,
    /// The definition.
    def: Arc<dyn AreaLikeSymDef>,
    /// The angle of the pattern.
    angle: f32,
    /// The center of the rotation of the pattern.
    rotation_center: PointF,
}

impl AreaSymbol {
    /// An area symbol (`new AreaSymbol(def, path, angle, rotationCenter)`).
    pub fn new(
        def: Arc<dyn AreaLikeSymDef>,
        path: SymPathWithHoles,
        angle: f32,
        rotation_center: PointF,
    ) -> AreaSymbol {
        let bounds = def.calc_bounds(&path);
        let base = SymbolBase::new(bounds);
        let area = AreaLikeBase::new(base.id(), &path);
        AreaSymbol { base, area, def, angle, rotation_center }
    }

    /// The angle of the pattern (`Angle`).
    pub fn angle(&self) -> f32 {
        self.angle
    }

    /// The center of rotation of the pattern (`RotationCenter`).
    pub fn rotation_center(&self) -> PointF {
        self.rotation_center
    }
}

impl Symbol for AreaSymbol {
    /// The symbol itself, for the exporters (`symbol as AreaSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The symbol as an area-like symbol.
    fn as_area_like(&self) -> Option<&dyn AreaLikeSymbol> {
        Some(self)
    }

    /// The symbol as an area-like symbol, mutable.
    fn as_area_like_mut(&mut self) -> Option<&mut dyn AreaLikeSymbol> {
        Some(self)
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The area definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Area(Arc::clone(&self.def))
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map, and the map of the holes.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map.clone())?;
        if let Some(holes) = &mut self.area.holes {
            for hole in holes {
                hole.set_map(new_map.clone())?;
            }
        }
        Ok(())
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed path; the pattern angle is not transformed.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Area(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("area")),
        };
        Ok(Box::new(AreaSymbol::new(def, self.path().transform(transform), self.angle, self.rotation_center)))
    }

    /// Hit tests the area, and its border when the definition has a border thickness.
    fn hit_test(&self, point_test: PointF, distance_test: f32, options: &MapHitTestOptions) -> HitTestResult {
        let path = self.path();
        let (hit_area, mut actual_distance, hole_index) =
            symbol_helpers::hit_test_area(&path, point_test, distance_test, options);
        let border_highlight_thickness = self.def.border_highlight_thickness();

        if border_highlight_thickness != 0.0 {
            // Hit test on the border also.
            let (hit_border, border_distance) =
                symbol_helpers::hit_test_line(path.main_path(), border_highlight_thickness, point_test, distance_test);
            if hit_border && !hit_area {
                return HitTestResult { hit: true, actual_distance: border_distance, hole_index };
            } else if hit_area && !hit_border {
                return HitTestResult { hit: true, actual_distance, hole_index };
            }
            actual_distance = actual_distance.min(border_distance);
            HitTestResult { hit: hit_area || hit_border, actual_distance, hole_index }
        } else {
            HitTestResult { hit: hit_area, actual_distance, hole_index }
        }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws the color with the definition.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.def.draw(g, &self.path(), color, self.angle, self.rotation_center, render_opts)
    }

    /// Draws the highlight with the definition.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        self.def.draw_highlight(g, &self.path(), options)
    }

    /// The highlight bounds of the definition.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        self.def.highlight_bounds(&self.path(), self.base.bounding_box(), options)
    }

    /// `Area`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Area
    }
}

impl AreaLikeSymbol for AreaSymbol {
    /// The area-like data.
    fn area_base(&self) -> &AreaLikeBase {
        &self.area
    }

    /// The area-like data, mutable.
    fn area_base_mut(&mut self) -> &mut AreaLikeBase {
        &mut self.area
    }

    /// Recomputes the bounds with the definition.
    fn holes_changed(&mut self) {
        let bounds = self.def.calc_bounds(&self.area.path());
        self.base.set_bounding_box(bounds);
    }

    /// A copy with another path.
    fn clone_detached_with_path(&self, new_path: &SymPathWithHoles) -> Box<dyn AreaLikeSymbol> {
        Box::new(AreaSymbol::new(Arc::clone(&self.def), new_path.clone(), self.angle, self.rotation_center))
    }
}

/// A rectangle symbol (`RectangleSymbol`).
#[derive(Debug)]
pub struct RectangleSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<RectangleSymDef>,
    /// The location.
    location: PointF,
    /// The size.
    size: SizeF,
    /// The rotation in degrees.
    rotation: f32,
    /// The path of the outside, including the corner rounding.
    path: SymPath,
}

impl RectangleSymbol {
    /// A rectangle symbol (`new RectangleSymbol(def, location, size, rotation)`).
    pub fn new(def: Arc<RectangleSymDef>, location: PointF, size: SizeF, rotation: f32) -> RectangleSymbol {
        let bounds = def.calc_bounds(location, size, rotation);
        let path = def.get_path(location, size, rotation);
        RectangleSymbol { base: SymbolBase::new(bounds), def, location, size, rotation, path }
    }

    /// The location (`Location`).
    pub fn location(&self) -> PointF {
        self.location
    }

    /// The size (`Size`).
    pub fn size(&self) -> SizeF {
        self.size
    }

    /// The rotation in degrees (`Rotation`).
    pub fn rotation(&self) -> f32 {
        self.rotation
    }
}

impl Symbol for RectangleSymbol {
    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The rectangle definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Rectangle(Arc::clone(&self.def))
    }

    /// The rectangle symbol itself (`symbol as RectangleSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed location, size and rotation.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Rectangle(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("rectangle")),
        };
        Ok(Box::new(RectangleSymbol::new(
            def,
            transform_point(self.location, transform),
            SizeF::new(transform_distance(self.size.width, transform), transform_distance(self.size.height, transform)),
            transform_angle(self.rotation, transform),
        )))
    }

    /// Hit tests the outline with the line thickness.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance) =
            symbol_helpers::hit_test_line(&self.path, self.def.line_thickness(), point_test, distance_test);
        HitTestResult { hit, actual_distance, hole_index: -1 }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws the color with the definition.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        self.def.draw(g, self.location, self.size, self.rotation, color, render_opts)
    }

    /// Draws the outline as a line highlight.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        symbol_helpers::draw_line_highlight(
            g,
            map.as_ref(),
            &self.path,
            self.def.line_thickness(),
            LineJoinMode::Miter,
            LineCapMode::Flat,
            options,
        )
    }

    /// The bounds of the line highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::line_highlight_bounds(&self.path, self.def.line_thickness(), options)
    }

    /// `Line`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Line
    }
}

impl RectLikeSymbol for RectangleSymbol {
    /// The rectangle without corner rounding, rotated.
    fn path(&self) -> SymPath {
        let mut path_without_corner_rounding = SymPath::create_rectangle_path(RectangleF::new(
            self.location.x,
            self.location.y,
            self.size.width,
            self.size.height,
        ));
        if self.rotation != 0.0 {
            let mut mat = Matrix::new();
            mat.rotate_at(self.rotation, self.location);
            path_without_corner_rounding = path_without_corner_rounding.transform(&mat);
        }
        path_without_corner_rounding
    }

    /// True.
    fn can_rotate(&self) -> bool {
        true
    }

    /// A copy from the points of a rectangle path.
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn RectLikeSymbol> {
        let pts = new_path.points();
        let new_location = pts[0];
        let new_size = SizeF::new(
            pp_graphics::geometry::distance_f(pts[0], pts[1]),
            pp_graphics::geometry::distance_f(pts[1], pts[2]),
        );
        let new_rotation = pp_graphics::geometry::angle(pts[0], pts[1]);
        Box::new(RectangleSymbol::new(Arc::clone(&self.def), new_location, new_size, new_rotation))
    }
}

/// An area symbol that defines its own color, created by a "ToGraphics" operation (`GraphicsAreaSymbol`).
#[derive(Debug)]
pub struct GraphicsAreaSymbol {
    /// The common data.
    base: SymbolBase,
    /// The area-like data.
    area: AreaLikeBase,
    /// The definition.
    def: Arc<GraphicsSymDef>,
    /// The fill color, `None` for none.
    fill_color: Option<Arc<SymColor>>,
}

impl GraphicsAreaSymbol {
    /// A graphics area symbol (`new GraphicsAreaSymbol(def, path, fillColor)`).
    pub fn new(
        def: Arc<GraphicsSymDef>,
        path: SymPathWithHoles,
        fill_color: Option<Arc<SymColor>>,
    ) -> GraphicsAreaSymbol {
        let base = SymbolBase::new(path.bounding_box());
        let area = AreaLikeBase::new(base.id(), &path);
        GraphicsAreaSymbol { base, area, def, fill_color }
    }

    /// The fill color (`FillColor`).
    pub fn fill_color(&self) -> Option<&Arc<SymColor>> {
        self.fill_color.as_ref()
    }
}

impl Symbol for GraphicsAreaSymbol {
    /// The symbol itself, for the exporters (`symbol as GraphicsAreaSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The symbol as a symbol that defines its own color (`IGraphicsSymbol`).
    fn as_graphics_symbol(&self) -> Option<&dyn GraphicsSymbol> {
        Some(self)
    }

    /// The symbol as an area-like symbol.
    fn as_area_like(&self) -> Option<&dyn AreaLikeSymbol> {
        Some(self)
    }

    /// The symbol as an area-like symbol, mutable.
    fn as_area_like_mut(&mut self) -> Option<&mut dyn AreaLikeSymbol> {
        Some(self)
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The graphics definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Graphics(Arc::clone(&self.def))
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map, and the map of the holes.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map.clone())?;
        self.area.set_holes_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed path.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Graphics(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("graphics")),
        };
        Ok(Box::new(GraphicsAreaSymbol::new(def, self.path().transform(transform), self.fill_color.clone())))
    }

    /// Hit tests the area.
    fn hit_test(&self, point_test: PointF, distance_test: f32, options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance, hole_index) =
            symbol_helpers::hit_test_area(&self.path(), point_test, distance_test, options);
        HitTestResult { hit, actual_distance, hole_index }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Fills the area when the color is the fill color.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if let Some(fill_color) = &self.fill_color
            && Arc::ptr_eq(fill_color, color)
        {
            let brush = fill_color.get_brush_key(g)?;
            self.path().fill(g, brush)?;
        }
        Ok(())
    }

    /// Draws the area highlight.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        symbol_helpers::draw_area_highlight(g, map.as_ref(), &self.path(), options)
    }

    /// The bounds of the area highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::area_highlight_bounds(&self.path(), options)
    }

    /// `Area`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Area
    }
}

impl AreaLikeSymbol for GraphicsAreaSymbol {
    /// The area-like data.
    fn area_base(&self) -> &AreaLikeBase {
        &self.area
    }

    /// The area-like data, mutable.
    fn area_base_mut(&mut self) -> &mut AreaLikeBase {
        &mut self.area
    }

    /// Recomputes the bounds from the path.
    fn holes_changed(&mut self) {
        let bounds = self.area.path().bounding_box();
        self.base.set_bounding_box(bounds);
    }

    /// A copy with another path.
    fn clone_detached_with_path(&self, new_path: &SymPathWithHoles) -> Box<dyn AreaLikeSymbol> {
        Box::new(GraphicsAreaSymbol::new(Arc::clone(&self.def), new_path.clone(), self.fill_color.clone()))
    }
}

impl GraphicsSymbol for GraphicsAreaSymbol {
    /// Whether the fill color is the color.
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        self.fill_color.as_ref().is_some_and(|c| Arc::ptr_eq(c, color))
    }
}

/// An area symbol of the image layer, below all colors, with a real color (`ImageAreaSymbol`).
#[derive(Debug)]
pub struct ImageAreaSymbol {
    /// The common data.
    base: SymbolBase,
    /// The area-like data.
    area: AreaLikeBase,
    /// The definition.
    def: Arc<ImageSymDef>,
    /// The fill color (a real color, not a `SymColor`).
    fill_color: CmykColor,
    /// Whether the symbol is visible.
    is_visible: bool,
    /// The sort order.
    sort_order: i32,
}

impl ImageAreaSymbol {
    /// An image area symbol (`new ImageAreaSymbol(def, path, fillColor, isVisible, sortOrder)`).
    pub fn new(
        def: Arc<ImageSymDef>,
        path: SymPathWithHoles,
        fill_color: CmykColor,
        is_visible: bool,
        sort_order: i32,
    ) -> ImageAreaSymbol {
        let base = SymbolBase::new(path.bounding_box());
        let area = AreaLikeBase::new(base.id(), &path);
        ImageAreaSymbol { base, area, def, fill_color, is_visible, sort_order }
    }

    /// The fill color (`FillColor`).
    pub fn fill_color(&self) -> CmykColor {
        self.fill_color
    }
}

impl Symbol for ImageAreaSymbol {
    /// The symbol itself, for the exporters (`symbol as ImageAreaSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The symbol as an area-like symbol.
    fn as_area_like(&self) -> Option<&dyn AreaLikeSymbol> {
        Some(self)
    }

    /// The symbol as an area-like symbol, mutable.
    fn as_area_like_mut(&mut self) -> Option<&mut dyn AreaLikeSymbol> {
        Some(self)
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The image definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Image(Arc::clone(&self.def))
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map, and the map of the holes.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map.clone())?;
        self.area.set_holes_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed path.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Image(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("image")),
        };
        Ok(Box::new(ImageAreaSymbol::new(
            def,
            self.path().transform(transform),
            self.fill_color,
            self.is_visible,
            self.sort_order,
        )))
    }

    /// Hit tests the area.
    fn hit_test(&self, point_test: PointF, distance_test: f32, options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance, hole_index) =
            symbol_helpers::hit_test_area(&self.path(), point_test, distance_test, options);
        HitTestResult { hit, actual_distance, hole_index }
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Fills the area with the map-transformed color when the definition draws the color; the symbol is its own
    /// brush key.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if self.def.has_color(color) {
            let key = self.base.key();
            if !g.has_brush(key)? {
                let map = self.base.map.as_ref().ok_or_else(no_map)?;
                g.create_solid_brush(key, map.transform_color(self.fill_color))?;
            }
            self.path().fill(g, key)?;
        }
        Ok(())
    }

    /// Draws the area highlight.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        symbol_helpers::draw_area_highlight(g, map.as_ref(), &self.path(), options)
    }

    /// The bounds of the area highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::area_highlight_bounds(&self.path(), options)
    }

    /// `Area`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Area
    }

    /// Whether the symbol is visible.
    fn is_visible(&self) -> bool {
        self.is_visible
    }

    /// The sort order.
    fn sort_order(&self) -> i32 {
        self.sort_order
    }
}

impl AreaLikeSymbol for ImageAreaSymbol {
    /// The area-like data.
    fn area_base(&self) -> &AreaLikeBase {
        &self.area
    }

    /// The area-like data, mutable.
    fn area_base_mut(&mut self) -> &mut AreaLikeBase {
        &mut self.area
    }

    /// Recomputes the bounds from the path.
    fn holes_changed(&mut self) {
        let bounds = self.area.path().bounding_box();
        self.base.set_bounding_box(bounds);
    }

    /// A copy with another path.
    fn clone_detached_with_path(&self, new_path: &SymPathWithHoles) -> Box<dyn AreaLikeSymbol> {
        Box::new(ImageAreaSymbol::new(
            Arc::clone(&self.def),
            new_path.clone(),
            self.fill_color,
            self.is_visible,
            self.sort_order,
        ))
    }
}

/// The parameters of the pen of a line symbol that draws with its own color.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LineLook {
    /// The thickness.
    thickness: f32,
    /// The line join.
    line_join: LineJoinMode,
    /// The line cap.
    line_cap: LineCapMode,
}

impl LineLook {
    /// The bounding box of a path drawn with the look.
    fn bounds(&self, path: &SymPath) -> RectangleF {
        let mut bounding_box = path.bounding_box();
        bounding_box.inflate(self.thickness / 2.0, self.thickness / 2.0);
        bounding_box
    }
}

/// A line symbol that defines its own color, line end and join, created by a "ToGraphics" operation
/// (`GraphicsLineSymbol`).
#[derive(Debug)]
pub struct GraphicsLineSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<GraphicsSymDef>,
    /// The path.
    path: SymPath,
    /// The line color, `None` for none.
    line_color: Option<Arc<SymColor>>,
    /// The thickness, join and cap.
    look: LineLook,
}

impl GraphicsLineSymbol {
    /// A graphics line symbol (`new GraphicsLineSymbol(...)`).
    pub fn new(
        def: Arc<GraphicsSymDef>,
        path: SymPath,
        line_color: Option<Arc<SymColor>>,
        thickness: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> GraphicsLineSymbol {
        let look = LineLook { thickness, line_join, line_cap };
        let base = SymbolBase::new(look.bounds(&path));
        GraphicsLineSymbol { base, def, path, line_color, look }
    }

    /// The line color (`LineColor`).
    pub fn line_color(&self) -> Option<&Arc<SymColor>> {
        self.line_color.as_ref()
    }

    /// The thickness (`Thickness`).
    pub fn thickness(&self) -> f32 {
        self.look.thickness
    }

    /// The line join (`LineJoinMode`).
    pub fn line_join_mode(&self) -> LineJoinMode {
        self.look.line_join
    }

    /// The line cap (`LineCapMode`).
    pub fn line_cap_mode(&self) -> LineCapMode {
        self.look.line_cap
    }
}

impl Symbol for GraphicsLineSymbol {
    /// The symbol itself, for the exporters (`symbol as GraphicsLineSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The symbol as a symbol that defines its own color (`IGraphicsSymbol`).
    fn as_graphics_symbol(&self) -> Option<&dyn GraphicsSymbol> {
        Some(self)
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The graphics definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Graphics(Arc::clone(&self.def))
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed path.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Graphics(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("graphics")),
        };
        Ok(Box::new(GraphicsLineSymbol::new(
            def,
            self.path.transform(transform),
            self.line_color.clone(),
            self.look.thickness,
            self.look.line_join,
            self.look.line_cap,
        )))
    }

    /// Hit tests the line with its thickness.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance) =
            symbol_helpers::hit_test_line(&self.path, self.look.thickness, point_test, distance_test);
        HitTestResult { hit, actual_distance, hole_index: -1 }
    }

    /// Tests the path inflated by the thickness.
    fn may_intersect_rect(&self, rect: RectangleF) -> bool {
        symbol_helpers::line_may_intersect_rect(&self.path, self.look.thickness, rect)
    }

    /// Draws the path with a pen of the line color when the color is the line color; the symbol is its own pen
    /// key.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if let Some(line_color) = &self.line_color
            && Arc::ptr_eq(line_color, color)
        {
            let key = self.base.key();
            if !g.has_pen(key)? {
                let value = line_color
                    .transformed_color_value()
                    .ok_or_else(|| GraphicsError::InvalidOperation("The line color has no value".to_string()))?;
                g.create_pen(key, value, self.look.thickness, self.look.line_cap, self.look.line_join, MITER_LIMIT)?;
            }
            self.path.draw(g, key)?;
        }
        Ok(())
    }

    /// Draws the line highlight.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        symbol_helpers::draw_line_highlight(
            g,
            map.as_ref(),
            &self.path,
            self.look.thickness,
            self.look.line_join,
            self.look.line_cap,
            options,
        )
    }

    /// The bounds of the line highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::line_highlight_bounds(&self.path, self.look.thickness, options)
    }

    /// `Line`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Line
    }
}

impl LineLikeSymbol for GraphicsLineSymbol {
    /// The path.
    fn path(&self) -> &SymPath {
        &self.path
    }

    /// A copy with another path.
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn LineLikeSymbol> {
        Box::new(GraphicsLineSymbol::new(
            Arc::clone(&self.def),
            new_path.clone(),
            self.line_color.clone(),
            self.look.thickness,
            self.look.line_join,
            self.look.line_cap,
        ))
    }
}

impl GraphicsSymbol for GraphicsLineSymbol {
    /// Whether the line color is the color.
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        self.line_color.as_ref().is_some_and(|c| Arc::ptr_eq(c, color))
    }
}

/// A line symbol of the image layer, below all colors, with a real color (`ImageLineSymbol`).
#[derive(Debug)]
pub struct ImageLineSymbol {
    /// The common data.
    base: SymbolBase,
    /// The definition.
    def: Arc<ImageSymDef>,
    /// The path.
    path: SymPath,
    /// The line color (a real color, not a `SymColor`).
    line_color: CmykColor,
    /// The thickness, join and cap.
    look: LineLook,
    /// Whether the symbol is visible.
    is_visible: bool,
    /// The sort order.
    sort_order: i32,
}

impl ImageLineSymbol {
    /// An image line symbol (`new ImageLineSymbol(...)`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        def: Arc<ImageSymDef>,
        path: SymPath,
        line_color: CmykColor,
        thickness: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
        is_visible: bool,
        sort_order: i32,
    ) -> ImageLineSymbol {
        let look = LineLook { thickness, line_join, line_cap };
        let base = SymbolBase::new(look.bounds(&path));
        ImageLineSymbol { base, def, path, line_color, look, is_visible, sort_order }
    }

    /// The line color (`LineColor`).
    pub fn line_color(&self) -> CmykColor {
        self.line_color
    }

    /// The thickness (`Thickness`).
    pub fn thickness(&self) -> f32 {
        self.look.thickness
    }

    /// The line join mode (`LineJoinMode`).
    pub fn line_join_mode(&self) -> LineJoinMode {
        self.look.line_join
    }

    /// The line cap mode (`LineCapMode`).
    pub fn line_cap_mode(&self) -> LineCapMode {
        self.look.line_cap
    }
}

impl Symbol for ImageLineSymbol {
    /// The symbol itself, for the exporters (`symbol as ImageLineSymbol`).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The image definition.
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Image(Arc::clone(&self.def))
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy with the transformed path.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        let def = match new_symdef {
            None => Arc::clone(&self.def),
            Some(SymDefHandle::Image(d)) => Arc::clone(d),
            Some(other) => return Err(other.wrong_kind("image")),
        };
        Ok(Box::new(ImageLineSymbol::new(
            def,
            self.path.transform(transform),
            self.line_color,
            self.look.thickness,
            self.look.line_join,
            self.look.line_cap,
            self.is_visible,
            self.sort_order,
        )))
    }

    /// Hit tests the line with its thickness.
    fn hit_test(&self, point_test: PointF, distance_test: f32, _options: &MapHitTestOptions) -> HitTestResult {
        let (hit, actual_distance) =
            symbol_helpers::hit_test_line(&self.path, self.look.thickness, point_test, distance_test);
        HitTestResult { hit, actual_distance, hole_index: -1 }
    }

    /// Tests the path inflated by the thickness.
    fn may_intersect_rect(&self, rect: RectangleF) -> bool {
        symbol_helpers::line_may_intersect_rect(&self.path, self.look.thickness, rect)
    }

    /// Draws the path with a pen of the map-transformed color when the definition draws the color; the symbol is
    /// its own pen key.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if self.def.has_color(color) {
            let key = self.base.key();
            if !g.has_pen(key)? {
                let map = self.base.map.as_ref().ok_or_else(no_map)?;
                g.create_pen(
                    key,
                    map.transform_color(self.line_color),
                    self.look.thickness,
                    self.look.line_cap,
                    self.look.line_join,
                    MITER_LIMIT,
                )?;
            }
            self.path.draw(g, key)?;
        }
        Ok(())
    }

    /// Draws the line highlight.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        symbol_helpers::draw_line_highlight(
            g,
            map.as_ref(),
            &self.path,
            self.look.thickness,
            self.look.line_join,
            self.look.line_cap,
            options,
        )
    }

    /// The bounds of the line highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::line_highlight_bounds(&self.path, self.look.thickness, options)
    }

    /// `Line`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::Line
    }

    /// Whether the symbol is visible.
    fn is_visible(&self) -> bool {
        self.is_visible
    }

    /// The sort order.
    fn sort_order(&self) -> i32 {
        self.sort_order
    }
}

impl LineLikeSymbol for ImageLineSymbol {
    /// The path.
    fn path(&self) -> &SymPath {
        &self.path
    }

    /// A copy with another path.
    fn clone_detached_with_path(&self, new_path: &SymPath) -> Box<dyn LineLikeSymbol> {
        Box::new(ImageLineSymbol::new(
            Arc::clone(&self.def),
            new_path.clone(),
            self.line_color,
            self.look.thickness,
            self.look.line_join,
            self.look.line_cap,
            self.is_visible,
            self.sort_order,
        ))
    }
}

/// A symbol that is a hole inside an area-like symbol. It is itself area-like, but holes cannot have holes
/// (`HoleSymbol`). The hole is owned by the area symbol it belongs to (see `AreaLikeSymbol::add_hole`) and refers
/// to it by identity; it is detached from it until it is added.
#[derive(Debug)]
pub struct HoleSymbol {
    /// The common data.
    base: SymbolBase,
    /// The area-like data: the hole path as the main path, no holes.
    area: AreaLikeBase,
    /// The identity of the symbol that has this hole.
    symbol_with_hole: SymbolId,
}

impl HoleSymbol {
    /// A hole of the symbol with the given identity, with the hole path (`new HoleSymbol(symbolWithHole, path)`).
    pub fn with_owner(symbol_with_hole: SymbolId, path: SymPath) -> HoleSymbol {
        let base = SymbolBase::new(path.bounding_box());
        let area = AreaLikeBase { main_path: path, holes: None };
        HoleSymbol { base, area, symbol_with_hole }
    }

    /// The identity of the symbol that has this hole (`SymbolWithHole`).
    pub fn symbol_with_hole(&self) -> SymbolId {
        self.symbol_with_hole
    }

    /// The path of the hole (`HolePath`).
    pub fn hole_path(&self) -> &SymPath {
        &self.area.main_path
    }

    /// Whether the hole is attached to its symbol, given that symbol (`IsAttached`).
    pub fn is_attached_to(&self, symbol: &dyn AreaLikeSymbol) -> bool {
        symbol.id() == self.symbol_with_hole && symbol.is_attached(self.id())
    }

    /// False: a hole has no color (`HasColor`).
    pub fn has_color(&self, _color: &Arc<SymColor>) -> bool {
        false
    }
}

impl Symbol for HoleSymbol {
    /// Takes the hole out of this object, leaving a copy of its path behind (the hole is moved into its area
    /// symbol when it is added to a map).
    fn take_hole(&mut self) -> Option<HoleSymbol> {
        let placeholder = HoleSymbol::with_owner(self.symbol_with_hole, self.hole_path().clone());
        Some(std::mem::replace(self, placeholder))
    }

    /// The identity.
    fn id(&self) -> SymbolId {
        self.base.id()
    }

    /// The hole definition (`HoleSymDef.Singleton`).
    fn definition(&self) -> SymDefHandle {
        SymDefHandle::Hole
    }

    /// The containing map.
    fn containing_map(&self) -> Option<&MapRef> {
        self.base.containing_map()
    }

    /// Sets the containing map.
    fn set_map(&mut self, new_map: Option<MapRef>) -> Result<(), MapUsageException> {
        self.base.set_map(new_map)
    }

    /// The bounding box.
    fn bounding_box(&self) -> RectangleF {
        self.base.bounding_box()
    }

    /// A copy of the hole with the transformed path, for the same symbol; the definition must be the hole
    /// definition.
    fn clone_detached(
        &self,
        new_symdef: Option<&SymDefHandle>,
        transform: &Matrix,
    ) -> Result<Box<dyn Symbol>, MapUsageException> {
        if let Some(other) = new_symdef
            && !matches!(other, SymDefHandle::Hole)
        {
            return Err(other.wrong_kind("hole"));
        }
        Ok(Box::new(HoleSymbol::with_owner(self.symbol_with_hole, self.hole_path().transform(transform))))
    }

    /// A hit only inside the hole, and only when hole interiors are included.
    fn hit_test(&self, point_test: PointF, _distance_test: f32, options: &MapHitTestOptions) -> HitTestResult {
        if options.area_include_hole_interiors && self.hole_path().is_inside(point_test) {
            // Point is inside the hole.
            return HitTestResult { hit: true, actual_distance: 0.0, hole_index: -1 };
        }
        HitTestResult::MISS
    }

    /// Always true.
    fn may_intersect_rect(&self, _rect: RectangleF) -> bool {
        true
    }

    /// Draws nothing.
    fn draw(
        &self,
        _g: &mut dyn GraphicsTarget,
        _color: &Arc<SymColor>,
        _render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        Ok(())
    }

    /// Draws the highlight of the hole.
    fn draw_highlight(&self, g: &mut dyn GraphicsTarget, options: &HighlightOptions) -> GraphicsResult<()> {
        let map = self.base.require_map()?;
        symbol_helpers::draw_area_highlighted_hole(g, map.as_ref(), self.hole_path(), options)
    }

    /// The bounds of the area highlight.
    fn highlight_bounds(&self, options: &HighlightOptions) -> RectangleF {
        symbol_helpers::area_highlight_bounds(&self.path(), options)
    }

    /// `AreaHole`.
    fn hit_order(&self) -> SymbolHitOrder {
        SymbolHitOrder::AreaHole
    }
}

impl AreaLikeSymbol for HoleSymbol {
    /// The area-like data.
    fn area_base(&self) -> &AreaLikeBase {
        &self.area
    }

    /// The area-like data, mutable.
    fn area_base_mut(&mut self) -> &mut AreaLikeBase {
        &mut self.area
    }

    /// Nothing to do.
    fn holes_changed(&mut self) {}

    /// A copy of the hole with the main path of the given path (a hole cannot have holes).
    fn clone_detached_with_path(&self, new_path: &SymPathWithHoles) -> Box<dyn AreaLikeSymbol> {
        debug_assert!(new_path.holes().is_none(), "A hole can't have holes in it.");
        Box::new(HoleSymbol::with_owner(self.symbol_with_hole, new_path.main_path().clone()))
    }
}

/// The helpers of `SymbolHelpers` in `Symbol.cs` (`internal` in C#).
pub mod symbol_helpers {
    use super::{MapContext, SymPath, SymPathWithHoles};
    use crate::render_options::{HighlightOptions, MapHitTestOptions};
    use crate::sym_path::dotnet_max_f32;
    use pp_graphics::geometry::{Matrix, PointF, RectangleF, bounds_of_rotated_rectangle};
    use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
    use pp_graphics::line_cap::LineCapMode;
    use pp_graphics::line_join::LineJoinMode;

    /// Hit tests an area: whether the point is inside, in a hole or within the distance of a border, the actual
    /// distance, and the index of the hole that was hit (-1 for none) (`HitTestArea`). When there is no hit
    /// the distance is `f32::MAX`.
    pub fn hit_test_area(
        path: &SymPathWithHoles,
        point: PointF,
        distance: f32,
        options: &MapHitTestOptions,
    ) -> (bool, f32, i32) {
        if !options.area_borders_only {
            if path.is_inside(point) {
                // Point is inside the area.
                return (true, 0.0, -1);
            }

            if options.area_include_hole_interiors
                && let Some(holes) = path.holes()
            {
                for (hole, hole_path) in holes.iter().enumerate() {
                    if hole_path.is_inside(point) {
                        // Point is inside a hole.
                        return (true, 0.0, hole as i32);
                    }
                }
            }
        }

        // Determine distance from a point to the boundary of this path.
        let mut min_distance = path.main_path().distance_from_point_only(point);
        let mut min_hole_index = -1;

        if let Some(holes) = path.holes() {
            for (i_hole, hole) in holes.iter().enumerate() {
                let d = hole.distance_from_point_only(point);
                if d < min_distance {
                    min_distance = d;
                    min_hole_index = if options.area_include_hole_interiors { i_hole as i32 } else { -1 };
                }
            }
        }

        if min_distance <= distance {
            return (true, min_distance, min_hole_index);
        }

        // Not in or near.
        (false, f32::MAX, -1)
    }

    /// Hit tests a line of a width: whether the point is within the distance of the line, and the actual
    /// distance (`HitTestLine`).
    pub fn hit_test_line(path: &SymPath, width: f32, point: PointF, distance: f32) -> (bool, f32) {
        let actual_distance = dotnet_max_f32(0.0, path.distance_from_point_only(point) - (width / 2.0));
        (actual_distance <= distance, actual_distance)
    }

    /// Whether a path of a width might intersect a rectangle (`LineMayIntersectRect`).
    pub fn line_may_intersect_rect(path: &SymPath, path_width: f32, mut rect: RectangleF) -> bool {
        rect.inflate(path_width, path_width);
        path.may_intersect_rect(rect)
    }

    /// The minimum thickness of a highlight, 1 logical pixel (`MinimumLineWidth`).
    pub fn minimum_line_width(options: &HighlightOptions) -> f32 {
        (1.0 * options.logical_pixel_size) as f32
    }

    /// The width of a highlight of a line (`HighlightWidth`).
    fn highlight_width(line_width: f32, options: &HighlightOptions) -> f32 {
        dotnet_max_f32(line_width, minimum_line_width(options))
    }

    /// Draws the highlight of a line (`DrawLineHighlight`).
    pub fn draw_line_highlight(
        g: &mut dyn GraphicsTarget,
        map: &dyn MapContext,
        path: &SymPath,
        line_width: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        let width = highlight_width(line_width, options);
        let pen = map.get_highlight_pen(g, width, line_join, line_cap)?;
        path.draw(g, pen)
    }

    /// The bounds of the highlight of a line (`LineHighlightBounds`).
    pub fn line_highlight_bounds(path: &SymPath, line_width: f32, options: &HighlightOptions) -> RectangleF {
        let width = highlight_width(line_width, options);
        let mut box_ = path.bounding_box();
        box_.inflate(width / 2.0, width / 2.0);
        box_
    }

    /// Draws the highlight of an area: the dim fill and the boundary (`DrawAreaHighlight`).
    pub fn draw_area_highlight(
        g: &mut dyn GraphicsTarget,
        map: &dyn MapContext,
        path: &SymPathWithHoles,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        let boundary_pen = map.get_highlight_pen(
            g,
            (options.logical_pixel_size * f64::from(1.5f32)) as f32,
            LineJoinMode::Miter,
            LineCapMode::Flat,
        )?;
        let fill_brush = map.get_dim_highlight_brush(g)?;
        path.fill(g, fill_brush)?;
        path.draw(g, boundary_pen)
    }

    /// Fills the interior of an area with the dim highlight, with no boundary (`FillAreaHighlight`).
    pub fn fill_area_highlight(
        g: &mut dyn GraphicsTarget,
        map: &dyn MapContext,
        path: &SymPathWithHoles,
        _options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        let fill_brush = map.get_dim_highlight_brush(g)?;
        path.fill(g, fill_brush)
    }

    /// Draws the highlight of a hole (`DrawAreaHighlightedHole`).
    pub fn draw_area_highlighted_hole(
        g: &mut dyn GraphicsTarget,
        map: &dyn MapContext,
        hole_path: &SymPath,
        options: &HighlightOptions,
    ) -> GraphicsResult<()> {
        let boundary_pen = map.get_hole_highlight_pen(g, (options.logical_pixel_size * f64::from(1.5f32)) as f32)?;
        let fill_brush = map.get_dim_hole_highlight_brush(g)?;
        hole_path.fill(g, fill_brush)?;
        hole_path.draw(g, boundary_pen)
    }

    /// The bounds of the highlight of an area (`AreaHighlightBounds`).
    pub fn area_highlight_bounds(path: &SymPathWithHoles, options: &HighlightOptions) -> RectangleF {
        let mut box_ = path.bounding_box();
        let d = options.logical_pixel_size as f32;
        box_.inflate(d, d);
        box_
    }

    /// Draws cross hatching into the interior of an area, clipped to it (`DrawCrossHatching`, `private` in C#).
    /// The transform and the clip are restored even when a drawing call fails.
    pub fn draw_cross_hatching(
        g: &mut dyn GraphicsTarget,
        path: &SymPathWithHoles,
        pen: GraphicsKey,
        spacing: f32,
    ) -> GraphicsResult<()> {
        // Set the clipping region to draw only inside the area.
        let clip_key = path.get_path_key(g)?;
        g.push_clip_path(clip_key)?;

        // use a transform to rotate and then draw hatching.
        let mut matrix = Matrix::new();
        matrix.rotate_at(45.0, PointF::new(0.0, 0.0));
        g.push_transform(&matrix)?;

        let result = (|| -> GraphicsResult<()> {
            // Get the correct bounding rect.
            let bounding = bounds_of_rotated_rectangle(path.bounding_box(), PointF::default(), -45.0);
            draw_hatch_lines(g, pen, spacing, 0.0, bounding)?;

            // and again for the second bound of hatching
            let bounding = bounds_of_rotated_rectangle(path.bounding_box(), PointF::default(), 45.0);
            let mut matrix = Matrix::new();
            matrix.rotate_at(-90.0, PointF::new(0.0, 0.0));
            g.push_transform(&matrix)?;
            let inner = draw_hatch_lines(g, pen, spacing, 0.0, bounding);
            let popped = g.pop_transform();
            inner.and(popped)
        })();

        // restore the clip region and the transform
        let popped = g.pop_transform();
        let clip_popped = g.pop_clip();
        result.and(popped).and(clip_popped)
    }

    /// Draws a set of horizontal hatching lines at a spacing with a pen; a line is centered on the zero y
    /// coordinate (`DrawHatchLines`).
    pub fn draw_hatch_lines(
        g: &mut dyn GraphicsTarget,
        pen_key: GraphicsKey,
        spacing: f32,
        offset: f32,
        bounding_rect: RectangleF,
    ) -> GraphicsResult<()> {
        let top = f64::from(bounding_rect.y);
        let bottom = f64::from(bounding_rect.y + bounding_rect.height);
        let (spacing_d, offset_d) = (f64::from(spacing), f64::from(offset));
        let first_line = ((top - offset_d) / spacing_d).round_ties_even() * spacing_d + offset_d;
        let last_line = (((bottom - offset_d) / spacing_d).round_ties_even() + 0.5) * spacing_d + offset_d;

        let left = bounding_rect.x;
        let right = bounding_rect.x + bounding_rect.width;
        let mut y = first_line;
        while y <= last_line {
            g.draw_line(pen_key, PointF::new(left, y as f32), PointF::new(right, y as f32))?;
            y += spacing_d;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glyph::Glyph;
    use pp_graphics::logging_graphics_target::LoggingGraphicsTarget;
    use pp_graphics::sym_color::SymLayer;

    /// A point.
    fn p(x: f32, y: f32) -> PointF {
        PointF::new(x, y)
    }

    /// A normal color with a value.
    fn color(c: f32, m: f32, y: f32, k: f32) -> Arc<SymColor> {
        let mut color = SymColor::new(SymLayer::Normal);
        color.set_cmyk(c, m, y, k);
        Arc::new(color)
    }

    /// A map that darkens colors and has fixed highlight pens and brushes.
    #[derive(Debug)]
    struct TestMap {
        /// The highlight pen.
        pen: GraphicsKey,
        /// The hole highlight pen.
        hole_pen: GraphicsKey,
        /// The dim highlight brush.
        brush: GraphicsKey,
        /// The dim hole highlight brush.
        hole_brush: GraphicsKey,
    }

    impl TestMap {
        /// A new map context.
        fn new() -> Arc<TestMap> {
            Arc::new(TestMap {
                pen: GraphicsKey::new(),
                hole_pen: GraphicsKey::new(),
                brush: GraphicsKey::new(),
                hole_brush: GraphicsKey::new(),
            })
        }
    }

    impl MapContext for TestMap {
        /// Sets black to 0.5.
        fn transform_color(&self, c: CmykColor) -> CmykColor {
            CmykColor { black: 0.5, ..c }
        }

        /// A red pen, created once.
        fn get_highlight_pen(
            &self,
            g: &mut dyn GraphicsTarget,
            width: f32,
            line_join: LineJoinMode,
            line_cap: LineCapMode,
        ) -> GraphicsResult<GraphicsKey> {
            if !g.has_pen(self.pen)? {
                g.create_pen(
                    self.pen,
                    CmykColor::from_cmyk(0.0, 1.0, 1.0, 0.0),
                    width,
                    line_cap,
                    line_join,
                    MITER_LIMIT,
                )?;
            }
            Ok(self.pen)
        }

        /// A hole pen, created once.
        fn get_hole_highlight_pen(&self, g: &mut dyn GraphicsTarget, width: f32) -> GraphicsResult<GraphicsKey> {
            if !g.has_pen(self.hole_pen)? {
                g.create_pen(
                    self.hole_pen,
                    CmykColor::from_cmyk(1.0, 0.0, 1.0, 0.0),
                    width,
                    LineCapMode::Flat,
                    LineJoinMode::Miter,
                    MITER_LIMIT,
                )?;
            }
            Ok(self.hole_pen)
        }

        /// A dim brush, created once.
        fn get_dim_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
            if !g.has_brush(self.brush)? {
                g.create_solid_brush(self.brush, CmykColor::from_cmyk(0.0, 0.5, 0.5, 0.0))?;
            }
            Ok(self.brush)
        }

        /// A dim hole brush, created once.
        fn get_dim_hole_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
            if !g.has_brush(self.hole_brush)? {
                g.create_solid_brush(self.hole_brush, CmykColor::from_cmyk(0.5, 0.0, 0.5, 0.0))?;
            }
            Ok(self.hole_brush)
        }

        /// A fixed identity.
        fn map_id(&self) -> MapId {
            MapId(7)
        }

        /// A red brush, created each time.
        fn get_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
            let brush = GraphicsKey::new();
            g.create_solid_brush(brush, CmykColor::from_cmyk(0.0, 1.0, 1.0, 0.0))?;
            Ok(brush)
        }

        /// The OCAD metric.
        fn use_euclidean_metric(&self) -> bool {
            false
        }

        /// No colors.
        fn colors(&self) -> Vec<Arc<SymColor>> {
            Vec::new()
        }
    }

    /// A square path from a corner and a side.
    fn square(x: f32, y: f32, side: f32) -> SymPath {
        SymPath::create_rectangle_path(RectangleF::new(x, y, side, side))
    }

    /// A point symbol draws its glyph, hit tests with rotation, and clones with a transform.
    #[test]
    fn point_symbol() {
        let red = color(0.0, 1.0, 1.0, 0.0);
        let mut glyph = Glyph::new();
        glyph.add_filled_circle(Arc::clone(&red), p(0.0, 0.0), 4.0);
        glyph.construction_complete().unwrap();
        let def = Arc::new(PointSymDef::new("point", "1.0", glyph, true).unwrap());
        let sym = PointSymbol::new(def, p(10.0, 10.0), 30.0, None);
        assert_eq!(sym.bounding_box(), RectangleF::new(8.0, 8.0, 4.0, 4.0));
        assert_eq!(sym.hit_order(), SymbolHitOrder::Point);
        assert!(sym.is_visible() && sym.sort_order() == 0);

        let hit = sym.hit_test(p(11.0, 10.0), 0.5, &MapHitTestOptions::default());
        assert!(hit.hit && hit.actual_distance == 0.0 && hit.hole_index == -1);
        assert!(!sym.hit_test(p(20.0, 10.0), 0.5, &MapHitTestOptions::default()).hit);

        let mut g = LoggingGraphicsTarget::new();
        sym.draw(&mut g, &red, &RenderOptions::default()).unwrap();
        assert_eq!(g.log().len(), 2);
        assert!(g.log()[1].starts_with("FillEllipse brush1 (10,10) 2 2"), "{:?}", g.log());

        let mut m = Matrix::new();
        m.translate(5.0, 0.0);
        let clone = sym.clone_detached_with_transform(&m).unwrap();
        assert_eq!(clone.bounding_box(), RectangleF::new(13.0, 8.0, 4.0, 4.0));
        assert_ne!(clone.id(), sym.id());
        assert!(matches!(clone.definition(), SymDefHandle::Point(_)));
        // A definition of another kind is refused.
        assert!(sym.clone_detached_with_def(&SymDefHandle::Hole).is_err());
    }

    /// A symbol can be in only one map.
    #[test]
    fn symbol_map_rules() {
        let def = Arc::new(GraphicsSymDef::new());
        let mut sym = GraphicsAreaSymbol::new(def, SymPathWithHoles::new(square(0.0, 0.0, 5.0), None), None);
        let map1: MapRef = TestMap::new();
        let map2: MapRef = TestMap::new();
        assert!(sym.containing_map().is_none());
        sym.set_map(Some(Arc::clone(&map1))).unwrap();
        sym.set_map(Some(Arc::clone(&map1))).unwrap();
        assert!(sym.set_map(Some(map2)).is_err());
        sym.set_map(None).unwrap();
        assert!(sym.containing_map().is_none());
    }

    /// Area symbols with holes: path, hole count, add and remove, and hit testing of the holes.
    #[test]
    fn area_like_holes() {
        let def = Arc::new(GraphicsSymDef::new());
        let path = SymPathWithHoles::new(square(0.0, 0.0, 10.0), Some(vec![square(2.0, 2.0, 2.0)]));
        let mut sym = GraphicsAreaSymbol::new(def, path.clone(), None);
        assert_eq!(sym.hole_count(), 1);
        assert_eq!(sym.path(), path);
        let hole_id = sym.get_hole(0).unwrap().id();
        assert!(sym.is_attached(hole_id));
        assert!(sym.get_hole(1).is_none());
        assert_eq!(sym.get_hole(0).unwrap().symbol_with_hole(), sym.id());

        let mut options = MapHitTestOptions::default();
        assert!(sym.hit_test(p(8.0, 8.0), 0.0, &options).hit);
        let inside_hole = sym.hit_test(p(3.0, 3.0), 0.0, &options);
        assert!(!inside_hole.hit || inside_hole.hole_index == -1);
        options.area_include_hole_interiors = true;
        let r = sym.hit_test(p(3.0, 3.0), 0.0, &options);
        assert!(r.hit && r.hole_index == 0);
        assert!(!sym.hit_test(p(30.0, 30.0), 1.0, &options).hit);

        let hole = HoleSymbol::with_owner(sym.id(), square(6.0, 6.0, 1.0));
        let new_id = hole.id();
        sym.add_hole(hole);
        assert_eq!(sym.hole_count(), 2);
        assert!(sym.get_hole(1).unwrap().is_attached_to(&sym));
        let removed = sym.remove_hole(hole_id).unwrap();
        assert_eq!(removed.id(), hole_id);
        assert_eq!(sym.hole_count(), 1);
        assert!(sym.is_attached(new_id) && !sym.is_attached(hole_id));
        assert!(sym.remove_hole(hole_id).is_none());
    }

    /// The hole symbol: hit order, hit test with the option, clone, and the highlight.
    #[test]
    fn hole_symbol() {
        let owner = SymbolId::new();
        let mut hole = HoleSymbol::with_owner(owner, square(0.0, 0.0, 4.0));
        assert_eq!(hole.hit_order(), SymbolHitOrder::AreaHole);
        assert!(matches!(hole.definition(), SymDefHandle::Hole));
        assert!(!hole.hit_test(p(2.0, 2.0), 1.0, &MapHitTestOptions::default()).hit);
        let options = MapHitTestOptions { area_include_hole_interiors: true, ..MapHitTestOptions::default() };
        assert_eq!(
            hole.hit_test(p(2.0, 2.0), 1.0, &options),
            HitTestResult { hit: true, actual_distance: 0.0, hole_index: -1 }
        );
        assert!(!hole.has_color(&color(0.0, 0.0, 0.0, 1.0)));
        let clone = hole.clone_detached_same().unwrap();
        assert!(matches!(clone.definition(), SymDefHandle::Hole));

        // Drawing nothing, and the highlight needs a map.
        let mut g = LoggingGraphicsTarget::new();
        hole.draw(&mut g, &color(0.0, 0.0, 0.0, 1.0), &RenderOptions::default()).unwrap();
        assert!(g.log().is_empty());
        let highlight =
            HighlightOptions { logical_pixel_size: 2.0, min_resolution: 1.0, ..HighlightOptions::default() };
        assert!(hole.draw_highlight(&mut g, &highlight).is_err());
        let map: MapRef = TestMap::new();
        hole.set_map(Some(map)).unwrap();
        hole.draw_highlight(&mut g, &highlight).unwrap();
        let log = g.log();
        assert_eq!(log[0], "CreatePen pen1 cmyka(1,0,1,0,1) 3 Flat Miter 5");
        assert_eq!(log[1], "CreateSolidBrush brush2 cmyka(0.5,0,0.5,0,1)");
        assert_eq!(log[2], "FillPolygon brush2 (0,0) (4,0) (4,4) (0,4) (0,0) Alternate");
        assert_eq!(log[3], "DrawPolygon pen1 (0,0) (4,0) (4,4) (0,4) (0,0)");
        assert_eq!(hole.highlight_bounds(&highlight), RectangleF::new(-2.0, -2.0, 8.0, 8.0));
    }

    /// Graphics symbols draw with their own colors; image symbols use the map to transform the color.
    #[test]
    fn graphics_and_image_symbols_draw() {
        let red = color(0.0, 1.0, 1.0, 0.0);
        let blue = color(1.0, 1.0, 0.0, 0.0);
        let gdef = Arc::new(GraphicsSymDef::new());
        let area = GraphicsAreaSymbol::new(
            Arc::clone(&gdef),
            SymPathWithHoles::new(square(0.0, 0.0, 5.0), None),
            Some(Arc::clone(&red)),
        );
        assert!(area.has_color(&red) && !area.has_color(&blue));
        let line = GraphicsLineSymbol::new(
            gdef,
            SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0)]).unwrap(),
            Some(Arc::clone(&blue)),
            2.0,
            LineJoinMode::Round,
            LineCapMode::Round,
        );
        assert_eq!(line.bounding_box(), RectangleF::new(-1.0, -1.0, 12.0, 2.0));
        assert!(line.may_intersect_rect(RectangleF::new(5.0, 0.5, 1.0, 1.0)));

        let mut g = LoggingGraphicsTarget::new();
        let opts = RenderOptions::default();
        area.draw(&mut g, &red, &opts).unwrap();
        area.draw(&mut g, &blue, &opts).unwrap();
        line.draw(&mut g, &blue, &opts).unwrap();
        line.draw(&mut g, &blue, &opts).unwrap();
        line.draw(&mut g, &red, &opts).unwrap();
        assert_eq!(
            g.log(),
            [
                "CreateSolidBrush brush1 cmyka(0,1,1,0,1)",
                "FillPolygon brush1 (0,0) (5,0) (5,5) (0,5) (0,0) Alternate",
                "CreatePen pen2 cmyka(1,1,0,0,1) 2 Round Round 5",
                "DrawPolyline pen2 (0,0) (10,0)",
                "DrawPolyline pen2 (0,0) (10,0)",
            ]
        );

        // Image symbols need the map for the transformed color.
        let idef = Arc::new(ImageSymDef::new(SymLayer::Image));
        let image = Arc::new(SymColor::new(SymLayer::Image));
        let mut image_area = ImageAreaSymbol::new(
            Arc::clone(&idef),
            SymPathWithHoles::new(square(0.0, 0.0, 5.0), None),
            CmykColor::from_cmyk(0.0, 0.0, 1.0, 0.0),
            false,
            7,
        );
        let mut image_line = ImageLineSymbol::new(
            idef,
            SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0)]).unwrap(),
            CmykColor::from_cmyk(0.0, 0.0, 1.0, 0.0),
            1.0,
            LineJoinMode::Miter,
            LineCapMode::Flat,
            true,
            3,
        );
        assert!(!image_area.is_visible() && image_area.sort_order() == 7);
        assert!(image_line.is_visible() && image_line.sort_order() == 3);
        let mut g = LoggingGraphicsTarget::new();
        assert!(image_area.draw(&mut g, &image, &opts).is_err());
        let map: MapRef = TestMap::new();
        image_area.set_map(Some(Arc::clone(&map))).unwrap();
        image_line.set_map(Some(map)).unwrap();
        image_area.draw(&mut g, &image, &opts).unwrap();
        image_area.draw(&mut g, &blue, &opts).unwrap();
        image_line.draw(&mut g, &image, &opts).unwrap();
        assert_eq!(
            g.log(),
            [
                "CreateSolidBrush brush1 cmyka(0,0,1,0.5,1)",
                "FillPolygon brush1 (0,0) (5,0) (5,5) (0,5) (0,0) Alternate",
                "CreatePen pen2 cmyka(0,0,1,0.5,1) 1 Flat Miter 5",
                "DrawPolyline pen2 (0,0) (10,0)",
            ]
        );
        // The clone keeps the visibility and sort order.
        let clone = image_area.clone_detached_same().unwrap();
        assert!(!clone.is_visible() && clone.sort_order() == 7 && clone.containing_map().is_none());
    }

    /// The helpers: hit testing of lines and areas, the minimum highlight width and the hatch lines.
    #[test]
    fn symbol_helpers_work() {
        let line = SymPath::new(&[p(0.0, 0.0), p(10.0, 0.0)]).unwrap();
        assert_eq!(symbol_helpers::hit_test_line(&line, 2.0, p(5.0, 3.0), 2.5), (true, 2.0));
        assert_eq!(symbol_helpers::hit_test_line(&line, 2.0, p(5.0, 3.0), 1.0), (false, 2.0));
        assert_eq!(symbol_helpers::hit_test_line(&line, 6.0, p(5.0, 1.0), 0.0), (true, 0.0));
        assert!(symbol_helpers::line_may_intersect_rect(&line, 4.0, RectangleF::new(4.0, 1.0, 1.0, 1.0)));
        assert!(!symbol_helpers::line_may_intersect_rect(&line, 0.0, RectangleF::new(4.0, 3.0, 1.0, 1.0)));

        let area = SymPathWithHoles::new(square(0.0, 0.0, 10.0), None);
        let defaults = MapHitTestOptions::default();
        assert_eq!(symbol_helpers::hit_test_area(&area, p(5.0, 5.0), 1.0, &defaults), (true, 0.0, -1));
        assert_eq!(symbol_helpers::hit_test_area(&area, p(12.0, 5.0), 3.0, &defaults), (true, 2.0, -1));
        let borders = MapHitTestOptions { area_borders_only: true, ..MapHitTestOptions::default() };
        assert_eq!(symbol_helpers::hit_test_area(&area, p(5.0, 5.0), 1.0, &borders), (false, f32::MAX, -1));

        let options = HighlightOptions { logical_pixel_size: 0.5, ..HighlightOptions::default() };
        assert_eq!(symbol_helpers::minimum_line_width(&options), 0.5);
        assert_eq!(
            symbol_helpers::line_highlight_bounds(&line, 0.1, &options),
            RectangleF::new(-0.25, -0.25, 10.5, 0.5)
        );
        assert_eq!(symbol_helpers::area_highlight_bounds(&area, &options), RectangleF::new(-0.5, -0.5, 11.0, 11.0));

        let mut g = LoggingGraphicsTarget::new();
        let pen = GraphicsKey::new();
        g.create_pen(pen, CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0), 1.0, LineCapMode::Flat, LineJoinMode::Miter, 5.0)
            .unwrap();
        symbol_helpers::draw_hatch_lines(&mut g, pen, 2.0, 0.0, RectangleF::new(0.0, 0.0, 10.0, 4.0)).unwrap();
        // Lines at y = 0, 2, 4 (the last end is rounded and half a spacing is added).
        assert_eq!(
            g.log()[1..],
            ["DrawLine pen1 (0,0) (10,0)", "DrawLine pen1 (0,2) (10,2)", "DrawLine pen1 (0,4) (10,4)"]
        );

        let mut g2 = LoggingGraphicsTarget::new();
        let pen2 = GraphicsKey::new();
        g2.create_pen(pen2, CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0), 1.0, LineCapMode::Flat, LineJoinMode::Miter, 5.0)
            .unwrap();
        symbol_helpers::draw_cross_hatching(&mut g2, &area, pen2, 5.0).unwrap();
        let log = g2.log();
        assert!(log[1].starts_with("CreatePath path2"));
        assert_eq!(log[2], "PushClipPath path2");
        assert_eq!(log.last().map(String::as_str), Some("PopClip"));
        assert_eq!(log.iter().filter(|l| l.starts_with("PushTransform")).count(), 2);
        assert_eq!(log.iter().filter(|l| *l == "PopTransform").count(), 2);
    }
}
