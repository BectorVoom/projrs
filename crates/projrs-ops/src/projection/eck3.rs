// Upstream: PROJ/src/projections/eck3.cpp
use projrs_core::TransformError;
use projrs_core::latitude::clamped_sqrt;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Scale of the easting.
/// Eckert III and its relatives: `eck3`, `putp1`, `wag6`, and `kav7`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eckert3 {
    c_x: f64,
    c_y: f64,
    a: f64,
    b: f64,
}

impl Eckert3 {
    /// Eckert III (`eck3`).
    #[must_use]
    pub const fn eck3() -> Self {
        Self {
            c_x: 0.4222382003157712,
            c_y: 0.8444764006315424,
            a: 1.0,
            b: 0.4052847345693511,
        }
    }

    /// Kavrayskiy VII (`kav7`).
    #[must_use]
    pub const fn kavrayskiy7() -> Self {
        Self {
            c_x: 0.8660254037844,
            c_y: 1.0,
            a: 0.0,
            b: 0.3039635509270133,
        }
    }

    /// Wagner VI (`wag6`).
    #[must_use]
    pub const fn wagner6() -> Self {
        Self {
            c_x: 1.0,
            c_y: 1.0,
            a: 0.0,
            b: 0.3039635509270133,
        }
    }

    /// Putnins P1 (`putp1`).
    #[must_use]
    pub const fn putnins_p1() -> Self {
        Self {
            c_x: 1.89490,
            c_y: 0.94745,
            a: -0.5,
            b: 0.3039635509270133,
        }
    }
}

impl Projection for Eckert3 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let y = self.c_y * latitude;
        let x = self.c_x * longitude * (self.a + clamped_sqrt(1.0 - self.b * latitude * latitude));
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let phi = y / self.c_y;
        let denominator = self.c_x * (self.a + clamped_sqrt(1.0 - self.b * phi * phi));
        let lam = if denominator == 0.0 {
            f64::INFINITY
        } else {
            x / denominator
        };
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Eckert3::eck3())
}

pub(super) fn create_kav7(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Eckert3::kavrayskiy7())
}

pub(super) fn create_wag6(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Eckert3::wagner6())
}

pub(super) fn create_putp1(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Eckert3::putnins_p1())
}
