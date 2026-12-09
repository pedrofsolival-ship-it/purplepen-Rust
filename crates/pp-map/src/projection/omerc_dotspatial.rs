//! Third-party notice: this file is derived from `HotineObliqueMercatorAzimuthCenter.cs` of the DotSpatial.Projections
//! library, distributed with that library under the GNU Lesser General Public License, version 2.1 (LGPL-2.1); the
//! original C# headers also mention the MIT licence. This file is therefore NOT covered by the BSD licence of the rest
//! of the repository: treat it as LGPL-2.1 until the licence is clarified (see THIRD-PARTY-NOTICES.md, item 1).
//!
//! The oblique Mercator projection (`+proj=omerc`) as DotSpatial computes it, with the scaling and offsets of
//! `Reproject.ConvertToProjected` and `Reproject.ConvertToLatLon`.
//!
//! D14a, deliberate C# compatibility. Several DotSpatial transforms have the Proj4 name `omerc`;
//! `TransformManager.GetProj4` gives the first one of its list, `HotineObliqueMercatorAzimuthCenter`
//! (`Transforms/HotineObliqueMercatorAzimuthCenter.cs`, a variant of `ObliqueMercator.cs`), so that is the one
//! ported here. Its behaviour differs from PROJ and `proj4rs`, which differ by hundreds of kilometres for the RSO
//! Malaysia grids (OCAD 54001 and 54002):
//!
//! - `+no_uoff`, `+no_rot`, `+rot_conv` and `+gamma` are never read (DotSpatial's parser skips them): the
//!   origin of the u axis is always the projection centre, the grid is always rotated, by `+alpha`;
//! - `+lonc` and `+alpha` are required (the two-point form is not supported: C# throws, an error here);
//! - for an azimuth of 90 degrees, the u offset takes the sign of `lonc - lambda` (OGP guidance note 7).

use super::ProjectionError;
use super::canonical::CanonicalParams;
use std::f64::consts::{FRAC_PI_2, PI};

/// `TOLERANCE` of `HotineObliqueMercatorAzimuthCenter`.
const TOLERANCE: f64 = 1e-7;
/// `EPS10` of `Transform`.
const EPS10: f64 = 1e-10;
/// `EPS` of `Reproject` (range check of the latitude).
const EPS12: f64 = 1e-12;
/// `GeographicInfo.Unit.Radians` of DotSpatial (one degree in radians).
const DEG_TO_RAD: f64 = 0.0174532925199433;

/// `Proj.Tsfn`.
fn tsfn(phi: f64, sinphi: f64, e: f64) -> f64 {
    let sinphi = sinphi * e;
    (0.5 * (FRAC_PI_2 - phi)).tan() / ((1.0 - sinphi) / (1.0 + sinphi)).powf(0.5 * e)
}

/// `Tsfn0` (spherical form).
fn tsfn0(x: f64) -> f64 {
    (0.5 * (FRAC_PI_2 - x)).tan()
}

/// `Proj.Phi2`: the latitude from `ts`, NaN when the iteration does not converge.
fn phi2(ts: f64, e: f64) -> f64 {
    let eccnth = 0.5 * e;
    let mut phi = FRAC_PI_2 - 2.0 * ts.atan();
    let mut i = 15;
    loop {
        let con = e * phi.sin();
        let dphi = FRAC_PI_2 - 2.0 * (ts * ((1.0 - con) / (1.0 + con)).powf(eccnth)).atan() - phi;
        phi += dphi;
        // `while (Math.Abs(dphi) > tol && --i > 0)`: the counter only goes down while not converged.
        if dphi.abs() <= 1e-10 {
            break;
        }
        i -= 1;
        if i <= 0 {
            break;
        }
    }
    if i <= 0 { f64::NAN } else { phi }
}

/// `Proj.Adjlon`: a longitude brought into -pi..pi.
fn adjlon(lon: f64) -> f64 {
    if lon.abs() <= PI {
        return lon;
    }
    let lon = lon + PI;
    let lon = lon - 2.0 * PI * (lon / (2.0 * PI)).floor();
    lon - PI
}

