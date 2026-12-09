//! The map side of the terrain model (phase 3, batch 13): the layers, the inventory and the ground transform read
//! directly from a map of `pp-map` (`ContourSource.Extract`, `MapInventory.Create`, the `GroundTransform(Map,
//! double)` constructor and `TerrainModel.Build(Map, ...)`), instead of the JSON files of the pilot.
//!
//! The map is only read. Coordinates are in mm on paper, Y up, in the single precision of the map model.

use std::collections::{BTreeMap, HashMap};

use pp_graphics::geometry::{PointF as MapPointF, RectangleF};
use pp_map::map::Map;
use pp_map::sym_def::SymDefHandle;
use pp_map::sym_path::SymPath;
use pp_map::symbol::{LineLikeSymbol, LineSymbol, PointSymbol, Symbol, TextSymbol};

use crate::geom::{PointF, RectF};
use crate::ground::{GroundTransform, RealWorldCoords};
use crate::inventory::{SymbolInventoryRow, proposed_roles, sort_rows};
use crate::layers::{ExtractedLayers, TerrainLine, TerrainPoint};
use crate::model::TerrainModel;
use crate::roles::{SymbolGeometry, SymbolRole};

/// A point of the map model as a terrain point.
fn point(p: MapPointF) -> PointF {
    [p.x, p.y]
}

/// A rectangle of the map model as a terrain rectangle.
fn rect(r: RectangleF) -> RectF {
    RectF { x: r.x, y: r.y, width: r.width, height: r.height }
}

/// Length on paper in mm of single precision vertices (`TerrainLine.LengthMm`): as in the C#, each difference of
/// coordinates is taken in single precision (`float - float`) and widened, then squared and summed in double
/// precision. ([`TerrainLine::length`] of the pilot widens first; the two differ by about 1e-10 relative.)
fn length_mm(points: &[PointF]) -> f64 {
    points
        .windows(2)
        .map(|pair| {
            let dx = f64::from(pair[1][0] - pair[0][0]);
            let dy = f64::from(pair[1][1] - pair[0][1]);
            (dx * dx + dy * dy).sqrt()
        })
        .sum()
}

/// A terrain line with its vertex count and length computed from its points (`new TerrainLine(...)`).
fn terrain_line(id: usize, symbol_id: &str, role: SymbolRole, points: Vec<PointF>, closed: bool) -> TerrainLine {
    TerrainLine {
        id: id as i32,
        symbol_id: symbol_id.to_string(),
        role,
        closed,
        vertex_count: points.len(),
        length_mm: length_mm(&points),
        points,
    }
}

/// A terrain point without a direction (`new TerrainPoint(...)`).
fn terrain_point(
    id: usize,
    symbol_id: &str,
    role: SymbolRole,
    location: PointF,
    rotation_degrees: f32,
    from_line: bool,
    text: Option<String>,
) -> TerrainPoint {
    TerrainPoint {
        id: id as i32,
        symbol_id: symbol_id.to_string(),
        role,
        location,
        rotation_degrees,
        from_line,
        text,
        direction_x: 0.0,
        direction_y: 0.0,
    }
}

/// The symbol as a line symbol (`symbol as LineSymbol`).
fn as_line(symbol: &dyn Symbol) -> Option<&LineSymbol> {
    symbol.as_any().and_then(|a| a.downcast_ref::<LineSymbol>())
}

/// The symbol as a point symbol (`symbol as PointSymbol`).
fn as_point(symbol: &dyn Symbol) -> Option<&PointSymbol> {
    symbol.as_any().and_then(|a| a.downcast_ref::<PointSymbol>())
}

/// The symbol as a text symbol (`symbol as TextSymbol`).
fn as_text(symbol: &dyn Symbol) -> Option<&TextSymbol> {
    symbol.as_any().and_then(|a| a.downcast_ref::<TextSymbol>())
}

/// True if a path is a closed curve: flagged as closed or ending where it starts (`MapInventory.IsClosed`).
pub fn is_closed(path: &SymPath) -> bool {
    if path.is_closed_curve() {
        return true;
    }
    path.points().len() > 2 && path.first_point() == path.last_point()
}

