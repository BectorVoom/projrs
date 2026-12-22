// Upstream: PROJ/src/transformations/vertoffset.cpp

//! A height offset with slopes (EPSG method 1046).

use projrs_core::float_math::{cos, sin};
use projrs_core::{Coord, DEG_TO_RAD, Ellipsoid, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

const ARCSEC_TO_RAD: f64 = DEG_TO_RAD / 3600.0;

/// Adds an offset to the height that changes with the place (`vertoffset`).
///
/// The longitude that goes into the calculation is relative to the central
/// meridian; the longitude that comes out keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VerticalOffset {
    central_meridian: f64,
    origin_latitude: f64,
    offset: f64,
    latitude_slope: f64,
    longitude_slope: f64,
    meridian_radius: f64,
    normal_radius: f64,
}

impl VerticalOffset {
    /// Creates the offset: `offset` in metres at the origin, and the slopes of
    /// the surface to the north and to the east in radians. The origin is at
    /// `central_meridian` and `origin_latitude` in radians.
    #[must_use]
    pub fn new(
        ellipsoid: &Ellipsoid,
        central_meridian: f64,
        origin_latitude: f64,
        offset: f64,
        latitude_slope: f64,
        longitude_slope: f64,
    ) -> Self {
        let es = ellipsoid.eccentricity_squared();
        let a = ellipsoid.semi_major();
        let sin = sin(origin_latitude);
        let term = 1.0 - es * (sin * sin);
        Self {
            central_meridian,
            origin_latitude,
            offset,
            latitude_slope,
            longitude_slope,
            meridian_radius: a * (1.0 - es) / (term * term.sqrt()),
            normal_radius: a / term.sqrt(),
        }
    }

    fn offset_at(&self, latitude: f64, longitude: f64) -> f64 {
        self.offset
            + self.latitude_slope * self.meridian_radius * (latitude - self.origin_latitude)
            + self.longitude_slope * self.normal_radius * longitude * cos(latitude)
    }
}

impl Kernel for VerticalOffset {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        Ok(Coord {
            x: coord.x + self.central_meridian,
            z: coord.z + self.offset_at(coord.y, coord.x),
            ..coord
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let longitude = coord.x - self.central_meridian;
        Ok(Coord {
            x: longitude,
            z: coord.z - self.offset_at(coord.y, longitude),
            ..coord
        })
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let number = |key| parameters.number(key).unwrap_or(0.0);
    let longitude_slope = number("slope_lon") * ARCSEC_TO_RAD;
    let latitude_slope = number("slope_lat") * ARCSEC_TO_RAD;
    let kernel = VerticalOffset::new(
        &frame.ellipsoid,
        frame.central_meridian,
        frame.origin_latitude,
        number("dh"),
        latitude_slope,
        longitude_slope,
    );
    Ok(Setup::new(kernel, Units::Radians, Units::Radians))
}
