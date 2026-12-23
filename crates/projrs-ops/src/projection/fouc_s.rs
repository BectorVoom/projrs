// Upstream: PROJ/src/projections/fouc_s.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Most iterations of the inverse latitude.
const MAX_ITER: usize = 10;
/// Convergence of the inverse latitude.
const LOOP_TOL: f64 = 1e-7;

/// Foucaut Sinusoidal projection (`fouc_s`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoucautSinusoidal {
    n: f64,
    n1: f64,
}

impl FoucautSinusoidal {
    /// Creates the projection with the `n` parameter.
    ///
    /// # Errors
    /// Returns an error if `n` is outside `[0, 1]`.
    pub fn new(n: f64) -> Result<Self, OperationError> {
        if n < 0.0 || n > 1.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "n",
                value: n,
                requirement: "should be in [0,1] range",
            });
        }
        Ok(Self { n, n1: 1.0 - n })
    }
}

impl Projection for FoucautSinusoidal {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let t = cos(latitude);
        let x = longitude * t / (self.n + self.n1 * t);
        let y = self.n * latitude + self.n1 * sin(latitude);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = if self.n != 0.0 {
            let mut phi = y;
            let mut converged = false;
            for _ in 0..MAX_ITER {
                let v = (self.n * phi + self.n1 * sin(phi) - y) / (self.n + self.n1 * cos(phi));
                phi -= v;
                if v.abs() < LOOP_TOL {
                    converged = true;
                    break;
                }
            }
            if !converged {
                if y < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 }
            } else {
                phi
            }
        } else {
            clamped_asin(y)?
        };
        let v = cos(phi);
        let lam = x * (self.n + self.n1 * v) / v;
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let n = parameters.number("n").unwrap_or(0.0);
    let projection = FoucautSinusoidal::new(n)?;
    spherical_setup(frame, projection)
}
