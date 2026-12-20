use std::str::FromStr;

use anyhow::{Result, bail};

/// `tol(f64)` from docs/DESIGN.md section 7.4: `10^-(f64::DIGITS - 3)`.
const RELATIVE_F64: f64 = 1e-12;

/// Tolerance classes from docs/DESIGN.md section 7.4.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tolerance {
    /// Bitwise equality.
    Exact,
    /// Closed formulas and forward projections.
    ClosedForm,
    /// Iterative inverses.
    Iterative,
}

impl Tolerance {
    /// Absolute limit for linear coordinates, in metres.
    #[must_use]
    pub const fn linear_limit(self) -> f64 {
        match self {
            Self::Exact => 0.0,
            Self::ClosedForm => 1e-6,
            Self::Iterative => 1e-5,
        }
    }

    /// Limit for angular coordinates, in degrees.
    #[must_use]
    pub const fn angular_limit(self) -> f64 {
        match self {
            Self::Exact => 0.0,
            Self::ClosedForm => 1e-11,
            Self::Iterative => 1e-10,
        }
    }

    /// Deviation of a linear coordinate, as a fraction of what is allowed.
    ///
    /// A result of at most 1 passes.
    #[must_use]
    pub fn linear_deviation(self, actual: f64, expected: f64) -> Deviation {
        let allowed = match self {
            Self::Exact => 0.0,
            _ => self.linear_limit() * linear_tolerance_scale(self, expected),
        };
        Deviation::new((actual - expected).abs(), allowed)
    }

    /// Deviation of a longitude or latitude, given in radians.
    #[must_use]
    pub fn angular_deviation(self, difference: f64) -> Deviation {
        Deviation::new(difference.abs().to_degrees(), self.angular_limit())
    }
}

impl FromStr for Tolerance {
    type Err = anyhow::Error;

    fn from_str(name: &str) -> Result<Self> {
        Ok(match name {
            "exact" => Self::Exact,
            "closed-form" => Self::ClosedForm,
            "iterative" => Self::Iterative,
            other => bail!("unknown tolerance class `{other}`"),
        })
    }
}

/// Factor by which the relative term raises the linear limit; at least 1.
#[must_use]
pub fn linear_tolerance_scale(tolerance: Tolerance, expected: f64) -> f64 {
    (RELATIVE_F64 * expected.abs() / tolerance.linear_limit()).max(1.0)
}

/// A measured difference and the largest one allowed, in the same unit.
#[derive(Clone, Copy, Debug)]
pub struct Deviation {
    /// Absolute difference.
    pub measured: f64,
    /// Largest accepted difference.
    pub allowed: f64,
}

impl Deviation {
    const fn new(measured: f64, allowed: f64) -> Self {
        Self { measured, allowed }
    }

    /// Returns true if the difference is within the limit. NaN never passes.
    #[must_use]
    pub fn passes(&self) -> bool {
        self.measured <= self.allowed
    }
}

/// Difference of two longitudes in radians, for a point at `expected_latitude`.
///
/// The difference wraps around only if the expected longitude is within `limit`
/// radians of the antimeridian. It is zero if the expected latitude is within
/// `limit` of a pole, where longitude has no meaning.
#[must_use]
pub fn longitude_difference(actual: f64, expected: f64, expected_latitude: f64, limit: f64) -> f64 {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};
    if FRAC_PI_2 - expected_latitude.abs() <= limit {
        return 0.0;
    }
    let difference = actual - expected;
    if (expected.abs() - PI).abs() <= limit && difference.abs() > PI {
        difference.abs() - TAU
    } else {
        difference
    }
}
