// Upstream: PROJ/src/projections/merc.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::device_program::ProjectionKind;
use projrs_core::float_math::{asinh, atan, atanh, cos, sin, sin_cos, sinh, tan};
use projrs_core::latitude::{parallel_radius, tan_latitude_from_sinh_isometric};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup, validate_scale};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// How the scale of a Mercator projection is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MercatorScale {
    /// Scale factor at the equator (`k_0`).
    Factor(f64),
    /// Latitude of true scale in radians (`lat_ts`).
    TrueScaleLatitude(f64),
}

/// Mercator projection (`merc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mercator {
    scale: f64,
    eccentricity: f64,
}

impl Mercator {
    /// Creates the projection.
    ///
    /// # Errors
    /// Returns an error if the scale factor is not positive, or the latitude of
    /// true scale is 90° or more.
    pub fn new(ellipsoid: &Ellipsoid, scale: MercatorScale) -> Result<Self, OperationError> {
        let scale = match scale {
            MercatorScale::Factor(factor) => validate_scale(factor)?,
            MercatorScale::TrueScaleLatitude(latitude) => {
                let latitude = latitude.abs();
                if latitude.is_nan() || latitude >= FRAC_PI_2 {
                    return Err(OperationError::InvalidParameter {
                        parameter: "lat_ts",
                        value: latitude,
                        requirement: "must be between -90° and 90°",
                    });
                }
                if ellipsoid.is_sphere() {
                    cos(latitude)
                } else {
                    parallel_radius(
                        sin(latitude),
                        cos(latitude),
                        ellipsoid.eccentricity_squared(),
                    )
                }
            }
        };
        Ok(Self {
            scale,
            eccentricity: ellipsoid.eccentricity(),
        })
    }
}

impl Projection for Mercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let e = self.eccentricity;
        let isometric = if e == 0.0 {
            asinh(tan(latitude))
        } else {
            let (sin, cos) = sin_cos(latitude);
            asinh(sin / cos) - e * atanh(e * sin)
        };
        Ok((self.scale * longitude, self.scale * isometric))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let sinh_isometric = sinh(y / self.scale);
        let tan_latitude = if self.eccentricity == 0.0 {
            sinh_isometric
        } else {
            tan_latitude_from_sinh_isometric(sinh_isometric, self.eccentricity)?
        };
        Ok((x / self.scale, atan(tan_latitude)))
    }

    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        Some(if self.eccentricity == 0.0 {
            (ProjectionKind::MercatorSphere, vec![self.scale])
        } else {
            (
                ProjectionKind::Mercator,
                vec![self.scale, self.eccentricity],
            )
        })
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let scale = match parameters.angle("lat_ts")? {
        Some(latitude) => MercatorScale::TrueScaleLatitude(latitude),
        None => MercatorScale::Factor(frame.scale),
    };
    let projection = Mercator::new(&frame.ellipsoid, scale)?;
    frame.scale = projection.scale;
    Ok(relative_setup(projection))
}

/// Uses the formulas for a sphere on any ellipsoid.
pub(super) fn create_web_mercator(
    _: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    frame.scale = 1.0;
    Ok(relative_setup(Mercator {
        scale: 1.0,
        eccentricity: 0.0,
    }))
}
