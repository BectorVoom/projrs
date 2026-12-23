// Upstream: PROJ/src/projections/goode.cpp
use projrs_core::TransformError;

use super::{GeneralSinusoidal, Mollweide, Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Shift of the Mollweide parts, so that they meet the sinusoidal part.
const Y_CORRECTION: f64 = 0.05280;
/// Latitude between the two projections.
const LATITUDE_LIMIT: f64 = 0.710_930_781_979_023_6;

/// Goode homolosine projection (`goode`), on a sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoodeHomolosine {
    sinusoidal: GeneralSinusoidal,
    mollweide: Mollweide,
}

impl GoodeHomolosine {
    /// Creates the projection.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sinusoidal: GeneralSinusoidal::new(0.0, 1.0),
            mollweide: Mollweide::new(),
        }
    }
}

impl Default for GoodeHomolosine {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for GoodeHomolosine {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if latitude.abs() <= LATITUDE_LIMIT {
            self.sinusoidal.project(longitude, latitude)
        } else {
            let (x, y) = self.mollweide.project(longitude, latitude)?;
            let correction = if latitude >= 0.0 {
                Y_CORRECTION
            } else {
                -Y_CORRECTION
            };
            Ok((x, y - correction))
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if y.abs() <= LATITUDE_LIMIT {
            self.sinusoidal.unproject(x, y)
        } else {
            let correction = if y >= 0.0 {
                Y_CORRECTION
            } else {
                -Y_CORRECTION
            };
            self.mollweide.unproject(x, y + correction)
        }
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, GoodeHomolosine::new())
}
