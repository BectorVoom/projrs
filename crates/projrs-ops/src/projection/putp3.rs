// Upstream: PROJ/src/projections/putp3.cpp

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const C: f64 = 0.79788456;
const RPISQ: f64 = 0.1013211836;

/// Putnins P3 / P3' projection (`putp3`, `putp3p`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PutninsP3 {
    a: f64,
}

impl PutninsP3 {
    /// Creates the Putnins P3 variant.
    pub fn new() -> Self {
        Self { a: 4.0 * RPISQ }
    }

    /// Creates the Putnins P3' variant.
    pub fn new_prime() -> Self {
        Self { a: 2.0 * RPISQ }
    }
}

impl Default for PutninsP3 {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for PutninsP3 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((
            C * longitude * (1.0 - self.a * latitude * latitude),
            C * latitude,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y / C;
        let lam = x / (C * (1.0 - self.a * phi * phi));
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP3::new())
}

pub(super) fn create_prime(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP3::new_prime())
}
