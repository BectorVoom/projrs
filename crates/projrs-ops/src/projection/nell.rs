// Upstream: PROJ/src/projections/nell.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const MAX_ITER: usize = 10;
const LOOP_TOL: f64 = 1e-7;

/// Nell projection (`nell`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nell;

impl Projection for Nell {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let k = 2.0 * sin(latitude);
        let phi_pow_2 = latitude * latitude;
        let mut phi = latitude * (1.00371 + phi_pow_2 * (-0.0935382 + phi_pow_2 * -0.011412));
        for _ in 0..MAX_ITER {
            let v = (phi + sin(phi) - k) / (1.0 + cos(phi));
            phi -= v;
            if v.abs() < LOOP_TOL {
                break;
            }
        }
        Ok((0.5 * longitude * (1.0 + cos(phi)), phi))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let lam = 2.0 * x / (1.0 + cos(y));
        let phi = clamped_asin(0.5 * (y + sin(y)))?;
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Nell)
}
