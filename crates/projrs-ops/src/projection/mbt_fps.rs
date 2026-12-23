// Upstream: PROJ/src/projections/mbt_fps.cpp
use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Most iterations of the forward latitude.
const MAX_ITER: usize = 10;
/// Convergence of the forward latitude.
const LOOP_TOL: f64 = 1e-7;
/// Series coefficients.
const C1: f64 = 0.45503;
const C2: f64 = 1.36509;
const C3: f64 = 1.41546;
const C_X: f64 = 0.22248;
const C_Y: f64 = 1.44492;
const C1_2: f64 = 0.3333333333333333;

/// McBryde-Thomas Flat-Pole Sine (No. 2) projection (`mbt_fps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct McBrydeThomasFlatPoleSine;

impl Projection for McBrydeThomasFlatPoleSine {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let k = C3 * sin(latitude);
        let mut phi = latitude;
        for _ in 0..MAX_ITER {
            let t = phi / C2;
            let v = (C1 * sin(t) + sin(phi) - k) / (C1_2 * cos(t) + cos(phi));
            phi -= v;
            if v.abs() < LOOP_TOL {
                break;
            }
        }
        let t = phi / C2;
        let x = C_X * longitude * (1.0 + 3.0 * cos(phi) / cos(t));
        let y = C_Y * sin(t);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let t = clamped_asin(y / C_Y)?;
        let mut phi = C2 * t;
        let lam = x / (C_X * (1.0 + 3.0 * cos(phi) / cos(t)));
        phi = clamped_asin((C1 * sin(t) + sin(phi)) / C3)?;
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, McBrydeThomasFlatPoleSine)
}
