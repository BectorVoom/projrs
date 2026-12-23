// Upstream: PROJ/src/projections/cea.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{asin, cos, sin};
use projrs_core::latitude::AuthalicCoefficients;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_value};
use crate::step::Setup;

const TOLERANCE: f64 = 1e-10;

/// Equal-area cylindrical projection (`cea`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqualAreaCylindrical {
    scale: f64,
    /// The series, and `q` at the pole. `None` on a sphere.
    authalic: Option<(AuthalicCoefficients, f64)>,
}

impl EqualAreaCylindrical {
    /// Creates the projection with a scale at the equator, or with a latitude of true
    /// scale in radians.
    ///
    /// # Errors
    /// Returns an error if the latitude is beyond a pole.
    pub fn new(
        ellipsoid: &Ellipsoid,
        scale: f64,
        true_scale_latitude: Option<f64>,
    ) -> Result<Self, OperationError> {
        let latitude = true_scale_latitude.unwrap_or(0.0);
        let mut scale = true_scale_latitude.map_or(scale, cos);
        if scale < 0.0 {
            return Err(invalid_value(
                "lat_ts",
                latitude,
                "must be between -90° and 90°",
            ));
        }
        let es = ellipsoid.eccentricity_squared();
        let authalic = (es != 0.0).then(|| {
            let t = sin(latitude);
            scale /= (1.0 - es * t * t).sqrt();
            let authalic = AuthalicCoefficients::new(ellipsoid);
            (authalic, quotient(&authalic, 1.0))
        });
        Ok(Self { scale, authalic })
    }
}

fn quotient(authalic: &AuthalicCoefficients, sin_phi: f64) -> f64 {
    AuthalicCoefficients::quotient(
        sin_phi,
        authalic.eccentricity(),
        authalic.one_minus_eccentricity_squared(),
    )
}

impl Projection for EqualAreaCylindrical {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let y = match &self.authalic {
            Some((authalic, _)) => 0.5 * quotient(authalic, sin(latitude)) / self.scale,
            None => sin(latitude) / self.scale,
        };
        Ok((self.scale * longitude, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let longitude = x / self.scale;
        if let Some((authalic, at_pole)) = &self.authalic {
            let beta = asin(2.0 * y * self.scale / at_pole);
            return Ok((longitude, authalic.inverse(beta)));
        }
        let y = y * self.scale;
        if y.abs() - TOLERANCE <= 1.0 {
            let latitude = if y.abs() >= 1.0 {
                FRAC_PI_2.copysign(y)
            } else {
                asin(y)
            };
            Ok((longitude, latitude))
        } else {
            Err(TransformError::OutsideDomain)
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let latitude = parameters.angle("lat_ts")?;
    let projection = EqualAreaCylindrical::new(&frame.ellipsoid, frame.scale, latitude)?;
    frame.scale = projection.scale;
    Ok(relative_setup(projection))
}
