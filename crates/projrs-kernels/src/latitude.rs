// Upstream: PROJ/src/latitudes.cpp
// Upstream: PROJ/src/phi2.cpp
// Upstream: PROJ/src/tsfn.cpp
//! Auxiliary latitudes, as in `projrs_core::latitude`.

use cubecl::prelude::*;

use crate::bits::{abs, copysign, is_finite, is_nan, nan};
use crate::transcendental::{asin, atan, atanh, cos, exp, sin_cos, sinh};

/// `exp(-ψ)`, where `ψ` is the isometric latitude.
#[cube]
pub fn exp_neg_isometric(latitude: f64, sin: f64, eccentricity: f64) -> f64 {
    let cos = cos(latitude);
    // Each form avoids cancellation in its own hemisphere.
    let spherical = select(sin > 0.0f64, cos / (1.0f64 + sin), (1.0f64 - sin) / cos);
    exp(eccentricity * atanh(eccentricity * sin)) * spherical
}

/// Converts a latitude with the series of 6 coefficients that start at `at`.
#[cube]
pub fn convert_latitude(
    latitude: f64,
    sin: f64,
    cos: f64,
    coefficients: &[f64],
    #[comptime] at: usize,
) -> f64 {
    let x = 2.0f64 * (cos - sin) * (cos + sin);
    // Clenshaw summation. Each value is new, so none can change while it is used.
    let c5 = coefficients[at + 5];
    let c4 = fma(x, c5, coefficients[at + 4]);
    let c3 = fma(x, c4, coefficients[at + 3] - c5);
    let c2 = fma(x, c3, coefficients[at + 2] - c4);
    let c1 = fma(x, c2, coefficients[at + 1] - c3);
    let c0 = fma(x, c1, coefficients[at] - c2);
    fma(2.0f64 * sin * cos, c0, latitude)
}

/// `tan(φ)` from `sinh(ψ)`. NaN if the iteration does not converge, so that the CPU
/// reports the error.
#[cube]
pub fn tan_latitude_from_sinh_isometric(sinh_psi: f64, eccentricity: f64) -> f64 {
    let e = eccentricity;
    let root_epsilon = 1.490_116_119_384_765_6e-8f64;
    let size = abs(sinh_psi);
    let tolerance = root_epsilon / 10.0f64 * select(size > 1.0f64, size, 1.0f64);
    let one_minus_es = fma(-e, e, 1.0f64);
    // 70 corresponds to a conformal latitude of 89.18°.
    let mut tau = select(
        size > 70.0f64,
        sinh_psi * exp(e * atanh(e)),
        sinh_psi / one_minus_es,
    );
    let mut is_done = abs(tau) >= 2.0f64 / root_epsilon || !is_finite(tau);
    let mut count = 0u32;
    while !is_done && count < 5u32 {
        let tau1 = Sqrt::sqrt(fma(tau, tau, 1.0f64));
        let sigma = sinh(e * atanh(e * tau / tau1));
        let estimate = fma(Sqrt::sqrt(fma(sigma, sigma, 1.0f64)), tau, -(sigma * tau1));
        let step = (sinh_psi - estimate) * fma(one_minus_es, tau * tau, 1.0f64)
            / (one_minus_es * tau1 * Sqrt::sqrt(fma(estimate, estimate, 1.0f64)));
        tau += step;
        is_done = abs(step) < tolerance;
        count += 1u32;
    }
    select(is_done, tau, nan())
}

/// Geographic latitude from `exp(-ψ)`. NaN if the iteration does not converge.
#[cube]
pub fn latitude_from_exp_neg_isometric(exp_neg_psi: f64, eccentricity: f64) -> f64 {
    let sinh_psi = (1.0f64 / exp_neg_psi - exp_neg_psi) / 2.0f64;
    atan(tan_latitude_from_sinh_isometric(sinh_psi, eccentricity))
}

// The numbers of the authalic latitude start at `at`: eccentricity, one minus its
// square, `q` at the pole, and the series to and from the authalic latitude.

/// `q` of the authalic latitude.
#[cube]
pub fn authalic_quotient(sin: f64, parameters: &[f64], #[comptime] at: usize) -> f64 {
    let e = parameters[at];
    let scaled = e * sin;
    let divisor = fma(-scaled, scaled, 1.0f64);
    let is_sphere = e < 1e-7f64;
    let part = atanh(scaled) / select(is_sphere, 1.0f64, e);
    // Infinite for a divisor of 0, and then the CPU decides.
    let quotient = parameters[at + 1] * (sin / divisor + part);
    select(is_sphere, 2.0f64 * sin, quotient)
}

/// The authalic latitude. Without `has_series`, the ellipsoid is too flat for the series.
#[cube]
pub fn authalic_from_latitude(
    latitude: f64,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] has_series: bool,
) -> f64 {
    let angle = sin_cos(latitude);
    if comptime!(has_series) {
        convert_latitude(
            latitude,
            angle.sin,
            angle.cos,
            parameters,
            comptime!(at + 3),
        )
    } else {
        let ratio = authalic_quotient(angle.sin, parameters, at) / parameters[at + 2];
        asin(select(abs(ratio) > 1.0f64, copysign(1.0f64, ratio), ratio))
    }
}

/// The geographic latitude from the authalic one. Without `has_series`, this is NaN close
/// to a pole, where each step divides a rounding error by almost 0.
#[cube]
pub fn latitude_from_authalic(
    beta: f64,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] has_series: bool,
) -> f64 {
    let angle = sin_cos(beta);
    let start = convert_latitude(beta, angle.sin, angle.cos, parameters, comptime!(at + 9));
    if comptime!(has_series) {
        start
    } else {
        let e = parameters[at];
        let one_minus_es = parameters[at + 1];
        let scaled = angle.sin * parameters[at + 2] / one_minus_es;
        let mut phi = start;
        let mut is_done = false;
        let mut count = 0u32;
        while !is_done && count < 10u32 {
            let place = sin_cos(phi);
            let part = e * place.sin;
            let divisor = fma(-part, part, 1.0f64);
            let rest = scaled - place.sin / divisor - atanh(part) / e;
            let step = divisor * divisor / (2.0f64 * place.cos) * rest;
            // A step that is not a number also ends the iteration.
            is_done = is_nan(step) || abs(step) < 1e-15f64;
            phi += select(is_done, 0.0f64, step);
            count += 1u32;
        }
        select(abs(angle.cos) < 1e-3f64, nan(), phi)
    }
}
