// Upstream: PROJ/src/projections/sts.cpp

use projrs_core::TransformError;
use projrs_core::float_math::{atan, cos, sin, tan};
use projrs_core::latitude::clamped_asin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Stereographic-like family projection used by `kav5`, `qua_aut`, `mbt_s`, `fouc`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sts {
    c_x: f64,
    c_y: f64,
    c_p: f64,
    tan_mode: bool,
}

impl Sts {
    fn new(p: f64, q: f64, tan_mode: bool) -> Self {
        Self {
            c_x: q / p,
            c_y: p,
            c_p: 1.0 / q,
            tan_mode,
        }
    }

    /// Kavrayskiy V (`kav5`).
    pub fn kav5() -> Self {
        Self::new(1.50488, 1.35439, false)
    }

    /// Quartic Authalic (`qua_aut`).
    pub fn qua_aut() -> Self {
        Self::new(2.0, 2.0, false)
    }

    /// McBryde-Thomas Flat-Polar Sine (`mbt_s`).
    pub fn mbt_s() -> Self {
        Self::new(1.48875, 1.36509, false)
    }

    /// Foucaut (`fouc`).
    pub fn fouc() -> Self {
        Self::new(2.0, 2.0, true)
    }
}

impl Projection for Sts {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut x = self.c_x * longitude * cos(latitude);
        let mut y = self.c_y;
        let phi = latitude * self.c_p;
        let c = cos(phi);
        if self.tan_mode {
            x *= c * c;
            y *= tan(phi);
        } else {
            x /= c;
            y *= sin(phi);
        }
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = y / self.c_y;
        let mut phi = if self.tan_mode {
            atan(y)
        } else {
            clamped_asin(y)?
        };
        let c = cos(phi);
        phi /= self.c_p;
        let mut lam = x / (self.c_x * cos(phi));
        if self.tan_mode {
            lam /= c * c;
        } else {
            lam *= c;
        }
        Ok((lam, phi))
    }
}

pub(super) fn create_kav5(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Sts::kav5())
}

pub(super) fn create_qua_aut(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Sts::qua_aut())
}

pub(super) fn create_mbt_s(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Sts::mbt_s())
}

pub(super) fn create_fouc(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Sts::fouc())
}
