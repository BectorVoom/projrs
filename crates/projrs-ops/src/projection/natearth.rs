// Upstream: PROJ/src/projections/natearth.cpp

use std::f64::consts::PI;

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const A0: f64 = 0.8707;
const A1: f64 = -0.131979;
const A2: f64 = -0.013791;
const A3: f64 = 0.003971;
const A4: f64 = -0.001529;
const B0: f64 = 1.007226;
const B1: f64 = 0.015085;
const B2: f64 = -0.044475;
const B3: f64 = 0.028874;
const B4: f64 = -0.005916;
const C0: f64 = B0;
const C1: f64 = 3.0 * B1;
const C2: f64 = 7.0 * B2;
const C3: f64 = 9.0 * B3;
const C4: f64 = 11.0 * B4;
const EPS: f64 = 1e-11;
const MAX_Y: f64 = 0.8707 * 0.52 * PI;
const MAX_ITER: usize = 100;

/// Natural Earth projection (`natearth`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NaturalEarth;

impl Projection for NaturalEarth {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi2 = latitude * latitude;
        let phi4 = phi2 * phi2;
        let x = longitude * (A0 + phi2 * (A1 + phi2 * (A2 + phi4 * phi2 * (A3 + phi2 * A4))));
        let y = latitude * (B0 + phi2 * (B1 + phi4 * (B2 + B3 * phi2 + B4 * phi4)));
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = y.clamp(-MAX_Y, MAX_Y);

        let mut yc = y;
        for _ in 0..MAX_ITER {
            let y2 = yc * yc;
            let y4 = y2 * y2;
            let f = (yc * (B0 + y2 * (B1 + y4 * (B2 + B3 * y2 + B4 * y4)))) - y;
            let fder = C0 + y2 * (C1 + y4 * (C2 + C3 * y2 + C4 * y4));
            let tol = f / fder;
            yc -= tol;
            if tol.abs() < EPS {
                let y2 = yc * yc;
                let lam = x / (A0 + y2 * (A1 + y2 * (A2 + y2 * y2 * y2 * (A3 + y2 * A4))));
                return Ok((lam, yc));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, NaturalEarth)
}
