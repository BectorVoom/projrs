// Upstream: PROJ/src/projections/eqdc.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{atan2, cos, hypot, sin};
use projrs_core::latitude::{MeridianDistance, parallel_radius};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_value};
use crate::step::Setup;

const TOLERANCE: f64 = 1e-10;

/// Equidistant conic projection (`eqdc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquidistantConic {
    n: f64,
    c: f64,
    rho0: f64,
    /// `None` on a sphere.
    meridian: Option<MeridianDistance>,
}

impl EquidistantConic {
    /// Creates the projection with two standard parallels. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if a parallel is beyond a pole, or if the parallels are opposite
    /// to each other.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        (phi1, phi2): (f64, f64),
    ) -> Result<Self, OperationError> {
        for (parameter, value) in [("lat_1", phi1), ("lat_2", phi2)] {
            if value.abs() > FRAC_PI_2 {
                return Err(invalid_value(
                    parameter,
                    value,
                    "must be between -90° and 90°",
                ));
            }
        }
        if (phi1 + phi2).abs() < TOLERANCE {
            return Err(invalid_value("lat_2", phi2, "must not be -lat_1"));
        }
        let phi0 = origin_latitude;
        let is_secant = (phi1 - phi2).abs() >= TOLERANCE;
        let (sin1, cos1) = (sin(phi1), cos(phi1));
        let mut n = sin1;
        if ellipsoid.is_sphere() {
            if is_secant {
                n = (cos1 - cos(phi2)) / (phi2 - phi1);
            }
            if n == 0.0 {
                return Err(invalid_value("lat_2", phi2, "must not be -lat_1"));
            }
            let c = phi1 + cos(phi1) / n;
            return Ok(Self {
                n,
                c,
                rho0: c - phi0,
                meridian: None,
            });
        }
        let es = ellipsoid.eccentricity_squared();
        let meridian = MeridianDistance::new(ellipsoid.third_flattening());
        let m1 = parallel_radius(sin1, cos1, es);
        let ml1 = meridian.distance(phi1, sin1, cos1);
        if is_secant {
            let (sin2, cos2) = (sin(phi2), cos(phi2));
            let ml2 = meridian.distance(phi2, sin2, cos2);
            n = (m1 - parallel_radius(sin2, cos2, es)) / (ml2 - ml1);
            if ml1 == ml2 || n == 0.0 {
                return Err(invalid_value("es", es, "is too close to 1"));
            }
        }
        let c = ml1 + m1 / n;
        Ok(Self {
            n,
            c,
            rho0: c - meridian.distance(phi0, sin(phi0), cos(phi0)),
            meridian: Some(meridian),
        })
    }
}

impl Projection for EquidistantConic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let distance = match &self.meridian {
            Some(meridian) => meridian.distance(latitude, sin(latitude), cos(latitude)),
            None => latitude,
        };
        let rho = self.c - distance;
        let angle = longitude * self.n;
        Ok((rho * sin(angle), self.rho0 - rho * cos(angle)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (mut x, mut y) = (x, self.rho0 - y);
        let mut rho = hypot(x, y);
        if rho == 0.0 {
            let pole = if self.n > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
            return Ok((0.0, pole));
        }
        if self.n < 0.0 {
            rho = -rho;
            x = -x;
            y = -y;
        }
        let distance = self.c - rho;
        let latitude = match &self.meridian {
            Some(meridian) => meridian.latitude(distance),
            None => distance,
        };
        Ok((atan2(x, y) / self.n, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let phi1 = parameters.angle("lat_1")?.unwrap_or(0.0);
    let phi2 = parameters.angle("lat_2")?.unwrap_or(0.0);
    let origin = frame.origin_latitude;
    let projection = EquidistantConic::new(&frame.ellipsoid, origin, (phi1, phi2))?;
    Ok(relative_setup(projection))
}
