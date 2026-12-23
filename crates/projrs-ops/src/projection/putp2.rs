// Upstream: PROJ/src/projections/putp2.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const C_X: f64 = 1.89490;
const C_Y: f64 = 1.71848;
const C_P: f64 = 0.6141848493043784;
const EPS: f64 = 1e-10;
const NITER: usize = 10;
const PI_DIV_3: f64 = 1.0471975511965977;

/// Putnins P2 projection (`putp2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PutninsP2;

impl Projection for PutninsP2 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let p = C_P * sin(latitude);
        let phi_pow_2 = latitude * latitude;
        let mut phi = latitude * (0.615709 + phi_pow_2 * (0.00909953 + phi_pow_2 * 0.0046292));
        let mut i = NITER;
        while i > 0 {
            let c = cos(phi);
            let s = sin(phi);
            let v = (phi + s * (c - 1.0) - p) / (1.0 + c * (c - 1.0) - s * s);
            phi -= v;
            if v.abs() < EPS {
                break;
            }
            i -= 1;
        }
        if i == 0 {
            phi = if phi < 0.0 { -PI_DIV_3 } else { PI_DIV_3 };
        }
        Ok((C_X * longitude * (cos(phi) - 0.5), C_Y * sin(phi)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = clamped_asin(y / C_Y)?;
        let c = cos(phi);
        let lam = x / (C_X * (c - 0.5));
        let lat = clamped_asin((phi + sin(phi) * (c - 1.0)) / C_P)?;
        Ok((lam, lat))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP2)
}
