// Upstream: PROJ/src/projections/times.cpp

use std::f64::consts::FRAC_PI_4;

use projrs_core::TransformError;
use projrs_core::float_math::{atan, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Times projection (`times`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Times;

impl Projection for Times {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let t = tan(latitude / 2.0);
        let s = sin(FRAC_PI_4 * t);
        let s2 = s * s;
        Ok((longitude * (0.74482 - 0.34588 * s2), 1.70711 * t))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let t = y / 1.70711;
        let s = sin(FRAC_PI_4 * t);
        let s2 = s * s;
        Ok((x / (0.74482 - 0.34588 * s2), 2.0 * atan(t)))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Times)
}
