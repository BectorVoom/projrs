// Upstream: PROJ/src/projections/gnom.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{asin, atan, atan2, cos, hypot, sin};
use projrs_core::geodesic::{Caps, GenFlags, Geodesic, GeodesicLine};
use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const TOLERANCE: f64 = 1e-10;
const MAX_ITERATIONS: usize = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Aspect {
    NorthPole,
    SouthPole,
    Equator,
    Oblique,
}

/// Gnomonic projection (`gnom`).
#[derive(Clone, Debug)]
pub struct Gnomonic {
    origin_latitude: f64,
    form: Form,
}

#[derive(Clone, Debug)]
enum Form {
    Sphere {
        aspect: Aspect,
        sinph0: f64,
        cosph0: f64,
    },
    /// Geodesics on an ellipsoid with a semi-major axis of 1.
    Ellipsoid(Box<Geodesic>),
}

impl Gnomonic {
    /// Creates the projection. The latitude is in radians.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64) -> Self {
        let phi0 = origin_latitude;
        let form = if ellipsoid.is_sphere() {
            Form::Sphere {
                aspect: if (phi0.abs() - FRAC_PI_2).abs() < TOLERANCE {
                    if phi0 < 0.0 {
                        Aspect::SouthPole
                    } else {
                        Aspect::NorthPole
                    }
                } else if phi0.abs() < TOLERANCE {
                    Aspect::Equator
                } else {
                    Aspect::Oblique
                },
                sinph0: sin(phi0),
                cosph0: cos(phi0),
            }
        } else {
            Form::Ellipsoid(Box::new(Geodesic::new(1.0, ellipsoid.flattening())))
        };
        Self {
            origin_latitude,
            form,
        }
    }

    fn unproject_ellipsoid(
        &self,
        geodesic: &Geodesic,
        x: f64,
        y: f64,
    ) -> Result<(f64, f64), TransformError> {
        let convergence = 0.01 * f64::EPSILON.sqrt();
        let azimuth = atan2(x, y) / DEG_TO_RAD;
        let mut rho = hypot(x, y);
        let mut s = atan(rho);
        let is_little = rho <= 1.0;
        if !is_little {
            rho = 1.0 / rho;
        }
        let caps = Caps::LATITUDE
            | Caps::LONGITUDE
            | Caps::DISTANCE_IN
            | Caps::REDUCED_LENGTH
            | Caps::GEODESIC_SCALE;
        let line = GeodesicLine::new(
            geodesic,
            self.origin_latitude / DEG_TO_RAD,
            0.0,
            azimuth,
            caps,
        );
        // After the last change of `s`, one more position is needed.
        let mut is_close = false;
        for _ in 0..MAX_ITERATIONS {
            let position = line.gen_position(GenFlags::NONE, s);
            let (Some(longitude), Some(m), Some(scale)) = (
                position.longitude,
                position.reduced_length,
                position.scale12,
            ) else {
                return Err(TransformError::OutsideDomain);
            };
            if is_close {
                return Ok((longitude * DEG_TO_RAD, position.latitude * DEG_TO_RAD));
            }
            // Solves `rho(s) = rho`, or `1 / rho(s) = 1 / rho` for a large one.
            let change = if is_little {
                (m - rho * scale) * scale
            } else {
                (rho * m - scale) * m
            };
            s -= change;
            // NaN ends the loop, too.
            let is_far = change.abs() >= convergence;
            is_close = !is_far;
        }
        Err(TransformError::OutsideDomain)
    }
}

/// The arcsine of a value that rounding can bring beyond 1.
fn latitude_from_sine(value: f64) -> f64 {
    if value.abs() >= 1.0 {
        FRAC_PI_2.copysign(value)
    } else {
        asin(value)
    }
}

impl Projection for Gnomonic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let (aspect, sinph0, cosph0) = match &self.form {
            Form::Ellipsoid(geodesic) => {
                let result = geodesic.gen_inverse(
                    self.origin_latitude / DEG_TO_RAD,
                    0.0,
                    latitude / DEG_TO_RAD,
                    longitude / DEG_TO_RAD,
                );
                if result.scale12 <= 0.0 {
                    return Err(TransformError::OutsideDomain);
                }
                let rho = result.reduced_length / result.scale12;
                let azimuth = result.azimuth1 * DEG_TO_RAD;
                return Ok((rho * sin(azimuth), rho * cos(azimuth)));
            }
            Form::Sphere {
                aspect,
                sinph0,
                cosph0,
            } => (*aspect, *sinph0, *cosph0),
        };
        let sinphi = sin(latitude);
        let cosphi = cos(latitude);
        let coslam = cos(longitude);
        let depth = match aspect {
            Aspect::Equator => cosphi * coslam,
            Aspect::Oblique => sinph0 * sinphi + cosph0 * cosphi * coslam,
            Aspect::SouthPole => -sinphi,
            Aspect::NorthPole => sinphi,
        };
        if depth <= TOLERANCE {
            return Err(TransformError::OutsideDomain);
        }
        let factor = 1.0 / depth;
        let y = match aspect {
            Aspect::Equator => sinphi,
            Aspect::Oblique => cosph0 * sinphi - sinph0 * cosphi * coslam,
            Aspect::NorthPole => cosphi * -coslam,
            Aspect::SouthPole => cosphi * coslam,
        };
        Ok((factor * cosphi * sin(longitude), factor * y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (aspect, sinph0, cosph0) = match &self.form {
            Form::Ellipsoid(geodesic) => return self.unproject_ellipsoid(geodesic, x, y),
            Form::Sphere {
                aspect,
                sinph0,
                cosph0,
            } => (*aspect, *sinph0, *cosph0),
        };
        let rh = hypot(x, y);
        let angle = atan(rh);
        let sinz = sin(angle);
        let cosz = (1.0 - sinz * sinz).sqrt();
        if rh.abs() <= TOLERANCE {
            return Ok((0.0, self.origin_latitude));
        }
        Ok(match aspect {
            Aspect::Oblique => {
                let latitude = latitude_from_sine(cosz * sinph0 + y * sinz * cosph0 / rh);
                let y = (cosz - sinph0 * sin(latitude)) * rh;
                (atan2(x * (sinz * cosph0), y), latitude)
            }
            Aspect::Equator => {
                let latitude = latitude_from_sine(y * sinz / rh);
                (atan2(x * sinz, cosz * rh), latitude)
            }
            Aspect::SouthPole => (atan2(x, y), angle - FRAC_PI_2),
            Aspect::NorthPole => (atan2(x, -y), FRAC_PI_2 - angle),
        })
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let projection = Gnomonic::new(&frame.ellipsoid, frame.origin_latitude);
    frame.ellipsoid = Ellipsoid::sphere(frame.ellipsoid.semi_major())?;
    Ok(relative_setup(projection))
}
