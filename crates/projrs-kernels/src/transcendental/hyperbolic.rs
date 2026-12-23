use cubecl::prelude::*;

use super::{exp, exp_m1, ln, ln_1p};
use crate::bits::{abs, copysign, infinity, is_nan, nan};

/// Hyperbolic sine.
#[cube]
pub fn sinh(x: f64) -> f64 {
    let size = abs(x);
    let small = exp_m1(select(size < 0.34f64, size, 0.0f64));
    let near = 0.5f64 * (small + small / (small + 1.0f64));
    let grown = exp(size);
    let far = select(
        size > 40.0f64,
        0.5f64 * grown,
        0.5f64 * (grown - 1.0f64 / grown),
    );
    copysign(select(size < 0.34f64, near, far), x)
}

/// Hyperbolic cosine.
#[cube]
pub fn cosh(x: f64) -> f64 {
    let grown = exp(abs(x));
    select(
        abs(x) > 40.0f64,
        0.5f64 * grown,
        0.5f64 * (grown + 1.0f64 / grown),
    )
}

/// Inverse hyperbolic sine.
#[cube]
pub fn asinh(x: f64) -> f64 {
    let size = abs(x);
    let square = size * size;
    let near = ln_1p(size + square / (1.0f64 + Sqrt::sqrt(square + 1.0f64)));
    let is_far = size > 1.0e8f64;
    let far = ln(select(is_far, size, 1.0f64)) + std::f64::consts::LN_2;
    copysign(select(is_far, far, near), x)
}

/// Inverse hyperbolic tangent. Infinite at ±1, and NaN beyond.
#[cube]
pub fn atanh(x: f64) -> f64 {
    let size = abs(x);
    let is_inner = size < 1.0f64 && !is_nan(x);
    let inner = select(is_inner, size, 0.0f64);
    let value = 0.5f64 * ln_1p(2.0f64 * inner / (1.0f64 - inner));
    let edge = select(size == 1.0f64, infinity(), nan());
    copysign(select(is_inner, value, edge), x)
}
