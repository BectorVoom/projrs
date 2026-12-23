// Upstream: PROJ/src/projections/natearth2.cpp

use std::f64::consts::PI;

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const A0: f64 = 0.84719;
const A1: f64 = -0.13063;
const A2: f64 = -0.04515;
const A3: f64 = 0.05494;
const A4: f64 = -0.02326;
const A5: f64 = 0.00331;
const B0: f64 = 1.01183;
const B1: f64 = -0.02625;
const B2: f64 = 0.01926;
const B3: f64 = -0.00396;
const C0: f64 = B0;
const C1: f64 = 9.0 * B1;
const C2: f64 = 11.0 * B2;
const C3: f64 = 13.0 * B3;
const EPS: f64 = 1e-11;
const MAX_Y: f64 = 0.84719 * 0.535117535153096 * PI;
const MAX_ITER: usize = 100;

/// Natural Earth II projection (`natearth2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NaturalEarth2;

impl Projection for NaturalEarth2 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi2 = latitude * latitude;
        let phi4 = phi2 * phi2;
        let phi6 = phi2 * phi4;

        let x =
            longitude * (A0 + A1 * phi2 + phi6 * phi6 * (A2 + A3 * phi2 + A4 * phi4 + A5 * phi6));
        let y = latitude * (B0 + phi4 * phi4 * (B1 + B2 * phi2 + B3 * phi4));
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = y.clamp(-MAX_Y, MAX_Y);

        let mut yc = y;
        for _ in 0..MAX_ITER {
            let y2 = yc * yc;
            let y4 = y2 * y2;
            let f = (yc * (B0 + y4 * y4 * (B1 + B2 * y2 + B3 * y4))) - y;
            let fder = C0 + y4 * y4 * (C1 + C2 * y2 + C3 * y4);
            let tol = f / fder;
            yc -= tol;
            if tol.abs() < EPS {
                let y2 = yc * yc;
                let y4 = y2 * y2;
                let y6 = y2 * y4;
                let lam = x / (A0 + A1 * y2 + y6 * y6 * (A2 + A3 * y2 + A4 * y4 + A5 * y6));
                return Ok((lam, yc));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, NaturalEarth2)
}
