// Upstream: PROJ/src/latitudes.cpp
// Upstream: PROJ/src/mlfn.cpp
// Upstream: PROJ/src/msfn.cpp
// Upstream: PROJ/src/tsfn.cpp
// Upstream: PROJ/src/phi2.cpp
//! Auxiliary latitudes and the functions built on them.
//!
//! Series conversions follow C. F. F. Karney, "On auxiliary latitudes",
//! Survey Review 56 (2024). They are sixth order in the third flattening and
//! give full double precision for flattenings up to 1/150.

use crate::TransformError;
use crate::float_math::{atan, atanh, cos, exp, sin, sinh};

/// Order of the series expansions.
pub const SERIES_ORDER: usize = 6;

#[rustfmt::skip]
const GEOGRAPHIC_FROM_RECTIFYING: [f64; 12] = [
    3.0 / 2.0, -27.0 / 32.0, 269.0 / 512.0,
    21.0 / 16.0, -55.0 / 32.0, 6759.0 / 4096.0,
    151.0 / 96.0, -417.0 / 128.0, 1097.0 / 512.0,
    -15543.0 / 2560.0, 8011.0 / 2560.0, 293393.0 / 61440.0,
];

#[rustfmt::skip]
const GEOGRAPHIC_FROM_CONFORMAL: [f64; 21] = [
    2.0, -2.0 / 3.0, -2.0,
    116.0 / 45.0, 26.0 / 45.0, -2854.0 / 675.0,
    7.0 / 3.0, -8.0 / 5.0, -227.0 / 45.0,
    2704.0 / 315.0, 2323.0 / 945.0, 56.0 / 15.0,
    -136.0 / 35.0, -1262.0 / 105.0, 73814.0 / 2835.0,
    4279.0 / 630.0, -332.0 / 35.0, -399572.0 / 14175.0,
    4174.0 / 315.0, -144838.0 / 6237.0, 601676.0 / 22275.0,
];

#[rustfmt::skip]
const RECTIFYING_FROM_GEOGRAPHIC: [f64; 12] = [
    -3.0 / 2.0, 9.0 / 16.0, -3.0 / 32.0,
    15.0 / 16.0, -15.0 / 32.0, 135.0 / 2048.0,
    -35.0 / 48.0, 105.0 / 256.0, 315.0 / 512.0,
    -189.0 / 512.0, -693.0 / 1280.0, 1001.0 / 2048.0,
];

#[rustfmt::skip]
const RECTIFYING_FROM_CONFORMAL: [f64; 21] = [
    1.0 / 2.0, -2.0 / 3.0, 5.0 / 16.0,
    41.0 / 180.0, -127.0 / 288.0, 7891.0 / 37800.0,
    13.0 / 48.0, -3.0 / 5.0, 557.0 / 1440.0,
    281.0 / 630.0, -1983433.0 / 1935360.0, 61.0 / 240.0,
    -103.0 / 140.0, 15061.0 / 26880.0, 167603.0 / 181440.0,
    49561.0 / 161280.0, -179.0 / 168.0, 6601661.0 / 7257600.0,
    34729.0 / 80640.0, -3418889.0 / 1995840.0, 212378941.0 / 319334400.0,
];

#[rustfmt::skip]
const CONFORMAL_FROM_GEOGRAPHIC: [f64; 21] = [
    -2.0, 2.0 / 3.0, 4.0 / 3.0,
    -82.0 / 45.0, 32.0 / 45.0, 4642.0 / 4725.0,
    5.0 / 3.0, -16.0 / 15.0, -13.0 / 9.0,
    904.0 / 315.0, -1522.0 / 945.0, -26.0 / 15.0,
    34.0 / 21.0, 8.0 / 5.0, -12686.0 / 2835.0,
    1237.0 / 630.0, -12.0 / 5.0, -24832.0 / 14175.0,
    -734.0 / 315.0, 109598.0 / 31185.0, 444337.0 / 155925.0,
];

#[rustfmt::skip]
const CONFORMAL_FROM_RECTIFYING: [f64; 21] = [
    -1.0 / 2.0, 2.0 / 3.0, -37.0 / 96.0,
    1.0 / 360.0, 81.0 / 512.0, -96199.0 / 604800.0,
    -1.0 / 48.0, -1.0 / 15.0, 437.0 / 1440.0,
    -46.0 / 105.0, 1118711.0 / 3870720.0, -17.0 / 480.0,
    37.0 / 840.0, 209.0 / 4480.0, -5569.0 / 90720.0,
    -4397.0 / 161280.0, 11.0 / 504.0, 830251.0 / 7257600.0,
    -4583.0 / 161280.0, 108847.0 / 3991680.0, -20648693.0 / 638668800.0,
];

