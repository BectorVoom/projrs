// Upstream: PROJ/src/projections/bonne.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{atan2, cos, hypot, sin, tan};
use projrs_core::latitude::MeridianDistance;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_value};
use crate::step::Setup;

const TOLERANCE: f64 = 1e-10;

/// Bonne projection (`bonne`). With a standard parallel of 90°, it is Werner's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bonne {
    standard_parallel: f64,
    /// Radius of the standard parallel on the map.
    parallel_radius: f64,
    /// Meridian distance of the standard parallel, or its latitude on a sphere.
    parallel_distance: f64,
    /// `None` on a sphere.
    meridian: Option<MeridianDistance>,
    eccentricity_squared: f64,
}

impl Bonne {
    /// Creates the projection. The latitude is in radians.
    ///
    /// # Errors
    /// Returns an error if the standard parallel is the equator.
    pub fn new(ellipsoid: &Ellipsoid, standard_parallel: f64) -> Result<Self, OperationError> {
        let phi1 = standard_parallel;
        if phi1.abs() < TOLERANCE {
            return Err(invalid_value("lat_1", phi1, "must not be zero"));
        }
        let es = ellipsoid.eccentricity_squared();
        let (parallel_radius, parallel_distance, meridian) = if es != 0.0 {
            let meridian = MeridianDistance::new(ellipsoid.third_flattening());
            let sin = sin(phi1);
            let cos = cos(phi1);
            let radius = cos / ((1.0 - es * sin * sin).sqrt() * sin);
            (radius, meridian.distance(phi1, sin, cos), Some(meridian))
        } else if phi1.abs() + TOLERANCE >= FRAC_PI_2 {
            (0.0, phi1, None)
        } else {
            (1.0 / tan(phi1), phi1, None)
        };
        Ok(Self {
            standard_parallel,
            parallel_radius,
            parallel_distance,
            meridian,
            eccentricity_squared: es,
        })
    }
}

impl Projection for Bonne {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_phi = sin(latitude);
        let cos_phi = cos(latitude);
        let distance = match &self.meridian {
            Some(meridian) => meridian.distance(latitude, sin_phi, cos_phi),
            None => latitude,
        };
        let radius = self.parallel_radius + self.parallel_distance - distance;
        if radius.abs() > TOLERANCE {
            let angle = if self.meridian.is_some() {
                cos_phi * longitude
                    / (radius * (1.0 - self.eccentricity_squared * sin_phi * sin_phi).sqrt())
            } else {
                longitude * cos_phi / radius
            };
            Ok((
                radius * sin(angle),
                self.parallel_radius - radius * cos(angle),
            ))
        } else {
            Ok((0.0, 0.0))
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = self.parallel_radius - y;
        let radius = hypot(x, y).copysign(self.standard_parallel);
        let distance = self.parallel_radius + self.parallel_distance - radius;
        let angle = || {
            if self.standard_parallel > 0.0 {
                atan2(x, y)
            } else {
                atan2(-x, -y)
            }
        };
        let Some(meridian) = &self.meridian else {
            let latitude = distance;
            if latitude.abs() > FRAC_PI_2 {
                return Err(TransformError::OutsideDomain);
            }
            let longitude = if FRAC_PI_2 - latitude.abs() <= TOLERANCE {
                0.0
            } else {
                radius / cos(latitude) * angle()
            };
            return Ok((longitude, latitude));
        };
        let latitude = meridian.latitude(distance);
        if latitude.abs() < FRAC_PI_2 {
            let sin_phi = sin(latitude);
            let factor = radius * (1.0 - self.eccentricity_squared * sin_phi * sin_phi).sqrt()
                / cos(latitude);
            Ok((factor * angle(), latitude))
        } else if latitude.abs() - FRAC_PI_2 <= TOLERANCE {
            Ok((0.0, latitude))
        } else {
            Err(TransformError::OutsideDomain)
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let standard_parallel = parameters.angle("lat_1")?.unwrap_or(0.0);
    let projection = Bonne::new(&frame.ellipsoid, standard_parallel)?;
    Ok(relative_setup(projection))
}
