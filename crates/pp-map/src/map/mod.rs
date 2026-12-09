//! `Map` (`MapModel/Map.cs`): the model of an orienteering map. Batch 6 of phase 3 ported its core for the OCAD
//! importer; batch 7 completes it, with the map's undo manager and the EPSG authority codes.
//!
//! Ported here:
//!
//! - [`Map`]: the colors, symbol definitions and symbols with their identities, the hidden definitions, the
//!   scales, print area, file information, templates, real-world coordinates, GPS reference, metric, the
//!   hiding of templates and layout, the color matrix, the missing fonts and not renderable objects, the OCAD
//!   setup and symbol header kept for round trips, the image and layout definitions, `Clear`, `Clone`, and the
//!   color, symbol and definition operations (`AddColor` and its siblings, `RemoveColorAtIndex`,
//!   `ChangeColorAtIndex`, `AddSymbol` (also holes), `RemoveSymbol`, `AddSymdef`, `RemoveSymdef`,
//!   `SymdefFromSymbolId`, `GetFreeSymbolId`, `SymColorFromOcadID`, `SymColorFromSymColor`, `SymdefsUsingColor`,
//!   `GraphicsSymbolsUsingColor`, `SetSymdefVisible`, `IsSymdefVisible`, `GetHighestSortOrder`, `Bounds`);
//! - the locks: `Read` and `CancellableRead` are `&self`, `Write` is `&mut self`, and `Write()` and
//!   `UndoableWrite(name)` are the guards [`Map::write`] and [`Map::undoable_write`] (see below);
//! - the undo manager of the map ([`undo::UndoMgr`], all of `UndoMgr.cs`) and the undo actions of the map
//!   (`actions`), the change events and dirty areas (`SetDirty`, `OnMapChanged`, `OnSymdefsChanged`);
//! - the templates: [`TemplateInfo`] (with the world file constructor and `CalculateTransform`), the file
//!   loader [`FileLoader`], [`LoadingError`], [`TemplateLoadInfo`] and the loaded templates (`LoadedTemplate`,
//!   `UnloadableTemplate`, `BitmapTemplate`, `OcadFileTemplate`) in `templates`; `TryLoadTemplate`,
//!   `GetTemplateLoadInfo`, `AnyVisibleTemplates`, `GetBoundsIncludingTemplates`, `GetReferencedFiles`;
//! - [`ColorMatrix`] and `TransformColor`, [`Map::map_to_real_world_transform`] and
//!   [`Map::real_world_to_map_transform`];
//! - drawing over the `GraphicsTarget` trait (`Draw`, `DrawHighlightedSymbols`, `SymbolsWithinRect`, `HitTest`)
//!   in `draw`;
//! - [`MapCore`]: the part of the map that its colors, definitions and symbols refer to (the [`MapContext`] of
//!   batch 3), so that they hold no reference to the whole map and there is no reference cycle: the identity,
//!   the colors, the metric, the color matrix and the cached highlight pens and brushes (`GetHighlightPen` and
//!   its siblings);
//! - [`RealWorldCoords`] (with the `Epsg` setter), [`GpsReferencePoint`], [`GpsReferenceInfo`] and
//!   [`MapProjectionType`];
//! - [`authority_codes::AuthorityCodeHandler`] (`Projections/AuthorityCodeHandler.cs` and its table);
//! - `OcadToProj4Projection.Proj4StringFromOcadProjectionId` of `MapProjection.cs` and its table.
//!
//! Deferred (nothing of the "Left for batch 7" list of batch 6 is missing otherwise):
//!
//! - `ProjectionUtil` (`CalcGridScaleFactor`, `GetTransformBetweenProjections`, `GetProjection`,
//!   `ProcessProj4`) is now [`crate::projection`] (batch 9, over `proj4rs`), which uses the authority codes of
//!   this module; the grid scale factor of the pseudo-Mercator grids 64000 and 65000 is set by the OCAD importer;
//! - the text and image bitmap symbols (batch 11b) take their font metrics from the text metrics of the map, which
//!   [`MapCore`] gives them ([`MapContext::text_metrics`]); `GetReferencedFiles` includes the files of the image
//!   bitmap symbols;
//! - the pixel work of drawing (rasterizing, the `GraphicsTarget` of a real back end) is batch 10; the drawing
//!   here is complete over the trait. `Dispose` is `Drop`.
//!
//! Decisions:
//!
//! - **Locks become borrowing** (D13): everything is `Send + Sync`, a reader takes `&Map`, a writer `&mut Map`
//!   (put the map in an `RwLock` to share it). `using (map.Write()) { ... }` is
//!   `{ let mut w = map.write(); w.set_map_scale(...); }`: the guard derefs to the map and, when dropped,
//!   calls [`Map::finish_write`], which sends the change events. `using (map.UndoableWrite("name")) { ... }` is
//!   `{ let mut w = map.undoable_write("name"); ... }`: the guard begins an undo command and, when dropped, ends
//!   it and finishes the write. Without a guard the changes are made all the same and the dirty state
//!   accumulates until [`Map::finish_write`] (so the importer needs no guard).
//! - **The undo manager** is owned by the map ([`Map::set_undo_mgr`], [`Map::undo_mgr`], [`Map::undo_mgr_mut`]),
//!   because the actions need `&mut Map`; [`Map::undo`], [`Map::redo`] and [`Map::rollback`] run it (taking it
//!   out of the map while the actions run, so they are not recorded again) and then finish the write. As in C#,
//!   a change that is recorded outside a command (a persistent action with no `undoable_write`) is an error:
//!   it panics with the message of the `ApplicationException`. `Clear` removes the undo manager, as in C#.
//!   A removed symbol or definition that is undoable is held by its undo action; see [`Map::remove_symbol`].
//! - **Change events**: listeners ([`Map::on_map_changed`], [`Map::on_symdefs_changed`]) run in
//!   [`Map::finish_write`]; the accumulated change can also be read as data ([`Map::pending_change`]). The
//!   cached `Bounds` of C# is not kept: the bounds are computed on each call.
//! - The colors are `Arc<SymColor>` shared by identity; `SymColor` has interior mutability so that
//!   `ChangeColorAtIndex` changes a color in place and every definition and symbol that holds it sees the
//!   change. The map sets the transformation of its color matrix on each color.
//! - A template whose file the loader cannot find is a [`LoadingError`]; a map made with [`Map::new`] has no file
//!   loader (use [`Map::with_file_loader`]).

mod actions;
pub mod authority_codes;
mod draw;
mod projection_table;
pub mod templates;
pub mod undo;

pub use actions::ColorSnapshot;
pub use templates::{
    FileKind, FileLoader, FileLoaderProvider, LoadedTemplate, LoadingError, TemplateInfo, TemplateLoadInfo,
};

use crate::ocad::format::{OcadSetup, OcadSymbolHeader};
use crate::sym_def::{ImageSymDef, SymDefHandle, SymDefId};
use crate::sym_path::DistanceMetric;
use crate::symbol::{ImageBitmapSymbol, MapContext, MapRef, Symbol, SymbolHitOrder, SymbolId};
use actions::MapAction;
use authority_codes::AuthorityCodeHandler;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::errors::{InvalidOperationException, MapUsageException};
use pp_graphics::geometry::{PointF, RectangleF};
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget, TextMetrics};
use pp_graphics::graphics_util::{LineStyle, MITER_LIMIT, create_solid_pen};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::matrix::{Matrix, MatrixOrder};
use pp_graphics::rect_set::RectSet;
use pp_graphics::sym_color::{ColorTransform, MapId, SymColor, SymLayer};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use templates::LoadedTemplate as Loaded;
use undo::{ApplicationException, UndoMgr};

pub use crate::render_options::{HighlightOptions, MapHitTestOptions, RenderOptions, RenderTemplateOption};

/// The next map identity.
static NEXT_MAP_ID: AtomicU64 = AtomicU64::new(1);

/// The Proj4 string of an OCAD grid and zone number, `None` if unknown
/// (`OcadToProj4Projection.Proj4StringFromOcadProjectionId`).
pub fn proj4_string_from_ocad_projection_id(ocad_projection_id: i32) -> Option<&'static str> {
    projection_table::PROJECTION_MAPPING
        .binary_search_by_key(&ocad_projection_id, |(id, _)| *id)
        .ok()
        .map(|index| projection_table::PROJECTION_MAPPING[index].1)
}

/// A color matrix (`ColorMatrix`): 5 by 5 entries that transform the colors when the map is rendered.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColorMatrix {
    /// The entries, row by row.
    entries: [[f32; 5]; 5],
}

impl ColorMatrix {
    /// A matrix of zeros (`new ColorMatrix()`).
    pub fn new() -> ColorMatrix {
        ColorMatrix::default()
    }

    /// A matrix with the given rows (`new ColorMatrix(float[][])`).
    pub fn from_rows(entries: [[f32; 5]; 5]) -> ColorMatrix {
        ColorMatrix { entries }
    }

    /// The entries, row by row (`Elements`).
    pub fn elements(&self) -> [[f32; 5]; 5] {
        self.entries
    }

