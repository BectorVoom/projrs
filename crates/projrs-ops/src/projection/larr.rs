// Upstream: PROJ/src/projections/larr.cpp
use projrs_core::TransformError;
use projrs_core::float_math::cos;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Sixth of longitude in the northing.
const SIXTH: f64 = 0.16666666666666666;

/// Larrivee projection (`larr`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Larrivee;

impl Projection for Larrivee {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let x = 0.5 * longitude * (1.0 + cos(latitude).sqrt());
        let y = latitude / (cos(0.5 * latitude) * cos(SIXTH * longitude));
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
    spherical_setup(frame, Larrivee)
}
