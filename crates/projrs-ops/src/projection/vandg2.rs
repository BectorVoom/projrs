// Upstream: PROJ/src/projections/vandg2.cpp

use std::f64::consts::PI;

use projrs_core::TransformError;

use super::{Projection, relative_setup, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const TOL: f64 = 1e-10;
const TWO_D_PI: f64 = std::f64::consts::FRAC_2_PI;

/// van der Grinten II / III projection (`vandg2`, `vandg3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VanDerGrinten2 {
    vdg3: bool,
}

impl VanDerGrinten2 {
    /// Creates van der Grinten II.
    pub fn vdg2() -> Self {
        Self { vdg3: false }
    }

    /// Creates van der Grinten III.
    pub fn vdg3() -> Self {
        Self { vdg3: true }
    }
}

impl Projection for VanDerGrinten2 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let bt = (TWO_D_PI * latitude).abs();
        let mut ct = 1.0 - bt * bt;
        if ct < 0.0 {
            ct = 0.0;
        } else {
            ct = ct.sqrt();
        }
        if longitude.abs() < TOL {
            let bt = if latitude < 0.0 { -bt } else { bt };
            return Ok((0.0, PI * bt / (1.0 + ct)));
        }
        let (mut x, mut y) = {
            let at = 0.5 * (PI / longitude - longitude / PI).abs();
            if self.vdg3 {
                let x1 = bt / (1.0 + ct);
                (PI * ((at * at + 1.0 - x1 * x1).sqrt() - at), PI * x1)
            } else {
                let x1 = (ct * (1.0 + at * at).sqrt() - at * ct * ct) / (1.0 + at * at * bt * bt);
                (PI * x1, PI * (1.0 - x1 * (x1 + 2.0 * at) + TOL).sqrt())
            }
        };
        if longitude < 0.0 {
            x = -x;
        }
        if latitude < 0.0 {
            y = -y;
        }
        Ok((x, y))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    // Upstream does not replace the ellipsoid here, only for `vandg3`.
    Ok(relative_setup(VanDerGrinten2::vdg2()))
}

pub(super) fn create_vdg3(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, VanDerGrinten2::vdg3())
}
