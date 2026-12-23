// Upstream: PROJ/src/projections/denoy.cpp
use projrs_core::TransformError;
use projrs_core::float_math::cos;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Series coefficients.
const C0: f64 = 0.95;
const C1: f64 = -0.08333333333333333;
const C3: f64 = 0.0016666666666666666;
const D1: f64 = 0.9;
const D5: f64 = 0.03;

/// Denoyer Semi-Elliptical projection (`denoy`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Denoyer;

impl Projection for Denoyer {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let lam = longitude.abs();
        let angle = (C0 + lam * (C1 + lam * lam * C3))
            * (latitude * (D1 + D5 * latitude * latitude * latitude * latitude));
        Ok((longitude * cos(angle), latitude))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Denoyer)
}
