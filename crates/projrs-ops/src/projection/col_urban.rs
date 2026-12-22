// Upstream: PROJ/src/projections/col_urban.cpp
use projrs_core::float_math::{cos, pow, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Colombia Urban projection (`col_urban`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColombiaUrban {
    height: f64,
    origin: f64,
    a_factor: f64,
    radius: f64,
    b_factor: f64,
    c_factor: f64,
    d_factor: f64,
    eccentricity_squared: f64,
}

impl ColombiaUrban {
    /// Creates the projection. Angles are in radians, the height in metres.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, height: f64) -> Self {
        let es = ellipsoid.eccentricity_squared();
        let sin_origin = sin(origin_latitude);
        let height = height / ellipsoid.semi_major();
        let normal0 = 1.0 / (1.0 - es * sin_origin * sin_origin).sqrt();
        let a_factor = 1.0 + height / normal0;
        let radius = (1.0 - es) / pow(1.0 - es * sin_origin * sin_origin, 1.5);
        let b_factor = tan(origin_latitude) / (2.0 * radius * normal0);
        let c_factor = 1.0 + height;
        Self {
            height,
            origin: origin_latitude,
            a_factor,
            radius,
            b_factor,
            c_factor,
            d_factor: radius * (1.0 + height / (1.0 - es)),
            eccentricity_squared: es,
        }
    }
}

impl Projection for ColombiaUrban {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let es = self.eccentricity_squared;
        let cosphi = cos(latitude);
        let sinphi = sin(latitude);
        let normal = 1.0 / (1.0 - es * sinphi * sinphi).sqrt();
        let scaled = longitude * normal * cosphi;
        let mean_sin = sin(0.5 * (latitude + self.origin));
        let mean_radius = (1.0 - es) / pow(1.0 - es * mean_sin * mean_sin, 1.5);
        let gravity = 1.0 + self.height / mean_radius;
        Ok((
            self.a_factor * scaled,
            gravity * self.radius * ((latitude - self.origin) + self.b_factor * scaled * scaled),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let es = self.eccentricity_squared;
        let latitude = self.origin + y / self.d_factor
            - self.b_factor * (x / self.c_factor) * (x / self.c_factor);
        let sinphi = sin(latitude);
        let normal = 1.0 / (1.0 - es * sinphi * sinphi).sqrt();
        Ok((x / (self.c_factor * normal * cos(latitude)), latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(ColombiaUrban::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        parameters.number("h_0").unwrap_or(0.0),
    )))
}