/// The geometric kind of a symbol definition (`MapInventory.GeometryOf`).
pub fn geometry_of(symdef: &SymDefHandle) -> SymbolGeometry {
    match symdef {
        SymDefHandle::Point(_) => SymbolGeometry::Point,
        SymDefHandle::Line(_) => SymbolGeometry::Line,
        SymDefHandle::Area(_) => SymbolGeometry::Area,
        SymDefHandle::Text(_) => SymbolGeometry::Text,
        _ => SymbolGeometry::Other,
    }
}

/// The inventory of a map: its symbol table with object counts, its scale and its georeferencing
/// (`MapInventory`).
#[derive(Debug, Clone, PartialEq)]
pub struct MapInventory {
    /// The symbol table, ordered by symbol number (`Rows`).
    pub rows: Vec<SymbolInventoryRow>,
    /// The number of objects of the map (`ObjectCount`).
    pub object_count: i32,
    /// The number of objects whose definition has no symbol id: graphics, images, layout
    /// (`ObjectsWithoutSymbolId`).
    pub objects_without_symbol_id: i32,
    /// The scale denominator, 15000 for 1:15000 (`MapScale`).
    pub map_scale: f32,
    /// The bounds of the map in mm on paper, Y up (`Bounds`).
    pub bounds: RectF,
    /// True if the map file has real world coordinates switched on (`RealWorldOn`).
    pub real_world_on: bool,
    /// The real world easting of the map origin (`RealWorldOffsetX`).
    pub real_world_offset_x: f64,
    /// The real world northing of the map origin (`RealWorldOffsetY`).
    pub real_world_offset_y: f64,
    /// The rotation of the map relative to the grid, in degrees (`RealWorldAngle`).
    pub real_world_angle: f64,
    /// The OCAD grid and zone id, 0 for none (`GridAndZone`).
    pub grid_and_zone: i32,
    /// The Proj4 string of the coordinate system, if the file gives one (`Proj4`).
    pub proj4: Option<String>,
}

impl MapInventory {
    /// Builds the inventory of a map read from its file (`MapInventory.Create`).
    pub fn create(map: &Map) -> MapInventory {
        let coords = map.real_world_coords();
        let mut inventory = MapInventory {
            rows: Vec::new(),
            object_count: 0,
            objects_without_symbol_id: 0,
            map_scale: map.map_scale(),
            bounds: rect(map.bounds()),
            real_world_on: coords.real_world_on,
            real_world_offset_x: coords.real_world_offset_x,
            real_world_offset_y: coords.real_world_offset_y,
            real_world_angle: coords.real_world_angle,
            grid_and_zone: coords.real_world_grid_and_zone(),
            proj4: coords.proj4_string().map(str::to_string),
        };

        // The row of each definition with a symbol id, by the identity of the definition.
        let mut row_of_symdef = HashMap::new();
        for symdef in map.all_symdefs() {
            let def = symdef.sym_def();
            if def.symbol_id().is_empty() {
                continue;
            }
            row_of_symdef.insert(def.id(), inventory.rows.len());
            inventory.rows.push(SymbolInventoryRow::new(
                def.symbol_id(),
                def.name(),
                geometry_of(symdef),
                !map.is_symdef_visible(symdef),
            ));
        }

        for symbol in map.all_symbols() {
            inventory.object_count += 1;
            let Some(&row) = row_of_symdef.get(&symbol.definition().sym_def().id()) else {
                inventory.objects_without_symbol_id += 1;
                continue;
            };
            inventory.rows[row].object_count += 1;
            if as_line(symbol.as_ref()).is_some_and(|line| is_closed(line.path())) {
                inventory.rows[row].closed_count += 1;
            }
        }

        // The C# List.Sort is not stable, but the order is total except for equal ids, which a map does not have.
        sort_rows(&mut inventory.rows);
        inventory
    }

    /// The roles proposed from the symbol table (`TerrainRoles.Proposed`).
    pub fn proposed_roles(&self) -> BTreeMap<String, SymbolRole> {
        proposed_roles(&self.rows)
    }

    /// The georeferencing used by the ground transform.
    pub fn real_world_coords(&self, map: &Map) -> RealWorldCoords {
        real_world_coords_of(map)
    }
}

