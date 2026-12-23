// Upstream: PROJ/src/projections/eck1.cpp
use std::f64::consts::FRAC_1_PI;

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of both axes.
const FC: f64 = 0.9213177319235613;
/// Scale of the latitude in the easting.
const RP: f64 = FRAC_1_PI;

/// Eckert I projection (`eck1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eckert1;

impl Projection for Eckert1 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((FC * longitude * (1.0 - RP * latitude.abs()), FC * latitude))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y / FC;
        Ok((x / (FC * (1.0 - RP * phi.abs())), phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Eckert1)
}
