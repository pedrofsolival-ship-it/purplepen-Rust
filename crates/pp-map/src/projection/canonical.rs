//! The reading of a Proj4 string as DotSpatial `ProjectionInfo.ParseProj4String` reads it, for the equality of two
//! projections (`ProjectionInfo.Equals`) and for the parameters of the oblique Mercator of DotSpatial.

use std::collections::BTreeMap;

/// One parameter of a Proj4 string, as DotSpatial keeps it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParamValue {
    /// A flag without value (`+south`, `+over`, `+geoc`, `+no_defs`, `+R_A`).
    Flag,
    /// A number.
    Number(f64),
    /// A list of numbers (`+towgs84`).
    Numbers(Vec<f64>),
    /// A text (`+proj`, `+datum`, `+ellps`, `+pm`, `+nadgrids`).
    Text(String),
}

/// The parameters of a Proj4 string that DotSpatial understands, after its normalizations, keyed by name.
///
/// DotSpatial decides that two projections are equal when their Esri strings or their regenerated Proj4 strings
/// (`ToEsriString`, `ToProj4String`) are equal. Both strings are made only from the parameters that
/// `ParseProj4String` recognizes, so comparing those parameters, normalized as DotSpatial normalizes them,
/// reproduces the result for the strings that Purple Pen meets (decision D14a; the rule is checked against the
/// 231 C# cases of `projutil-reference.json`):
///
/// - the order of the parameters does not matter, and the last occurrence of a parameter wins;
/// - the parameters that DotSpatial skips do not count: `+axis`, `+wktext`, `+gamma`, `+no_uoff`, `+no_rot`,
///   `+rot_conv`, `+lon_1`, `+type`, ...; everything after a `+to` is ignored;
/// - numbers are compared as numbers (`+k=1.0` is `+k=1`); `+k_0` is `+k`, `+lat_ts` is `+lat_1` and `+R` is
///   `+a`; a scale factor of 1 is the same as no scale factor, and a string with a `zone=` has the default scale
///   factor 0.9996 and is a UTM projection whatever its `+proj` (DotSpatial `tmercIsUtm`);
/// - `+proj=latlong` is `+proj=longlat`; `+units=m` is no unit, `+units=ft`, `+units=f` and `+units=us-ft` are
///   the `+to_meter` of the foot and the US survey foot, and a unit of 1 metre is no unit;
/// - a `+datum` discards the ellipsoid and datum parameters given before it (`new Datum(value)`), but
///   `+ellps=WGS84` stays different from `+datum=WGS84`, and an ellipsoid with `+towgs84` stays different from
///   a named datum.
///
/// Known limit: DotSpatial may also find equal two strings with different parameters whose Esri strings
/// coincide (for example a UTM zone and the transverse Mercator that it stands for); those are not equal here.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct CanonicalParams {
    /// The parameters by normalized name.
    params: BTreeMap<String, ParamValue>,
}

/// The ellipsoid and datum parameters that a `+datum` replaces.
const DATUM_PARAMS: [&str; 6] = ["ellps", "towgs84", "nadgrids", "a", "b", "rf"];

/// The sections of a Proj4 string as DotSpatial splits them: on `+`, trimmed, without the empty ones.
pub(crate) fn sections(proj4: &str) -> impl Iterator<Item = &str> {
    proj4.split('+').map(str::trim).filter(|s| !s.is_empty())
}

/// Parses a number as `double.Parse` with the invariant culture would, `None` when it is not one.
fn number(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok()
}