    /// An entry (`this[i, j]`); 0 outside the matrix.
    pub fn get(&self, i: usize, j: usize) -> f32 {
        self.entries.get(i).and_then(|row| row.get(j)).copied().unwrap_or(0.0)
    }

    /// Sets an entry (`this[i, j]`); nothing outside the matrix.
    pub fn set(&mut self, i: usize, j: usize, value: f32) {
        if let Some(entry) = self.entries.get_mut(i).and_then(|row| row.get_mut(j)) {
            *entry = value;
        }
    }

    /// Whether two optional matrices are equal; two `None` are (`ColorMatrix.Equal`).
    pub fn equal(mat1: Option<&ColorMatrix>, mat2: Option<&ColorMatrix>) -> bool {
        mat1 == mat2
    }

    /// The color transformed by the matrix (the body of `Map.TransformColor`).
    fn transform(&self, color_in: CmykColor) -> CmykColor {
        let (red_in, green_in, blue_in) = (color_in.red(), color_in.green(), color_in.blue());
        let m = &self.entries;
        let red_out = red_in * m[0][0] + green_in * m[1][0] + blue_in * m[2][0] + m[4][0];
        let green_out = red_in * m[0][1] + green_in * m[1][1] + blue_in * m[2][1] + m[4][1];
        let blue_out = red_in * m[0][2] + green_in * m[1][2] + blue_in * m[2][2] + m[4][2];
        CmykColor::from_rgb(red_out, green_out, blue_out)
    }
}

/// A symbol that a hit test found (`SymbolHit`).
#[derive(Debug, Clone, Copy)]
pub struct SymbolHit<'a> {
    /// The symbol that was hit; the hole when a hole of an area was hit.
    pub symbol: &'a dyn Symbol,
    /// The distance from the point to the symbol.
    pub distance: f32,
    /// The layer of the symbol (0 is the top).
    pub layer: i32,
}

impl SymbolHit<'_> {
    /// The order of the hit among the kinds of symbols (`HitOrder`, `internal` in C#).
    pub fn hit_order(&self) -> SymbolHitOrder {
        self.symbol.hit_order()
    }
}

/// What a change of the map affected (`MapChangedEventArgs`).
#[derive(Debug, Clone, PartialEq)]
pub struct MapChangedEventArgs {
    /// If true, everything may have changed; otherwise only the changed area (`AllChanged`).
    pub all_changed: bool,
    /// The area of the map that changed, when not everything did (`ChangedArea`).
    pub changed_area: Option<RectSet>,
}

impl MapChangedEventArgs {
    /// A change of everything (`MapChangedEventArgs()`).
    pub fn all() -> MapChangedEventArgs {
        MapChangedEventArgs { all_changed: true, changed_area: None }
    }

    /// A change of an area (`MapChangedEventArgs(changedArea)`).
    pub fn area(changed_area: Option<RectSet>) -> MapChangedEventArgs {
        MapChangedEventArgs { all_changed: false, changed_area }
    }
}

/// The function that a drawing calls now and then to see if it was canceled (`Action throwOnCancel`): it returns
/// `Err(GraphicsError::Canceled)` to stop.
pub type ThrowOnCancel<'a> = Option<&'a dyn Fn() -> GraphicsResult<()>>;

/// A listener of `OnMapChanged`.
pub type MapChangedHandler = Box<dyn Fn(&Map, &MapChangedEventArgs) + Send + Sync>;

/// A listener of `OnSymdefsChanged`.
pub type SymdefsChangedHandler = Box<dyn Fn(&Map) + Send + Sync>;

/// The flag that a reader of the map polls to see if it should stop (`CancellationToken`), the one of the
/// graphics crate. Under borrowing a reader is never cancelled by a writer (`CancellableRead` is a plain `&self`),
/// so a reader that wants cancellation makes its own token.
pub use pp_graphics::recording_graphics_target::CancellationToken;

/// Options of [`Map::clone_map`] (`Map.CloneOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CloneOptions {
    /// Whether to copy the color table (`CloneColors`).
    pub clone_colors: bool,
}

/// Whether a map has a projection (`MapProjectionType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MapProjectionType {
    /// No projection.
    #[default]
    None,
    /// A projection that is not known.
    Unknown,
    /// A known projection, with a Proj4 string.
    Known,
}

/// Information about real-world coordinates (`RealWorldCoords`).
#[derive(Debug, Clone, PartialEq)]
pub struct RealWorldCoords {
    /// Whether real-world coordinates are on (`RealWorldOn`).
    pub real_world_on: bool,
    /// The horizontal offset (`RealWorldOffsetX`).
    pub real_world_offset_x: f64,
    /// The vertical offset (`RealWorldOffsetY`).
    pub real_world_offset_y: f64,
    /// The local horizontal offset (`RealWorldLocalOffsetX`).
    pub real_world_local_offset_x: f64,
    /// The local vertical offset (`RealWorldLocalOffsetY`).
    pub real_world_local_offset_y: f64,
    /// The angle in degrees (`RealWorldAngle`).
    pub real_world_angle: f64,
    /// The grid distance in the real world (`RealWorldGridDistance`).
    pub real_world_grid_distance: f64,
    /// The grid distance on paper (`PaperGridDistance`).
    pub paper_grid_distance: f64,
    /// The grid scale factor, 1 except for pseudo-Mercator (`GridScaleFactor`).
    pub grid_scale_factor: f64,
    /// The OCAD grid and zone number, 0 for none (`realWorldGridAndZone`).
    real_world_grid_and_zone: i32,
    /// The EPSG number, 0 for none (`epsg`).
    epsg: i32,
    /// The Proj4 string (`proj4`).
    proj4: Option<String>,
}

impl Default for RealWorldCoords {
    /// Grid distances 100 and 10, scale factor 1, everything else off (`RealWorldCoords()`).
    fn default() -> RealWorldCoords {
        RealWorldCoords {
            real_world_on: false,
            real_world_offset_x: 0.0,
            real_world_offset_y: 0.0,
            real_world_local_offset_x: 0.0,
            real_world_local_offset_y: 0.0,
            real_world_angle: 0.0,
            real_world_grid_distance: 100.0,
            paper_grid_distance: 10.0,
            grid_scale_factor: 1.0,
            real_world_grid_and_zone: 0,
            epsg: 0,
            proj4: None,
        }
    }
}

impl RealWorldCoords {
    /// The default coordinates (`new RealWorldCoords()`).
    pub fn new() -> RealWorldCoords {
        RealWorldCoords::default()
    }

    /// The kind of projection (`ProjectionType`).
    pub fn projection_type(&self) -> MapProjectionType {
        if self.proj4.as_deref().is_some_and(|p| !p.is_empty()) {
            MapProjectionType::Known
        } else if self.real_world_grid_and_zone == 0 || self.real_world_grid_and_zone == 1000 {
            MapProjectionType::None
        } else {
            MapProjectionType::Unknown
        }
    }

    /// The OCAD grid and zone number (`RealWorldGridAndZone`).
    pub fn real_world_grid_and_zone(&self) -> i32 {
        self.real_world_grid_and_zone
    }

    /// Sets the OCAD grid and zone number and the Proj4 string that it maps to (`RealWorldGridAndZone`).
    pub fn set_real_world_grid_and_zone(&mut self, value: i32) {
        self.real_world_grid_and_zone = value;
        self.proj4 = proj4_string_from_ocad_projection_id(value).map(str::to_string);
    }

    /// The EPSG number (`Epsg`).
    pub fn epsg(&self) -> i32 {
        self.epsg
    }

    /// Sets the EPSG number and the Proj4 string of its authority code, `None` when the code is not in the table
    /// (`Epsg` setter); the OCAD grid and zone number is cleared.
    pub fn set_epsg(&mut self, value: i32) {
        self.real_world_grid_and_zone = 0;
        self.epsg = value;
        self.proj4 = AuthorityCodeHandler::instance().get(&format!("EPSG:{value}")).map(str::to_string);
    }

    /// The Proj4 string (`Proj4String`).
    pub fn proj4_string(&self) -> Option<&str> {
        self.proj4.as_deref()
    }

    /// Sets the Proj4 string and clears the OCAD and EPSG numbers (`Proj4String`).
    pub fn set_proj4_string(&mut self, value: Option<String>) {
        self.real_world_grid_and_zone = 0;
        self.epsg = 0;
        self.proj4 = value;
    }
}

/// A GPS reference point (`GpsReferencePoint`).
#[derive(Debug, Clone, PartialEq)]
pub struct GpsReferencePoint {
    /// The name (`Name`).
    pub name: Option<String>,
    /// The map coordinate (`MapCoord`).
    pub map_coord: PointF,
    /// The longitude (`Longitude`).
    pub longitude: f64,
    /// The latitude (`Latitude`).
    pub latitude: f64,
    /// Whether the point is active (`Active`).
    pub active: bool,
}

/// The GPS reference of a map (`GpsReferenceInfo`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GpsReferenceInfo {
    /// Whether the GPS reference is on (`GpsReferenceOn`).
    pub gps_reference_on: bool,
    /// The angle (`Angle`).
    pub angle: f32,
    /// The reference points, `None` for none (`ReferencePoints`).
    pub reference_points: Option<Vec<GpsReferencePoint>>,
}

