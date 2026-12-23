// Upstream: PROJ/src/projections/fahey.cpp
use projrs_core::TransformError;
use projrs_core::float_math::{atan, tan};
use projrs_core::latitude::clamped_sqrt;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the inverse longitude.
const TOL: f64 = 1e-6;

/// Fahey projection (`fahey`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fahey;

impl Projection for Fahey {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let x = tan(0.5 * latitude);
        let y = 1.819152 * x;
        let x = 0.819152 * longitude * clamped_sqrt(1.0 - x * x);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = y / 1.819152;
        let phi = 2.0 * atan(y);
        let y = 1.0 - y * y;
        let lam = if y.abs() < TOL {
            0.0
        } else {
            x / (0.819152 * y.sqrt())
        };
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Fahey)
}
