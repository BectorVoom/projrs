// Upstream: PROJ/src/projections/comill.cpp
use std::f64::consts::PI;

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Series coefficients.
const K1: f64 = 0.9902;
const K2: f64 = 0.1604;
const K3: f64 = -0.03054;
const C1: f64 = K1;
const C2: f64 = 3.0 * K2;
const C3: f64 = 5.0 * K3;
/// Convergence of the inverse.
const EPS: f64 = 1e-11;
/// Largest valid inverse northing.
const MAX_Y: f64 = 0.6000207669862655 * PI;
/// Most inverse iterations.
const MAX_ITER: usize = 100;

/// Compact Miller projection (`comill`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompactMiller;

impl Projection for CompactMiller {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let lat_sq = latitude * latitude;
        Ok((longitude, latitude * (K1 + lat_sq * (K2 + K3 * lat_sq))))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = y.clamp(-MAX_Y, MAX_Y);
        let mut yc = y;
        let mut converged = false;
        for _ in 0..MAX_ITER {
            let y2 = yc * yc;
            let f = (yc * (K1 + y2 * (K2 + K3 * y2))) - y;
            let fder = C1 + y2 * (C2 + C3 * y2);
            let tol = f / fder;
            yc -= tol;
            if tol.abs() < EPS {
                converged = true;
                break;
            }
        }
        if !converged {
            return Err(TransformError::OutsideDomain);
        }
        Ok((x, yc))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, CompactMiller)
}
