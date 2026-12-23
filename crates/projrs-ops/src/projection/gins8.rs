// Upstream: PROJ/src/projections/gins8.cpp
use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Longitude term of the easting scale.
const CL: f64 = 0.000952426;
/// Latitude term of the easting scale.
const CP: f64 = 0.162388;
/// Northing term.
const C12: f64 = 0.08333333333333333;

/// Ginsburg VIII (TsNIIGAiK) projection (`gins8`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ginsburg8;

impl Projection for Ginsburg8 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut t = latitude * latitude;
        let y = latitude * (1.0 + t * C12);
        let mut x = longitude * (1.0 - CP * t);
        t = longitude * longitude;
        x *= 0.87 - CL * t * t;
        Ok((x, y))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Ginsburg8)
}
