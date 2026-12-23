// Upstream: PROJ/src/generic_inverse.cpp

//! The inverse of a projection from its forward direction.

use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::TransformError;

/// Most steps.
const MAX_STEPS: usize = 15;
/// The derivatives are calculated again while the distance is larger than this.
const REFRESH_DISTANCE: f64 = 1e-6;
/// Largest change of an angle in one step.
const MAX_CHANGE: f64 = 0.3;

/// Finds the longitude and latitude that `project` maps to `(x, y)`, starting
/// from a guess (`pj_generic_inverse_2d`).
///
/// # Errors
/// Returns an error if `project` fails, or if the search does not come close
/// enough.
pub(super) fn invert(
    project: impl Fn(f64, f64) -> Result<(f64, f64), TransformError>,
    (x, y): (f64, f64),
    (mut longitude, mut latitude): (f64, f64),
    tolerance: f64,
) -> Result<(f64, f64), TransformError> {
    let (mut lam_x, mut lam_y, mut phi_x, mut phi_y) = (0.0, 0.0, 0.0, 0.0);
    for step in 0..MAX_STEPS {
        let (near_x, near_y) = project(longitude, latitude)?;
        let dx = near_x - x;
        let dy = near_y - y;
        if dx.abs() < tolerance && dy.abs() < tolerance {
            return Ok((longitude, latitude));
        }
        if step == 0 || dx.abs() > REFRESH_DISTANCE || dy.abs() > REFRESH_DISTANCE {
            let dlam = if longitude > 0.0 { -1e-6 } else { 1e-6 };
            let (moved_x, moved_y) = project(longitude + dlam, latitude)?;
            let x_lam = (moved_x - near_x) / dlam;
            let y_lam = (moved_y - near_y) / dlam;
            let dphi = if latitude > 0.0 { -1e-6 } else { 1e-6 };
            let (moved_x, moved_y) = project(longitude, latitude + dphi)?;
            let x_phi = (moved_x - near_x) / dphi;
            let y_phi = (moved_y - near_y) / dphi;
            let determinant = x_lam * y_phi - x_phi * y_lam;
            if determinant != 0.0 {
                lam_x = y_phi / determinant;
                lam_y = -x_phi / determinant;
                phi_x = -y_lam / determinant;
                phi_y = x_lam / determinant;
            }
        }
        let change = (dx * lam_x + dy * lam_y).clamp(-MAX_CHANGE, MAX_CHANGE);
        longitude = (longitude - change).clamp(-PI, PI);
        let change = (dx * phi_x + dy * phi_y).clamp(-MAX_CHANGE, MAX_CHANGE);
        latitude = (latitude - change).clamp(-FRAC_PI_2, FRAC_PI_2);
    }
    Err(TransformError::OutsideDomain)
}
