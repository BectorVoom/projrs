// Upstream: PROJ/src/projections/nell_h.cpp

use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{cos, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const NITER: usize = 9;
const EPS: f64 = 1e-7;

/// Nell-Hammer projection (`nell_h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NellHammer;

impl Projection for NellHammer {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((
            0.5 * longitude * (1.0 + cos(latitude)),
            2.0 * (latitude - tan(0.5 * latitude)),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let p = 0.5 * y;
        let mut phi = 0.0;
        for _ in 0..NITER {
            let c = cos(0.5 * phi);
            let v = (phi - tan(phi / 2.0) - p) / (1.0 - 0.5 / (c * c));
            phi -= v;
            if v.abs() < EPS {
                let lam = 2.0 * x / (1.0 + cos(phi));
                return Ok((lam, phi));
            }
        }
        // Upstream returns pole / full longitude when it does not converge.
        let phi = if p < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        let lam = 2.0 * x;
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, NellHammer)
}
