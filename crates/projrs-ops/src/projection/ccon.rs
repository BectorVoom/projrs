// Upstream: PROJ/src/projections/ccon.cpp
use projrs_core::TransformError;
use projrs_core::float_math::{atan, atan2, cos, hypot, sin, tan};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Smallest accepted magnitude of `lat_1`.
const EPS10: f64 = 1e-10;

/// Central Conic projection (`ccon`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentralConic {
    phi1: f64,
    ctgphi1: f64,
    sinphi1: f64,
}

impl CentralConic {
    /// Creates the projection with the cone latitude in radians.
    ///
    /// # Errors
    /// Returns an error if the latitude is zero.
    pub fn new(phi1: f64) -> Result<Self, OperationError> {
        if phi1.abs() < EPS10 {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: phi1,
                requirement: "|lat_1| should be > 0",
            });
        }
        let sinphi1 = sin(phi1);
        let cosphi1 = cos(phi1);
        Ok(Self {
            phi1,
            ctgphi1: cosphi1 / sinphi1,
            sinphi1,
        })
    }
}

impl Projection for CentralConic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let r = self.ctgphi1 - tan(latitude - self.phi1);
        let angle = longitude * self.sinphi1;
        Ok((r * sin(angle), self.ctgphi1 - r * cos(angle)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = self.ctgphi1 - y;
        Ok((
            atan2(x, y) / self.sinphi1,
            self.phi1 - atan(hypot(x, y) - self.ctgphi1),
        ))
    }
}

pub(super) fn create(parameters: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    let phi1 = parameters.angle("lat_1")?.unwrap_or(0.0);
    Ok(relative_setup(CentralConic::new(phi1)?))
}
