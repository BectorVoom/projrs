// Upstream: PROJ/src/projections/mbtfpq.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{asin, cos, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Most iterations of the forward latitude.
const NITER: usize = 20;
/// Convergence of the forward latitude.
const EPS: f64 = 1e-7;
/// Tolerance of rounding at the poles.
const ONETOL: f64 = 1.000001;
/// Scale of the forward latitude.
const C: f64 = 1.7071067811865475;
/// Reciprocal scale of the inverse latitude.
const RC: f64 = 0.585786437626905;
/// Scale of the northing.
const FYC: f64 = 1.874758284622695;
/// Reciprocal scale of the inverse northing.
const RYC: f64 = 0.533402096794177;
/// Scale of the easting.
const FXC: f64 = 0.3124597141037825;
/// Reciprocal scale of the inverse easting.
const RXC: f64 = 3.2004125807650623;

/// McBryde-Thomas Flat-Polar Quartic projection (`mbtfpq`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct McBrydeThomasFlatPolarQuartic;

impl Projection for McBrydeThomasFlatPolarQuartic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let c = C * sin(latitude);
        let mut phi = latitude;
        for _ in 0..NITER {
            let th1 = (sin(0.5 * phi) + sin(phi) - c) / (0.5 * cos(0.5 * phi) + cos(phi));
            phi -= th1;
            if th1.abs() < EPS {
                break;
            }
        }
        let x = FXC * longitude * (1.0 + 2.0 * cos(phi) / cos(0.5 * phi));
        let y = FYC * sin(0.5 * phi);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut phi = RYC * y;
        let t;
        if phi.abs() > 1.0 {
            if phi.abs() > ONETOL {
                return Err(TransformError::OutsideDomain);
            } else if phi < 0.0 {
                t = -1.0;
                phi = -PI;
            } else {
                t = 1.0;
                phi = PI;
            }
        } else {
            t = phi;
            phi = 2.0 * asin(phi);
        }
        let lam = RXC * x / (1.0 + 2.0 * cos(phi) / cos(0.5 * phi));
        phi = RC * (t + sin(phi));
        if phi.abs() > 1.0 {
            if phi.abs() > ONETOL {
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
    spherical_setup(frame, McBrydeThomasFlatPolarQuartic)
}
