// Upstream: PROJ/src/projections/august.cpp
use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the epicycloid.
const M: f64 = 1.333333333333333;

/// August Epicycloidal projection (`august`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AugustEpicycloidal;

impl Projection for AugustEpicycloidal {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let t = tan(0.5 * latitude);
        let c1 = (1.0 - t * t).sqrt();
        let longitude = longitude * 0.5;
        let c = 1.0 + c1 * cos(longitude);
        let x1 = sin(longitude) * c1 / c;
        let y1 = t / c;
        let x12 = x1 * x1;
        let y12 = y1 * y1;
        Ok((
            M * x1 * (3.0 + x12 - 3.0 * y12),
            M * y1 * (3.0 + 3.0 * x12 - y12),
        ))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, AugustEpicycloidal)
}