/// The georeferencing of a map as the ground transform uses it.
pub fn real_world_coords_of(map: &Map) -> RealWorldCoords {
    let coords = map.real_world_coords();
    RealWorldCoords {
        real_world_on: coords.real_world_on,
        offset_x: coords.real_world_offset_x,
        offset_y: coords.real_world_offset_y,
        angle: coords.real_world_angle,
        grid_scale_factor: coords.grid_scale_factor,
        proj4: coords.proj4_string().map(str::to_string),
    }
}

/// The conversion from map mm to ground meters of a map, with a scale denominator that the user may choose
/// different from the file's (`new GroundTransform(Map, double)`).
pub fn ground_transform(map: &Map, map_scale: f64) -> GroundTransform {
    GroundTransform::new(Some(&real_world_coords_of(map)), map_scale)
}

/// Extracts the terrain layers of a map (`ContourSource.Extract`). `roles` gives the role of each symbol id that
/// has one; other symbols are ignored. The map is not changed.
pub fn extract(map: &Map, roles: &BTreeMap<String, SymbolRole>) -> ExtractedLayers {
    let mut layers = ExtractedLayers {
        map_bounds: rect(map.bounds()),
        unusable: 0,
        contours: Vec::new(),
        ticks: Vec::new(),
        anchors: Vec::new(),
        inventory_lines: Vec::new(),
        inventory_points: Vec::new(),
        excluded: Vec::new(),
    };

    for symbol in map.all_symbols() {
        let definition = symbol.definition();
        let symbol_id = definition.sym_def().symbol_id();
        if symbol_id.is_empty() {
            continue;
        }
        let Some(&role) = roles.get(symbol_id) else { continue };
        let symbol = symbol.as_ref();
        match role {
            SymbolRole::None => {}
            SymbolRole::Contour | SymbolRole::IndexContour | SymbolRole::FormLine => {
                add_line(&mut layers.contours, &mut layers.unusable, symbol, symbol_id, role);
            }
            SymbolRole::Excluded => add_line(&mut layers.excluded, &mut layers.unusable, symbol, symbol_id, role),
            SymbolRole::SlopeTick => add_tick(&mut layers, symbol, &definition, symbol_id),
            SymbolRole::Anchor => add_anchor(&mut layers, symbol, symbol_id),
            SymbolRole::InventoryOnly => add_inventory(&mut layers, symbol, symbol_id),
        }
    }
    layers
}

/// Adds a line object to a line layer; an object that is not a line is unusable (`AddLine`).
fn add_line(target: &mut Vec<TerrainLine>, unusable: &mut i32, symbol: &dyn Symbol, symbol_id: &str, role: SymbolRole) {
    let Some(line) = as_line(symbol) else {
        *unusable += 1;
        return;
    };
    let points = line.path().flattened_points().iter().map(|&p| point(p)).collect();
    target.push(terrain_line(target.len() + 1, symbol_id, role, points, is_closed(line.path())));
}

/// Adds a slope tick (`AddTick`). A tick is normally a point object; its direction is the center of the bounding
/// box of the symbol's glyph relative to its origin, rotated counterclockwise by the rotation. A tick drawn as a
/// line is taken from its start to its end.
fn add_tick(layers: &mut ExtractedLayers, symbol: &dyn Symbol, definition: &SymDefHandle, symbol_id: &str) {
    if let Some(point_symbol) = as_point(symbol) {
        let mut tick = terrain_point(
            layers.ticks.len() + 1,
            symbol_id,
            SymbolRole::SlopeTick,
            point(point_symbol.location()),
            point_symbol.rotation(),
            false,
            None,
        );
        if let SymDefHandle::Point(symdef) = definition {
            // Deviation from C#: a glyph that is not constructed (never in a map read from a file) throws in C#;
            // here the tick has no direction.
            if let Ok(bounds) = symdef.glyph().bounding_box() {
                let cx = f64::from(bounds.left()) + f64::from(bounds.width) / 2.0;
                let cy = f64::from(bounds.top()) + f64::from(bounds.height) / 2.0;
                let length = (cx * cx + cy * cy).sqrt();
                if length > 1e-4 {
                    let angle = f64::from(point_symbol.rotation()) * std::f64::consts::PI / 180.0;
                    tick.direction_x = (cx * angle.cos() - cy * angle.sin()) / length;
                    tick.direction_y = (cx * angle.sin() + cy * angle.cos()) / length;
                }
            }
        }
        layers.ticks.push(tick);
        return;
    }

    if let Some(line) = as_line(symbol) {
        let first = line.path().first_point();
        let last = line.path().last_point();
        // Atan2 of the single precision differences, widened; the angle is stored in single precision.
        let angle =
            ((f64::from(last.y - first.y)).atan2(f64::from(last.x - first.x)) * 180.0 / std::f64::consts::PI) as f32;
        let mut line_tick =
            terrain_point(layers.ticks.len() + 1, symbol_id, SymbolRole::SlopeTick, point(first), angle, true, None);
        let dx = f64::from(last.x - first.x);
        let dy = f64::from(last.y - first.y);
        let line_length = (dx * dx + dy * dy).sqrt();
        if line_length > 1e-4 {
            line_tick.direction_x = f64::from(last.x - first.x) / line_length;
            line_tick.direction_y = f64::from(last.y - first.y) / line_length;
        }
        layers.ticks.push(line_tick);
        return;
    }

    layers.unusable += 1;
}