/// The oblique Mercator of DotSpatial, initialized from a Proj4 string
/// (`HotineObliqueMercatorAzimuthCenter.OnInit`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DotSpatialObliqueMercator {
    /// Semi-major axis (`A`).
    a: f64,
    /// Its inverse (`Ra`).
    ra: f64,
    /// Eccentricity (`E`).
    e: f64,
    /// False easting (`FalseEasting`).
    x0: f64,
    /// False northing (`FalseNorthing`).
    y0: f64,
    /// Metres per unit (`Unit.Meters`).
    to_meter: f64,
    /// Central longitude computed by the initialization (`Lam0`).
    lam0: f64,
    /// Over-ranging flag (`Over`).
    over: bool,
    /// Whether the earth is an ellipsoid (`_ellips`).
    ellips: bool,
    /// Whether the azimuth is 90 degrees (`bAlphaIs90`).
    alpha_is_90: bool,
    /// `Adjlon(_lamc - Lam0)`.
    lamc_minus_lam0: f64,
    /// `_al`.
    al: f64,
    /// `_bl`.
    bl: f64,
    /// `_el`.
    el: f64,
    /// `_singam`.
    singam: f64,
    /// `_cosgam`.
    cosgam: f64,
    /// `_sinrot` (sine of the azimuth).
    sinrot: f64,
    /// `_cosrot` (cosine of the azimuth).
    cosrot: f64,
    /// `_u0`.
    u0: f64,
}

impl DotSpatialObliqueMercator {
    /// Initializes the projection from its parameters and the ellipsoid (`a`, `es`) of its geographic system.
    /// The errors are those of C#: `ProjectionException` 32, or the `InvalidOperationException` of a missing
    /// `+lonc` (their message).
    pub(crate) fn new(params: &CanonicalParams, a: f64, es: f64) -> Result<DotSpatialObliqueMercator, String> {
        let e = es.sqrt();
        let one_es = 1.0 - es;
        let phi0 = params.number("lat_0").map_or(0.0, |v| v * DEG_TO_RAD);
        let k0 = params.number("k").unwrap_or(1.0);

        let lamc = params
            .number("lonc")
            .ok_or_else(|| "oblique Mercator: +lonc is required (DotSpatial InvalidOperationException)".to_string())?
            * DEG_TO_RAD;
        let alpha = params.number("alpha").map_or(0.0, |v| v * DEG_TO_RAD);
        if alpha.abs() < TOLERANCE || (phi0.abs() - FRAC_PI_2).abs() <= TOLERANCE {
            return Err("oblique Mercator: DotSpatial ProjectionException 32".to_string());
        }

        let ellips = es > 0.0;
        let com = if ellips { one_es.sqrt() } else { 1.0 };
        let (bl, al, mut el, d, mut f);
        if phi0.abs() > EPS10 {
            let sinph0 = phi0.sin();
            let cosph0 = phi0.cos();
            if ellips {
                let con = 1.0 - es * sinph0 * sinph0;
                let b = cosph0 * cosph0;
                bl = (1.0 + es * b * b / one_es).sqrt();
                al = bl * k0 * com / con;
                d = bl * com / (cosph0 * con.sqrt());
            } else {
                bl = 1.0;
                al = k0;
                d = 1.0 / cosph0;
            }
            f = d * d - 1.0;
            if f <= 0.0 {
                f = 0.0;
            } else {
                f = f.sqrt();
                if phi0 < 0.0 {
                    f = -f;
                }
            }
            f += d;
            el = f;
            if ellips {
                el *= tsfn(phi0, sinph0, e).powf(bl);
            } else {
                el *= tsfn0(phi0);
            }
        } else {
            bl = 1.0 / com;
            al = k0;
            el = 1.0;
            d = 1.0;
            f = 1.0;
        }

        let gamma = (alpha.sin() / d).asin();
        let mut g_tan_gamma = 0.5 * (f - 1.0 / f) * gamma.tan();
        if g_tan_gamma * g_tan_gamma > 1.0 {
            g_tan_gamma = if g_tan_gamma < 0.0 { -1.0 } else { 1.0 };
        }
        // `projInfo.Lam0 = Lam0` stores it in degrees (`CentralMeridian`), and `Reproject` reads it back.
        let lam0 = (lamc - g_tan_gamma.asin() / bl) / DEG_TO_RAD * DEG_TO_RAD;

        let (sinrot, cosrot) = (alpha.sin(), alpha.cos());
        let u0 = if (alpha.abs() - FRAC_PI_2).abs() > TOLERANCE {
            let u0 = (al * ((d * d - 1.0).sqrt() / cosrot).atan() / bl).abs();
            if phi0 < 0.0 { -u0 } else { u0 }
        } else {
            al * (lamc - lam0)
        };

        Ok(DotSpatialObliqueMercator {
            a,
            ra: 1.0 / a,
            e,
            x0: params.number("x_0").unwrap_or(0.0),
            y0: params.number("y_0").unwrap_or(0.0),
            to_meter: params.number("to_meter").unwrap_or(1.0),
            lam0,
            over: params.flag("over"),
            ellips,
            alpha_is_90: (alpha.abs() - FRAC_PI_2).abs() <= EPS10,
            lamc_minus_lam0: adjlon(lamc - lam0),
            al,
            bl,
            el,
            singam: gamma.sin(),
            cosgam: gamma.cos(),
            sinrot,
            cosrot,
            u0,
        })
    }

