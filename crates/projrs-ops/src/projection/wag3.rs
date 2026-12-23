// Upstream: PROJ/src/projections/wag3.cpp

use projrs_core::TransformError;
use projrs_core::float_math::cos;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const TWOTHIRD: f64 = 0.6666666666666666;

/// Wagner III projection (`wag3`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wagner3 {
    c_x: f64,
}

impl Wagner3 {
    /// Creates the projection.
    pub fn new(ts: f64) -> Self {
        Self {
            c_x: cos(ts) / cos(2.0 * ts / 3.0),
        }
    }
}

impl Projection for Wagner3 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((self.c_x * longitude * cos(TWOTHIRD * latitude), latitude))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y;
        let lam = x / (self.c_x * cos(TWOTHIRD * phi));
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let ts = parameters.angle("lat_ts")?.unwrap_or(0.0);
    spherical_setup(frame, Wagner3::new(ts))
}
