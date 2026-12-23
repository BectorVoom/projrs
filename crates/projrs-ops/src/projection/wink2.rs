// Upstream: PROJ/src/projections/wink2.cpp

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};

use super::{Projection, newton, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const MAX_ITER: usize = 10;
const LOOP_TOL: f64 = 1e-7;
const TWO_D_PI: f64 = std::f64::consts::FRAC_2_PI;

/// Winkel II projection (`wink2`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Winkel2 {
    cosphi1: f64,
}

impl Winkel2 {
    /// Creates the projection.
    pub fn new(lat_1: f64) -> Self {
        Self {
            cosphi1: cos(lat_1),
        }
    }
}

impl Projection for Winkel2 {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut y = latitude * TWO_D_PI;
        let k = PI * sin(latitude);
        let mut phi = latitude * 1.8;
        let mut i = MAX_ITER;
        while i > 0 {
            let v = (phi + sin(phi) - k) / (1.0 + cos(phi));
            phi -= v;
            if v.abs() < LOOP_TOL {
                break;
            }
            i -= 1;
        }
        if i == 0 {
            phi = if phi < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        } else {
            phi *= 0.5;
        }
        let x = 0.5 * longitude * (cos(phi) + self.cosphi1);
        y = FRAC_PI_4 * (sin(phi) + y);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (longitude, latitude) =
            newton::invert(|lon, lat| self.project(lon, lat), (x, y), (x, y), 1e-10)?;
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let lat_1 = parameters.angle("lat_1")?.unwrap_or(0.0);
    spherical_setup(frame, Winkel2::new(lat_1))
}
