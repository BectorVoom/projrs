// Upstream: PROJ/src/projections/putp5.cpp

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const C: f64 = 1.01346;
const D: f64 = 1.2158542;

/// Putnins P5 / P5' projection (`putp5`, `putp5p`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PutninsP5 {
    a: f64,
    b: f64,
}

impl PutninsP5 {
    /// Creates the Putnins P5 variant.
    pub fn new() -> Self {
        Self { a: 2.0, b: 1.0 }
    }

    /// Creates the Putnins P5' variant.
    pub fn new_prime() -> Self {
        Self { a: 1.5, b: 0.5 }
    }
}

impl Default for PutninsP5 {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for PutninsP5 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((
            C * longitude * (self.a - self.b * (1.0 + D * latitude * latitude).sqrt()),
            C * latitude,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y / C;
        let lam = x / (C * (self.a - self.b * (1.0 + D * phi * phi).sqrt()));
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP5::new())
}

pub(super) fn create_prime(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP5::new_prime())
}
