//! The layers that the terrain model uses, as extracted from a map (`ContourSource.cs`).
//!
//! In the pilot the layers are read from `layers.json`, written by the C# reference tool; extracting
//! them from an OCAD file belongs to phase 3. Coordinates are in mm on paper, Y up, in single
//! precision as stored by the map model.

use std::path::Path;

use serde::Deserialize;

use crate::Error;
use crate::geom::{PointF, RectF};
use crate::roles::SymbolRole;

/// A line object of the terrain model: a contour, an excluded contour or a listed line feature (`TerrainLine`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TerrainLine {
    /// Sequential id of the object within its layer, starting at 1.
    pub id: i32,
    /// Id of the symbol of the object, such as "101.0".
    pub symbol_id: String,
    /// Role of the symbol.
    pub role: SymbolRole,
    /// True if the line is a closed curve.
    pub closed: bool,
    /// The vertices, with Bezier curves flattened. Empty for excluded lines, whose points are not in the file.
    #[serde(default)]
    pub points: Vec<PointF>,
    /// Number of vertices as written by the reference tool (equal to `points.len()` when points are given).
    pub vertex_count: usize,
    /// Length on paper in mm as written by the reference tool.
    pub length_mm: f64,
}

impl TerrainLine {
    /// Length of the line on paper, in mm, computed in double precision from the single precision vertices
    /// (`TerrainLine.LengthMm`).
    pub fn length(&self) -> f64 {
        self.points
            .windows(2)
            .map(|pair| {
                let dx = f64::from(pair[1][0]) - f64::from(pair[0][0]);
                let dy = f64::from(pair[1][1]) - f64::from(pair[0][1]);
                (dx * dx + dy * dy).sqrt()
            })
            .sum()
    }
}

/// A point object of the terrain model: a slope tick, a height anchor or a listed point feature (`TerrainPoint`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TerrainPoint {
    /// Sequential id of the object within its layer, starting at 1.
    pub id: i32,
    /// Id of the symbol of the object.
    pub symbol_id: String,
    /// Role of the symbol.
    pub role: SymbolRole,
    /// Location of the object, in mm, Y up.
    pub location: PointF,
    /// Rotation of the object as stored in the map, in degrees (0 if it has none).
    pub rotation_degrees: f32,
    /// True if the object is drawn as a line; the location is then the start of the line.
    pub from_line: bool,
    /// Text of the object (for height values), or none.
    pub text: Option<String>,
    /// For slope ticks, X of the unit vector along the drawn tick (downhill); 0 with `direction_y` if unknown.
    pub direction_x: f64,
    /// For slope ticks, Y of the unit vector along the drawn tick.
    pub direction_y: f64,
}

impl TerrainPoint {
    /// The height value in the text, or none if the text is not a number (`TerrainPoint.HeightValue`).
    /// A comma is accepted as decimal separator.
    pub fn height_value(&self) -> Option<f64> {
        let text = self.text.as_ref()?;
        let value: f64 = text.trim().replace(',', ".").parse().ok()?;
        Some(value)
    }
}

/// The layers extracted from a map for the terrain model (`ExtractedLayers`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExtractedLayers {
    /// Bounds of the map in mm on paper, Y up.
    pub map_bounds: RectF,
    /// Number of objects with a role but a geometry that the role cannot use.
    pub unusable: i32,
    /// Contour lines: normal contours, index contours and form lines.
    pub contours: Vec<TerrainLine>,
    /// Slope ticks.
    pub ticks: Vec<TerrainPoint>,
    /// Height anchors: contour values and spot heights.
    pub anchors: Vec<TerrainPoint>,
    /// Relief features that are listed but not modelled, drawn as lines.
    pub inventory_lines: Vec<TerrainLine>,
    /// Relief features that are listed but not modelled, drawn as points.
    pub inventory_points: Vec<TerrainPoint>,
    /// Contour-like lines excluded from the model (without points in the file).
    pub excluded: Vec<TerrainLine>,
}

impl ExtractedLayers {
    /// Reads the layers from a `layers.json` file written by the reference tool.
    pub fn load(path: &Path) -> Result<ExtractedLayers, Error> {
        crate::error::read_json(path)
    }
}
