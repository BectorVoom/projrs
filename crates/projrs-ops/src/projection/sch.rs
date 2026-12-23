// Upstream: PROJ/src/projections/sch.cpp
use projrs_core::float_math::{cos, pow, sin};
use projrs_core::{Coord, Ellipsoid, TransformError};

use crate::OperationError;
use crate::conversion::Cartesian;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

/// Spherical Cross-track Height (`sch`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphericalCrossTrackHeight {
    cart: Cartesian,
    sphere: Cartesian,
    matrix: [f64; 9],
    offset: [f64; 3],
    radius: f64,
    per_radius: f64,
    semi_major: f64,
}

impl SphericalCrossTrackHeight {
    /// Creates the projection. Angles are in radians, heights in metres.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn new(
        ellipsoid: &Ellipsoid,
        peg_latitude: Option<f64>,
        peg_longitude: Option<f64>,
        peg_heading: Option<f64>,
        height: f64,
    ) -> Result<Self, OperationError> {
        let (Some(peg_latitude), Some(peg_longitude), Some(peg_heading)) =
            (peg_latitude, peg_longitude, peg_heading)
        else {
            return Err(OperationError::MissingParameter {
                parameter: "plat_0",
            });
        };
        let cart = Cartesian::new(ellipsoid);
        let cos_lat = cos(peg_latitude);
        let sin_lat = sin(peg_latitude);
        let cos_lon = cos(peg_longitude);
        let sin_lon = sin(peg_longitude);
        // Radius of curvature at the peg point.
        let es = ellipsoid.eccentricity_squared();
        let a = ellipsoid.semi_major();
        let temp = (1.0 - es * sin_lat * sin_lat).sqrt();
        let east = a / temp;
        let north = a * (1.0 - es) / pow(temp, 3.0);
        let cos_heading = cos(peg_heading);
        let sin_heading = sin(peg_heading);
        let radius = height
            + (east * north)
                / (east * cos_heading * cos_heading + north * sin_heading * sin_heading);
        let sphere = Cartesian::new(&Ellipsoid::sphere(radius)?);
        let matrix = [
            cos_lat * cos_lon,
            -sin_heading * sin_lon - sin_lat * cos_lon * cos_heading,
            sin_lon * cos_heading - sin_lat * cos_lon * sin_heading,
            cos_lat * sin_lon,
            cos_lon * sin_heading - sin_lat * sin_lon * cos_heading,
            -cos_lon * cos_heading - sin_lat * sin_lon * sin_heading,
            sin_lat,
            cos_lat * cos_heading,
            cos_lat * sin_heading,
        ];
        let peg = cart.forward(Coord::new(peg_longitude, peg_latitude, height, 0.0));
        let peg = match peg {
            Ok(peg) => peg,
            Err(_) => {
                return Err(OperationError::InvalidParameter {
                    parameter: "plat_0",
                    value: peg_latitude,
                    requirement: "must project to a point",
                });
            }
        };
        let offset = [
            peg.x - radius * cos_lat * cos_lon,
            peg.y - radius * cos_lat * sin_lon,
            peg.z - radius * sin_lat,
        ];
        Ok(Self {
            cart,
            sphere,
            matrix,
            offset,
            radius,
            per_radius: a / radius,
            semi_major: a,
        })
    }
}

impl Kernel for SphericalCrossTrackHeight {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        // Geocentric coordinates on the ellipsoid.
        let xyz = self.cart.forward(coord)?;
        let x = xyz.x - self.offset[0];
        let y = xyz.y - self.offset[1];
        let z = xyz.z - self.offset[2];
        // Transposed rotation to the local frame.
        let rotated = Coord {
            x: self.matrix[0] * x + self.matrix[3] * y + self.matrix[6] * z,
            y: self.matrix[1] * x + self.matrix[4] * y + self.matrix[7] * z,
            z: self.matrix[2] * x + self.matrix[5] * y + self.matrix[8] * z,
            t: coord.t,
        };
        // Local angles on the sphere of the peg curvature.
        let local = self.sphere.inverse(rotated)?;
        Ok(Coord {
            x: local.x * (self.radius / self.semi_major),
            y: local.y * (self.radius / self.semi_major),
            z: local.z,
            t: coord.t,
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        // Local angles scaled back to the peg sphere.
        let scaled = Coord {
            x: coord.x * self.per_radius,
            y: coord.y * self.per_radius,
            z: coord.z,
            t: coord.t,
        };
        let xyz = self.sphere.forward(scaled)?;
        // Rotation to the geocentric frame.
        let rotated = Coord {
            x: self.matrix[0] * xyz.x + self.matrix[1] * xyz.y + self.matrix[2] * xyz.z,
            y: self.matrix[3] * xyz.x + self.matrix[4] * xyz.y + self.matrix[5] * xyz.z,
            z: self.matrix[6] * xyz.x + self.matrix[7] * xyz.y + self.matrix[8] * xyz.z,
            t: coord.t,
        };
        let shifted = Coord {
            x: rotated.x + self.offset[0],
            y: rotated.y + self.offset[1],
            z: rotated.z + self.offset[2],
            t: coord.t,
        };
        self.cart.inverse(shifted)
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let projection = SphericalCrossTrackHeight::new(
        &frame.ellipsoid,
        parameters.angle("plat_0")?,
        parameters.angle("plon_0")?,
        parameters.angle("phdg_0")?,
        parameters.number("h_0").unwrap_or(0.0),
    )?;
    Ok(Setup::new(projection, Units::Radians, Units::Relative))
}