/// The highlight colors of `Map` (`HighlightColor` and its siblings, `internal` in C#).
mod highlight {
    use pp_graphics::cmyk_color::CmykColor;

    /// `HighlightDimColor`.
    pub(super) fn dim() -> CmykColor {
        CmykColor::from_rgba(1.0, 0.0, 0.0, 0.25)
    }

    /// `HoleHighlightColor`.
    pub(super) fn hole() -> CmykColor {
        CmykColor::from_rgba(1.0, 0.3333, 0.0, 1.0)
    }

    /// `HoleHighlightDimColor`.
    pub(super) fn hole_dim() -> CmykColor {
        CmykColor::from_rgba(1.0, 0.3333, 0.0, 0.33)
    }
}

/// The part of a map that its colors, definitions and symbols refer to (the [`MapContext`] of the map).
#[derive(Debug)]
pub struct MapCore {
    /// The identity of the map.
    id: MapId,
    /// The colors, lowest layer first (`colors`).
    colors: RwLock<Vec<Arc<SymColor>>>,
    /// Whether line distances use the Euclidean metric (`useEuclideanMetric`).
    use_euclidean_metric: AtomicBool,
    /// The color matrix that transforms the colors when rendering, shared with the transformation of the colors
    /// (`colorMatrix`).
    color_matrix: Arc<RwLock<Option<ColorMatrix>>>,
    /// The highlight pens by width, join and cap (`highlightPens`).
    highlight_pens: Mutex<Vec<(f32, LineJoinMode, LineCapMode, GraphicsKey)>>,
    /// The hole highlight pens by width (`holeHighlightPens`).
    hole_highlight_pens: Mutex<Vec<(f32, GraphicsKey)>>,
    /// `highlightBrush`.
    highlight_brush: GraphicsKey,
    /// `highlightDimBrush`.
    highlight_dim_brush: GraphicsKey,
    /// `holeHighlightBrush`.
    hole_highlight_brush: GraphicsKey,
    /// `holeHighlightDimBrush`.
    hole_highlight_dim_brush: GraphicsKey,
    /// The source of text metrics of the map (`textMetricsProvider`), for its text definitions and symbols.
    text_metrics: TextMetricsHandle,
}

/// The text metrics of a map, with a `Debug` that shows nothing of them.
#[derive(Clone)]
struct TextMetricsHandle(Arc<dyn TextMetrics>);

impl fmt::Debug for TextMetricsHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TextMetrics")
    }
}

impl MapCore {
    /// A new core with a new identity, no colors and a source of text metrics.
    fn new(text_metrics: Arc<dyn TextMetrics>) -> MapCore {
        MapCore {
            id: MapId(NEXT_MAP_ID.fetch_add(1, Ordering::Relaxed)),
            colors: RwLock::new(Vec::new()),
            use_euclidean_metric: AtomicBool::new(false),
            color_matrix: Arc::new(RwLock::new(None)),
            highlight_pens: Mutex::new(Vec::new()),
            hole_highlight_pens: Mutex::new(Vec::new()),
            highlight_brush: GraphicsKey::new(),
            highlight_dim_brush: GraphicsKey::new(),
            hole_highlight_brush: GraphicsKey::new(),
            hole_highlight_dim_brush: GraphicsKey::new(),
            text_metrics: TextMetricsHandle(text_metrics),
        }
    }

    /// The transformation of the colors by the color matrix, shared by the colors of the map.
    fn color_transform(&self) -> ColorTransform {
        let matrix = Arc::clone(&self.color_matrix);
        ColorTransform::new(move |color| match matrix.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
            None => color,
            Some(m) => m.transform(color),
        })
    }

    /// The colors (a copy of the list).
    fn color_list(&self) -> Vec<Arc<SymColor>> {
        self.colors.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The brush of a color, created on the target when missing.
    fn brush(&self, g: &mut dyn GraphicsTarget, key: GraphicsKey, color: CmykColor) -> GraphicsResult<GraphicsKey> {
        if !g.has_brush(key)? {
            g.create_solid_brush(key, color)?;
        }
        Ok(key)
    }

    /// The brush for the highlight of holes (`GetHoleHighlightBrush`).
    pub fn get_hole_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        self.brush(g, self.hole_highlight_brush, highlight::hole())
    }
}

impl MapContext for MapCore {
    /// The color transformed by the color matrix of the map, if any (`TransformColor`).
    fn transform_color(&self, color: CmykColor) -> CmykColor {
        match self.color_matrix.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
            None => color,
            Some(matrix) => matrix.transform(color),
        }
    }

    /// A cached pen of the highlight color (`GetHighlightPen`).
    fn get_highlight_pen(
        &self,
        g: &mut dyn GraphicsTarget,
        width: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> GraphicsResult<GraphicsKey> {
        let pen = {
            let mut pens = self.highlight_pens.lock().unwrap_or_else(PoisonError::into_inner);
            match pens.iter().find(|(w, j, c, _)| *w == width && *j == line_join && *c == line_cap) {
                Some((_, _, _, key)) => *key,
                None => {
                    let key = GraphicsKey::new();
                    pens.push((width, line_join, line_cap, key));
                    key
                }
            }
        };
        if !g.has_pen(pen)? {
            g.create_pen(pen, self.highlight_color(), width, line_cap, line_join, MITER_LIMIT)?;
        }
        Ok(pen)
    }

    /// A cached pen of the hole highlight color (`GetHoleHighlightPen`).
    fn get_hole_highlight_pen(&self, g: &mut dyn GraphicsTarget, width: f32) -> GraphicsResult<GraphicsKey> {
        let pen = {
            let mut pens = self.hole_highlight_pens.lock().unwrap_or_else(PoisonError::into_inner);
            match pens.iter().find(|(w, _)| *w == width) {
                Some((_, key)) => *key,
                None => {
                    let key = GraphicsKey::new();
                    pens.push((width, key));
                    key
                }
            }
        };
        if !g.has_pen(pen)? {
            create_solid_pen(g, pen, highlight::hole(), width, LineStyle::Mitered)?;
        }
        Ok(pen)
    }

    /// `GetDimHighlightBrush`.
    fn get_dim_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        self.brush(g, self.highlight_dim_brush, highlight::dim())
    }

    /// `GetDimHoleHighlightBrush`.
    fn get_dim_hole_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        self.brush(g, self.hole_highlight_dim_brush, highlight::hole_dim())
    }

    /// The identity of the map.
    fn map_id(&self) -> MapId {
        self.id
    }

    /// `GetHighlightBrush`.
    fn get_highlight_brush(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
        self.brush(g, self.highlight_brush, self.highlight_color())
    }

    /// `UseEuclideanMetric`.
    fn use_euclidean_metric(&self) -> bool {
        self.use_euclidean_metric.load(Ordering::Relaxed)
    }

    /// The colors, lowest first.
    fn colors(&self) -> Vec<Arc<SymColor>> {
        self.color_list()
    }

    /// The text metrics of the map (`TextMetricsProvider`).
    fn text_metrics(&self) -> Option<Arc<dyn TextMetrics>> {
        Some(Arc::clone(&self.text_metrics.0))
    }
}

/// The changes that the writes since the last [`Map::finish_write`] made, as data (`mapDirty`, `allDirty`,
/// `dirtyArea` and `symdefsDirty`).
#[derive(Debug, Clone, Default)]
struct DirtyState {
    /// Something that affects the drawing changed.
    map_dirty: bool,
    /// All of the map must be considered dirty.
    all_dirty: bool,
    /// When `map_dirty` and not `all_dirty`, the area that is dirty.
    dirty_area: Option<RectSet>,
    /// The definitions or the colors changed.
    symdefs_dirty: bool,
}

/// What the next [`Map::finish_write`] will report (see [`Map::pending_change`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PendingChange {
    /// The `OnMapChanged` event that will be sent, `None` when the map did not change.
    pub map_changed: Option<MapChangedEventArgs>,
    /// Whether `OnSymdefsChanged` will be sent.
    pub symdefs_changed: bool,
}

