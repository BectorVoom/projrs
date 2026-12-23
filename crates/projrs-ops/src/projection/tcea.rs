// Upstream: PROJ/src/projections/tcea.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{asin, atan2, cos, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Transverse Cylindrical Equal Area projection (`tcea`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransverseCylindricalEqualArea {
    k0: f64,
    phi0: f64,
}

impl Projection for TransverseCylindricalEqualArea {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((
            cos(latitude) * sin(longitude) / self.k0,
            self.k0 * (atan2(tan(latitude), cos(longitude)) - self.phi0),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = y / self.k0 + self.phi0;
        let x = x * self.k0;
        let t = (1.0 - x * x).sqrt();
        Ok((atan2(x, t * cos(y)), asin(t * sin(y))))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let k0 = frame.scale;
    spherical_setup(
        frame,
        TransverseCylindricalEqualArea {
            k0,
            phi0: frame.origin_latitude,
        },
    )
}
