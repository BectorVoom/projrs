// Upstream: PROJ/src/projections/lagrng.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{atan, atan2, cos, pow, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the poles and of the inverse.
const TOL: f64 = 1e-10;

/// Lagrange projection (`lagrng`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lagrange {
    a1: f64,
    a2: f64,
    hrw: f64,
    hw: f64,
    rw: f64,
    w: f64,
}

impl Lagrange {
    /// Creates the projection with `W` and the standard parallel `lat_1`.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn new(w: f64, lat_1: f64) -> Result<Self, OperationError> {
        if w <= 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "W",
                value: w,
                requirement: "should be > 0",
            });
        }
        let hw = 0.5 * w;
        let rw = 1.0 / w;
        let hrw = 0.5 * rw;
        let sin_phi1 = sin(lat_1);
        if (sin_phi1.abs() - 1.0).abs() < TOL {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: lat_1,
                requirement: "|lat_1| should be < 90°",
            });
        }
        let a1 = pow((1.0 - sin_phi1) / (1.0 + sin_phi1), hrw);
        let a2 = a1 * a1;
        Ok(Self {
            a1,
            a2,
            hrw,
            hw,
            rw,
            w,
        })
    }
}

impl Projection for Lagrange {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_phi = sin(latitude);
        if (sin_phi.abs() - 1.0).abs() < TOL {
            return Ok((0.0, if latitude < 0.0 { -2.0 } else { 2.0 }));
        }
        let v = self.a1 * pow((1.0 + sin_phi) / (1.0 - sin_phi), self.hrw);
        let lam = longitude * self.rw;
        let c = 0.5 * (v + 1.0 / v) + cos(lam);
        if c < TOL {
            return Err(TransformError::OutsideDomain);
        }
        Ok((2.0 * sin(lam) / c, (v - 1.0 / v) / c))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if (y.abs() - 2.0).abs() < TOL {
            return Ok((0.0, if y < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 }));
        }
        let x2 = x * x;
        let y2p = 2.0 + y;
        let y2m = 2.0 - y;
        let c = y2p * y2m - x2;
        if c.abs() < TOL {
            return Err(TransformError::OutsideDomain);
        }
        let phi =
            2.0 * atan(pow(
                (y2p * y2p + x2) / (self.a2 * (y2m * y2m + x2)),
                self.hw,
            )) - FRAC_PI_2;
        let lam = self.w * atan2(4.0 * x, c);
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let w = if parameters.has("W") {
        parameters.number("W").unwrap_or(0.0)
    } else {
        2.0
    };
    let lat_1 = parameters.angle("lat_1")?.unwrap_or(0.0);
    let projection = Lagrange::new(w, lat_1)?;
    spherical_setup(frame, projection)
}
