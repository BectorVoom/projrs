// Upstream: PROJ/src/projections/vandg4.cpp

use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const TOL: f64 = 1e-10;
const TWO_D_PI: f64 = std::f64::consts::FRAC_2_PI;

/// van der Grinten IV projection (`vandg4`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VanDerGrinten4;

impl Projection for VanDerGrinten4 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if latitude.abs() < TOL {
            Ok((longitude, 0.0))
        } else if longitude.abs() < TOL || (latitude.abs() - FRAC_PI_2).abs() < TOL {
            Ok((0.0, latitude))
        } else {
            let bt = (TWO_D_PI * latitude).abs();
            let bt2 = bt * bt;
            let ct = 0.5 * (bt * (8.0 - bt * (2.0 + bt2)) - 5.0) / (bt2 * (bt - 1.0));
            let ct2 = ct * ct;
            let mut dt = TWO_D_PI * longitude;
            dt = dt + 1.0 / dt;
            dt = (dt * dt - 4.0).sqrt();
            if (longitude.abs() - FRAC_PI_2) < 0.0 {
                dt = -dt;
            }
            let dt2 = dt * dt;
            let mut x1 = bt + ct;
            x1 *= x1;
            let t = bt + 3.0 * ct;
            let ft = x1 * (bt2 + ct2 * dt2 - 1.0)
                + (1.0 - bt2) * (bt2 * (t * t + 4.0 * ct2) + ct2 * (12.0 * bt * ct + 4.0 * ct2));
            x1 = (dt * (x1 + ct2 - 1.0) + 2.0 * ft.sqrt()) / (4.0 * x1 + dt2);
            let mut x = FRAC_PI_2 * x1;
            let mut y = FRAC_PI_2 * (1.0 + dt * x1.abs() - x1 * x1).sqrt();
            if longitude < 0.0 {
                x = -x;
            }
            if latitude < 0.0 {
                y = -y;
            }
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
    spherical_setup(frame, VanDerGrinten4)
}