    /// Geographic coordinates (radians, on the ellipsoid of the projection) to projected coordinates
    /// (`ConvertToProjected` and `OnForward`). DotSpatial gives infinite or NaN coordinates where this gives an
    /// error.
    pub(crate) fn forward(&self, lam: f64, phi: f64) -> Result<(f64, f64), ProjectionError> {
        let t = phi.abs() - FRAC_PI_2;
        if t > EPS12 || lam.abs() > 10.0 {
            return Err(ProjectionError::coordinate("oblique Mercator: coordinate out of range"));
        }
        let phi = if t.abs() <= EPS12 { if phi < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 } } else { phi };
        let mut lam = lam - self.lam0;
        if !self.over {
            lam = adjlon(lam);
        }

        let vl = (self.bl * lam).sin();
        let (ul, mut us);
        if (phi.abs() - FRAC_PI_2).abs() <= EPS10 {
            ul = if phi < 0.0 { -self.singam } else { self.singam };
            us = self.al * phi / self.bl;
        } else {
            let q = self.el / if self.ellips { tsfn(phi, phi.sin(), self.e).powf(self.bl) } else { tsfn0(phi) };
            let s = 0.5 * (q - 1.0 / q);
            ul = 2.0 * (s * self.singam - vl * self.cosgam) / (q + 1.0 / q);
            let con = (self.bl * lam).cos();
            us = if con.abs() >= TOLERANCE {
                // DotSpatial does not add pi * al / bl when con < 0 (unlike `ObliqueMercator`).
                self.al * ((s * self.cosgam + vl * self.singam) / con).atan() / self.bl
            } else {
                self.al * self.bl * lam
            };
        }
        if (ul.abs() - 1.0).abs() <= EPS10 {
            return Err(ProjectionError::coordinate("oblique Mercator: point at infinity"));
        }
        let vs = 0.5 * self.al * ((1.0 - ul) / (1.0 + ul)).ln() / self.bl;
        if self.alpha_is_90 {
            if (self.lamc_minus_lam0 - lam).abs() < EPS10 {
                us = 0.0;
            } else if self.lamc_minus_lam0 - lam < 0.0 {
                us += self.u0;
            } else {
                us -= self.u0;
            }
        } else {
            us -= self.u0;
        }
        let x = vs * self.cosrot + us * self.sinrot;
        let y = us * self.cosrot - vs * self.sinrot;

        let fr_meter = 1.0 / self.to_meter;
        Ok((fr_meter * (self.a * x + self.x0), fr_meter * (self.a * y + self.y0)))
    }

    /// Projected coordinates to geographic coordinates (radians, on the ellipsoid of the projection)
    /// (`ConvertToLatLon` and `OnInverse`).
    pub(crate) fn inverse(&self, x: f64, y: f64) -> Result<(f64, f64), ProjectionError> {
        let x = (x * self.to_meter - self.x0) * self.ra;
        let y = (y * self.to_meter - self.y0) * self.ra;

        let vs = x * self.cosrot - y * self.sinrot;
        let us = y * self.cosrot + x * self.sinrot + self.u0;
        let q = (-self.bl * vs / self.al).exp();
        let s = 0.5 * (q - 1.0 / q);
        let vl = (self.bl * us / self.al).sin();
        let ul = 2.0 * (vl * self.cosgam + s * self.singam) / (q + 1.0 / q);
        let (lam, phi);
        if (ul.abs() - 1.0).abs() < EPS10 {
            lam = 0.0;
            phi = if ul < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        } else {
            let mut p = self.el / ((1.0 + ul) / (1.0 - ul)).sqrt();
            if self.ellips {
                p = phi2(p.powf(1.0 / self.bl), self.e);
                if !p.is_finite() {
                    return Err(ProjectionError::coordinate("oblique Mercator: the latitude does not converge"));
                }
            } else {
                p = FRAC_PI_2 - 2.0 * p.atan();
            }
            phi = p;
            lam = -(s * self.cosgam - vl * self.singam).atan2((self.bl * us / self.al).cos()) / self.bl;
        }

        let mut lam = lam + self.lam0;
        if !self.over {
            lam = adjlon(lam);
        }
        Ok((lam, phi))
    }
}
