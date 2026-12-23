// Upstream: PROJ/src/projections/hatano.cpp
use std::f64::consts::FRAC_PI_2;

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
/// Scale of the northern forward latitude.
const CN: f64 = 2.67595;
/// Scale of the southern forward latitude.
const CSZ: f64 = 2.43763;
/// Reciprocal scale of the northern inverse latitude.
const RCN: f64 = 0.3736990601468637;
/// Reciprocal scale of the southern inverse latitude.
const RCS: f64 = 0.4102345310814193;
/// Scale of the northern northing.
const FYCN: f64 = 1.75859;
/// Scale of the southern northing.
const FYCS: f64 = 1.93052;
/// Reciprocal scale of the northern inverse northing.
const RYCN: f64 = 0.5686373742600607;
/// Reciprocal scale of the southern inverse northing.
const RYCS: f64 = 0.5179951515653813;
/// Scale of the easting.
const FXC: f64 = 0.85;
/// Reciprocal scale of the inverse easting.
const RXC: f64 = 1.1764705882352942;

/// Hatano Asymmetrical Equal Area projection (`hatano`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hatano;

impl Projection for Hatano {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut phi = latitude;
        let c = sin(phi) * if phi < 0.0 { CSZ } else { CN };
        for _ in 0..NITER {
            let th1 = (phi + sin(phi) - c) / (1.0 + cos(phi));
            phi -= th1;
            if th1.abs() < EPS {
                break;
            }
        }
        phi *= 0.5;
        let x = FXC * longitude * cos(phi);
        let y = sin(phi) * if phi < 0.0 { FYCS } else { FYCN };
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut th = y * if y < 0.0 { RYCS } else { RYCN };
        if th.abs() > 1.0 {
            if th.abs() > ONETOL {
                return Err(TransformError::OutsideDomain);
            }
            th = if th > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
        } else {
            th = asin(th);
        }
        let lam = RXC * x / cos(th);
        th += th;
        let mut phi = (th + sin(th)) * if y < 0.0 { RCS } else { RCN };
        if phi.abs() > 1.0 {
            if phi.abs() > ONETOL {
                return Err(TransformError::OutsideDomain);
            }
            phi = if phi > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
        } else {
            phi = asin(phi);
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Hatano)
}
