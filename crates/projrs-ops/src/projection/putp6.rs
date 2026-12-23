// Upstream: PROJ/src/projections/putp6.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{ln, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const EPS: f64 = 1e-10;
const NITER: usize = 10;
const CON_POLE: f64 = 1.732050807568877;

/// Putnins P6 / P6' projection (`putp6`, `putp6p`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PutninsP6 {
    c_x: f64,
    c_y: f64,
    a: f64,
    b: f64,
    d: f64,
}

impl PutninsP6 {
    /// Creates the Putnins P6 variant.
    pub fn new() -> Self {
        Self {
            c_x: 1.01346,
            c_y: 0.91910,
            a: 4.0,
            b: 2.147143718212938,
            d: 2.0,
        }
    }

    /// Creates the Putnins P6' variant.
    pub fn new_prime() -> Self {
        Self {
            c_x: 0.44329,
            c_y: 0.80404,
            a: 6.0,
            b: 5.61125,
            d: 3.0,
        }
    }
}

impl Default for PutninsP6 {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for PutninsP6 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let p = self.b * sin(latitude);
        let mut phi = latitude * 1.10265779;
        let mut i = NITER;
        while i > 0 {
            let r = (1.0 + phi * phi).sqrt();
            let v = ((self.a - r) * phi - ln(phi + r) - p) / (self.a - 2.0 * r);
            phi -= v;
            if v.abs() < EPS {
                break;
            }
            i -= 1;
        }
        let sqrt_1_plus_phi2 = if i == 0 {
            phi = if p < 0.0 { -CON_POLE } else { CON_POLE };
            2.0
        } else {
            (1.0 + phi * phi).sqrt()
        };
        Ok((
            self.c_x * longitude * (self.d - sqrt_1_plus_phi2),
            self.c_y * phi,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y / self.c_y;
        let r = (1.0 + phi * phi).sqrt();
        let lam = x / (self.c_x * (self.d - r));
        let lat = clamped_asin(((self.a - r) * phi - ln(phi + r)) / self.b)?;
        Ok((lam, lat))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP6::new())
}

pub(super) fn create_prime(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, PutninsP6::new_prime())
}
