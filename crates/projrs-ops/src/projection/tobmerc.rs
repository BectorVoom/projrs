// Upstream: PROJ/src/projections/tobmerc.cpp

use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{asinh, atan, cos, sinh, tan};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tobler-Mercator projection (`tobmerc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToblerMercator {
    k0: f64,
}

impl Projection for ToblerMercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if latitude.abs() >= FRAC_PI_2 {
            return Err(TransformError::OutsideDomain);
        }
        let cosphi = cos(latitude);
        Ok((
            self.k0 * longitude * cosphi * cosphi,
            self.k0 * asinh(tan(latitude)),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = atan(sinh(y / self.k0));
        let cosphi = cos(phi);
        Ok((x / self.k0 / (cosphi * cosphi), phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    // Upstream keeps the ellipsoid, although the formulas are for a sphere.
    let k0 = frame.scale;
    Ok(relative_setup(ToblerMercator { k0 }))
}
