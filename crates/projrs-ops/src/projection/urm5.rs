// Upstream: PROJ/src/projections/urm5.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Urmaev V projection (`urm5`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UrmaevV {
    m: f64,
    rmn: f64,
    q3: f64,
    n: f64,
}

impl UrmaevV {
    /// Creates the projection.
    pub fn new(n: f64, q: f64, alpha: f64) -> Result<Self, OperationError> {
        if n <= 0.0 || n > 1.0 || n.is_nan() {
            return Err(OperationError::InvalidParameter {
                parameter: "n",
                value: n,
                requirement: "must be in (0, 1]",
            });
        }
        let q3 = q / 3.0;
        let t = n * sin(alpha);
        let denom = (1.0 - t * t).sqrt();
        if denom == 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "alpha",
                value: alpha,
                requirement: "n * sin(|alpha|) must be < 1",
            });
        }
        let m = cos(alpha) / denom;
        let rmn = 1.0 / (m * n);
        Ok(Self { m, rmn, q3, n })
    }
}

impl Projection for UrmaevV {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut t = clamped_asin(self.n * sin(latitude))?;
        let x = self.m * longitude * cos(t);
        let y_input = t;
        t *= t;
        let y = y_input * (1.0 + t * self.q3) * self.rmn;
        Ok((x, y))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let n = parameters
        .number("n")
        .ok_or(OperationError::MissingParameter { parameter: "n" })?;
    let q = parameters.number("q").unwrap_or(0.0);
    let alpha = parameters.angle("alpha")?.unwrap_or(0.0);
    spherical_setup(frame, UrmaevV::new(n, q, alpha)?)
}
