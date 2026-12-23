// Upstream: PROJ/src/projections/gall.cpp
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

use projrs_core::TransformError;
use projrs_core::float_math::{atan, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the northing.
const YF: f64 = 1.7071067811865475;
/// Scale of the easting.
const XF: f64 = FRAC_1_SQRT_2;
/// Reciprocal scale of the inverse northing.
const RYF: f64 = 0.585786437626905;
/// Reciprocal scale of the inverse easting.
const RXF: f64 = SQRT_2;

/// Gall Stereographic projection (`gall`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gall;

impl Projection for Gall {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((XF * longitude, YF * tan(0.5 * latitude)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        Ok((RXF * x, 2.0 * atan(y * RYF)))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Gall)
}
