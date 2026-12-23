// Upstream: PROJ/src/conversions/cart.cpp
// Upstream: PROJ/src/conversions/geocent.cpp

//! Geographic to geocentric coordinates and back.

use std::f64::consts::FRAC_PI_2;

use projrs_core::device_program::{OpCode, Program};
use projrs_core::float_math::{atan, atan2, cos, sin};
use projrs_core::{Coord, Ellipsoid, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, NoProgram, Setup, Units};

/// Converts longitude, latitude, and height to geocentric coordinates (`cart`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cartesian {
    ellipsoid: Ellipsoid,
}

impl Cartesian {
    /// Creates the conversion for an ellipsoid.
    #[must_use]
    pub const fn new(ellipsoid: &Ellipsoid) -> Self {
        Self {
            ellipsoid: *ellipsoid,
        }
    }

    /// Radius of curvature in the prime vertical.
    fn normal_radius(&self, sin: f64) -> f64 {
        let (a, es) = (
            self.ellipsoid.semi_major(),
            self.ellipsoid.eccentricity_squared(),
        );
        if es == 0.0 {
            a
        } else {
            a / (1.0 - es * sin * sin).sqrt()
        }
    }

    /// Distance from the center to the surface.
    fn geocentric_radius(&self, axis_ratio: f64, cos: f64, sin: f64) -> f64 {
        let cos_squared = cos * cos;
        let sin_squared = sin * sin;
        let ratio_squared = axis_ratio * axis_ratio;
        let scaled_sin_squared = ratio_squared * sin_squared;
        self.ellipsoid.semi_major()
            * ((cos_squared + ratio_squared * scaled_sin_squared)
                / (cos_squared + scaled_sin_squared))
                .sqrt()
    }
}

/// Divides a vector by its length. A vector without length gives `(1, 0)`.
fn direction(x: f64, y: f64, length: f64) -> (f64, f64) {
    if length == 0.0 {
        (1.0, 0.0)
    } else {
        let per_length = 1.0 / length;
        (x * per_length, y * per_length)
    }
}

impl Kernel for Cartesian {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let cos_latitude = cos(coord.y);
        let sin_latitude = sin(coord.y);
        let normal = self.normal_radius(sin_latitude);
        let es = self.ellipsoid.eccentricity_squared();
        Ok(Coord {
            x: (normal + coord.z) * cos_latitude * cos(coord.x),
            y: (normal + coord.z) * cos_latitude * sin(coord.x),
            z: (normal * (1.0 - es) + coord.z) * sin_latitude,
            t: coord.t,
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let a = self.ellipsoid.semi_major();
        let per_axis = 1.0 / a;
        let (x, y, z) = (coord.x * per_axis, coord.y * per_axis, coord.z * per_axis);
        let axis_distance = (x * x + y * y).sqrt();

        let axis_ratio = 1.0 - self.ellipsoid.flattening();
        let scaled_distance = axis_distance * axis_ratio;
        let length = (z * z + scaled_distance * scaled_distance).sqrt();
        let (c, s) = direction(scaled_distance, z, length);

        let e2s = self.ellipsoid.second_eccentricity_squared();
        let y_latitude = z + e2s * axis_ratio * s * s * s;
        let x_latitude = axis_distance - self.ellipsoid.eccentricity_squared() * c * c * c;
        let length = (y_latitude * y_latitude + x_latitude * x_latitude).sqrt();
        let (mut cos, mut sin) = direction(x_latitude, y_latitude, length);
        let latitude = if x_latitude <= 0.0 {
            // Close to the center there is no single solution.
            let sign = if coord.z >= 0.0 { 1.0 } else { -1.0 };
            (cos, sin) = (0.0, sign);
            sign * FRAC_PI_2
        } else {
            atan(y_latitude / x_latitude)
        };
        let height = if cos < 1e-6 {
            // Avoids a division by zero close to the poles.
            coord.z.abs() - self.geocentric_radius(axis_ratio, cos, sin)
        } else {
            a * axis_distance / cos - self.normal_radius(sin)
        };
        Ok(Coord {
            x: atan2(y, x),
            y: latitude,
            z: height,
            t: coord.t,
        })
    }

    fn write_program(&self, is_forward: bool, program: &mut Program) -> Result<(), NoProgram> {
        let ellipsoid = &self.ellipsoid;
        let (a, es) = (ellipsoid.semi_major(), ellipsoid.eccentricity_squared());
        if is_forward {
            program.push(OpCode::CartesianForward, &[a, es]);
        } else {
            let e2s = ellipsoid.second_eccentricity_squared();
            program.push(
                OpCode::CartesianInverse,
                &[a, es, ellipsoid.flattening(), e2s],
            );
        }
        Ok(())
    }
}

/// Keeps longitude and latitude; the shared changes convert them.
#[derive(Clone, Copy, Debug)]
struct Geocentric;

impl Kernel for Geocentric {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        Ok(coord)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        Ok(coord)
    }

    fn write_program(&self, _: bool, _: &mut Program) -> Result<(), NoProgram> {
        Ok(())
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let kernel = Cartesian::new(&frame.ellipsoid);
    Ok(Setup::new(kernel, Units::Radians, Units::Cartesian))
}

pub(super) fn create_geocentric(
    _: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    frame.false_easting = 0.0;
    frame.false_northing = 0.0;
    Ok(Setup {
        is_geocentric: true,
        ..Setup::new(Geocentric, Units::Radians, Units::Cartesian)
    })
}
