// Upstream: PROJ/src/projections/eck2.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{asin, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the easting.
const FXC: f64 = 0.46065886596178063;
/// Scale of the northing.
const FYC: f64 = 1.4472025091165353;
/// Third of a radian.
const C13: f64 = 0.3333333333333333;
/// Tolerance of rounding at the poles.
const ONEEPS: f64 = 1.0000001;

/// Eckert II projection (`eck2`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eckert2;

impl Projection for Eckert2 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let y = (4.0 - 3.0 * sin(latitude.abs())).sqrt();
        let x = FXC * longitude * y;
        let mut y = FYC * (2.0 - y);
        if latitude < 0.0 {
            y = -y;
        }
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = 2.0 - y.abs() / FYC;
        let lam = x / (FXC * phi);
        let mut phi = (4.0 - phi * phi) * C13;
        if phi.abs() >= 1.0 {
            if phi.abs() > ONEEPS {
                return Err(TransformError::OutsideDomain);
            } else if phi < 0.0 {
                phi = -FRAC_PI_2;
            } else {
                phi = FRAC_PI_2;
            }
        } else {
            phi = asin(phi);
        }
        if y < 0.0 {
            phi = -phi;
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Eckert2)
}
