// Upstream: PROJ/src/projections/hourglass.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::float_math::{asin, atanh, cos, pow, sin};
use projrs_core::latitude::AuthalicCoefficients;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// The inverse gives the origin below this `y`.
const SINGULAR_Y: f64 = 1e-8;
/// Slack of the check for points outside the hourglass.
const OUTLINE_TOLERANCE: f64 = 1.0e-7;

/// Hourglass projection (`hourglass`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hourglass {
    outline: i32,
    n: f64,
    np1: f64,
    sqrt_s: f64,
    l: f64,
    l_nm1_n: f64,
    l_1mn: f64,
    qp: f64,
    authalic: Option<AuthalicCoefficients>,
}

fn not_positive(parameter: &'static str, value: f64) -> OperationError {
    OperationError::InvalidParameter {
        parameter,
        value,
        requirement: "must be positive",
    }
}

impl Hourglass {
    /// Creates the projection with the ratio `s` and the exponent `n`. If
    /// `outline` is not 0, the inverse rejects points with a longitude beyond
    /// `(2 * outline - 1) * 180°`.
    ///
    /// # Errors
    /// Returns an error if `s` or `n` is not positive.
    pub fn new(
        ellipsoid: &Ellipsoid,
        s: f64,
        n: f64,
        outline: i32,
    ) -> Result<Self, OperationError> {
        if s <= 0.0 {
            return Err(not_positive("s", s));
        }
        if n <= 0.0 {
            return Err(not_positive("n", n));
        }
        let np1 = n + 1.0;
        let e = ellipsoid.eccentricity();
        let es = ellipsoid.eccentricity_squared();
        let (l, qp, authalic) = if e != 0.0 {
            (
                (FRAC_PI_2 * np1 / n * (1.0 + (1.0 - es) / e * atanh(e))).sqrt(),
                AuthalicCoefficients::quotient(1.0, e, ellipsoid.one_minus_eccentricity_squared()),
                Some(AuthalicCoefficients::new(ellipsoid)),
            )
        } else {
            ((PI * np1 / n).sqrt(), 2.0, None)
        };
        Ok(Self {
            outline,
            n,
            np1,
            sqrt_s: s.sqrt(),
            l,
            l_nm1_n: pow(l, (n - 1.0) / n),
            l_1mn: pow(l, 1.0 - n),
            qp,
            authalic,
        })
    }
}

impl Projection for Hourglass {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let beta = self.authalic.map_or(latitude, |authalic| {
            authalic.latitude(latitude, sin(latitude), cos(latitude))
        });
        let sign = if latitude >= 0.0 { 1.0 } else { -1.0 };
        let n = self.n;
        let np1 = self.np1;
        let q = self.qp * sin(beta).abs();
        let x = longitude / self.sqrt_s / PI
            * pow(FRAC_PI_2 * np1 / n * pow(self.l, n - 1.0) * q, 1.0 / np1);
        let y = sign
            * self.sqrt_s
            * pow(
                FRAC_PI_2 * np1 / n * pow(self.l, (1.0 - n) / n) * q,
                n / np1,
            );
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if y.abs() <= SINGULAR_Y {
            return Ok((0.0, 0.0));
        }
        let sign = if y >= 0.0 { 1.0 } else { -1.0 };
        let t = pow(y.abs() / self.sqrt_s, self.np1 / self.n);
        let sin_beta = t * self.n / self.np1 / PI * 2.0 / self.qp * self.l_nm1_n;
        if sin_beta > 1.0 {
            return Err(TransformError::OutsideDomain);
        }
        let u = self.n / self.np1 / PI * 2.0 / self.qp * self.l_1mn / sin_beta;
        let lam = x * PI * self.sqrt_s * pow(u, 1.0 / self.np1);
        let beta = asin(sin_beta);
        let mut phi = self
            .authalic
            .map_or(beta, |authalic| authalic.inverse(beta));
        phi *= sign;
        // Upstream calculates the factor with `int`.
        let turns = i64::from(self.outline) * 2 - 1;
        if self.outline != 0 && lam.abs() > turns as f64 * PI + OUTLINE_TOLERANCE {
            return Err(TransformError::OutsideDomain);
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let outline = parameters.integer("outinvalid")?.unwrap_or(1);
    let s = parameters.number("s").unwrap_or(1.0);
    let n = parameters.number("n").unwrap_or(1.0);
    Ok(relative_setup(Hourglass::new(
        &frame.ellipsoid,
        s,
        n,
        outline,
    )?))
}
