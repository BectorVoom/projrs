// Upstream: PROJ/src/projections/urmfps.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const C_X: f64 = 0.8773826753;
const CY: f64 = 1.139753528477;

/// Urmaev Flat-Polar Sinusoidal projection (`urmfps`, `wag1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UrmaevFlatPolarSinusoidal {
    n: f64,
    c_y: f64,
}

impl UrmaevFlatPolarSinusoidal {
    /// Creates the projection.
    pub fn new(n: f64) -> Result<Self, OperationError> {
        if n <= 0.0 || n > 1.0 || n.is_nan() {
            return Err(OperationError::InvalidParameter {
                parameter: "n",
                value: n,
                requirement: "must be in (0, 1]",
            });
        }
        Ok(Self { n, c_y: CY / n })
    }

    /// Wagner I / Kavrayskiy VI.
    pub fn wag1() -> Self {
        Self {
            n: 0.8660254037844386,
            c_y: CY / 0.8660254037844386,
        }
    }
}

impl Projection for UrmaevFlatPolarSinusoidal {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi = clamped_asin(self.n * sin(latitude))?;
        Ok((C_X * longitude * cos(phi), self.c_y * phi))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = y / self.c_y;
        let phi = clamped_asin(sin(y) / self.n)?;
        let lam = x / (C_X * cos(y));
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let n = parameters
        .number("n")
        .ok_or(OperationError::MissingParameter { parameter: "n" })?;
    spherical_setup(frame, UrmaevFlatPolarSinusoidal::new(n)?)
}

pub(super) fn create_wag1(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, UrmaevFlatPolarSinusoidal::wag1())
}
