use cubecl::prelude::*;

use crate::bits::{abs, infinity, is_nan, is_positive_infinity, nan};

const LN2_HIGH: f64 = 6.931_471_803_691_238e-1;
const LN2_LOW: f64 = 1.908_214_929_270_587_7e-10;
const PER_LN2: f64 = std::f64::consts::LOG2_E;

/// `2^n` for `n` from -1022 to 1023.
#[cube]
fn two_to_the(n: i32) -> f64 {
    f64::reinterpret(u64::cast_from(n + 1023i32) << 52u64)
}

/// `exp(x) - 1` for `x` between -ln(2)/2 and ln(2)/2.
#[cube]
fn exp_m1_near_zero(x: f64) -> f64 {
    let z = x * x;
    let mut p = 4.138_136_797_057_238_5e-8f64;
    p = fma(p, z, -1.653_390_220_546_525e-6f64);
    p = fma(p, z, 6.613_756_321_437_934e-5f64);
    p = fma(p, z, -2.777_777_777_701_559_3e-3f64);
    p = fma(p, z, 1.666_666_666_666_660_2e-1f64);
    let c = fma(-z, p, x);
    x + x * c / (2.0f64 - c)
}

/// Exponential function.
#[cube]
pub fn exp(x: f64) -> f64 {
    // The clamp keeps the exponent in the range of `two_to_the`.
    let is_large = x > 709.0f64;
    let is_small = x < -708.0f64;
    let inner = select(is_large || is_small || is_nan(x), 0.0f64, x);
    let n = Floor::floor(fma(inner, PER_LN2, 0.5f64));
    let rest = fma(n, -LN2_LOW, fma(n, -LN2_HIGH, inner));
    let value = (exp_m1_near_zero(rest) + 1.0f64) * two_to_the(i32::cast_from(n));
    let value = select(is_small, 0.0f64, value);
    // Between 709 and 709.78 the CPU decides, above the result is infinite.
    let value = select(is_large, select(x > 709.79f64, infinity(), nan()), value);
    select(is_nan(x), x, value)
}

/// `exp(x) - 1`, exact near 0.
#[cube]
pub fn exp_m1(x: f64) -> f64 {
    let is_near = abs(x) < 0.34f64;
    let near = exp_m1_near_zero(select(is_near, x, 0.0f64));
    // The series would lose the sign of -0.
    select(x == 0.0f64, x, select(is_near, near, exp(x) - 1.0f64))
}

/// `ln(1 + f) + n * ln(2)` for `f` between √½ - 1 and √2 - 1. `rest` corrects `f`.
#[cube]
fn ln_from_parts(f: f64, rest: f64, n: f64) -> f64 {
    let s = f / (2.0f64 + f);
    let z = s * s;
    let mut r = 1.479_819_860_511_658_6e-1f64;
    r = fma(r, z, 1.531_383_769_920_937_3e-1f64);
    r = fma(r, z, 1.818_357_216_161_805e-1f64);
    r = fma(r, z, 2.222_219_843_214_978_4e-1f64);
    r = fma(r, z, 2.857_142_874_366_239e-1f64);
    r = fma(r, z, 3.999_999_999_940_942e-1f64);
    r = fma(r, z, 6.666_666_666_666_735e-1f64);
    r *= z;
    let half_square = 0.5f64 * f * f;
    let low = fma(n, LN2_LOW, rest);
    fma(
        n,
        LN2_HIGH,
        f - (half_square - fma(s, half_square + r, low)),
    )
}

/// Natural logarithm. Subnormal numbers give NaN.
#[cube]
pub fn ln(x: f64) -> f64 {
    let is_usable = x >= f64::MIN_POSITIVE && !is_nan(x) && !is_positive_infinity(x);
    let bits = u64::reinterpret(select(is_usable, x, 1.0f64));
    // Adds so much that the exponent changes at √½.
    let shifted = bits + 0x0009_5f62_0000_0000u64;
    let n = i32::cast_from(shifted >> 52u64) - 1023i32;
    let fraction =
        f64::reinterpret((shifted & 0x000f_ffff_ffff_ffffu64) + 0x3fe6_a09e_0000_0000u64);
    let value = ln_from_parts(fraction - 1.0f64, 0.0f64, f64::cast_from(n));
    let value = select(is_usable, value, nan());
    let value = select(x == 0.0f64, -infinity(), value);
    select(is_positive_infinity(x), x, value)
}

/// `ln(1 + x)`, exact near 0. NaN below -1.
#[cube]
pub fn ln_1p(x: f64) -> f64 {
    let is_near = x > -0.29f64 && x < 0.41f64;
    let near = ln_from_parts(select(is_near, x, 0.0f64), 0.0f64, 0.0f64);
    // The series would lose the sign of -0.
    select(x == 0.0f64, x, select(is_near, near, ln(1.0f64 + x)))
}

/// `x` to the power `y`, for a positive `x`. The relative error grows with
/// `|y * ln(x)|`, by one unit in the last place each.
#[cube]
pub fn pow(x: f64, y: f64) -> f64 {
    let value = exp(y * ln(x));
    let of_zero = select(y > 0.0f64, 0.0f64, select(y < 0.0f64, infinity(), 1.0f64));
    select(x == 0.0f64, of_zero, value)
}
