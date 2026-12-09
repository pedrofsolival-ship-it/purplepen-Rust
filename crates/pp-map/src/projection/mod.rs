//! Projections (`ProjectionUtil` of `MapProjection.cs`, batch 9 of phase 3): a [`Projection`] built from a Proj4
//! string, the conversion of a point between two projections ([`project`]), the equality of two projections
//! (DotSpatial `ProjectionInfo.Equals`), the grid scale factor ([`calc_grid_scale_factor`]) and the affine
//! transform between two projections at a point ([`transform_between_projections`]).
//!
//! The C# code uses DotSpatial; this port uses the crate `proj4rs` (decision D14, pilot of step 3.0d) with a
//! small compatibility layer that keeps the results of C# (decision D14a):
//!
//! - `+axis` is ignored, as DotSpatial ignores it (the OCAD grids 18001 to 18010 have `+axis=wsu`);
//! - `+proj=omerc` is computed by a port of the DotSpatial oblique Mercator ([`omerc_dotspatial`]), not by
//!   `proj4rs`: DotSpatial never reads `+no_uoff` nor `+gamma` (OCAD grids 54001 and 54002, RSO Malaysia);
//! - the equality of two projections compares the parameters that DotSpatial reads, normalized as it normalizes
//!   them (see `CanonicalParams` in `canonical.rs`).
//!
//! Geographic coordinates are in degrees (longitude, latitude), as in C#.
//!
//! Errors: where C# throws (a Proj4 string that DotSpatial cannot read, a projection that it does not know, a
//! singular matrix), the functions return [`ProjectionError::InvalidProj4`] or [`ProjectionError::Matrix`].
//! Where DotSpatial gives infinite or NaN coordinates without an exception (a point out of the range of a
//! projection), they return [`ProjectionError::Coordinate`], so that a caller can decide to go on as C# does.
//! Known difference: a Proj4 string without `+proj` (for example an `+init` that is not in the table of
//! authority codes) is an error here, where DotSpatial builds a meaningless projection without an exception.

mod canonical;
mod omerc_dotspatial;
mod util;

pub use util::{calc_grid_scale_factor, get_projection, process_proj4, transform_between_projections};

use canonical::CanonicalParams;
use omerc_dotspatial::DotSpatialObliqueMercator;
use proj4rs::Proj;
use proj4rs::transform::transform;
use std::fmt;

/// The Proj4 string of geographic WGS 84 that `ProjectionUtil` uses as a hub.
pub const WGS84_PROJ4: &str = "+proj=longlat +ellps=WGS84 +datum=WGS84 +no_defs";

/// An error of the projection layer.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectionError {
    /// The Proj4 string cannot be read or names a projection that is not known (C# throws a
    /// `ProjectionException` in `ProjectionInfo.FromProj4String`).
    InvalidProj4 {
        /// The Proj4 string (after `process_proj4`).
        proj4: String,
        /// The reason.
        message: String,
    },
    /// A point cannot be converted (out of the range of a projection). DotSpatial gives infinite or NaN
    /// coordinates there, without an exception.
    Coordinate {
        /// The reason.
        message: String,
    },
    /// The linear system of the affine transform cannot be solved (C# `MatrixUtil` throws).
    Matrix {
        /// The reason.
        message: String,
    },
}

impl ProjectionError {
    /// A coordinate error with its reason.
    pub(crate) fn coordinate(message: &str) -> ProjectionError {
        ProjectionError::Coordinate { message: message.to_string() }
    }

    /// Whether the error is a point that cannot be converted, where C# goes on with non-finite numbers.
    pub fn is_coordinate(&self) -> bool {
        matches!(self, ProjectionError::Coordinate { .. })
    }
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectionError::InvalidProj4 { proj4, message } => write!(f, "invalid projection '{proj4}': {message}"),
            ProjectionError::Coordinate { message } => write!(f, "coordinate cannot be projected: {message}"),
            ProjectionError::Matrix { message } => write!(f, "projection transform cannot be computed: {message}"),
        }
    }
}

impl std::error::Error for ProjectionError {}

/// A projection built from a Proj4 string (`ProjectionInfo` of DotSpatial, made by
/// `ProjectionUtil.GetProjection`).
#[derive(Clone)]
pub struct Projection {
    /// The Proj4 string, after `process_proj4`.
    proj4: String,
    /// The parameters as DotSpatial reads them, for the equality.
    params: CanonicalParams,
    /// The `proj4rs` projection; for an oblique Mercator, the geographic system of the projection (its ellipsoid,
    /// datum and prime meridian), which does the datum step.
    proj: Proj,
    /// The DotSpatial oblique Mercator, for `+proj=omerc`.
    omerc: Option<DotSpatialObliqueMercator>,
}

