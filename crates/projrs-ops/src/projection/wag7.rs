// Upstream: PROJ/src/projections/wag7.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{asin, cos, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Wagner VII projection (`wag7`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wagner7;

impl Projection for Wagner7 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let y0 = 0.9063077870366499 * sin(latitude);
        let theta = asin(y0);
        let ct = cos(theta);
        let lam = longitude / 3.0;
        let mut x = 2.66723 * ct * sin(lam);
        let d = 1.0 / (0.5 * (1.0 + ct * cos(lam))).sqrt();
        let y = y0 * 1.24104 * d;
        x *= d;
        Ok((x, y))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Wagner7)
}
