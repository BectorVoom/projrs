// Upstream: PROJ/src/projections/collg.cpp
use std::f64::consts::{FRAC_2_SQRT_PI, FRAC_PI_2};

use projrs_core::TransformError;
use projrs_core::float_math::{asin, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the easting.
const FXC: f64 = FRAC_2_SQRT_PI;
/// Scale of the northing.
const FYC: f64 = 1.772453850905516;
/// Tolerance of rounding at the poles.
const ONEEPS: f64 = 1.0000001;

/// Collignon projection (`collg`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collignon;

impl Projection for Collignon {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut y = 1.0 - sin(latitude);
        if y <= 0.0 {
            y = 0.0;
        } else {
            y = y.sqrt();
        }
        let x = FXC * longitude * y;
        let y = FYC * (1.0 - y);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut phi = y / FYC - 1.0;
        phi = 1.0 - phi * phi;
        if phi.abs() < 1.0 {
            phi = asin(phi);
        } else if phi.abs() > ONEEPS {
            return Err(TransformError::OutsideDomain);
        } else if phi < 0.0 {
            phi = -FRAC_PI_2;
        } else {
            phi = FRAC_PI_2;
        }
        let mut lam = 1.0 - sin(phi);
        if lam <= 0.0 {
            lam = 0.0;
        } else {
            lam = x / (FXC * lam.sqrt());
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Collignon)
}
