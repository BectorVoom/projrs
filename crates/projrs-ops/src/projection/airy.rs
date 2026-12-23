// Upstream: PROJ/src/projections/airy.cpp
use projrs_core::TransformError;
use projrs_core::float_math::{cos, ln, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the mode and domain checks.
const EPSILON: f64 = 1e-10;

/// Orientation of the Airy projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    NorthPole,
    SouthPole,
    Equatorial,
    Oblique,
}

/// Airy projection (`airy`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Airy {
    half_pi: f64,
    sin_origin: f64,
    cos_origin: f64,
    balance: f64,
    mode: Mode,
    no_cut: bool,
}

impl Airy {
    /// Creates the projection. Angles are in radians.
    pub fn new(origin_latitude: f64, latitude_b: f64, no_cut: bool) -> Self {
        let beta = 0.5 * (std::f64::consts::FRAC_PI_2 - latitude_b);
        let balance = if beta.abs() < EPSILON {
            -0.5
        } else {
            let cot = 1.0 / tan(beta);
            cot * cot * ln(cos(beta))
        };
        if (origin_latitude.abs() - std::f64::consts::FRAC_PI_2).abs() < EPSILON {
            if origin_latitude < 0.0 {
                Self {
                    half_pi: -std::f64::consts::FRAC_PI_2,
                    sin_origin: 0.0,
                    cos_origin: 0.0,
                    balance,
                    mode: Mode::SouthPole,
                    no_cut,
                }
            } else {
                Self {
                    half_pi: std::f64::consts::FRAC_PI_2,
                    sin_origin: 0.0,
                    cos_origin: 0.0,
                    balance,
                    mode: Mode::NorthPole,
                    no_cut,
                }
            }
        } else if origin_latitude.abs() < EPSILON {
            Self {
                half_pi: 0.0,
                sin_origin: 0.0,
                cos_origin: 0.0,
                balance,
                mode: Mode::Equatorial,
                no_cut,
            }
        } else {
            Self {
                half_pi: 0.0,
                sin_origin: sin(origin_latitude),
                cos_origin: cos(origin_latitude),
                balance,
                mode: Mode::Oblique,
                no_cut,
            }
        }
    }
}

impl Projection for Airy {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_lam = sin(longitude);
        let cos_lam = cos(longitude);
        match self.mode {
            Mode::Equatorial | Mode::Oblique => {
                let sin_phi = sin(latitude);
                let cos_phi = cos(latitude);
                let mut cos_z = cos_phi * cos_lam;
                if self.mode == Mode::Oblique {
                    cos_z = self.sin_origin * sin_phi + self.cos_origin * cos_z;
                }
                // NaN fails the comparison, so it continues, as upstream.
                if !self.no_cut && cos_z < -EPSILON {
                    return Err(TransformError::OutsideDomain);
                }
                let s = 1.0 - cos_z;
                let rho = if s.abs() > EPSILON {
                    let t = 0.5 * (1.0 + cos_z);
                    if t == 0.0 {
                        return Err(TransformError::OutsideDomain);
                    }
                    -ln(t) / s - self.balance / t
                } else {
                    0.5 - self.balance
                };
                let x = rho * cos_phi * sin_lam;
                let y = if self.mode == Mode::Oblique {
                    rho * (self.cos_origin * sin_phi - self.sin_origin * cos_phi * cos_lam)
                } else {
                    rho * sin_phi
                };
                Ok((x, y))
            }
            Mode::SouthPole | Mode::NorthPole => {
                let mut phi = (self.half_pi - latitude).abs();
                // NaN fails the comparison, so it continues, as upstream.
                if !self.no_cut && (phi - EPSILON) > std::f64::consts::FRAC_PI_2 {
                    return Err(TransformError::OutsideDomain);
                }
                phi *= 0.5;
                if phi > EPSILON {
                    let t = tan(phi);
                    let rho = -2.0 * (ln(cos(phi)) / t + t * self.balance);
                    let x = rho * sin_lam;
                    let mut y = rho * cos_lam;
                    if self.mode == Mode::NorthPole {
                        y = -y;
                    }
                    Ok((x, y))
                } else {
                    Ok((0.0, 0.0))
                }
            }
        }
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let no_cut = parameters.flag("no_cut")?;
    let latitude_b = parameters.angle("lat_b")?.unwrap_or(0.0);
    spherical_setup(frame, Airy::new(frame.origin_latitude, latitude_b, no_cut))
}
