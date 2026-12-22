// Upstream: PROJ/src/projections/eqearth.cpp
use projrs_core::float_math::{asin, cos, sin};
use projrs_core::latitude::AuthalicCoefficients;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Polynomial coefficients.
const A1: f64 = 1.340264;
const A2: f64 = -0.081106;
const A3: f64 = 0.000893;
const A4: f64 = 0.003796;
/// `sqrt(3) / 2`.
const M: f64 = 0.866_025_403_784_438_6;
/// Largest valid inverse input: 90 degrees latitude on the unit sphere.
const MAX_Y: f64 = 1.3173627591574;
/// Convergence of the inverse iteration.
const CONVERGENCE: f64 = 1e-11;
/// Most inverse iterations.
const MAX_ITERATIONS: usize = 12;

/// Equal Earth projection (`eqearth`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqualEarth {
    authalic: AuthalicCoefficients,
    quotient_at_pole: f64,
    authalic_radius: f64,
    eccentricity_squared: f64,
}

impl EqualEarth {
    /// Creates the projection.
    pub fn new(ellipsoid: &Ellipsoid) -> Self {
        let authalic = AuthalicCoefficients::new(ellipsoid);
        let quotient_at_pole = AuthalicCoefficients::quotient(
            1.0,
            authalic.eccentricity(),
            authalic.one_minus_eccentricity_squared(),
        );
        Self {
            authalic,
            quotient_at_pole,
            authalic_radius: (0.5 * quotient_at_pole).sqrt(),
            eccentricity_squared: ellipsoid.eccentricity_squared(),
        }
    }
}

impl Projection for EqualEarth {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_beta = if self.eccentricity_squared != 0.0 {
            let sinphi = sin(latitude);
            let ratio = AuthalicCoefficients::quotient(
                sinphi,
                self.authalic.eccentricity(),
                self.authalic.one_minus_eccentricity_squared(),
            ) / self.quotient_at_pole;
            ratio.clamp(-1.0, 1.0)
        } else {
            sin(latitude)
        };
        let psi = asin(M * sin_beta);
        let squared = psi * psi;
        let sixth = squared * squared * squared;
        Ok((
            longitude * cos(psi)
                / (M * (A1 + 3.0 * A2 * squared + sixth * (7.0 * A3 + 9.0 * A4 * squared)))
                * self.authalic_radius,
            psi * (A1 + A2 * squared + sixth * (A3 + A4 * squared)) * self.authalic_radius,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let x = x / self.authalic_radius;
        let mut y = y / self.authalic_radius;
        // Upstream clamps finite inputs only: silent comparisons let NaN
        // fall through to the Newton walk, which rejects it.
        if !y.is_nan() {
            y = y.clamp(-MAX_Y, MAX_Y);
        }
        let mut psi = y;
        for _ in 0..MAX_ITERATIONS {
            let squared = psi * psi;
            let sixth = squared * squared * squared;
            let value = psi * (A1 + A2 * squared + sixth * (A3 + A4 * squared)) - y;
            let slope = A1 + 3.0 * A2 * squared + sixth * (7.0 * A3 + 9.0 * A4 * squared);
            let step = value / slope;
            psi -= step;
            if step.abs() < CONVERGENCE {
                let squared = psi * psi;
                let sixth = squared * squared * squared;
                let longitude =
                    M * x * (A1 + 3.0 * A2 * squared + sixth * (7.0 * A3 + 9.0 * A4 * squared))
                        / cos(psi);
                let mut latitude = asin(sin(psi) / M);
                if self.eccentricity_squared != 0.0 {
                    latitude = self.authalic.inverse(latitude);
                }
                return Ok((longitude, latitude));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(EqualEarth::new(&frame.ellipsoid)))
}