impl fmt::Debug for Projection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Projection").field("proj4", &self.proj4).finish_non_exhaustive()
    }
}

/// The parameters kept by the geographic system of an oblique Mercator (the datum step and the prime meridian).
const GEOGRAPHIC_PARAMS: [&str; 12] =
    ["ellps", "datum", "towgs84", "nadgrids", "a", "b", "rf", "f", "R", "es", "e", "pm"];

impl Projection {
    /// The projection of a Proj4 string (`ProjectionUtil.GetProjection`): `+init` is resolved and `+no_defs`
    /// added by [`process_proj4`].
    pub fn from_proj4(proj4: &str) -> Result<Projection, ProjectionError> {
        let proj4 = process_proj4(proj4);
        let params = CanonicalParams::parse(&proj4);
        let invalid = |message: String| ProjectionError::InvalidProj4 { proj4: proj4.clone(), message };

        // D14a, deliberate C# compatibility: DotSpatial ignores `+axis`, so it is removed before proj4rs reads
        // the string (OCAD 18001 to 18010 have `+axis=wsu`, which would swap the signs of both coordinates).
        let tokens: Vec<&str> = proj4.split_whitespace().filter(|t| !t.starts_with("+axis=")).collect();
        let is_omerc = tokens.contains(&"+proj=omerc");

        if is_omerc {
            // D14a, deliberate C# compatibility: the oblique Mercator of DotSpatial (see `omerc_dotspatial`);
            // proj4rs only does the datum step, through the geographic system of the projection.
            let mut geographic = vec!["+proj=longlat"];
            geographic.extend(tokens.iter().copied().filter(|t| {
                t.strip_prefix('+')
                    .and_then(|t| t.split('=').next())
                    .is_some_and(|name| GEOGRAPHIC_PARAMS.contains(&name))
            }));
            let proj = Proj::from_proj_string(&geographic.join(" ")).map_err(|e| invalid(e.to_string()))?;
            let (a, b) = proj.ellipse_parameters();
            let es = (a * a - b * b) / (a * a);
            let omerc = DotSpatialObliqueMercator::new(&params, a, es).map_err(invalid)?;
            Ok(Projection { proj4, params, proj, omerc: Some(omerc) })
        } else {
            let proj = Proj::from_proj_string(&tokens.join(" ")).map_err(|e| invalid(e.to_string()))?;
            Ok(Projection { proj4, params, proj, omerc: None })
        }
    }

    /// The Proj4 string, after `process_proj4`.
    pub fn proj4(&self) -> &str {
        &self.proj4
    }

    /// Whether the coordinates are geographic (degrees of longitude and latitude).
    pub fn is_geographic(&self) -> bool {
        self.omerc.is_none() && self.proj.is_latlong()
    }
}

impl PartialEq for Projection {
    /// The equality of DotSpatial (`ProjectionInfo.Equals`, D14a): the parameters that DotSpatial reads, with
    /// its normalizations, are the same (see `CanonicalParams`).
    fn eq(&self, other: &Projection) -> bool {
        self.params == other.params
    }
}

/// Converts a point from one projection to another (`ProjectionUtil.Project`, `Reproject.ReprojectPoints`).
/// Geographic coordinates are in degrees; the height is 1 m, as in C#.
pub fn project(from: &Projection, x: f64, y: f64, to: &Projection) -> Result<(f64, f64), ProjectionError> {
    let mut point = if let Some(omerc) = &from.omerc {
        let (lam, phi) = omerc.inverse(x, y)?;
        (lam, phi, 1.0)
    } else if from.proj.is_latlong() {
        // proj4rs works in radians for geographic coordinates.
        (x.to_radians(), y.to_radians(), 1.0)
    } else {
        (x, y, 1.0)
    };
    transform(&from.proj, &to.proj, &mut point).map_err(|e| ProjectionError::coordinate(&e.to_string()))?;
    let result = if let Some(omerc) = &to.omerc {
        omerc.forward(point.0, point.1)?
    } else if to.proj.is_latlong() {
        (point.0.to_degrees(), point.1.to_degrees())
    } else {
        (point.0, point.1)
    };
    if result.0.is_finite() && result.1.is_finite() {
        Ok(result)
    } else {
        Err(ProjectionError::coordinate("non-finite result"))
    }
}
