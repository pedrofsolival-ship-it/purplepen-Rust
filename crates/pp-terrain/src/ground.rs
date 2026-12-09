//! Conversion from map mm to ground meters (`GroundTransform.cs`). Batch A (Haiku).

use std::f64::consts::PI;

/// The georeferencing of a map file (the part of `RealWorldCoords` that the conversion uses).
#[derive(Debug, Clone, PartialEq)]
pub struct RealWorldCoords {
    /// True if the map file has real world coordinates switched on.
    pub real_world_on: bool,
    /// Easting of the map origin, in meters.
    pub offset_x: f64,
    /// Northing of the map origin, in meters.
    pub offset_y: f64,
    /// Rotation of the map, in degrees.
    pub angle: f64,
    /// Grid scale factor of the projection.
    pub grid_scale_factor: f64,
    /// Proj4 string of the coordinate system, if the file gives one.
    pub proj4: Option<String>,
}

/// Conversion from map mm to ground meters (`GroundTransform`).
#[derive(Debug, Clone, PartialEq)]
pub struct GroundTransform {
    /// Ground meters per mm on paper.
    meters_per_mm: f64,
    /// Cosine of the rotation (1 for a local system).
    cos: f64,
    /// Sine of the rotation (0 for a local system).
    sin: f64,
    /// Easting of the map origin, in meters (0 for a local system).
    offset_x: f64,
    /// Northing of the map origin, in meters (0 for a local system).
    offset_y: f64,
    /// True if the result is in the real world coordinate system of the map file.
    is_real_world: bool,
    /// Proj4 string of the coordinate system, or none if local or not given by the file.
    proj4: Option<String>,
    /// Scale denominator used for the conversion.
    map_scale: f64,
}

impl GroundTransform {
    /// Creates the conversion from the georeferencing of the map (none if the file has none) and the scale
    /// denominator to use.
    ///
    /// The real world system is used only if `coords` is given and has real world coordinates switched on.
    /// The rotation is by minus the map angle, as in `GroundTransform.cs`.
    pub fn new(coords: Option<&RealWorldCoords>, map_scale: f64) -> GroundTransform {
        match coords {
            Some(coords) if coords.real_world_on => {
                let angle = -coords.angle * PI / 180.0;
                GroundTransform {
                    meters_per_mm: coords.grid_scale_factor * map_scale / 1000.0,
                    cos: angle.cos(),
                    sin: angle.sin(),
                    offset_x: coords.offset_x,
                    offset_y: coords.offset_y,
                    is_real_world: true,
                    proj4: coords.proj4.clone(),
                    map_scale,
                }
            }
            _ => GroundTransform {
                meters_per_mm: map_scale / 1000.0,
                cos: 1.0,
                sin: 0.0,
                offset_x: 0.0,
                offset_y: 0.0,
                is_real_world: false,
                proj4: None,
                map_scale,
            },
        }
    }

    /// True if the result is in the real world coordinate system of the map file; false if local.
    pub fn is_real_world(&self) -> bool {
        self.is_real_world
    }

    /// Proj4 string of the coordinate system, or none if local or not given by the file.
    pub fn proj4(&self) -> Option<&str> {
        self.proj4.as_deref()
    }

    /// Scale denominator used for the conversion.
    pub fn map_scale(&self) -> f64 {
        self.map_scale
    }

    /// Ground meters per mm on paper.
    pub fn meters_per_mm(&self) -> f64 {
        self.meters_per_mm
    }

    /// Converts a map point (single precision, mm, Y up) to ground coordinates (easting, northing) in meters.
    ///
    /// The single precision inputs are widened to double precision before scaling, as the C# code does.
    pub fn to_ground(&self, x: f32, y: f32) -> (f64, f64) {
        let sx = f64::from(x) * self.meters_per_mm;
        let sy = f64::from(y) * self.meters_per_mm;
        let ground_x = sx * self.cos - sy * self.sin + self.offset_x;
        let ground_y = sx * self.sin + sy * self.cos + self.offset_y;
        (ground_x, ground_y)
    }

    /// Converts ground coordinates in meters to a map point in mm, Y up.
    pub fn to_map(&self, x: f64, y: f64) -> (f64, f64) {
        let dx = x - self.offset_x;
        let dy = y - self.offset_y;
        let map_x = (dx * self.cos + dy * self.sin) / self.meters_per_mm;
        let map_y = (-dx * self.sin + dy * self.cos) / self.meters_per_mm;
        (map_x, map_y)
    }
}
