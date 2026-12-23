// Upstream: PROJ/src/projections/mbtfpp.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{asin, cos, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the forward latitude.
const CSY: f64 = 0.9525793444156804;
/// Scale of the easting.
const FXC: f64 = 0.9258200997725514;
/// Scale of the northing.
const FYC: f64 = 3.401680257083045;
/// Two thirds.
const C23: f64 = 0.6666666666666666;
/// One third.
const C13: f64 = 0.3333333333333333;
/// Tolerance of rounding at the poles.
const ONEEPS: f64 = 1.0000001;

/// McBride-Thomas Flat-Polar Parabolic projection (`mbtfpp`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct McBrideThomasFlatPolarParabolic;

impl Projection for McBrideThomasFlatPolarParabolic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi = asin(CSY * sin(latitude));
        let x = FXC * longitude * (2.0 * cos(C23 * phi) - 1.0);
        let y = FYC * sin(C13 * phi);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut phi = y / FYC;
        if phi.abs() >= 1.0 {
            if phi.abs() > ONEEPS {
                return Err(TransformError::OutsideDomain);
            }
            phi = if phi < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        } else {
            phi = asin(phi);
        }
        phi *= 3.0;
        let lam = x / (FXC * (2.0 * cos(C23 * phi) - 1.0));
        phi = sin(phi) / CSY;
        if phi.abs() >= 1.0 {
            if phi.abs() > ONEEPS {
                return Err(TransformError::OutsideDomain);
            }
            phi = if phi < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        } else {
            phi = asin(phi);
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, McBrideThomasFlatPolarParabolic)
}
