// Upstream: PROJ/src/conversions/topocentric.cpp

//! Geocentric coordinates to east, north, and up at a place, and back.

use projrs_core::float_math::{cos, sin};
use projrs_core::{Coord, Ellipsoid, TransformError};

use super::Cartesian;
use crate::OperationError;
use projrs_core::normalize_longitude;

use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

/// Largest longitude that the conversion of the origin accepts, in radians.
const MAX_LONGITUDE: f64 = 10.0;

/// Converts geocentric coordinates to coordinates east, north, and up of an
/// origin (`topocentric`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Topocentric {
    /// The origin in geocentric coordinates.
    origin: [f64; 3],
    sin_latitude: f64,
    cos_latitude: f64,
    sin_longitude: f64,
    cos_longitude: f64,
}

impl Topocentric {
    fn new(origin: [f64; 3], longitude: f64, latitude: f64) -> Self {
        Self {
            origin,
            sin_latitude: sin(latitude),
            cos_latitude: cos(latitude),
            sin_longitude: sin(longitude),
            cos_longitude: cos(longitude),
        }
    }

    /// Creates the conversion for an origin in geocentric coordinates, in
    /// metres.
    ///
    /// # Errors
    /// Returns an error if the origin has no geographic coordinates.
    pub fn from_geocentric(
        ellipsoid: &Ellipsoid,
        origin: [f64; 3],
    ) -> Result<Self, TransformError> {
        let [x, y, z] = origin;
        let place = Cartesian::new(ellipsoid).inverse(Coord::new(x, y, z, 0.0))?;
        let longitude = normalize_longitude(place.x);
        Ok(Self::new(origin, longitude, place.y))
    }

    /// Creates the conversion for an origin given by longitude and latitude in
    /// radians and height in metres.
    ///
    /// A longitude beyond 10 radians gives no valid origin, and then no point
    /// has a finite result, as upstream.
    ///
    /// # Errors
    /// Returns an error if the origin has no geocentric coordinates.
    pub fn from_geographic(
        ellipsoid: &Ellipsoid,
        longitude: f64,
        latitude: f64,
        height: f64,
    ) -> Result<Self, TransformError> {
        let origin = if longitude.abs() > MAX_LONGITUDE {
            [f64::INFINITY; 3]
        } else {
            let place = Coord::new(normalize_longitude(longitude), latitude, height, 0.0);
            let origin = Cartesian::new(ellipsoid).forward(place)?;
            [origin.x, origin.y, origin.z]
        };
        Ok(Self::new(origin, longitude, latitude))
    }
}

impl Kernel for Topocentric {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let [x0, y0, z0] = self.origin;
        let dx = coord.x - x0;
        let dy = coord.y - y0;
        let dz = coord.z - z0;
        Ok(Coord {
            x: -dx * self.sin_longitude + dy * self.cos_longitude,
            y: -dx * self.sin_latitude * self.cos_longitude
                - dy * self.sin_latitude * self.sin_longitude
                + dz * self.cos_latitude,
            z: dx * self.cos_latitude * self.cos_longitude
                + dy * self.cos_latitude * self.sin_longitude
                + dz * self.sin_latitude,
            t: coord.t,
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let [x0, y0, z0] = self.origin;
        let Coord { x, y, z, t } = coord;
        Ok(Coord {
            x: x0 - x * self.sin_longitude - y * self.sin_latitude * self.cos_longitude
                + z * self.cos_latitude * self.cos_longitude,
            y: y0 + x * self.cos_longitude - y * self.sin_latitude * self.sin_longitude
                + z * self.cos_latitude * self.sin_longitude,
            z: z0 + y * self.cos_latitude + z * self.sin_latitude,
            t,
        })
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let [has_x, has_y, has_z] = ["X_0", "Y_0", "Z_0"].map(|key| parameters.has(key));
    let [has_longitude, has_latitude, has_height] =
        ["lon_0", "lat_0", "h_0"].map(|key| parameters.has(key));
    if !has_x && !has_longitude {
        return Err(OperationError::MissingParameter { parameter: "X_0" });
    }
    if (has_x || has_y || has_z) && (has_longitude || has_latitude || has_height) {
        return Err(OperationError::ExclusiveParameters {
            first: "X_0",
            second: "lon_0",
        });
    }
    if has_x && !has_y {
        return Err(OperationError::MissingParameter { parameter: "Y_0" });
    }
    if has_x && !has_z {
        return Err(OperationError::MissingParameter { parameter: "Z_0" });
    }
    if has_longitude && !has_latitude {
        return Err(OperationError::MissingParameter { parameter: "lat_0" });
    }
    let number = |key| parameters.number(key).unwrap_or(0.0);
    let kernel = if has_x {
        let origin = [number("X_0"), number("Y_0"), number("Z_0")];
        Topocentric::from_geocentric(&frame.ellipsoid, origin)
    } else {
        Topocentric::from_geographic(
            &frame.ellipsoid,
            frame.central_meridian,
            frame.origin_latitude,
            number("h_0"),
        )
    };
    let kernel = kernel.map_err(|_| OperationError::InvalidDefinition {
        problem: "the topocentric origin is not a valid point",
    })?;
    Ok(Setup::new(kernel, Units::Cartesian, Units::Cartesian))
}
