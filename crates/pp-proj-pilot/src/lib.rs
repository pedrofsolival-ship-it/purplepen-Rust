//! Pilot (phase 3, step 3.0d, decision D14): compares `proj4rs` with reference coordinates computed by
//! the C# projection code of Purple Pen (DotSpatial).

use proj4rs::Proj;
use proj4rs::transform::transform;
use serde_json::Value;

/// Approximate length of one degree of latitude in metres, used to express inverse errors in metres.
pub const METRES_PER_DEGREE: f64 = 111_320.0;

/// Result of the comparison for one reference entry.
#[derive(Debug, Clone)]
pub struct EntryResult {
    /// OCAD coordinate system code.
    pub code: i64,
    /// Name of the coordinate system.
    pub name: String,
    /// Projection type (value of `+proj=`).
    pub kind: String,
    /// Reason why proj4rs could not build or use the projection (None when everything worked).
    pub failure: Option<String>,
    /// Largest forward difference over the points (metres, or degrees for `longlat`).
    pub max_forward: f64,
    /// Largest inverse difference over the points (degrees).
    pub max_inverse: f64,
}

/// Extracts the value of the `+proj=` parameter of a Proj4 string.
pub fn proj_kind(proj4: &str) -> String {
    proj4.split_whitespace().find_map(|t| t.strip_prefix("+proj=")).unwrap_or("?").to_string()
}

/// Reads a number from a JSON object field.
fn num(v: &Value, key: &str) -> Result<f64, String> {
    v.get(key).and_then(Value::as_f64).ok_or_else(|| format!("missing number '{key}'"))
}

/// Compares one entry: forward (lon/lat to x/y) and inverse (x/y to lon/lat) for every point.
fn check_entry(entry: &Value) -> EntryResult {
    let code = entry.get("code").and_then(Value::as_i64).unwrap_or(0);
    let name = entry.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let proj4 = entry.get("proj4").and_then(Value::as_str).unwrap_or("");
    let kind = proj_kind(proj4);
    let mut result = EntryResult { code, name, kind, failure: None, max_forward: 0.0, max_inverse: 0.0 };
    result.failure = compare_points(entry, proj4, &mut result).err();
    result
}

/// Builds the projections and compares all points of an entry, updating the maxima in `result`.
fn compare_points(entry: &Value, proj4: &str, result: &mut EntryResult) -> Result<(), String> {
    let wgs84 =
        Proj::from_proj_string("+proj=longlat +datum=WGS84 +no_defs").map_err(|e| format!("build wgs84: {e}"))?;
    let dst = Proj::from_proj_string(proj4).map_err(|e| format!("build: {e}"))?;
    let points = entry.get("points").and_then(Value::as_array).ok_or("no points")?;
    // proj4rs works in radians for geographic coordinates (both input and output).
    let geographic_out = dst.is_latlong();
    for p in points {
        let (lon, lat) = (num(p, "lon")?, num(p, "lat")?);
        let (x, y) = (num(p, "x")?, num(p, "y")?);
        let (lon_back, lat_back) = (num(p, "lon_back")?, num(p, "lat_back")?);
        let _ = (lon_back, lat_back);

        let mut fwd = (lon.to_radians(), lat.to_radians());
        transform(&wgs84, &dst, &mut fwd).map_err(|e| format!("forward: {e}"))?;
        if geographic_out {
            fwd = (fwd.0.to_degrees(), fwd.1.to_degrees());
        }
        let d = (fwd.0 - x).hypot(fwd.1 - y);
        if !d.is_finite() {
            return Err("forward: non finite result".into());
        }
        result.max_forward = result.max_forward.max(d);

        let mut inv = if geographic_out { (x.to_radians(), y.to_radians()) } else { (x, y) };
        transform(&dst, &wgs84, &mut inv).map_err(|e| format!("inverse: {e}"))?;
        let d = (inv.0.to_degrees() - lon).abs().max((inv.1.to_degrees() - lat).abs());
        if !d.is_finite() {
            return Err("inverse: non finite result".into());
        }
        result.max_inverse = result.max_inverse.max(d);
    }
    Ok(())
}

/// Runs the comparison for every entry of the reference JSON text.
pub fn run_reference(json: &str) -> Result<Vec<EntryResult>, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let entries = root.as_array().ok_or("root is not an array")?;
    Ok(entries.iter().map(check_entry).collect())
}

/// Median of a list of values (0 for an empty list).
pub fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n % 2 == 1 { values[n / 2] } else { (values[n / 2 - 1] + values[n / 2]) / 2.0 }
}

/// Runs the comparison after removing every `+axis=...` parameter from the Proj4 strings
/// (diagnostic: DotSpatial ignores the axis order, proj4rs applies it).
pub fn run_reference_without_axis(json: &str) -> Result<Vec<EntryResult>, String> {
    let mut root: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let entries = root.as_array_mut().ok_or("root is not an array")?;
    for e in entries.iter_mut() {
        let stripped = e
            .get("proj4")
            .and_then(Value::as_str)
            .map(|s| s.split_whitespace().filter(|t| !t.starts_with("+axis=")).collect::<Vec<_>>().join(" "));
        if let Some(s) = stripped {
            e["proj4"] = Value::String(s);
        }
    }
    Ok(entries.iter().map(check_entry).collect())
}

/// Forward transform of one longitude/latitude (degrees) with a Proj4 string, for diagnostics.
pub fn forward_one(proj4: &str, lon: f64, lat: f64) -> Result<(f64, f64), String> {
    let wgs84 = Proj::from_proj_string("+proj=longlat +datum=WGS84 +no_defs").map_err(|e| e.to_string())?;
    let dst = Proj::from_proj_string(proj4).map_err(|e| e.to_string())?;
    let mut p = (lon.to_radians(), lat.to_radians());
    transform(&wgs84, &dst, &mut p).map_err(|e| e.to_string())?;
    Ok(p)
}