/// An orienteering map: colors, symbol definitions, symbols and their settings (`Map`).
pub struct Map {
    /// The part that the colors, definitions and symbols refer to.
    core: Arc<MapCore>,
    /// The definitions, in order (`symdefs`).
    symdefs: Vec<SymDefHandle>,
    /// The symbols, in order (`symbols`).
    symbols: Vec<Box<dyn Symbol>>,
    /// The visibility of the definitions that were set; missing means visible (`hiddenSymbols`).
    hidden_symbols: HashMap<SymDefId, bool>,
    /// The file information (`fileInformation`).
    file_information: Option<String>,
    /// The map scale (`mapScale`).
    map_scale: f32,
    /// The print scale (`printScale`).
    print_scale: f32,
    /// The print area; empty means the whole map (`printArea`).
    print_area: RectangleF,
    /// The templates, top to bottom, `None` for none (`templates`).
    templates: Option<Vec<TemplateInfo>>,
    /// The loaded templates, loaded on demand; `None` while not loaded, `None` for a template that is not
    /// visible (`loadedTemplates`).
    loaded_templates: Mutex<Option<Vec<Option<Arc<Loaded>>>>>,
    /// Whether all templates are hidden (`templatesHidden`).
    templates_hidden: bool,
    /// Whether all layout objects are hidden (`layoutHidden`).
    layout_hidden: bool,
    /// The real-world coordinates (`realWorldCoords`).
    real_world_coords: RealWorldCoords,
    /// The GPS reference (`gpsReferenceInfo`).
    gps_reference_info: GpsReferenceInfo,
    /// The source of text metrics (`textMetricsProvider`).
    text_metrics_provider: Arc<dyn TextMetrics>,
    /// The loader of the files that the map refers to (`fileLoader`).
    file_loader: Option<Arc<dyn FileLoader>>,
    /// The color of the layout layer (`LayoutColor`).
    layout_color: Arc<SymColor>,
    /// The color of the image layer (`ImageColor`).
    image_color: Arc<SymColor>,
    /// The definition of layout objects, created on demand (`layoutSymDef`).
    layout_symdef: Option<Arc<ImageSymDef>>,
    /// The definition of image objects, created on demand (`imageSymDef`).
    image_symdef: Option<Arc<ImageSymDef>>,
    /// The OCAD setup kept for round trips (`ocadSetupStructure`).
    ocad_setup_structure: Option<OcadSetup>,
    /// The OCAD symbol header kept for round trips (`ocadSymbolHeader`).
    ocad_symbol_header: Option<OcadSymbolHeader>,
    /// The objects that cannot be rendered correctly (`nonRenderableObjects`).
    pub(crate) non_renderable_objects: Vec<String>,
    /// The fonts used by the map that are not installed (`missingFonts`).
    pub(crate) missing_fonts: Vec<String>,
    /// The undo manager; changes are recorded with it when it is there (`undoMgr`).
    undo_mgr: Option<UndoMgr<Map>>,
    /// The cookie of the next undoable write (`undoCookie`).
    undo_cookie: i32,
    /// The changes since the last `finish_write`.
    dirty: DirtyState,
    /// The listeners of `OnMapChanged`.
    map_changed_handlers: Vec<MapChangedHandler>,
    /// The listeners of `OnSymdefsChanged`.
    symdefs_changed_handlers: Vec<SymdefsChangedHandler>,
    /// The pen that draws the bounds of symbols (`boundsPenKey`).
    pub(crate) bounds_pen_key: GraphicsKey,
}

impl fmt::Debug for Map {
    /// The counts and the main settings.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Map")
            .field("id", &self.core.id)
            .field("colors", &self.core.color_list().len())
            .field("symdefs", &self.symdefs.len())
            .field("symbols", &self.symbols.len())
            .field("map_scale", &self.map_scale)
            .finish()
    }
}

/// The guard of `Map.Write()`: the map for changing; when it is dropped the changes are reported
/// ([`Map::finish_write`]).
pub struct WriteGuard<'a> {
    /// The map.
    map: &'a mut Map,
}

impl Deref for WriteGuard<'_> {
    type Target = Map;

    /// The map.
    fn deref(&self) -> &Map {
        self.map
    }
}

impl DerefMut for WriteGuard<'_> {
    /// The map, for changing.
    fn deref_mut(&mut self) -> &mut Map {
        self.map
    }
}

impl Drop for WriteGuard<'_> {
    /// Reports the changes (`FinishWrite`).
    fn drop(&mut self) {
        self.map.finish_write();
    }
}

/// The guard of `Map.UndoableWrite(name)`: the map for changing, with the changes recorded as one undo command;
/// when it is dropped the command ends and the changes are reported.
pub struct UndoableWriteGuard<'a> {
    /// The map.
    map: &'a mut Map,
    /// The cookie of the command; `None` when the map has no undo manager, so that nothing is recorded.
    cookie: Option<i32>,
}

impl Deref for UndoableWriteGuard<'_> {
    type Target = Map;

    /// The map.
    fn deref(&self) -> &Map {
        self.map
    }
}

impl DerefMut for UndoableWriteGuard<'_> {
    /// The map, for changing.
    fn deref_mut(&mut self) -> &mut Map {
        self.map
    }
}

impl Drop for UndoableWriteGuard<'_> {
    /// Ends the undo command and reports the changes (`FinishUndoableWrite`). A command that was already ended
    /// (by a rollback inside the write) is not an error here.
    fn drop(&mut self) {
        if let (Some(cookie), Some(mgr)) = (self.cookie, self.map.undo_mgr.as_mut()) {
            let _ = mgr.end_command(cookie);
        }
        self.map.finish_write();
    }
}

impl Map {
    /// An empty map with a source of text metrics and no file loader (`new Map(textMetricsProvider, fileLoader)`
    /// with no loader).
    pub fn new(text_metrics_provider: Arc<dyn TextMetrics>) -> Map {
        Map::with_file_loader(text_metrics_provider, None)
    }

    /// An empty map with a source of text metrics and a file loader (`new Map(textMetricsProvider,
    /// fileLoader)`).
    pub fn with_file_loader(
        text_metrics_provider: Arc<dyn TextMetrics>,
        file_loader: Option<Arc<dyn FileLoader>>,
    ) -> Map {
        Map {
            core: Arc::new(MapCore::new(Arc::clone(&text_metrics_provider))),
            symdefs: Vec::new(),
            symbols: Vec::new(),
            hidden_symbols: HashMap::new(),
            file_information: None,
            map_scale: 0.0,
            print_scale: 0.0,
            print_area: RectangleF::default(),
            templates: None,
            loaded_templates: Mutex::new(None),
            templates_hidden: false,
            layout_hidden: false,
            real_world_coords: RealWorldCoords::new(),
            gps_reference_info: GpsReferenceInfo::default(),
            text_metrics_provider,
            file_loader,
            layout_color: Arc::new(SymColor::new(SymLayer::Layout)),
            image_color: Arc::new(SymColor::new(SymLayer::Image)),
            layout_symdef: None,
            image_symdef: None,
            ocad_setup_structure: None,
            ocad_symbol_header: None,
            non_renderable_objects: Vec::new(),
            missing_fonts: Vec::new(),
            undo_mgr: None,
            undo_cookie: 332,
            dirty: DirtyState::default(),
            map_changed_handlers: Vec::new(),
            symdefs_changed_handlers: Vec::new(),
            bounds_pen_key: GraphicsKey::new(),
        }
    }

    /// The core of the map as the context of its colors, definitions and symbols.
    pub fn context(&self) -> MapRef {
        let core: Arc<MapCore> = Arc::clone(&self.core);
        core
    }

    /// The core of the map.
    pub fn core(&self) -> &Arc<MapCore> {
        &self.core
    }

    /// The identity of the map.
    pub fn id(&self) -> MapId {
        self.core.id
    }

    /// The loader of the files that the map refers to (`FileLoader`).
    pub fn file_loader(&self) -> Option<&Arc<dyn FileLoader>> {
        self.file_loader.as_ref()
    }

    // ---- The locks, the dirty state and the events ----

