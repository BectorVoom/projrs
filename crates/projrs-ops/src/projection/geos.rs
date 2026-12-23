// Upstream: PROJ/src/projections/geos.cpp
use projrs_core::float_math::{atan, atan2, cos, hypot, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text, invalid_value};
use crate::step::Setup;

/// Highest accepted height, relative to the semi-major axis.
const MAX_HEIGHT: f64 = 1e10;

/// The axis around which the satellite turns its instrument for a line of the image.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SweepAxis {
    /// The axis along the flight, as for GOES.
    X,
    /// The axis towards north, as for Meteosat.
    #[default]
    Y,
}

/// View from a geostationary satellite (`geos`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geostationary {
    sweep: SweepAxis,
    /// Height of the satellite above the ground.
    height: f64,
    /// Distance of the satellite from the center of the earth.
    distance: f64,
    c: f64,
    /// The semi-minor axis and its square, and one over the square.
    polar_radius: f64,
    polar_radius_squared: f64,
    per_polar_radius_squared: f64,
    is_sphere: bool,
}

impl Geostationary {
    /// Creates the projection. The height is in metres.
    ///
    /// # Errors
    /// Returns an error if the height is not positive, or too large.
    pub fn new(
        ellipsoid: &Ellipsoid,
        height: f64,
        sweep: SweepAxis,
    ) -> Result<Self, OperationError> {
        let relative = height / ellipsoid.semi_major();
        if relative <= 0.0 || relative > MAX_HEIGHT {
            return Err(invalid_value("h", height, "must be positive"));
        }
        let distance = 1.0 + relative;
        let one_es = ellipsoid.one_minus_eccentricity_squared();
        Ok(Self {
            sweep,
            height: relative,
            distance,
            c: distance * distance - 1.0,
            polar_radius: one_es.sqrt(),
            polar_radius_squared: one_es,
            per_polar_radius_squared: 1.0 / one_es,
            is_sphere: ellipsoid.is_sphere(),
        })
    }
}

impl Projection for Geostationary {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        // The vector from the center of the earth to the point.
        let (vx, vy, vz) = if self.is_sphere {
            let cos_phi = cos(latitude);
            // Upstream does not check on a sphere whether the point is visible.
            (
                cos(longitude) * cos_phi,
                sin(longitude) * cos_phi,
                sin(latitude),
            )
        } else {
            let phi = atan(self.polar_radius_squared * tan(latitude));
            let r = self.polar_radius / hypot(self.polar_radius * cos(phi), sin(phi));
            let vx = r * cos(longitude) * cos(phi);
            let vy = r * sin(longitude) * cos(phi);
            let vz = r * sin(phi);
            let side =
                (self.distance - vx) * vx - vy * vy - vz * vz * self.per_polar_radius_squared;
            if side < 0.0 {
                return Err(TransformError::OutsideDomain);
            }
            (vx, vy, vz)
        };
        let depth = self.distance - vx;
        Ok(match self.sweep {
            SweepAxis::X => (
                self.height * atan(vy / hypot(vz, depth)),
                self.height * atan(vz / depth),
            ),
            SweepAxis::Y => (
                self.height * atan(vy / depth),
                self.height * atan(vz / hypot(vy, depth)),
            ),
        })
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let slant = |tangent: f64| {
            if self.is_sphere {
                (1.0 + tangent * tangent).sqrt()
            } else {
                hypot(1.0, tangent)
            }
        };
        // The vector from the satellite to the point.
        let vx = -1.0;
        let (vy, vz) = match self.sweep {
            SweepAxis::X => {
                let vz = tan(y / self.height);
                (tan(x / self.height) * slant(vz), vz)
            }
            SweepAxis::Y => {
                let vy = tan(x / self.height);
                (vy, tan(y / self.height) * slant(vy))
            }
        };
        let scaled = if self.is_sphere {
            vz
        } else {
            vz / self.polar_radius
        };
        let a = vy * vy + scaled * scaled + vx * vx;
        let b = 2.0 * self.distance * vx;
        let determinant = (b * b) - 4.0 * a * self.c;
        if determinant < 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let k = (-b - determinant.sqrt()) / (2.0 * a);
        let vx = self.distance + k * vx;
        let vy = vy * k;
        let vz = vz * k;
        let latitude = if self.is_sphere {
            atan(vz / hypot(vx, vy))
        } else {
            atan(self.per_polar_radius_squared * vz / hypot(vx, vy))
        };
        Ok((atan2(vy, vx), latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let height = parameters.number("h").unwrap_or(0.0);
    let sweep = match parameters.text("sweep") {
        None | Some("y") => SweepAxis::Y,
        Some("x") => SweepAxis::X,
        Some(text) => return Err(invalid_text("sweep", text)),
    };
    let projection = Geostationary::new(&frame.ellipsoid, height, sweep)?;
    Ok(relative_setup(projection))
}
