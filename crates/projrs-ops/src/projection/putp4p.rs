// Upstream: PROJ/src/projections/putp4p.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Putnins P4' / Werenskiold I projection (`putp4p`, `weren`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PutninsP4p {
    c_x: f64,
    c_y: f64,
}

impl PutninsP4p {
    /// Creates the Putnins P4' variant.
    pub fn new() -> Self {
        Self {
            c_x: 0.874038744,
            c_y: 3.883251825,
        }
    }

    /// Creates the Werenskiold I variant.
    pub fn weren() -> Self {
        Self {
            c_x: 1.0,
            c_y: 4.442882938,
        }
    }
}

impl Default for PutninsP4p {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for PutninsP4p {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut phi = clamped_asin(0.883883476 * sin(latitude))?;
        let mut x = self.c_x * longitude * cos(phi);
        phi *= 0.333333333333333;
        x /= cos(phi);
        let y = self.c_y * sin(phi);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut phi = clamped_asin(y / self.c_y)?;
        let mut lam = x * cos(phi) / self.c_x;
        phi *= 3.0;
        lam /= cos(phi);
        let lat = clamped_asin(1.13137085 * sin(phi))?;
        Ok((lam, lat))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP4p::new())
}

pub(super) fn create_weren(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP4p::weren())
}
