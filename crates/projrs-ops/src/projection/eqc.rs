// Upstream: PROJ/src/projections/eqc.cpp
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::MeridianDistance;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Equidistant Cylindrical projection (`eqc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquidistantCylindrical {
    radius: f64,
    origin_distance: f64,
    origin: f64,
    meridian: MeridianDistance,
    eccentricity_squared: f64,
}

impl EquidistantCylindrical {
    /// Creates the projection with the latitude of origin and the true scale
    /// latitude in radians.
    ///
    /// # Errors
    /// Returns an error if the true scale latitude is out of range.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        true_scale_latitude: f64,
    ) -> Result<Self, OperationError> {
        if cos(true_scale_latitude) <= 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_ts",
                value: true_scale_latitude,
                requirement: "must be within 90° of the equator",
            });
        }
        let sin_scale = sin(true_scale_latitude);
        let es = ellipsoid.eccentricity_squared();
        let normal = 1.0 / (1.0 - es * sin_scale * sin_scale).sqrt();
        let radius = normal * cos(true_scale_latitude);
        let meridian = MeridianDistance::new(ellipsoid.third_flattening());
        let (sin_origin, cos_origin) = (sin(origin_latitude), cos(origin_latitude));
        Ok(Self {
            radius,
            origin_distance: meridian.distance(origin_latitude, sin_origin, cos_origin),
            origin: origin_latitude,
            meridian,
            eccentricity_squared: es,
        })
    }
}

impl Projection for EquidistantCylindrical {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if self.eccentricity_squared == 0.0 {
            Ok((self.radius * longitude, latitude - self.origin))
        } else {
            let sinphi = sin(latitude);
            let cosphi = cos(latitude);
            Ok((
                self.radius * longitude,
                self.meridian.distance(latitude, sinphi, cosphi) - self.origin_distance,
            ))
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        Ok((
            x / self.radius,
            if self.eccentricity_squared == 0.0 {
                y + self.origin
            } else {
                self.meridian.latitude(self.origin_distance + y)
            },
        ))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(EquidistantCylindrical::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        parameters.angle("lat_ts")?.unwrap_or(0.0),
    )?))
}
