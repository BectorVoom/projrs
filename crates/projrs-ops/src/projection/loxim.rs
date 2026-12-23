// Upstream: PROJ/src/projections/loxim.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use projrs_core::TransformError;
use projrs_core::float_math::{cos, ln, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the standard parallel and of the equator.
const EPS: f64 = 1e-8;

/// Loximuthal projection (`loxim`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loximuthal {
    phi1: f64,
    cosphi1: f64,
    tanphi1: f64,
}

impl Loximuthal {
    /// Creates the projection with the standard parallel `lat_1`.
    ///
    /// # Errors
    /// Returns an error if the cosine of the parallel is too small.
    pub fn new(phi1: f64) -> Result<Self, OperationError> {
        let cosphi1 = cos(phi1);
        if cosphi1 < EPS {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: phi1,
                requirement: "|lat_1| should be < 90°",
            });
        }
        let tanphi1 = tan(FRAC_PI_4 + 0.5 * phi1);
        Ok(Self {
            phi1,
            cosphi1,
            tanphi1,
        })
    }
}

impl Projection for Loximuthal {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let y = latitude - self.phi1;
        let x = if y.abs() < EPS {
            longitude * self.cosphi1
        } else {
            let angle = FRAC_PI_4 + 0.5 * latitude;
            if angle.abs() < EPS || (angle.abs() - FRAC_PI_2).abs() < EPS {
                0.0
            } else {
                longitude * y / ln(tan(angle) / self.tanphi1)
            }
        };
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y + self.phi1;
        let lam = if y.abs() < EPS {
            x / self.cosphi1
        } else {
            let angle = FRAC_PI_4 + 0.5 * phi;
            if angle.abs() < EPS || (angle.abs() - FRAC_PI_2).abs() < EPS {
                0.0
            } else {
                x * ln(tan(angle) / self.tanphi1) / y
            }
        };
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let phi1 = parameters.angle("lat_1")?.unwrap_or(0.0);
    let projection = Loximuthal::new(phi1)?;
    spherical_setup(frame, projection)
}
