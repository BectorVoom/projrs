// Upstream: PROJ/src/projections/moll.cpp
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Most forward iterations.
const MAX_ITERATIONS: usize = 30;
/// Convergence of the forward iteration.
const TOLERANCE: f64 = 1e-7;

/// Mollweide (`moll`), Wagner IV (`wag4`), and Wagner V (`wag5`) projections,
/// on a sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mollweide {
    c_x: f64,
    c_y: f64,
    c_p: f64,
}

impl Mollweide {
    /// The Mollweide projection.
    #[must_use]
    pub fn new() -> Self {
        Self::with_parallel(FRAC_PI_2)
    }

    /// The Wagner IV projection.
    #[must_use]
    pub fn wagner_4() -> Self {
        // Not `FRAC_PI_3`, which differs in the last bit.
        Self::with_parallel(PI / 3.0)
    }

    /// The Wagner V projection.
    #[must_use]
    pub const fn wagner_5() -> Self {
        Self {
            c_x: 0.90977,
            c_y: 1.65014,
            c_p: 3.00896,
        }
    }

    fn with_parallel(p: f64) -> Self {
        let p2 = p + p;
        let sp = sin(p);
        let r = (TAU * sp / (p2 + sin(p2))).sqrt();
        Self {
            c_x: 2.0 * r / PI,
            c_y: r / sp,
            c_p: p2 + sin(p2),
        }
    }
}

impl Default for Mollweide {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for Mollweide {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let k = self.c_p * sin(latitude);
        let mut phi = latitude;
        let mut converged = false;
        for _ in 0..MAX_ITERATIONS {
            let v = (phi + sin(phi) - k) / (1.0 + cos(phi));
            phi -= v;
            if v.abs() < TOLERANCE {
                converged = true;
                break;
            }
        }
        if converged {
            phi *= 0.5;
        } else {
            phi = if phi < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        }
        Ok((self.c_x * longitude * cos(phi), self.c_y * sin(phi)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = clamped_asin(y / self.c_y)?;
        let lam = x / (self.c_x * cos(phi));
        if lam.abs() < PI {
            let phi = phi + phi;
            Ok((lam, clamped_asin((phi + sin(phi)) / self.c_p)?))
        } else {
            Err(TransformError::OutsideDomain)
        }
    }
}

fn setup(frame: &mut Frame, projection: Mollweide) -> Result<Setup, OperationError> {
    spherical_setup(frame, projection)
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, Mollweide::new())
}

pub(super) fn create_wag4(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, Mollweide::wagner_4())
}

pub(super) fn create_wag5(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, Mollweide::wagner_5())
}
