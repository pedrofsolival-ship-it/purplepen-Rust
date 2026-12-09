//! The functions of `ProjectionUtil` (`MapProjection.cs`).

use super::{Projection, ProjectionError, WGS84_PROJ4, project};
use crate::map::authority_codes::AuthorityCodeHandler;
use pp_graphics::matrix::Matrix;
use pp_graphics::matrix_util::{matrix_create, matrix_inverse, matrix_vector_product};

/// Handles `+init=` in a Proj4 string and adds `+no_defs` (`ProjectionUtil.ProcessProj4`).
pub fn process_proj4(input: &str) -> String {
    let mut proj4 = input.to_string();
    for section in input.split('+') {
        if section.get(..4).is_some_and(|prefix| prefix.eq_ignore_ascii_case("init")) {
            let values: Vec<&str> = section.split('=').collect();
            if values.len() > 1 {
                let value = values[1].trim().to_uppercase();
                if let Some(new_proj4) = AuthorityCodeHandler::instance().get(&value) {
                    proj4 = new_proj4.to_string();
                    break;
                }
            }
        }
    }
    if !proj4.contains("+no_defs") {
        proj4.push_str(" +no_defs");
    }
    proj4
}

/// The projection of a Proj4 string (`ProjectionUtil.GetProjection`), the same as [`Projection::from_proj4`].
pub fn get_projection(proj4: &str) -> Result<Projection, ProjectionError> {
    Projection::from_proj4(proj4)
}

/// The grid scale factor of a projection at projected coordinates (`ProjectionUtil.CalcGridScaleFactor`), with the
/// algorithm of Open Orienteering Mapper (`Georeferencing::updateGridCompensation`): the area scale of a
/// 1 km cross of a local stereographic projection, mapped into the projection.
pub fn calc_grid_scale_factor(proj4: &str, x_projected: f64, y_projected: f64) -> Result<f64, ProjectionError> {
    const DELTA: f64 = 1000.0; // 1 km

    // Coordinates in latitude and longitude.
    let queried = Projection::from_proj4(proj4)?;
    let wgs84 = Projection::from_proj4(WGS84_PROJ4)?;
    let (lng, lat) = project(&queried, x_projected, y_projected, &wgs84)?;

    // Points 1 km apart east-west and north-south. Rust prints the shortest text that reads back as the same
    // number, as `string.Format` of .NET does.
    let local = Projection::from_proj4(&format!("+proj=sterea +lat_0={lat} +lon_0={lng} +ellps=WGS84 +units=m"))?;
    let (x_e, y_e) = project(&local, DELTA / 2.0, 0.0, &queried)?;
    let (x_w, y_w) = project(&local, -DELTA / 2.0, 0.0, &queried)?;
    let (x_n, y_n) = project(&local, 0.0, DELTA / 2.0, &queried)?;
    let (x_s, y_s) = project(&local, 0.0, -DELTA / 2.0, &queried)?;

    let northing_dy = (y_n - y_s) / DELTA;
    let easting_dy = (x_n - x_s) / DELTA;
    let northing_dx = (y_e - y_w) / DELTA;
    let easting_dx = (x_e - x_w) / DELTA;

    Ok((easting_dx * northing_dy - northing_dx * easting_dy).abs().sqrt())
}

/// The affine transform from one projection to another at a sample point
/// (`ProjectionUtil.GetTransformBetweenProjections`): the identity when the projections are equal (DotSpatial
/// equality, see [`Projection`]), otherwise the affine map of three points 1 km apart, converted through
/// geographic WGS 84 as C# does. The elements are rounded to `f32` as in C#.
pub fn transform_between_projections(
    from_proj4: &str,
    to_proj4: &str,
    x: f64,
    y: f64,
) -> Result<Matrix, ProjectionError> {
    // Formula of https://math.stackexchange.com/questions/2314083 (affine map given the images of three points).
    let projection_from = Projection::from_proj4(from_proj4)?;
    let wgs84 = Projection::from_proj4(WGS84_PROJ4)?;
    let projection_to = Projection::from_proj4(to_proj4)?;
    if projection_from == projection_to {
        return Ok(Matrix::new()); // Equal projections: the identity.
    }

    // Through WGS 84, as C# does (closer to what Open Orienteering Mapper does, mainly for EPSG:3857).
    let from_points = [(x, y), (x + 1000.0, y), (x, y + 1000.0)];
    let mut to_values = Vec::with_capacity(6);
    for &(px, py) in &from_points {
        let (wx, wy) = project(&projection_from, px, py, &wgs84)?;
        let (tx, ty) = project(&wgs84, wx, wy, &projection_to)?;
        to_values.push(tx);
        to_values.push(ty);
    }

    // The 6 by 6 system to invert.
    let mut m = matrix_create(6, 6);
    for (i, &(px, py)) in from_points.iter().enumerate() {
        let (r0, r1) = (2 * i, 2 * i + 1);
        m[r0][0] = px;
        m[r1][3] = px;
        m[r0][1] = py;
        m[r1][4] = py;
        m[r0][2] = 1.0;
        m[r1][5] = 1.0;
    }
    let matrix_error = |e: pp_graphics::errors::GeneralException| ProjectionError::Matrix { message: e.to_string() };
    let m_inverse = matrix_inverse(&m).map_err(matrix_error)?;
    let t = matrix_vector_product(&m_inverse, &to_values).map_err(matrix_error)?;

    // The coefficients in the order of the matrix elements.
    Ok(Matrix::from_elements(t[0] as f32, t[3] as f32, t[1] as f32, t[4] as f32, t[2] as f32, t[5] as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_proj4_adds_no_defs_and_resolves_init() {
        assert_eq!(process_proj4("+proj=utm +zone=30"), "+proj=utm +zone=30 +no_defs");
        assert_eq!(process_proj4(""), " +no_defs");
        assert!(process_proj4("+init=epsg:27700").starts_with("+proj=tmerc"));
    }

    #[test]
    fn equal_projections_give_identity() {
        let m = transform_between_projections(
            "+proj=utm +zone=30 +datum=WGS84",
            "+proj=utm +datum=WGS84 +zone=30",
            0.0,
            0.0,
        );
        assert_eq!(m.map(|m| m.elements()), Ok([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
    }

    #[test]
    fn unknown_projection_is_an_error() {
        let e = get_projection("+proj=nosuchprojection +ellps=WGS84").unwrap_err();
        assert!(!e.is_coordinate());
    }
}
