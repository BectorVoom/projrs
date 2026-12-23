// Upstream: PROJ/src/projections/patterson.cpp

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const K1: f64 = 1.0148;
const K2: f64 = 0.23185;
const K3: f64 = -0.14499;
const K4: f64 = 0.02406;
const C1: f64 = K1;
const C2: f64 = 5.0 * K2;
const C3: f64 = 7.0 * K3;
const C4: f64 = 9.0 * K4;
const EPS11: f64 = 1.0e-11;
const MAX_Y: f64 = 1.790857183;
const MAX_ITER: usize = 100;

/// Patterson Cylindrical projection (`patterson`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Patterson;

impl Projection for Patterson {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi2 = latitude * latitude;
        Ok((
            longitude,
            latitude * (K1 + phi2 * phi2 * (K2 + phi2 * (K3 + K4 * phi2))),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut yc = y;
        let y = y.clamp(-MAX_Y, MAX_Y);

        for _ in 0..MAX_ITER {
            let y2 = yc * yc;
            let f = (yc * (K1 + y2 * y2 * (K2 + y2 * (K3 + K4 * y2)))) - y;
            let fder = C1 + y2 * y2 * (C2 + y2 * (C3 + C4 * y2));
            let tol = f / fder;
            yc -= tol;
            if tol.abs() < EPS11 {
                return Ok((x, yc));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Patterson)
}
