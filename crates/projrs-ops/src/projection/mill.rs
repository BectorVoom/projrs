// Upstream: PROJ/src/projections/mill.cpp

use std::f64::consts::FRAC_PI_4;

use projrs_core::TransformError;
use projrs_core::float_math::{atan, exp, ln, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Miller Cylindrical projection (`mill`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MillerCylindrical;

impl Projection for MillerCylindrical {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((longitude, ln(tan(FRAC_PI_4 + latitude * 0.4)) * 1.25))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        Ok((x, 2.5 * (atan(exp(0.8 * y)) - FRAC_PI_4)))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, MillerCylindrical)
}
