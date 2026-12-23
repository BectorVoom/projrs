// Upstream: PROJ/src/projections/lcca.cpp
use projrs_core::float_math::{atan2, cos, sin, tan};
use projrs_core::latitude::MeridianDistance;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Most inverse iterations.
const MAX_ITERATIONS: usize = 10;
/// Convergence of the inverse walk.
const CONVERGENCE: f64 = 1e-12;

/// The forward series and its derivative.
fn series(value: f64, constant: f64) -> f64 {
    value * (1.0 + value * value * constant)
}

/// Derivative of [`series`].
fn series_derivative(value: f64, constant: f64) -> f64 {
    1.0 + 3.0 * value * value * constant
}

/// Lambert Conformal Conic Alternative (`lcca`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LambertConformalConicAlternative {
    meridian: MeridianDistance,
    origin_distance: f64,
    cone: f64,
    constant: f64,
    origin_radius: f64,
    scale: f64,
}

impl LambertConformalConicAlternative {
    /// Creates the projection. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if the origin latitude is the equator.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        scale: f64,
    ) -> Result<Self, OperationError> {
        if origin_latitude == 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_0",
                value: origin_latitude,
                requirement: "must not be the equator",
            });
        }
        let meridian = MeridianDistance::new(ellipsoid.third_flattening());
        let sin_origin = sin(origin_latitude);
        let origin_distance = meridian.distance(origin_latitude, sin_origin, cos(origin_latitude));
        let cone = sin_origin;
        let es = ellipsoid.eccentricity_squared();
        let squared = sin_origin * sin_origin;
        let mut normal = 1.0 / (1.0 - es * squared);
        let prime_vertical = normal.sqrt();
        normal *= (1.0 - es) * prime_vertical;
        let origin_radius = prime_vertical / tan(origin_latitude);
        Ok(Self {
            meridian,
            origin_distance,
            cone,
            constant: 1.0 / (6.0 * normal * prime_vertical),
            origin_radius,
            scale,
        })
    }
}

impl Projection for LambertConformalConicAlternative {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let distance = self
            .meridian
            .distance(latitude, sin(latitude), cos(latitude))
            - self.origin_distance;
        let radius = self.origin_radius - series(distance, self.constant);
        let angle = longitude * self.cone;
        Ok((
            self.scale * (radius * sin(angle)),
            self.scale * (self.origin_radius - radius * cos(angle)),
        ))
    }

    fn unproject(&self, mut x: f64, mut y: f64) -> Result<(f64, f64), TransformError> {
        x /= self.scale;
        y /= self.scale;
        let longitude = atan2(x, self.origin_radius - y) / self.cone;
        let drift = y - x * tan(0.5 * atan2(x, self.origin_radius - y));
        let mut distance = drift;
        for _ in 0..MAX_ITERATIONS {
            let step = (series(distance, self.constant) - drift)
                / series_derivative(distance, self.constant);
            distance -= step;
            if step.abs() < CONVERGENCE {
                let latitude = self.meridian.latitude(distance + self.origin_distance);
                return Ok((longitude, latitude));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let _ = parameters;
    Ok(relative_setup(LambertConformalConicAlternative::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        frame.scale,
    )?))
}
