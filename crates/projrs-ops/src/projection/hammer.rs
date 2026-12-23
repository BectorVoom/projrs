// Upstream: PROJ/src/projections/hammer.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::{atan2_or_zero, clamped_asin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const EPS: f64 = 1.0e-10;

/// Hammer & Eckert-Greifendorff projection (`hammer`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hammer {
    w: f64,
    m: f64,
    rm: f64,
}

impl Hammer {
    /// Creates the projection.
    pub fn new(w: f64, m: f64) -> Result<Self, OperationError> {
        let w = w.abs();
        if w <= 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "W",
                value: w,
                requirement: "must be > 0",
            });
        }
        let mut m = m.abs();
        if m <= 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "M",
                value: m,
                requirement: "must be > 0",
            });
        }
        let rm = 1.0 / m;
        m /= w;
        Ok(Self { w, m, rm })
    }
}

impl Projection for Hammer {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let cosphi = cos(latitude);
        let lam = longitude * self.w;
        let denom = 1.0 + cosphi * cos(lam);
        if denom == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let d = (2.0 / denom).sqrt();
        Ok((self.m * d * cosphi * sin(lam), self.rm * d * sin(latitude)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let z = (1.0 - 0.25 * self.w * self.w * x * x - 0.25 * y * y).sqrt();
        if (2.0 * z * z - 1.0).abs() < EPS {
            Err(TransformError::OutsideDomain)
        } else {
            let lam = atan2_or_zero(self.w * x * z, 2.0 * z * z - 1.0) / self.w;
            let phi = clamped_asin(z * y);
            Ok((lam, phi?))
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let w = parameters.number("W").unwrap_or(0.5);
    let m = parameters.number("M").unwrap_or(1.0);
    spherical_setup(frame, Hammer::new(w, m)?)
}