/// A supported conversion between two kinds of latitude.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum LatitudeConversion {
    /// Rectifying latitude to geographic latitude.
    RectifyingToGeographic,
    /// Conformal latitude to geographic latitude.
    ConformalToGeographic,
    /// Geographic latitude to rectifying latitude.
    GeographicToRectifying,
    /// Conformal latitude to rectifying latitude.
    ConformalToRectifying,
    /// Geographic latitude to conformal latitude.
    GeographicToConformal,
    /// Rectifying latitude to conformal latitude.
    RectifyingToConformal,
}

/// Fourier coefficients that convert one kind of latitude to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatitudeSeries([f64; SERIES_ORDER]);

impl LatitudeSeries {
    /// Computes the coefficients for an ellipsoid with third flattening `n`.
    #[must_use]
    pub fn new(conversion: LatitudeConversion, n: f64) -> Self {
        use LatitudeConversion as C;
        // Conversions between geographic and rectifying latitude have only
        // even powers of `n` inside each coefficient.
        let (table, even_powers_only): (&[f64], bool) = match conversion {
            C::RectifyingToGeographic => (&GEOGRAPHIC_FROM_RECTIFYING, true),
            C::ConformalToGeographic => (&GEOGRAPHIC_FROM_CONFORMAL, false),
            C::GeographicToRectifying => (&RECTIFYING_FROM_GEOGRAPHIC, true),
            C::ConformalToRectifying => (&RECTIFYING_FROM_CONFORMAL, false),
            C::GeographicToConformal => (&CONFORMAL_FROM_GEOGRAPHIC, false),
            C::RectifyingToConformal => (&CONFORMAL_FROM_RECTIFYING, false),
        };
        let variable = if even_powers_only { n * n } else { n };
        let mut coefficients = [0.0; SERIES_ORDER];
        let mut rest = table;
        let mut power = n;
        for (index, coefficient) in coefficients.iter_mut().enumerate() {
            let remaining = SERIES_ORDER - index;
            let terms = if even_powers_only {
                remaining.div_ceil(2)
            } else {
                remaining
            };
            let (polynomial, tail) = rest.split_at(terms);
            *coefficient = power * evaluate_polynomial(variable, polynomial);
            rest = tail;
            power *= n;
        }
        Self(coefficients)
    }

    /// Converts a latitude in radians.
    #[must_use]
    pub fn convert(&self, latitude: f64) -> f64 {
        self.convert_with_sin_cos(latitude, sin(latitude), cos(latitude))
    }

    /// Converts a latitude whose sine and cosine are already known.
    #[must_use]
    pub fn convert_with_sin_cos(&self, latitude: f64, sin: f64, cos: f64) -> f64 {
        // Clenshaw summation of `coefficient[k] * sin((2k + 2) * latitude)`.
        let twice_cos_double = 2.0 * (cos - sin) * (cos + sin);
        let (mut current, mut previous) = (0.0, 0.0);
        for coefficient in self.0.iter().rev() {
            let next = twice_cos_double * current - previous + coefficient;
            previous = current;
            current = next;
        }
        latitude + 2.0 * sin * cos * current
    }

    /// The coefficients, starting with that of `sin(2 * latitude)`.
    #[must_use]
    pub const fn coefficients(&self) -> &[f64; SERIES_ORDER] {
        &self.0
    }
}

fn evaluate_polynomial(x: f64, coefficients: &[f64]) -> f64 {
    let mut terms = coefficients.iter().rev();
    let first = terms.next().copied().unwrap_or(0.0);
    terms.fold(first, |sum, coefficient| sum * x + coefficient)
}

/// Radius of the rectifying sphere, relative to the semi-major axis.
#[must_use]
pub fn rectifying_radius(n: f64) -> f64 {
    evaluate_polynomial(n * n, &[1.0, 1.0 / 4.0, 1.0 / 64.0, 1.0 / 256.0]) / (1.0 + n)
}

