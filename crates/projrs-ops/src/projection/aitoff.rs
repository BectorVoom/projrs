// Upstream: PROJ/src/projections/aitoff.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{acos, asin, atan2, cos, fmod, hypot, pow, sin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the Winkel Tripel inverse.
const EPSILON: f64 = 1e-12;
/// Most Newton steps of the Winkel Tripel inverse.
const MAX_ITERATIONS: i32 = 10;
/// Most restarts of the Winkel Tripel inverse.
const MAX_ROUNDS: i32 = 20;
/// Default `cos(lat_1)`: 50 degrees 28 minutes, or `2 / pi`.
/// Upstream writes the decimal; it is the same `f64` as `FRAC_2_PI`.
const DEFAULT_COS_PHI1: f64 = std::f64::consts::FRAC_2_PI;

/// Aitoff projection (`aitoff`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aitoff {
    mode: Mode,
    cos_phi1: f64,
}

/// Which projection is computed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    Aitoff,
    WinkelTripel,
}

impl Aitoff {
    /// Creates the Aitoff projection.
    pub fn new() -> Self {
        Self {
            mode: Mode::Aitoff,
            cos_phi1: DEFAULT_COS_PHI1,
        }
    }

    /// Creates the Winkel Tripel projection (`wintri`).
    ///
    /// # Errors
    /// Returns an error if `latitude` is a pole.
    pub fn winkel_tripel(latitude: f64) -> Result<Self, OperationError> {
        let cos_phi1 = cos(latitude);
        if cos_phi1 == 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: latitude,
                requirement: "must not be a pole",
            });
        }
        Ok(Self {
            mode: Mode::WinkelTripel,
            cos_phi1,
        })
    }

    /// Forward of the Aitoff form, without the Winkel Tripel mean.
    fn aitoff_forward(longitude: f64, latitude: f64) -> (f64, f64) {
        let sin_half = sin(0.5 * longitude);
        let sin_phi = sin(latitude);
        let cos_phi = cos(latitude);
        // Computing with `atan2` instead of `acos` keeps relative
        // accuracy near the origin.
        let sin_alpha = hypot(cos_phi * sin_half, sin_phi);
        // `alpha / sin(alpha)`, with limit 1 at the origin.
        let factor = if sin_alpha == 0.0 {
            1.0
        } else {
            atan2(sin_alpha, cos_phi * cos(0.5 * longitude)) / sin_alpha
        };
        (2.0 * cos_phi * sin_half * factor, sin_phi * factor)
    }
}

impl Default for Aitoff {
    fn default() -> Self {
        Self::new()
    }
}

