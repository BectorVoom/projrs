// Upstream: PROJ/src/projections/eck5.cpp
use projrs_core::TransformError;
use projrs_core::float_math::cos;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the easting.
const XF: f64 = 0.4410127717245515;
/// Reciprocal scale of the inverse easting.
const RXF: f64 = 2.267508027238226;
/// Scale of the northing.
const YF: f64 = 0.882025543449103;
/// Reciprocal scale of the inverse northing.
const RYF: f64 = 1.133754013619113;

/// Eckert V projection (`eck5`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eckert5;

impl Projection for Eckert5 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        Ok((XF * (1.0 + cos(latitude)) * longitude, YF * latitude))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = RYF * y;
        Ok((RXF * x / (1.0 + cos(phi)), phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Eckert5)
}
