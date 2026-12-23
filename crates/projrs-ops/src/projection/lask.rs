// Upstream: PROJ/src/projections/lask.cpp
use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Polynomial coefficients.
const A10: f64 = 0.975534;
const A12: f64 = -0.119161;
const A32: f64 = -0.0143059;
const A14: f64 = -0.0547009;
const B01: f64 = 1.00384;
const B21: f64 = 0.0802894;
const B03: f64 = 0.0998909;
const B41: f64 = 0.000199025;
const B23: f64 = -0.0285500;
const B05: f64 = -0.0491032;

/// Laskowski projection (`lask`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laskowski;

impl Projection for Laskowski {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let l2 = longitude * longitude;
        let p2 = latitude * latitude;
        let x = longitude * (A10 + p2 * (A12 + l2 * A32 + p2 * A14));
        let y = latitude * (B01 + l2 * (B21 + p2 * B23 + l2 * B41) + p2 * (B03 + p2 * B05));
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
    spherical_setup(frame, Laskowski)
}
