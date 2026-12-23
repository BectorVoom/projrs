// Upstream: PROJ/src/projections/rpoly.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{atan, cos, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const EPS: f64 = 1e-9;

/// Rectangular Polyconic projection (`rpoly`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectangularPolyconic {
    phi0: f64,
    fxa: f64,
    fxb: f64,
    mode: bool,
}

impl RectangularPolyconic {
    /// Creates the projection.
    pub fn new(phi0: f64, phi1: f64) -> Self {
        let phi1 = phi1.abs();
        let mode = phi1 > EPS;
        let (fxa, fxb) = if mode {
            let fxb = 0.5 * sin(phi1);
            (0.5 / fxb, fxb)
        } else {
            (0.0, 0.0)
        };
        Self {
            phi0,
            fxa,
            fxb,
            mode,
        }
    }
}

impl Projection for RectangularPolyconic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut fa = if self.mode {
            tan(longitude * self.fxb) * self.fxa
        } else {
            0.5 * longitude
        };
        if latitude.abs() < EPS {
            Ok((fa + fa, -self.phi0))
        } else {
            let mut y = 1.0 / tan(latitude);
            fa = 2.0 * atan(fa * sin(latitude));
            let x = sin(fa) * y;
            y = latitude - self.phi0 + (1.0 - cos(fa)) * y;
            Ok((x, y))
        }
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let phi1 = parameters.angle("lat_ts")?.unwrap_or(0.0);
    spherical_setup(
        frame,
        RectangularPolyconic::new(frame.origin_latitude, phi1),
    )
}
