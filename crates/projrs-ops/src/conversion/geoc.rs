// Upstream: PROJ/src/conversions/geoc.cpp

//! Geographic to geocentric latitude and back.

use projrs_core::{Coord, Ellipsoid, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units, scaled_latitude};

/// Converts geographic latitude to geocentric latitude (`geoc`).
///
/// Close to a pole, and on a sphere, the latitude stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeocentricLatitude {
    ellipsoid: Ellipsoid,
}

impl GeocentricLatitude {
    /// Creates the conversion for an ellipsoid.
    #[must_use]
    pub const fn new(ellipsoid: &Ellipsoid) -> Self {
        Self {
            ellipsoid: *ellipsoid,
        }
    }

    fn scale(&self, coord: Coord, factor: f64) -> Coord {
        if self.ellipsoid.eccentricity_squared() == 0.0 {
            coord
        } else {
            Coord {
                y: scaled_latitude(coord.y, factor),
                ..coord
            }
        }
    }
}

impl Kernel for GeocentricLatitude {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let factor = self.ellipsoid.one_minus_eccentricity_squared();
        Ok(self.scale(coord, factor))
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let factor = 1.0 / self.ellipsoid.one_minus_eccentricity_squared();
        Ok(self.scale(coord, factor))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let kernel = GeocentricLatitude::new(&frame.ellipsoid);
    Ok(Setup::new(kernel, Units::Radians, Units::Radians))
}
