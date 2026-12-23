// Upstream: PROJ/src/projections/crast.cpp
use projrs_core::TransformError;
use projrs_core::float_math::{asin, cos, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the easting.
const XM: f64 = 0.9772050238058398;
/// Reciprocal scale of the inverse easting.
const RXM: f64 = 1.0233267079464885;
/// Scale of the northing.
const YM: f64 = 3.0699801238394655;
/// Reciprocal scale of the inverse northing.
const RYM: f64 = 0.32573500793527993;
/// Third of a radian.
const THIRD: f64 = 0.3333333333333333;

/// Craster Parabolic projection (`crast`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrasterParabolic;

impl Projection for CrasterParabolic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi = latitude * THIRD;
        Ok((XM * longitude * (2.0 * cos(phi + phi) - 1.0), YM * sin(phi)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = 3.0 * asin(y * RYM);
        Ok((x * RXM / (2.0 * cos((phi + phi) * THIRD) - 1.0), phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, CrasterParabolic)
}