/// Distance along the meridian from the equator, relative to the semi-major axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeridianDistance {
    radius: f64,
    to_rectifying: LatitudeSeries,
    to_geographic: LatitudeSeries,
}

impl MeridianDistance {
    /// Prepares the series for an ellipsoid with third flattening `n`.
    #[must_use]
    pub fn new(n: f64) -> Self {
        Self {
            radius: rectifying_radius(n),
            to_rectifying: LatitudeSeries::new(LatitudeConversion::GeographicToRectifying, n),
            to_geographic: LatitudeSeries::new(LatitudeConversion::RectifyingToGeographic, n),
        }
    }

    /// Distance to a latitude whose sine and cosine are already known.
    #[must_use]
    pub fn distance(&self, latitude: f64, sin: f64, cos: f64) -> f64 {
        self.radius * self.to_rectifying.convert_with_sin_cos(latitude, sin, cos)
    }

    /// Latitude at a distance from the equator.
    #[must_use]
    pub fn latitude(&self, distance: f64) -> f64 {
        self.to_geographic.convert(distance / self.radius)
    }
}

/// Radius of a parallel, relative to the semi-major axis (`pj_msfn`).
#[must_use]
pub fn parallel_radius(sin: f64, cos: f64, eccentricity_squared: f64) -> f64 {
    cos / (1.0 - eccentricity_squared * sin * sin).sqrt()
}

/// `exp(-ψ)`, where `ψ` is the isometric latitude (`pj_tsfn`).
#[must_use]
pub fn exp_neg_isometric(latitude: f64, sin: f64, eccentricity: f64) -> f64 {
    let cos = cos(latitude);
    // Each form avoids cancellation in its own hemisphere.
    let spherical = if sin > 0.0 {
        cos / (1.0 + sin)
    } else {
        (1.0 - sin) / cos
    };
    exp(eccentricity * atanh(eccentricity * sin)) * spherical
}

/// Geographic latitude from `exp(-ψ)` (`pj_phi2`).
///
/// # Errors
/// Returns [`TransformError::LatitudeNotConverged`] if the iteration fails.
pub fn latitude_from_exp_neg_isometric(
    exp_neg_psi: f64,
    eccentricity: f64,
) -> Result<f64, TransformError> {
    let sinh_psi = (1.0 / exp_neg_psi - exp_neg_psi) / 2.0;
    tan_latitude_from_sinh_isometric(sinh_psi, eccentricity).map(atan)
}

/// `tan(φ)` from `sinh(ψ)` (`pj_sinhpsi2tanphi`).
///
/// Uses Newton's method, following Karney (2011), equation 7.
///
/// # Errors
/// Returns [`TransformError::LatitudeNotConverged`] if the iteration fails.
pub fn tan_latitude_from_sinh_isometric(
    sinh_psi: f64,
    eccentricity: f64,
) -> Result<f64, TransformError> {
    const MAX_ITERATIONS: usize = 5;
    let e = eccentricity;
    let root_epsilon = f64::EPSILON.sqrt();
    let tolerance = root_epsilon / 10.0 * sinh_psi.abs().max(1.0);
    let large_argument = 2.0 / root_epsilon;
    let one_minus_es = 1.0 - e * e;

    // 70 corresponds to a conformal latitude of 89.18°.
    let mut tau = if sinh_psi.abs() > 70.0 {
        sinh_psi * exp(e * atanh(e))
    } else {
        sinh_psi / one_minus_es
    };
    // The negated comparison also returns for infinities and NaN.
    if !is_less(tau.abs(), large_argument) {
        return Ok(tau);
    }
    for _ in 0..MAX_ITERATIONS {
        let tau1 = (1.0 + tau * tau).sqrt();
        let sigma = sinh(e * atanh(e * tau / tau1));
        let estimate = (1.0 + sigma * sigma).sqrt() * tau - sigma * tau1;
        let step = (sinh_psi - estimate) * (1.0 + one_minus_es * (tau * tau))
            / (one_minus_es * tau1 * (1.0 + estimate * estimate).sqrt());
        tau += step;
        // NaN ends the iteration as a success, as it does upstream.
        if step.is_nan() || step.abs() < tolerance {
            return Ok(tau);
        }
    }
    Err(TransformError::LatitudeNotConverged)
}

/// `a < b`, false if either is NaN.
fn is_less(a: f64, b: f64) -> bool {
    a < b
}
