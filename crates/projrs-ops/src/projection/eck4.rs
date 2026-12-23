// Upstream: PROJ/src/projections/eck4.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the easting.
const C_X: f64 = 0.4222382003157712;
/// Scale of the northing.
const C_Y: f64 = 1.3265004281770023;
/// Reciprocal scale of the inverse northing.
const RC_Y: f64 = 0.7538633073600218;
/// `2 + pi / 2`.
const C_P: f64 = 3.5707963267948966;
/// Reciprocal of `C_P`.
const RC_P: f64 = 0.2800495767557787;

/// Eckert IV projection (`eck4`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eckert4 {
    over: bool,
}

impl Eckert4 {
    /// Creates the projection, with `over` keeping longitudes outside ±180°.
    #[must_use]
    pub const fn new(over: bool) -> Self {
        Self { over }
    }
}

impl Projection for Eckert4 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let p = C_P * sin(latitude);
        let mut v = latitude * latitude;
        let mut theta = latitude * (0.895168 + v * (0.0218849 + v * 0.00826809));
        let mut converged = false;
        for _ in 0..6 {
            let c = cos(theta);
            let s = sin(theta);
            v = (theta + s * (c + 2.0) - p) / (1.0 + c * (c + 2.0) - s * s);
            theta -= v;
            const EPS: f64 = 1e-7;
            if v.abs() < EPS {
                converged = true;
                break;
            }
        }
        if !converged {
            Ok((C_X * longitude, if theta < 0.0 { -C_Y } else { C_Y }))
        } else {
            Ok((C_X * longitude * (1.0 + cos(theta)), C_Y * sin(theta)))
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let sin_theta = y * RC_Y;
        let one_minus_abs_sin_theta = 1.0 - sin_theta.abs();
        let (mut lam, phi) = if (0.0..=1e-12).contains(&one_minus_abs_sin_theta) {
            (
                x / C_X,
                if sin_theta > 0.0 {
                    FRAC_PI_2
                } else {
                    -FRAC_PI_2
                },
            )
        } else {
            let theta = clamped_asin(sin_theta)?;
            let cos_theta = cos(theta);
            let lam = x / (C_X * (1.0 + cos_theta));
            let sin_phi = (theta + sin_theta * (cos_theta + 2.0)) * RC_P;
            (lam, clamped_asin(sin_phi)?)
        };
        if !self.over {
            let fabs_lam_minus_pi = lam.abs() - PI;
            if fabs_lam_minus_pi > 0.0 {
                if fabs_lam_minus_pi > 1e-10 {
                    return Err(TransformError::OutsideDomain);
                }
                lam = if lam > 0.0 { PI } else { -PI };
            }
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let over = frame.keeps_longitude_range;
    spherical_setup(frame, Eckert4::new(over))
}
