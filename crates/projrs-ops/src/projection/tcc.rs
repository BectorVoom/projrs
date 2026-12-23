// Upstream: PROJ/src/projections/tcc.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{atan2, cos, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const EPS10: f64 = 1e-10;

/// Transverse Central Cylindrical projection (`tcc`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransverseCentralCylindrical;

impl Projection for TransverseCentralCylindrical {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let b = cos(latitude) * sin(longitude);
        let bt = 1.0 - b * b;
        if bt < EPS10 {
            return Err(TransformError::OutsideDomain);
        }
        Ok((b / bt.sqrt(), atan2(tan(latitude), cos(longitude))))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, TransverseCentralCylindrical)
}
