// Upstream: PROJ/src/projections/bacon.cpp
use projrs_core::TransformError;
use projrs_core::float_math::sin;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Half of `(pi / 2)^2`.
const HALF_PI_SQUARED: f64 = 2.4674011002723395;
/// Tolerance of the central meridian check.
const EPSILON: f64 = 1e-10;

/// Bacon Globular and its relatives (`bacon`, `apian`, `ortel`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bacon {
    bacn: bool,
    ortl: bool,
}

impl Bacon {
    /// Creates the Bacon Globular projection (`bacon`).
    pub fn new() -> Self {
        Self {
            bacn: true,
            ortl: false,
        }
    }

    /// Creates the Apian Globular I projection (`apian`).
    pub fn apian() -> Self {
        Self {
            bacn: false,
            ortl: false,
        }
    }

    /// Creates the Ortelius Oval projection (`ortel`).
    pub fn ortelius() -> Self {
        Self {
            bacn: false,
            ortl: true,
        }
    }
}

impl Default for Bacon {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for Bacon {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let y = if self.bacn {
            std::f64::consts::FRAC_PI_2 * sin(latitude)
        } else {
            latitude
        };
        let distance = longitude.abs();
        let x = if distance >= EPSILON {
            let x = if self.ortl && distance >= std::f64::consts::FRAC_PI_2 {
                (HALF_PI_SQUARED - latitude * latitude + EPSILON).sqrt() + distance
                    - std::f64::consts::FRAC_PI_2
            } else {
                let f = 0.5 * (HALF_PI_SQUARED / distance + distance);
                distance - f + (f * f - y * y).sqrt()
            };
            if longitude < 0.0 { -x } else { x }
        } else {
            0.0
        };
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
    spherical_setup(frame, Bacon::new())
}

pub(super) fn create_apian(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Bacon::apian())
}

pub(super) fn create_ortel(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Bacon::ortelius())
}