impl Projection for Aitoff {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let (mut x, mut y) = Self::aitoff_forward(longitude, latitude);
        if self.mode == Mode::WinkelTripel {
            x = (x + longitude * self.cos_phi1) * 0.5;
            y = (y + latitude) * 0.5;
        }
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if self.mode == Mode::Aitoff {
            let half_x = 0.5 * x;
            let alpha = hypot(half_x, y);
            let sin_alpha = sin(alpha);
            let cos_alpha = cos(alpha);
            // With long doubles `sin(pi)` is negative; testing the sine is
            // needed.
            if alpha > PI || sin_alpha < 0.0 {
                return Err(TransformError::OutsideDomain);
            }
            // The `asin` argument lies in [-1, 1]: `hypot(a, b) >= |b|`
            // and `0 <= sin(alpha) <= 1`.
            let latitude = if alpha == 0.0 {
                y
            } else {
                asin((y / alpha) * sin_alpha)
            };
            let longitude = 2.0 * atan2(half_x * sin_alpha, alpha * cos_alpha);
            return Ok((longitude, latitude));
        }
        if x.abs() < EPSILON && y.abs() < EPSILON {
            return Ok((0.0, 0.0));
        }
        // Newton-Raphson of Bildirici and Ipbuker (2002).
        let mut longitude = x;
        let mut latitude = y;
        let mut rounds = 0;
        loop {
            let mut iterations = 0;
            loop {
                let half = sin(longitude * 0.5);
                let half_cos = cos(longitude * 0.5);
                let sin_phi = sin(latitude);
                let cos_phi = cos(latitude);
                let mut d = cos_phi * half_cos;
                let c = 1.0 - d * d;
                let denom = pow(c, 1.5);
                if denom == 0.0 {
                    return Err(TransformError::OutsideDomain);
                }
                d = acos(d) / denom;
                let mut f1 = 2.0 * d * c * cos_phi * half;
                let mut f2 = d * c * sin_phi;
                let mut f1_phi =
                    2.0 * (half * half_cos * sin_phi * cos_phi / c - d * sin_phi * half);
                let mut f1_lam = cos_phi * cos_phi * half * half / c
                    + d * cos_phi * half_cos * sin_phi * sin_phi;
                let mut f2_phi = sin_phi * sin_phi * half_cos / c + d * half * half * cos_phi;
                let mut f2_lam = 0.5
                    * (sin_phi * cos_phi * half / c
                        - d * sin_phi * cos_phi * cos_phi * half * half_cos);
                f1 = 0.5 * (f1 + longitude * self.cos_phi1);
                f2 = 0.5 * (f2 + latitude);
                f1_phi *= 0.5;
                f1_lam = 0.5 * (f1_lam + self.cos_phi1);
                f2_phi = 0.5 * (f2_phi + 1.0);
                f2_lam *= 0.5;
                f1 -= x;
                f2 -= y;
                let det = f1_phi * f2_lam - f2_phi * f1_lam;
                let mut step_lam = (f2 * f1_phi - f1 * f2_phi) / det;
                let step_phi = (f1 * f2_lam - f2 * f1_lam) / det;
                step_lam = fmod(step_lam, PI);
                latitude -= step_phi;
                longitude -= step_lam;
                if !(step_phi.abs() > EPSILON || step_lam.abs() > EPSILON) {
                    break;
                }
                iterations += 1;
                if iterations > MAX_ITERATIONS {
                    break;
                }
            }
            if latitude > FRAC_PI_2 {
                // Correct a symmetrical solution for Aitoff.
                latitude -= 2.0 * (latitude - FRAC_PI_2);
            }
            if latitude < -FRAC_PI_2 {
                latitude -= 2.0 * (latitude + FRAC_PI_2);
            }
            // Coordinates of the solution.
            let half = 0.5 * longitude;
            let d = acos(cos(latitude) * cos(half));
            let (mut fx, mut fy) = (0.0, 0.0);
            if d != 0.0 {
                let inv = 1.0 / sin(d);
                fx = 2.0 * d * cos(latitude) * sin(half) * inv;
                fy = inv * (d * sin(latitude));
            }
            fx = (fx + longitude * self.cos_phi1) * 0.5;
            fy = (fy + latitude) * 0.5;
            let is_far = (x - fx).abs() > EPSILON || (y - fy).abs() > EPSILON;
            if !is_far || rounds >= MAX_ROUNDS {
                // Upstream counts past the limits when they end the loops, so it
                // reports an error only if both loops needed all their rounds.
                if iterations == MAX_ITERATIONS && rounds == MAX_ROUNDS && !is_far {
                    return Err(TransformError::OutsideDomain);
                }
                return Ok((longitude, latitude));
            }
            rounds += 1;
        }
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, Aitoff::new())
}

pub(super) fn create_wintri(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    let projection = if parameters.has("lat_1") {
        let latitude = parameters.angle("lat_1")?.unwrap_or(0.0);
        Aitoff::winkel_tripel(latitude)?
    } else {
        Aitoff {
            mode: Mode::WinkelTripel,
            cos_phi1: DEFAULT_COS_PHI1,
        }
    };
    spherical_setup(frame, projection)
}
