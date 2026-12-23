// Upstream: PROJ/src/proj_mdist.cpp
//! The meridian distance as a series in the eccentricity, which only `rouss` uses.

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin};

const MAX_TERMS: usize = 20;
const TOLERANCE: f64 = 1e-14;

/// The coefficients for one eccentricity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MeridianSeries {
    es: f64,
    /// Factor of the latitude.
    linear: f64,
    /// Coefficients of the powers of the squared sine.
    powers: [f64; MAX_TERMS],
    /// How many of `powers` are in use.
    count: usize,
}

impl MeridianSeries {
    /// Computes the coefficients from the squared eccentricity.
    pub fn new(es: f64) -> Self {
        let mut terms = [0.0; MAX_TERMS];
        terms[0] = 1.0;
        let mut es_power = es;
        let (mut numerator, mut odd, mut denominator_factor) = (1.0, 1.0, 1.0);
        let mut denominator = 1.0;
        let mut four_power = 4.0;
        let (mut previous, mut sum) = (1.0, 1.0);
        let mut count = MAX_TERMS;
        for (index, term) in terms.iter_mut().enumerate().skip(1) {
            numerator *= odd * odd;
            let divisor = four_power * denominator * denominator * odd;
            *term = numerator / divisor * es_power;
            sum -= *term;
            es_power *= es;
            four_power *= 4.0;
            denominator_factor += 1.0;
            denominator *= denominator_factor;
            odd += 2.0;
            if sum == previous {
                count = index;
                break;
            }
            previous = sum;
        }
        let linear = sum;
        let mut powers = [0.0; MAX_TERMS];
        let mut rest = 1.0 - sum;
        powers[0] = rest;
        let (mut numerator, mut denominator) = (1.0, 1.0);
        let (mut even, mut odd) = (2.0, 3.0);
        for (power, term) in powers.iter_mut().zip(terms).take(count).skip(1) {
            rest -= term;
            numerator *= even;
            denominator *= odd;
            *power = rest * numerator / denominator;
            even += 2.0;
            odd += 2.0;
        }
        Self {
            es,
            linear,
            powers,
            count,
        }
    }

    /// The distance from the equator to a latitude, for a semi-major axis of 1.
    pub fn distance(&self, latitude: f64, sin_phi: f64, cos_phi: f64) -> f64 {
        let product = sin_phi * cos_phi;
        let squared = sin_phi * sin_phi;
        let closed = latitude * self.linear - self.es * product / (1.0 - self.es * squared).sqrt();
        let sum = self.powers[..self.count]
            .iter()
            .rev()
            .copied()
            .reduce(|sum, power| power + squared * sum)
            .unwrap_or(0.0);
        closed + product * sum
    }

    /// The latitude at a distance from the equator.
    pub fn latitude(&self, distance: f64) -> Result<f64, TransformError> {
        let k = 1.0 / (1.0 - self.es);
        let mut latitude = distance;
        for _ in 0..MAX_TERMS {
            let sin_phi = sin(latitude);
            let t = 1.0 - self.es * sin_phi * sin_phi;
            let step =
                (self.distance(latitude, sin_phi, cos(latitude)) - distance) * (t * t.sqrt()) * k;
            latitude -= step;
            if step.abs() < TOLERANCE {
                return Ok(latitude);
            }
        }
        Err(TransformError::OutsideDomain)
    }
}
