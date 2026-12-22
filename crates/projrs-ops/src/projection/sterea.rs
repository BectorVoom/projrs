// Upstream: PROJ/src/projections/sterea.cpp
// Upstream: PROJ/src/gauss.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use projrs_core::float_math::{asin, atan, atan2, cos, hypot, pow, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Most iterations of the inverse Gauss projection.
const MAX_ITERATIONS: usize = 20;
/// Convergence of the inverse Gauss projection.
const CONVERGENCE: f64 = 1e-14;

/// Conformal projection of the ellipsoid on the sphere (`pj_gauss`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gauss {
    conformal_factor: f64,
    constant: f64,
    eccentricity: f64,
    ratexp: f64,
}

impl Gauss {
    /// Prepares the projection (`pj_gauss_ini`).
    ///
    /// # Errors
    /// Returns an error if the eccentricity is so large that a factor of the
    /// projection vanishes.
    fn new(eccentricity: f64, origin_latitude: f64) -> Result<(Self, f64, f64), OperationError> {
        let e = eccentricity;
        let es = e * e;
        let sin = sin(origin_latitude);
        let cos = cos(origin_latitude);
        let radius = (1.0 - es).sqrt() / (1.0 - es * sin * sin);
        let cos_square = cos * cos;
        let factor = (1.0 + es * cos_square * cos_square / (1.0 - es)).sqrt();
        let chi = asin(sin / factor);
        let ratexp = 0.5 * factor * e;
        let scaled = scaled_ratio(e * sin, ratexp);
        if scaled == 0.0 {
            return Err(OperationError::UnsupportedEccentricity {
                eccentricity_squared: es,
            });
        }
        let constant = if 0.5 * origin_latitude + FRAC_PI_4 < 1e-10 {
            1.0 / scaled
        } else {
            tan(0.5 * chi + FRAC_PI_4)
                / (pow(tan(0.5 * origin_latitude + FRAC_PI_4), factor) * scaled)
        };
        Ok((
            Self {
                conformal_factor: factor,
                constant,
                eccentricity: e,
                ratexp,
            },
            chi,
            radius,
        ))
    }

    /// Projects to the sphere (`pj_gauss`).
    fn forward(&self, latitude: f64, longitude: f64) -> (f64, f64) {
        let latitude =
            2.0 * atan(
                self.constant
                    * pow(tan(0.5 * latitude + FRAC_PI_4), self.conformal_factor)
                    * scaled_ratio(self.eccentricity * sin(latitude), self.ratexp),
            ) - FRAC_PI_2;
        (latitude, self.conformal_factor * longitude)
    }

    /// Projects back to the ellipsoid (`pj_inv_gauss`).
    fn inverse(&self, latitude: f64, longitude: f64) -> Result<(f64, f64), TransformError> {
        let longitude = longitude / self.conformal_factor;
        let num = pow(
            tan(0.5 * latitude + FRAC_PI_4) / self.constant,
            1.0 / self.conformal_factor,
        );
        let mut latitude = latitude;
        for _ in 0..MAX_ITERATIONS {
            let next =
                2.0 * atan(
                    num * scaled_ratio(self.eccentricity * sin(latitude), -0.5 * self.eccentricity),
                ) - FRAC_PI_2;
            if (next - latitude).abs() < CONVERGENCE {
                return Ok((next, longitude));
            }
            latitude = next;
        }
        Err(TransformError::OutsideDomain)
    }
}

/// `((1 - x) / (1 + x))^rate`.
fn scaled_ratio(scaled_sin: f64, ratexp: f64) -> f64 {
    pow((1.0 - scaled_sin) / (1.0 + scaled_sin), ratexp)
}

/// Oblique Stereographic Alternative (`sterea`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObliqueStereographicAlternative {
    conformal_origin: f64,
    sin_origin: f64,
    cos_origin: f64,
    doubled_radius: f64,
    scale: f64,
    gauss: Gauss,
}

impl ObliqueStereographicAlternative {
    /// Creates the projection. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if the ellipsoid is too eccentric.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        scale: f64,
    ) -> Result<Self, OperationError> {
        let (gauss, origin, radius) = Gauss::new(ellipsoid.eccentricity(), origin_latitude)?;
        Ok(Self {
            conformal_origin: origin,
            sin_origin: sin(origin),
            cos_origin: cos(origin),
            doubled_radius: 2.0 * radius,
            scale,
            gauss,
        })
    }
}

impl Projection for ObliqueStereographicAlternative {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let (latitude, longitude) = self.gauss.forward(latitude, longitude);
        let sinc = sin(latitude);
        let cosc = cos(latitude);
        let cosl = cos(longitude);
        let denom = 1.0 + self.sin_origin * sinc + self.cos_origin * cosc * cosl;
        if denom == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let k = self.scale * self.doubled_radius / denom;
        Ok((
            k * cosc * sin(longitude),
            k * (self.cos_origin * sinc - self.sin_origin * cosc * cosl),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let x = x / self.scale;
        let y = y / self.scale;
        let rho = hypot(x, y);
        if rho != 0.0 {
            let c = 2.0 * atan2(rho, self.doubled_radius);
            let sinc = sin(c);
            let cosc = cos(c);
            let latitude = asin(cosc * self.sin_origin + y * sinc * self.cos_origin / rho);
            let longitude = atan2(
                x * sinc,
                rho * self.cos_origin * cosc - y * self.sin_origin * sinc,
            );
            let (latitude, longitude) = self.gauss.inverse(latitude, longitude)?;
            Ok((longitude, latitude))
        } else {
            let (latitude, longitude) = self.gauss.inverse(self.conformal_origin, 0.0)?;
            Ok((longitude, latitude))
        }
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(ObliqueStereographicAlternative::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        frame.scale,
    )?))
}