/// Adds a height anchor: a text (contour value, spot height value) or a point (spot height) (`AddAnchor`).
fn add_anchor(layers: &mut ExtractedLayers, symbol: &dyn Symbol, symbol_id: &str) {
    if let Some(text) = as_text(symbol) {
        let content = text.text().join(" ");
        layers.anchors.push(terrain_point(
            layers.anchors.len() + 1,
            symbol_id,
            SymbolRole::Anchor,
            point(text.location()),
            text.rotation(),
            false,
            Some(content),
        ));
        return;
    }
    if let Some(point_symbol) = as_point(symbol) {
        layers.anchors.push(terrain_point(
            layers.anchors.len() + 1,
            symbol_id,
            SymbolRole::Anchor,
            point(point_symbol.location()),
            point_symbol.rotation(),
            false,
            None,
        ));
        return;
    }
    layers.unusable += 1;
}

/// Adds a relief feature that is only listed: lines keep their shape, anything else becomes a point
/// (`AddInventory`).
fn add_inventory(layers: &mut ExtractedLayers, symbol: &dyn Symbol, symbol_id: &str) {
    if let Some(line) = as_line(symbol) {
        let points = line.path().flattened_points().iter().map(|&p| point(p)).collect();
        let id = layers.inventory_lines.len() + 1;
        layers.inventory_lines.push(terrain_line(
            id,
            symbol_id,
            SymbolRole::InventoryOnly,
            points,
            is_closed(line.path()),
        ));
        return;
    }
    let (location, rotation) = match as_point(symbol) {
        Some(point_symbol) => (point(point_symbol.location()), point_symbol.rotation()),
        None => {
            let b = symbol.bounding_box();
            ([b.left() + b.width / 2.0, b.top() + b.height / 2.0], 0.0)
        }
    };
    let id = layers.inventory_points.len() + 1;
    layers.inventory_points.push(terrain_point(
        id,
        symbol_id,
        SymbolRole::InventoryOnly,
        location,
        rotation,
        false,
        None,
    ));
}

/// A terrain model built from a map (`TerrainModel.Build(Map, roles, indexEvery)`): the inventory, the roles
/// (the given ones, or those proposed by the inventory when none are given), the layers and the ground transform
/// at the scale of the file, then the levels and the surface.
#[derive(Debug)]
pub struct MapTerrainModel {
    /// The inventory of the map (`Inventory`).
    pub inventory: MapInventory,
    /// The roles used (`Roles`).
    pub roles: BTreeMap<String, SymbolRole>,
    /// The ground transform (`Ground`).
    pub ground: GroundTransform,
    /// The model built from the layers.
    pub model: TerrainModel,
}

impl MapTerrainModel {
    /// Builds the model of a map (`TerrainModel.Build`).
    pub fn build(map: &Map, roles: Option<&BTreeMap<String, SymbolRole>>, index_every: i32) -> MapTerrainModel {
        let inventory = MapInventory::create(map);
        let roles = match roles {
            Some(roles) if !roles.is_empty() => roles.clone(),
            _ => inventory.proposed_roles(),
        };
        let layers = extract(map, &roles);
        let ground = ground_transform(map, f64::from(inventory.map_scale));
        let model = TerrainModel::build(layers, index_every);
        MapTerrainModel { inventory, roles, ground, model }
    }
}
