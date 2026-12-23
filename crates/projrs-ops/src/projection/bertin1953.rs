// Upstream: PROJ/src/projections/bertin1953.cpp
use std::f64::consts::PI;

use projrs_core::float_math::{asin, atan2, cos, sin};
use projrs_core::{TransformError, normalize_longitude};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Rotation of the input longitudes, in radians.
const ROTATION: f64 = -16.5 * PI / 180.0;
/// Latitude of the rotation pole, in radians.
const POLE_LATITUDE: f64 = -42.0 * PI / 180.0;
/// Pre-projection fold threshold.
const FOLD: f64 = 1.4;
/// Post-projection scaling divisor.
const SCALE_DIVISOR: f64 = 12.0;
/// Hammer x scaling.
const HAMMER_X: f64 = 1.68;

/// Bertin 1953 projection (`bertin1953`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bertin1953 {
    cos_delta_phi: f64,
    sin_delta_phi: f64,
}

impl Bertin1953 {
    /// Creates the projection.
    pub fn new() -> Self {
        Self {
            cos_delta_phi: cos(POLE_LATITUDE),
            sin_delta_phi: sin(POLE_LATITUDE),
        }
    }
}

impl Default for Bertin1953 {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for Bertin1953 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut lam = longitude + ROTATION;
        let cos_phi = cos(latitude);
        let x = cos(lam) * cos_phi;
        let y = sin(lam) * cos_phi;
        let z = sin(latitude);
        // Rotation uses fixed gamma of 1 and 0, so only phi matters.
        let z0 = z * self.cos_delta_phi + x * self.sin_delta_phi;
        lam = atan2(y, x * self.cos_delta_phi - z * self.sin_delta_phi);
        let mut phi = asin(z0);
        lam = normalize_longitude(lam);
        // Pre-projection fold.
        if lam + phi < -FOLD {
            let d = (lam - phi + 1.6) * (lam + phi + FOLD) / 8.0;
            lam += d;
            phi -= 0.8 * d * sin(phi + PI / 2.0);
        }
        // Hammer (1.68, 2).
        let cos_phi = cos(phi);
        let mut d = (2.0 / (1.0 + cos_phi * cos(lam / 2.0))).sqrt();
        let mut out_x = HAMMER_X * d * cos_phi * sin(lam / 2.0);
        let mut out_y = d * sin(phi);
        // Post-projection stretch.
        d = (1.0 - cos(lam * phi)) / SCALE_DIVISOR;
        if out_y < 0.0 {
            out_x *= 1.0 + d;
        }
        if out_y > 0.0 {
            out_y *= 1.0 + d / 1.5 * out_x * out_x;
        }
        Ok((out_x, out_y))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    frame.origin_latitude = POLE_LATITUDE;
    frame.central_meridian = 0.0;
    spherical_setup(frame, Bertin1953::new())
}
