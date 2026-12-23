// Upstream: PROJ/src/projections/cc.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{atan, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the poles.
const EPS10: f64 = 1e-10;

/// Central Cylindrical projection (`cc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentralCylindrical;

impl Projection for CentralCylindrical {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if (latitude.abs() - FRAC_PI_2).abs() <= EPS10 {
            return Err(TransformError::OutsideDomain);
        }
        Ok((longitude, tan(latitude)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        Ok((x, atan(y)))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, CentralCylindrical)
}