impl CanonicalParams {
    /// Reads the parameters of a Proj4 string (after `process_proj4`).
    pub(crate) fn parse(proj4: &str) -> CanonicalParams {
        let mut params: BTreeMap<String, ParamValue> = BTreeMap::new();
        let utm_like = proj4.contains("zone=");
        for s in sections(proj4) {
            match s {
                "no_defs" | "over" | "geoc" | "south" | "R_A" => {
                    params.insert(s.to_string(), ParamValue::Flag);
                    continue;
                }
                "to" => break,
                _ => {}
            }
            let set: Vec<&str> = s.split('=').collect();
            if set.len() != 2 {
                continue;
            }
            let (name, value) = (set[0].trim(), set[1].trim());
            let num = |key: &str, params: &mut BTreeMap<String, ParamValue>| {
                if let Some(v) = number(value) {
                    params.insert(key.to_string(), ParamValue::Number(v));
                }
            };
            match name {
                "lonc" | "alpha" | "x_0" | "y_0" | "lat_0" | "lat_1" | "lat_2" | "lon_0" | "zone" | "b" | "rf" => {
                    num(name, &mut params)
                }
                "k" | "k_0" => num("k", &mut params),
                "lat_ts" => num("lat_1", &mut params),
                "a" | "R" => num("a", &mut params),
                "to_meter" => num("to_meter", &mut params),
                "units" => {
                    let meters = match value {
                        "ft" | "f" => Some(0.3048),
                        "us-ft" => Some(0.304800609601219),
                        _ => None,
                    };
                    if let Some(m) = meters {
                        params.insert("to_meter".to_string(), ParamValue::Number(m));
                    }
                }
                "proj" => {
                    let v = if value == "latlong" { "longlat" } else { value };
                    params.insert("proj".to_string(), ParamValue::Text(v.to_string()));
                }
                "datum" => {
                    for key in DATUM_PARAMS {
                        params.remove(key);
                    }
                    params.insert("datum".to_string(), ParamValue::Text(value.to_string()));
                }
                "ellps" | "pm" | "nadgrids" => {
                    params.insert(name.to_string(), ParamValue::Text(value.to_string()));
                }
                "towgs84" => {
                    let values: Vec<f64> = value.split(',').map(|v| number(v).unwrap_or(f64::NAN)).collect();
                    params.insert("towgs84".to_string(), ParamValue::Numbers(values));
                }
                _ => {}
            }
        }

        // UTM: any string with a zone is a UTM projection with the default scale factor 0.9996.
        if utm_like {
            if params.contains_key("proj") {
                params.insert("proj".to_string(), ParamValue::Text("utm".to_string()));
            }
            params.entry("k".to_string()).or_insert(ParamValue::Number(0.9996));
        }
        // A scale factor or a unit of 1 is the same as none.
        for key in ["k", "to_meter"] {
            if params.get(key) == Some(&ParamValue::Number(1.0)) {
                params.remove(key);
            }
        }
        CanonicalParams { params }
    }

    /// The number of a parameter (after the normalizations), `None` when it is absent.
    pub(crate) fn number(&self, name: &str) -> Option<f64> {
        match self.params.get(name) {
            Some(ParamValue::Number(v)) => Some(*v),
            _ => None,
        }
    }

    /// The text of a parameter, `None` when it is absent.
    #[cfg(test)]
    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        match self.params.get(name) {
            Some(ParamValue::Text(v)) => Some(v),
            _ => None,
        }
    }

    /// Whether a flag is present.
    pub(crate) fn flag(&self, name: &str) -> bool {
        self.params.get(name) == Some(&ParamValue::Flag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_units_and_numbers_do_not_matter() {
        let a = CanonicalParams::parse("+proj=utm +datum=WGS84 +zone=30 +no_defs");
        let b = CanonicalParams::parse("+proj=utm +zone=30 +datum=WGS84 +units=m +no_defs");
        assert_eq!(a, b);
        let c = CanonicalParams::parse("+proj=merc +k=1.0 +lat_ts=0.0 +a=6378137 +wktext +no_defs");
        let d = CanonicalParams::parse("+proj=merc +lat_1=0 +R=6378137 +no_defs");
        assert_eq!(c, d);
    }

    #[test]
    fn datum_and_ellipsoid_differ() {
        let a = CanonicalParams::parse("+proj=utm +zone=30 +ellps=WGS84 +no_defs");
        let b = CanonicalParams::parse("+proj=utm +zone=30 +datum=WGS84 +no_defs");
        assert_ne!(a, b);
        // A datum discards the ellipsoid given before it, not the one given after it.
        let c = CanonicalParams::parse("+proj=utm +zone=30 +ellps=intl +datum=WGS84 +no_defs");
        assert_eq!(c, b);
        assert_eq!(c.text("ellps"), None);
        let d = CanonicalParams::parse("+proj=utm +zone=30 +datum=WGS84 +ellps=intl +no_defs");
        assert_ne!(d, b);
    }

    #[test]
    fn skipped_parameters() {
        let a = CanonicalParams::parse("+proj=tmerc +lon_0=15 +axis=wsu +ellps=WGS84 +no_defs");
        let b = CanonicalParams::parse("+proj=tmerc +lon_0=15 +ellps=WGS84 +no_defs");
        assert_eq!(a, b);
        assert!(a.flag("no_defs"));
        assert_eq!(a.number("lon_0"), Some(15.0));
    }
}
