// Upstream: PROJ/src/projections/nicol.cpp

use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const EPS: f64 = 1e-10;

/// Nicolosi Globular projection (`nicol`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NicolosiGlobular;

impl Projection for NicolosiGlobular {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if longitude.abs() < EPS {
            Ok((0.0, latitude))
        } else if latitude.abs() < EPS {
            Ok((longitude, 0.0))
        } else if (longitude.abs() - FRAC_PI_2).abs() < EPS {
            Ok((longitude * cos(latitude), FRAC_PI_2 * sin(latitude)))
        } else if (latitude.abs() - FRAC_PI_2).abs() < EPS {
            Ok((0.0, latitude))
        } else {
            let tb = FRAC_PI_2 / longitude - longitude / FRAC_PI_2;
            let c = latitude / FRAC_PI_2;
            let sp = sin(latitude);
            let d = (1.0 - c * c) / (sp - c);
            let mut r2 = tb / d;
            r2 *= r2;
            let m = (tb * sp / d - 0.5 * tb) / (1.0 + r2);
            let n = (sp / r2 + 0.5 * d) / (1.0 + 1.0 / r2);
            let x_component = cos(latitude);
            let mut x = (m * m + x_component * x_component / (1.0 + r2)).sqrt();
            x = FRAC_PI_2 * (m + if longitude < 0.0 { -x } else { x });
            let mut y = (n * n - (sp * sp / r2 + d * sp - 1.0) / (1.0 + 1.0 / r2)).sqrt();
            y = FRAC_PI_2 * (n + if latitude < 0.0 { y } else { -y });
            Ok((x, y))
        }
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, NicolosiGlobular)
}
