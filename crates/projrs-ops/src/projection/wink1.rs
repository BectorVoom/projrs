// Upstream: PROJ/src/projections/wink1.cpp

use projrs_core::TransformError;
use projrs_core::float_math::cos;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Winkel I projection (`wink1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Winkel1 {
    cosphi1: f64,
}

impl Winkel1 {
    /// Creates the projection.
    pub fn new(lat_ts: f64) -> Self {
        Self {
            cosphi1: cos(lat_ts),
        }
    }
}

impl Projection for Winkel1 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((0.5 * longitude * (self.cosphi1 + cos(latitude)), latitude))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y;
        let lam = 2.0 * x / (self.cosphi1 + cos(phi));
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let ts = parameters.angle("lat_ts")?.unwrap_or(0.0);
    spherical_setup(frame, Winkel1::new(ts))
}