    /// `Map.Write()`: the map for changing. The guard reports the changes when it is dropped.
    pub fn write(&mut self) -> WriteGuard<'_> {
        WriteGuard { map: self }
    }

    /// `Map.UndoableWrite(commandName)`: the map for changing, with the changes recorded as one undo command
    /// that has the given name. The guard ends the command and reports the changes when it is dropped. With no
    /// undo manager nothing is recorded (C# would throw a `NullReferenceException`).
    ///
    /// # Panics
    ///
    /// When an undo command is already in progress (the `ApplicationException` of C#); use
    /// [`Map::try_undoable_write`] to get the error.
    pub fn undoable_write(&mut self, command_name: &str) -> UndoableWriteGuard<'_> {
        match self.try_undoable_write(command_name) {
            Ok(guard) => guard,
            Err(e) => panic!("{}", e.message),
        }
    }

    /// Like [`Map::undoable_write`], with an error when an undo command is already in progress.
    pub fn try_undoable_write(&mut self, command_name: &str) -> Result<UndoableWriteGuard<'_>, ApplicationException> {
        let cookie = self.undo_cookie;
        self.undo_cookie += 1;
        let cookie = match self.undo_mgr.as_mut() {
            Some(mgr) => {
                mgr.begin_command(cookie, command_name)?;
                Some(cookie)
            }
            None => None,
        };
        Ok(UndoableWriteGuard { map: self, cookie })
    }

    /// What the next [`Map::finish_write`] will report, `None` when the map is clean.
    pub fn pending_change(&self) -> Option<PendingChange> {
        let d = &self.dirty;
        if !(d.map_dirty || d.symdefs_dirty) {
            return None;
        }
        // If the definitions changed, anything could change.
        let was_all_dirty = d.all_dirty || d.symdefs_dirty;
        let map_changed =
            if was_all_dirty { MapChangedEventArgs::all() } else { MapChangedEventArgs::area(d.dirty_area.clone()) };
        Some(PendingChange { map_changed: Some(map_changed), symdefs_changed: d.symdefs_dirty })
    }

    /// Reports the changes made since the last report to the listeners and clears them (`FinishWrite`). The
    /// guards call it; call it yourself after changes made with no guard.
    pub fn finish_write(&mut self) {
        let Some(change) = self.pending_change() else {
            self.dirty = DirtyState::default();
            return;
        };
        self.dirty = DirtyState::default();
        if let Some(args) = &change.map_changed {
            for handler in &self.map_changed_handlers {
                handler(self, args);
            }
        }
        if change.symdefs_changed {
            for handler in &self.symdefs_changed_handlers {
                handler(self);
            }
        }
    }

    /// Adds a listener of `OnMapChanged`.
    pub fn on_map_changed(&mut self, handler: impl Fn(&Map, &MapChangedEventArgs) + Send + Sync + 'static) {
        self.map_changed_handlers.push(Box::new(handler));
    }

    /// Adds a listener of `OnSymdefsChanged`.
    pub fn on_symdefs_changed(&mut self, handler: impl Fn(&Map) + Send + Sync + 'static) {
        self.symdefs_changed_handlers.push(Box::new(handler));
    }

    /// Sets the entire map as potentially dirty (`SetDirty()`).
    pub(crate) fn set_dirty(&mut self) {
        self.dirty.map_dirty = true;
        self.dirty.all_dirty = true;
        self.dirty.dirty_area = None;
    }

    /// Adds a rectangle to the dirty area (`SetDirty(RectangleF)`).
    pub(crate) fn set_dirty_rect(&mut self, dirty_rect: RectangleF) {
        self.dirty.map_dirty = true;
        if !self.dirty.all_dirty {
            match &mut self.dirty.dirty_area {
                None => self.dirty.dirty_area = Some(RectSet::from_rect(dirty_rect)),
                Some(area) => area.add(dirty_rect),
            }
        }
    }

    // ---- The undo manager ----

    /// Sets or removes the undo manager (`UndoMgr` setter).
    pub fn set_undo_mgr(&mut self, undo_mgr: Option<UndoMgr<Map>>) {
        self.undo_mgr = undo_mgr;
    }

    /// The undo manager (`UndoMgr` getter); `None` while the map runs an undo, a redo or a rollback.
    pub fn undo_mgr(&self) -> Option<&UndoMgr<Map>> {
        self.undo_mgr.as_ref()
    }

    /// The undo manager, for `MarkClean`, `Clear` and the other operations that do not need the map.
    pub fn undo_mgr_mut(&mut self) -> Option<&mut UndoMgr<Map>> {
        self.undo_mgr.as_mut()
    }

    /// Takes the undo manager away from the map.
    pub fn take_undo_mgr(&mut self) -> Option<UndoMgr<Map>> {
        self.undo_mgr.take()
    }

    /// Runs an operation of the undo manager on the map, with the manager taken out of the map so that what the
    /// actions do is not recorded again, and reports the changes.
    fn with_undo_mgr(
        &mut self,
        operation: impl FnOnce(&mut UndoMgr<Map>, &mut Map) -> Result<(), ApplicationException>,
    ) -> Result<(), ApplicationException> {
        let Some(mut mgr) = self.undo_mgr.take() else {
            return Err(ApplicationException::new("The map has no undo manager."));
        };
        let result = operation(&mut mgr, self);
        self.undo_mgr = Some(mgr);
        self.finish_write();
        result
    }

    /// Undoes the last command (`UndoMgr.Undo()` inside `Map.Write()`).
    pub fn undo(&mut self) -> Result<(), ApplicationException> {
        self.with_undo_mgr(|mgr, map| mgr.undo(map))
    }

    /// Redoes the command that was last undone (`UndoMgr.Redo()` inside `Map.Write()`).
    pub fn redo(&mut self) -> Result<(), ApplicationException> {
        self.with_undo_mgr(|mgr, map| mgr.redo(map))
    }

    /// Rolls back the command in progress (`UndoMgr.Rollback()` inside `Map.Write()`).
    pub fn rollback(&mut self) -> Result<(), ApplicationException> {
        self.with_undo_mgr(|mgr, map| mgr.rollback(map))
    }

    /// Records an action with the undo manager, if there is one. A persistent action outside a command is the
    /// `ApplicationException` of C#, here a panic with its message.
    fn record(&mut self, action: MapAction) {
        if let Some(mgr) = self.undo_mgr.as_mut()
            && let Err(e) = mgr.record_action(Box::new(action))
        {
            panic!("{}", e.message);
        }
    }

    /// Whether changes are being recorded (an undo manager is there).
    fn recording(&self) -> bool {
        self.undo_mgr.is_some()
    }

    // ---- Whole map ----

    /// A copy with the scales, the print area and the real-world coordinates and, as the options say, the colors
    /// (`Clone(CloneOptions)`).
    pub fn clone_map(&self, options: &CloneOptions) -> Map {
        let mut new_map = Map::with_file_loader(Arc::clone(&self.text_metrics_provider), self.file_loader.clone());
        new_map.map_scale = self.map_scale;
        new_map.print_scale = self.print_scale;
        new_map.print_area = self.print_area;
        new_map.real_world_coords = self.real_world_coords.clone();

        if options.clone_colors {
            for color in self.core.color_list() {
                let (c, m, y, k) = color.get_cmyk().unwrap_or_default();
                // The index is the count of the colors, so adding cannot fail.
                let _ =
                    new_map.add_color(color.name().map(str::to_string), color.ocad_id(), c, m, y, k, color.overprint());
            }
        }
        new_map.finish_write();
        new_map
    }

    /// Removes the colors, definitions and symbols, and the undo manager (`Clear`). As in C#, the other settings
    /// and the image and layout definitions are kept. This is not an undoable action.
    pub fn clear(&mut self) {
        self.core.colors.write().unwrap_or_else(PoisonError::into_inner).clear();
        self.symdefs.clear();
        self.symbols.clear();
        self.set_dirty();
        self.undo_mgr = None;
        self.dirty.symdefs_dirty = true;
    }

    /// The full paths of all the files that the map refers to: templates and, through them, the files of the
    /// template maps, and the files of the image bitmap symbols (`GetReferencedFiles`).
    pub fn get_referenced_files(&self, template_recursion_count: i32) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        self.get_referenced_files_recursive(&mut files, &mut seen, template_recursion_count);
        files
    }

    /// Adds the referenced files, once each, ignoring case (`GetReferencedFilesRecursive`).
    fn get_referenced_files_recursive(
        &self,
        files: &mut Vec<String>,
        seen: &mut HashSet<String>,
        template_recursion_count: i32,
    ) {
        // Don't recurse more than 15 levels. Prevents unbounded recursion when a template directly or indirectly
        // has itself as a template.
        if template_recursion_count > 15 {
            return;
        }
        let template_recursion_count = template_recursion_count + 1;
        let mut add = |path: String| {
            if seen.insert(path.to_lowercase()) {
                files.push(path);
            }
        };

        // Templates.
        if let Some(loader) = &self.file_loader {
            for template_info in self.templates.iter().flatten() {
                if let Some(name) = template_info.absolute_file_name.as_deref().filter(|n| !n.is_empty())
                    && let Some(full_path) = loader.search_for_file(name)
                {
                    add(full_path);
                }
            }
        }

        // Recursively add any files referenced by loaded templates.
        if let Some(loaded) = self.load_templates() {
            for template in loaded.iter().flatten() {
                for path in template.get_referenced_files(template_recursion_count) {
                    add(path);
                }
            }
        }

        // Symbols: image bitmap symbols can reference external images.
        if let Some(loader) = &self.file_loader {
            for symbol in &self.symbols {
                if let Some(bitmap) = symbol.as_any().and_then(|a| a.downcast_ref::<ImageBitmapSymbol>())
                    && let Some(name) = bitmap.file_name().filter(|n| !n.is_empty())
                    && let Some(full_path) = loader.search_for_file(name)
                {
                    add(full_path);
                }
            }
        }
    }

    /// The source of text metrics (`TextMetricsProvider`).
    pub fn text_metrics_provider(&self) -> &Arc<dyn TextMetrics> {
        &self.text_metrics_provider
    }

    /// The definitions, in order (`AllSymdefs`).
    pub fn all_symdefs(&self) -> &[SymDefHandle] {
        &self.symdefs
    }

    /// The symbols, in order (`AllSymbols`).
    pub fn all_symbols(&self) -> &[Box<dyn Symbol>] {
        &self.symbols
    }

    /// The colors, lowest first (`AllColors`).
    pub fn all_colors(&self) -> Vec<Arc<SymColor>> {
        self.core.color_list()
    }

    /// The symbols of a definition, in map order (`SymDef.Symbols` resolved by the map).
    pub fn symbols_of(&self, symdef: &SymDefHandle) -> Vec<&dyn Symbol> {
        let id = symdef.sym_def().id();
        self.symbols.iter().filter(|s| s.definition().sym_def().id() == id).map(|s| s.as_ref()).collect()
    }

    /// The symbol with an identity; a hole is found too.
    pub fn symbol(&self, id: SymbolId) -> Option<&dyn Symbol> {
        if let Some(s) = self.symbols.iter().find(|s| s.id() == id) {
            return Some(s.as_ref());
        }
        self.symbols
            .iter()
            .filter_map(|s| s.as_area_like())
            .find_map(|a| (0..a.hole_count()).filter_map(|i| a.get_hole(i)).find(|h| h.id() == id))
            .map(|h| h as &dyn Symbol)
    }

    /// The definition with an identity.
    pub fn symdef(&self, id: SymDefId) -> Option<&SymDefHandle> {
        self.symdefs.iter().find(|d| d.sym_def().id() == id)
    }

    // ---- Properties ----

    /// The file information (`FileInformation`).
    pub fn file_information(&self) -> Option<&str> {
        self.file_information.as_deref()
    }

    /// Sets the file information (`FileInformation`). It does not affect the drawing.
    pub fn set_file_information(&mut self, value: Option<String>) {
        if self.file_information != value {
            if self.recording() {
                self.record(MapAction::FileInformation { before: self.file_information.clone(), after: value.clone() });
            }
            self.file_information = value;
        }
    }

    /// The map scale (`MapScale`).
    pub fn map_scale(&self) -> f32 {
        self.map_scale
    }

    /// Sets the map scale (`MapScale`).
    pub fn set_map_scale(&mut self, value: f32) {
        if self.map_scale != value {
            self.record(MapAction::MapScale { before: self.map_scale, after: value });
            self.map_scale = value;
            self.set_dirty();
        }
    }

    /// The print scale (`PrintScale`).
    pub fn print_scale(&self) -> f32 {
        self.print_scale
    }

    /// Sets the print scale (`PrintScale`).
    pub fn set_print_scale(&mut self, value: f32) {
        if self.print_scale != value {
            self.record(MapAction::PrintScale { before: self.print_scale, after: value });
            self.print_scale = value;
        }
    }

    /// The print area; an empty rectangle means the whole map (`PrintArea`).
    pub fn print_area(&self) -> RectangleF {
        self.print_area
    }

    /// Sets the print area (`PrintArea`).
    pub fn set_print_area(&mut self, value: RectangleF) {
        if self.print_area != value {
            self.record(MapAction::PrintArea { before: self.print_area, after: value });
            self.print_area = value;
        }
    }

    /// The one image definition, created and added on first use (`GetImageSymDef`).
    pub fn get_image_symdef(&mut self) -> Result<Arc<ImageSymDef>, MapUsageException> {
        if let Some(def) = &self.image_symdef {
            return Ok(Arc::clone(def));
        }
        let def = Arc::new(ImageSymDef::new(SymLayer::Image));
        self.add_symdef(SymDefHandle::Image(Arc::clone(&def)))?;
        self.image_symdef = Some(Arc::clone(&def));
        Ok(def)
    }

    /// The one layout definition, created and added on first use (`GetLayoutSymDef`).
    pub fn get_layout_symdef(&mut self) -> Result<Arc<ImageSymDef>, MapUsageException> {
        if let Some(def) = &self.layout_symdef {
            return Ok(Arc::clone(def));
        }
        let def = Arc::new(ImageSymDef::new(SymLayer::Layout));
        self.add_symdef(SymDefHandle::Image(Arc::clone(&def)))?;
        self.layout_symdef = Some(Arc::clone(&def));
        Ok(def)
    }

    /// The highest sort order of the symbols of a definition that sorts its symbols, 0 for none
    /// (`GetHighestSortOrder`).
    pub fn get_highest_sort_order(&self, symdef: &SymDefHandle) -> i32 {
        debug_assert!(symdef.sym_def().sort_symbols_for_drawing());
        self.symbols_of(symdef).iter().map(|s| s.sort_order()).max().unwrap_or(0)
    }

    /// Whether lines use the Euclidean metric (`UseEuclideanMetric`).
    pub fn use_euclidean_metric(&self) -> bool {
        self.core.use_euclidean_metric()
    }

    /// Sets the metric (`UseEuclideanMetric`).
    pub fn set_use_euclidean_metric(&mut self, value: bool) {
        let before = self.core.use_euclidean_metric();
        if before != value {
            self.record(MapAction::Metric { before, after: value });
            self.core.use_euclidean_metric.store(value, Ordering::Relaxed);
            self.set_dirty();
        }
    }

    /// The distance metric of lines (`MapDistanceMetric`).
    pub fn map_distance_metric(&self) -> DistanceMetric {
        self.core.map_distance_metric()
    }

    /// Whether layout objects are hidden (`HideLayout`).
    pub fn hide_layout(&self) -> bool {
        self.layout_hidden
    }

    /// Hides or shows the layout objects (`HideLayout`).
    ///
    /// Deliberate deviation from C# (decision D19): C# records `ChangeHideTemplatesAction` here, so undo restores
    /// the wrong property; this port records the `HideLayout` action.
    pub fn set_hide_layout(&mut self, value: bool) {
        if self.layout_hidden != value {
            self.record(MapAction::HideLayout { before: self.layout_hidden, after: value });
            self.layout_hidden = value;
            self.set_dirty();
        }
    }

    /// The templates, top to bottom (`Templates`).
    pub fn templates(&self) -> Vec<TemplateInfo> {
        self.templates.clone().unwrap_or_default()
    }

    /// Sets the templates; `None` or an empty list removes them (`Templates`). The loaded templates are freed.
    pub fn set_templates(&mut self, value: Option<Vec<TemplateInfo>>) {
        if self.recording() {
            self.record(MapAction::Templates { before: self.templates.clone(), after: value.clone() });
        }
        self.templates = value.filter(|t| !t.is_empty());
        self.free_loaded_templates(); // Existing loaded templates are probably bunk.
        self.set_dirty();
    }

    /// Whether all templates are hidden (`HideTemplates`).
    pub fn hide_templates(&self) -> bool {
        self.templates_hidden
    }

    /// Hides or shows all templates (`HideTemplates`).
    pub fn set_hide_templates(&mut self, value: bool) {
        if self.templates_hidden != value {
            self.record(MapAction::HideTemplates { before: self.templates_hidden, after: value });
            self.templates_hidden = value;
            if self.templates_hidden {
                self.free_loaded_templates(); // To save memory.
            }
            self.set_dirty();
        }
    }

    /// Whether there are any visible templates (`AnyVisibleTemplates`).
    pub fn any_visible_templates(&self) -> bool {
        match &self.templates {
            None => false,
            Some(_) if self.templates_hidden => false,
            Some(templates) => templates.iter().any(|t| t.visible),
        }
    }

    /// Tries to load a template and returns what it found; the map is not changed (`TryLoadTemplate`).
    pub fn try_load_template(&self, template: &TemplateInfo) -> TemplateLoadInfo {
        Loaded::create(self, template).get_template_load_info()
    }

    /// What loading each template gives, even for templates that are not visible; may load files
    /// (`GetTemplateLoadInfo`).
    pub fn get_template_load_info(&self) -> Vec<TemplateLoadInfo> {
        let Some(templates) = &self.templates else {
            return Vec::new();
        };
        let loaded = self.loaded_templates.lock().unwrap_or_else(PoisonError::into_inner).clone();
        templates
            .iter()
            .enumerate()
            .map(|(i, template)| {
                // Use the loaded template, if there is one, otherwise load and discard.
                match loaded.as_ref().and_then(|l| l.get(i)).and_then(Option::as_ref) {
                    Some(l) => l.get_template_load_info(),
                    None => Loaded::create(self, template).get_template_load_info(),
                }
            })
            .collect()
    }

    /// Loads all the visible templates, in preparation for drawing; returns them (`LoadTemplates`). `None` when
    /// there are none to load.
    pub(crate) fn load_templates(&self) -> Option<Vec<Option<Arc<Loaded>>>> {
        let lock = || self.loaded_templates.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(loaded) = lock().as_ref() {
            return Some(loaded.clone()); // already loaded.
        }
        if !self.any_visible_templates() {
            return None;
        }
        // Load outside the lock: loading a template map may use this map.
        let templates = self.templates.as_deref().unwrap_or(&[]);
        let list: Vec<Option<Arc<Loaded>>> =
            templates.iter().map(|t| t.visible.then(|| Arc::new(Loaded::create(self, t)))).collect();
        let mut loaded = lock();
        Some(loaded.get_or_insert(list).clone())
    }

    /// Frees the loaded templates (`FreeLoadedTemplates`).
    fn free_loaded_templates(&mut self) {
        *self.loaded_templates.get_mut().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The real-world coordinates (`RealWorldCoords`).
    pub fn real_world_coords(&self) -> RealWorldCoords {
        self.real_world_coords.clone()
    }

    /// Sets the real-world coordinates (`RealWorldCoords`).
    pub fn set_real_world_coords(&mut self, value: RealWorldCoords) {
        if self.real_world_coords != value {
            self.record(MapAction::RealWorldCoords { before: self.real_world_coords.clone(), after: value.clone() });
            self.real_world_coords = value;
        }
    }

    /// The transform from map coordinates to real-world coordinates (`MapToRealWorldTransform`).
    pub fn map_to_real_world_transform(&self) -> Matrix {
        // The factor between OCAD units and meters in the real world.
        let scale_factor_this = (self.real_world_coords.grid_scale_factor * f64::from(self.map_scale) / 1000.0) as f32;

        let mut transform = Matrix::new();
        transform.scale_order(scale_factor_this, scale_factor_this, MatrixOrder::Append);
        transform.rotate_order(-(self.real_world_coords.real_world_angle as f32), MatrixOrder::Append);
        transform.translate_order(
            self.real_world_coords.real_world_offset_x as f32,
            self.real_world_coords.real_world_offset_y as f32,
            MatrixOrder::Append,
        );
        transform
    }

    /// The transform from real-world coordinates to map coordinates (`RealWorldToMapTransform`); an error when
    /// the transform cannot be inverted (a map scale of zero).
    pub fn real_world_to_map_transform(&self) -> Result<Matrix, InvalidOperationException> {
        let mut transform = self.map_to_real_world_transform();
        transform.invert()?;
        Ok(transform)
    }

    /// The GPS reference (`GpsReferenceInfo`).
    pub fn gps_reference_info(&self) -> GpsReferenceInfo {
        self.gps_reference_info.clone()
    }

    /// Sets the GPS reference (`GpsReferenceInfo`).
    pub fn set_gps_reference_info(&mut self, value: GpsReferenceInfo) {
        self.record(MapAction::GpsReferenceInfo { before: self.gps_reference_info.clone(), after: value.clone() });
        self.gps_reference_info = value;
        self.set_dirty();
    }

    /// The color matrix that transforms the colors when the map is rendered, `None` for none (`ColorMatrix`).
    pub fn color_matrix(&self) -> Option<ColorMatrix> {
        self.core.color_matrix.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Sets the color matrix (`ColorMatrix`). The colors of the map see the new matrix at once, through their
    /// transformation, so nothing needs freeing.
    pub fn set_color_matrix(&mut self, value: Option<ColorMatrix>) {
        let before = self.color_matrix();
        if ColorMatrix::equal(before.as_ref(), value.as_ref()) {
            return; // no change in matrix.
        }
        self.record(MapAction::ColorMatrix { before, after: value.clone() });
        *self.core.color_matrix.write().unwrap_or_else(PoisonError::into_inner) = value;
    }

    /// The color transformed by the color matrix, if any (`TransformColor`).
    pub fn transform_color(&self, color: CmykColor) -> CmykColor {
        self.core.transform_color(color)
    }

    /// The color of the layout layer (`LayoutColor`).
    pub fn layout_color(&self) -> &Arc<SymColor> {
        &self.layout_color
    }

    /// The color of the image layer (`ImageColor`).
    pub fn image_color(&self) -> &Arc<SymColor> {
        &self.image_color
    }

    /// The OCAD setup kept for round trips (`OcadSetupStructure`, `internal` in C#).
    pub fn ocad_setup_structure(&self) -> Option<&OcadSetup> {
        self.ocad_setup_structure.as_ref()
    }

    /// Sets the OCAD setup kept for round trips.
    pub fn set_ocad_setup_structure(&mut self, value: Option<OcadSetup>) {
        self.ocad_setup_structure = value;
    }

    /// The OCAD symbol header kept for round trips (`OcadSymbolHeaderStructure`, `internal` in C#).
    pub fn ocad_symbol_header_structure(&self) -> Option<&OcadSymbolHeader> {
        self.ocad_symbol_header.as_ref()
    }

    /// Sets the OCAD symbol header kept for round trips.
    pub fn set_ocad_symbol_header_structure(&mut self, value: Option<OcadSymbolHeader>) {
        self.ocad_symbol_header = value;
    }

    /// The messages about objects that cannot be rendered correctly (`NotRenderableObjects`).
    pub fn not_renderable_objects(&self) -> &[String] {
        &self.non_renderable_objects
    }

    /// The fonts of the map that are not installed (`MissingFonts`).
    pub fn missing_fonts(&self) -> &[String] {
        &self.missing_fonts
    }

    // ---- Colors ----

    /// Inserts a new color of the normal layer at an index (`AddColorAtIndex`). An error when the index is
    /// beyond the end of the colors.
    #[allow(clippy::too_many_arguments)]
    pub fn add_color_at_index(
        &mut self,
        index: usize,
        name: Option<String>,
        ocad_id: i16,
        cyan: f32,
        magenta: f32,
        yellow: f32,
        black: f32,
        overprint: bool,
    ) -> Result<Arc<SymColor>, MapUsageException> {
        let mut color = SymColor::new(SymLayer::Normal);
        color.set_name(name);
        color.set_ocad_id(ocad_id);
        color.set_cmyk(cyan, magenta, yellow, black);
        color.set_overprint(overprint);
        color.set_color_transform(Some(self.core.color_transform()));
        color.set_map(Some(self.core.id))?;
        let color = Arc::new(color);
        {
            let mut colors = self.core.colors.write().unwrap_or_else(PoisonError::into_inner);
            if index > colors.len() {
                return Err(MapUsageException::new("Color index out of range"));
            }
            colors.insert(index, Arc::clone(&color));
        }
        if self.recording() {
            self.record(MapAction::ColorTable { index, from: None, to: Some(ColorSnapshot::of(&color)) });
        }
        self.dirty.symdefs_dirty = true;
        Ok(color)
    }

    /// Adds a new color on top of the others (`AddColor`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_color(
        &mut self,
        name: Option<String>,
        ocad_id: i16,
        cyan: f32,
        magenta: f32,
        yellow: f32,
        black: f32,
        overprint: bool,
    ) -> Result<Arc<SymColor>, MapUsageException> {
        let count = self.core.color_list().len();
        self.add_color_at_index(count, name, ocad_id, cyan, magenta, yellow, black, overprint)
    }

    /// Adds a new color below the others (`AddColorBottom`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_color_bottom(
        &mut self,
        name: Option<String>,
        ocad_id: i16,
        cyan: f32,
        magenta: f32,
        yellow: f32,
        black: f32,
        overprint: bool,
    ) -> Result<Arc<SymColor>, MapUsageException> {
        self.add_color_at_index(0, name, ocad_id, cyan, magenta, yellow, black, overprint)
    }

    /// Removes the color at an index and returns it (`RemoveColorAtIndex`). A color that is in use cannot be
    /// removed; see [`Map::symdefs_using_color`] and [`Map::graphics_symbols_using_color`].
    pub fn remove_color_at_index(&mut self, index: usize) -> Result<Arc<SymColor>, MapUsageException> {
        let color = self
            .core
            .color_list()
            .get(index)
            .cloned()
            .ok_or_else(|| MapUsageException::new("Color index out of range"))?;
        debug_assert!(self.symdefs_using_color(&color).is_none(), "Color still in use");
        debug_assert!(self.graphics_symbols_using_color(&color).is_empty(), "Color still in use");

        let snapshot = ColorSnapshot::of(&color);
        self.core.colors.write().unwrap_or_else(PoisonError::into_inner).remove(index);
        color.set_map_shared(None)?;
        if self.recording() {
            self.record(MapAction::ColorTable { index, from: Some(snapshot), to: None });
        }
        Ok(color)
    }

    /// Changes the color at an index in place; it can be in use, and the definitions and symbols that hold it
    /// see the change (`ChangeColorAtIndex`).
    #[allow(clippy::too_many_arguments)]
    pub fn change_color_at_index(
        &mut self,
        index: usize,
        name: Option<String>,
        ocad_id: i16,
        cyan: f32,
        magenta: f32,
        yellow: f32,
        black: f32,
        overprint: bool,
    ) -> Result<(), MapUsageException> {
        let color = self
            .core
            .color_list()
            .get(index)
            .cloned()
            .ok_or_else(|| MapUsageException::new("Color index out of range"))?;
        let old_color = ColorSnapshot::of(&color);
        color.update_shared(name, ocad_id, cyan, magenta, yellow, black, overprint);
        if self.recording() {
            self.record(MapAction::ColorTable { index, from: Some(old_color), to: Some(ColorSnapshot::of(&color)) });
        }
        self.dirty.symdefs_dirty = true;
        self.set_dirty();
        Ok(())
    }

    // ---- Symbols ----

    /// Adds a symbol to the map and to the symbols of its definition, and returns its identity (`AddSymbol`). A
    /// hole (a `HoleSymbol`) is added to its area symbol, which must be in the map.
    pub fn add_symbol(&mut self, mut sym: Box<dyn Symbol>) -> Result<SymbolId, MapUsageException> {
        let id = sym.id();
        if let Some(mut hole) = sym.take_hole() {
            hole.set_map(Some(self.context()))?;
            let owner = hole.symbol_with_hole();
            let area = self
                .symbols
                .iter_mut()
                .find(|s| s.id() == owner)
                .and_then(|s| s.as_area_like_mut())
                .ok_or_else(|| MapUsageException::new("The symbol of the hole is not in the map"))?;
            area.add_hole(hole);
            let bounds = area.bounding_box();
            self.set_dirty_rect(bounds);
        } else {
            sym.set_map(Some(self.context()))?;
            sym.definition().sym_def().base().add_symbol(id);
            let bounds = sym.bounding_box();
            self.symbols.push(sym);
            self.set_dirty_rect(bounds);
        }
        if self.recording() {
            self.record(MapAction::SymbolToggle { id, held: None });
        }
        Ok(id)
    }

    /// Removes a symbol or a hole by identity (`RemoveSymbol`). When the map has an undo manager the removed
    /// symbol is held by the undo action (so that undo puts back the same object) and `Ok(None)` is returned;
    /// otherwise the symbol is returned, detached from the map. An error when the symbol is not in the map.
    pub fn remove_symbol(&mut self, id: SymbolId) -> Result<Option<Box<dyn Symbol>>, MapUsageException> {
        let removed: Box<dyn Symbol> = if let Some(index) = self.symbols.iter().position(|s| s.id() == id) {
            let mut sym = self.symbols.remove(index);
            let bounds = sym.bounding_box();
            sym.definition().sym_def().base().remove_symbol(id);
            sym.set_map(None)?;
            self.set_dirty_rect(bounds);
            sym
        } else {
            let owner_index = self
                .symbols
                .iter()
                .position(|s| s.as_area_like().is_some_and(|a| a.is_attached(id)))
                .ok_or_else(|| MapUsageException::new("The symbol is not in the map"))?;
            let area = self.symbols[owner_index]
                .as_area_like_mut()
                .ok_or_else(|| MapUsageException::new("The symbol is not in the map"))?;
            let bounds = area.bounding_box();
            let mut hole = area.remove_hole(id).ok_or_else(|| MapUsageException::new("The hole is not in the map"))?;
            hole.set_map(None)?;
            self.set_dirty_rect(bounds);
            Box::new(hole)
        };
        if self.recording() {
            self.record(MapAction::SymbolToggle { id, held: Some(removed) });
            Ok(None)
        } else {
            Ok(Some(removed))
        }
    }

    /// Adds a definition to the map (`AddSymdef`); the definition it depends on records it.
    pub fn add_symdef(&mut self, symdef: SymDefHandle) -> Result<(), MapUsageException> {
        symdef.sym_def().set_map(Some(self.context()))?;
        if let Some(depends_on) = symdef.sym_def().depends_on_symdef() {
            depends_on.sym_def().base().add_dependent_symdef(symdef.sym_def().id());
        }
        if self.recording() {
            self.record(MapAction::SymdefToggle { symdef: symdef.clone(), in_map: true });
        }
        self.symdefs.push(symdef);
        self.dirty.symdefs_dirty = true;
        Ok(())
    }

    /// Removes a definition from the map; no symbol may use it and no definition may depend on it
    /// (`RemoveSymdef`).
    pub fn remove_symdef(&mut self, symdef: &SymDefHandle) -> Result<(), MapUsageException> {
        let id = symdef.sym_def().id();
        let index = self
            .symdefs
            .iter()
            .position(|d| d.sym_def().id() == id)
            .ok_or_else(|| MapUsageException::new("The definition is not in the map"))?;
        debug_assert!(symdef.sym_def().base().symbols().is_empty(), "A symbol uses the definition");
        debug_assert!(symdef.sym_def().base().dependent_symdefs().is_empty(), "A definition depends on it");

        if let Some(depends_on) = symdef.sym_def().depends_on_symdef() {
            depends_on.sym_def().base().remove_dependent_symdef(id);
        }
        let removed = self.symdefs.remove(index);
        symdef.sym_def().set_map(None)?;
        self.dirty.symdefs_dirty = true;
        if self.recording() {
            self.record(MapAction::SymdefToggle { symdef: removed, in_map: false });
        }
        Ok(())
    }

    /// The definition with a symbol number, or `None` (`SymdefFromSymbolId`).
    pub fn symdef_from_symbol_id(&self, symbol_id: &str) -> Option<SymDefHandle> {
        self.symdefs.iter().find(|d| d.sym_def().symbol_id() == symbol_id).cloned()
    }

    /// A free symbol number, OCAD 6 to 8 compatible, starting at an integer part (`GetFreeSymbolId`).
    pub fn get_free_symbol_id(&self, mut integer_part: i32) -> String {
        let mut frac_part = 0;
        loop {
            let id = format!("{integer_part}.{frac_part}");
            if self.symdef_from_symbol_id(&id).is_none() {
                return id;
            }
            frac_part += 1;
            if frac_part >= 10 {
                integer_part += 1;
                frac_part = 0;
            }
        }
    }

    /// The color with an OCAD number, or `None` (`SymColorFromOcadID`).
    pub fn sym_color_from_ocad_id(&self, ocad_id: i32) -> Option<Arc<SymColor>> {
        self.core.color_list().into_iter().find(|c| i32::from(c.ocad_id()) == ocad_id)
    }

    /// The color of this map with the same OCAD number, name and value as a color of another map
    /// (`SymColorFromSymColor`).
    pub fn sym_color_from_sym_color(&self, other: &SymColor) -> Option<Arc<SymColor>> {
        self.core.color_list().into_iter().find(|c| {
            c.ocad_id() == other.ocad_id() && c.name() == other.name() && c.cmyk_color() == other.cmyk_color()
        })
    }

    /// The definitions that use a color, `None` for none (`SymdefsUsingColor`).
    pub fn symdefs_using_color(&self, color: &Arc<SymColor>) -> Option<Vec<SymDefHandle>> {
        let list: Vec<SymDefHandle> = self.symdefs.iter().filter(|d| d.sym_def().has_color(color)).cloned().collect();
        if list.is_empty() { None } else { Some(list) }
    }

    /// The special symbols, which do not take their color from the definition, that use a color
    /// (`GraphicsSymbolsUsingColor`).
    pub fn graphics_symbols_using_color(&self, color: &Arc<SymColor>) -> Vec<&dyn Symbol> {
        self.symbols
            .iter()
            .filter(|s| s.as_graphics_symbol().is_some_and(|g| g.has_color(color)))
            .map(|s| s.as_ref())
            .collect()
    }

    /// Shows or hides a definition (`SetSymdefVisible`).
    pub fn set_symdef_visible(&mut self, symdef: &SymDefHandle, is_visible: bool) {
        debug_assert!(self.symdef(symdef.sym_def().id()).is_some());
        let was_visible = self.is_symdef_visible(symdef);
        if is_visible != was_visible {
            if self.recording() {
                self.record(MapAction::SymdefVisible {
                    symdef: symdef.clone(),
                    before: was_visible,
                    after: is_visible,
                });
            }
            self.hidden_symbols.insert(symdef.sym_def().id(), is_visible);
        }
    }

    /// Whether a definition is visible; holes always are (`IsSymdefVisible`).
    pub fn is_symdef_visible(&self, symdef: &SymDefHandle) -> bool {
        if matches!(symdef, SymDefHandle::Hole) {
            return true;
        }
        !matches!(self.hidden_symbols.get(&symdef.sym_def().id()), Some(false))
    }

    /// The union of the bounding boxes of the symbols of visible definitions, empty for none (`Bounds`). Not
    /// cached.
    pub fn bounds(&self) -> RectangleF {
        let mut bounds: Option<RectangleF> = None;
        for sym in &self.symbols {
            if self.is_symdef_visible(&sym.definition()) {
                let b = sym.bounding_box();
                bounds = Some(match bounds {
                    None => b,
                    Some(u) => RectangleF::union(u, b),
                });
            }
        }
        bounds.unwrap_or_default()
    }

    /// The bounds of the map and of its visible templates (`GetBoundsIncludingTemplates`).
    pub fn get_bounds_including_templates(&self) -> RectangleF {
        self.get_bounds_including_templates_at(0)
    }

    /// The bounds of the map and of its visible templates, at a depth of template recursion
    /// (`GetBoundsIncludingTemplates(templateRecursionCount)`, `internal` in C#).
    pub(crate) fn get_bounds_including_templates_at(&self, template_recursion_count: i32) -> RectangleF {
        let mut bounds = self.bounds();
        if self.any_visible_templates()
            && let Some(loaded) = self.load_templates()
        {
            for template in loaded.iter().rev().flatten() {
                bounds = RectangleF::union(bounds, template.get_bounds(template_recursion_count));
            }
        }
        bounds
    }
}

#[cfg(test)]
mod send_sync_check {
    use super::*;
    fn assert_send_sync<T: Send + Sync>() {}
    #[test]
    fn parts() {
        assert_send_sync::<Arc<MapCore>>();
        assert_send_sync::<Vec<SymDefHandle>>();
        assert_send_sync::<Vec<Box<dyn Symbol>>>();
        assert_send_sync::<Option<UndoMgr<Map>>>();
        assert_send_sync::<Vec<MapChangedHandler>>();
        assert_send_sync::<Mutex<Option<Vec<Option<Arc<Loaded>>>>>>();
        assert_send_sync::<Option<OcadSetup>>();
        assert_send_sync::<Option<OcadSymbolHeader>>();
        assert_send_sync::<RealWorldCoords>();
        assert_send_sync::<Arc<dyn TextMetrics>>();
        assert_send_sync::<Option<Arc<dyn FileLoader>>>();
        assert_send_sync::<Map>();
    }
}
