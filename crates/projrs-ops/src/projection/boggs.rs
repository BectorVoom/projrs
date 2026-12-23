// Upstream: PROJ/src/projections/boggs.cpp
use std::f64::consts::{FRAC_PI_2, PI, SQRT_2};

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Most iterations of the auxiliary angle.
const NITER: usize = 20;
/// Convergence of the auxiliary angle.
const EPS: f64 = 1e-7;
/// Scale of the easting.
const FXC: f64 = 2.00276;
/// Second scale of the easting.
const FXC2: f64 = 1.11072;
/// Scale of the northing.
const FYC: f64 = 0.49931;

/// Boggs Eumorphic projection (`boggs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoggsEumorphic;

impl Projection for BoggsEumorphic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut theta = latitude;
        let x = if (latitude.abs() - FRAC_PI_2).abs() < EPS {
            0.0
        } else {
            let c = sin(theta) * PI;
            for _ in 0..NITER {
                let th1 = (theta + sin(theta) - c) / (1.0 + cos(theta));
                theta -= th1;
                if th1.abs() < EPS {
                    break;
                }
            }
            theta *= 0.5;
            FXC * longitude / (1.0 / cos(latitude) + FXC2 / cos(theta))
        };
        let y = FYC * (latitude + SQRT_2 * sin(theta));
        Ok((x, y))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, BoggsEumorphic)
}
