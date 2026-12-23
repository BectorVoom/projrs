// Upstream: PROJ/src/projections/wag2.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const C_X: f64 = 0.92483;
const C_Y: f64 = 1.38725;
const C_P1: f64 = 0.88022;
const C_P2: f64 = 0.88550;

/// Wagner II projection (`wag2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wagner2;

impl Projection for Wagner2 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi = clamped_asin(C_P1 * sin(C_P2 * latitude))?;
        Ok((C_X * longitude * cos(phi), C_Y * phi))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y / C_Y;
        let lam = x / (C_X * cos(phi));
        let lat = clamped_asin(sin(phi) / C_P1)? / C_P2;
        Ok((lam, lat))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Wagner2)
}
