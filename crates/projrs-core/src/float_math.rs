//! Transcendental functions with the same results on every platform.
//!
//! The methods on `f64` call the system math library, whose rounding differs
//! between Linux, macOS, and Windows. All CPU code must use this module instead;
//! Clippy rejects the `f64` methods. Correctly rounded operations such as
//! `f64::sqrt` are safe to use directly.

/// Sine.
#[inline]
#[must_use]
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// Cosine.
#[inline]
#[must_use]
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

/// Tangent.
#[inline]
#[must_use]
pub fn tan(x: f64) -> f64 {
    libm::tan(x)
}

/// Arcsine.
#[inline]
#[must_use]
pub fn asin(x: f64) -> f64 {
    libm::asin(x)
}

/// Arccosine.
#[inline]
#[must_use]
pub fn acos(x: f64) -> f64 {
    libm::acos(x)
}

/// Arctangent.
#[inline]
#[must_use]
pub fn atan(x: f64) -> f64 {
    libm::atan(x)
}

/// Hyperbolic sine.
#[inline]
#[must_use]
pub fn sinh(x: f64) -> f64 {
    libm::sinh(x)
}

/// Hyperbolic cosine.
#[inline]
#[must_use]
pub fn cosh(x: f64) -> f64 {
    libm::cosh(x)
}

/// Hyperbolic tangent.
#[inline]
#[must_use]
pub fn tanh(x: f64) -> f64 {
    libm::tanh(x)
}

/// Inverse hyperbolic sine.
#[inline]
#[must_use]
pub fn asinh(x: f64) -> f64 {
    libm::asinh(x)
}

/// Inverse hyperbolic cosine.
#[inline]
#[must_use]
pub fn acosh(x: f64) -> f64 {
    libm::acosh(x)
}

/// Inverse hyperbolic tangent.
#[inline]
#[must_use]
pub fn atanh(x: f64) -> f64 {
    libm::atanh(x)
}

/// Exponential function.
#[inline]
#[must_use]
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// Natural logarithm.
#[inline]
#[must_use]
pub fn ln(x: f64) -> f64 {
    libm::log(x)
}

/// Sine and cosine, as `(sin, cos)`.
#[inline]
#[must_use]
pub fn sin_cos(x: f64) -> (f64, f64) {
    libm::sincos(x)
}

/// Angle of the point `(x, y)`, in `[-π, π]`.
#[inline]
#[must_use]
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// `x` raised to the power `y`.
#[inline]
#[must_use]
pub fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

/// Length of the vector `(x, y)`, correctly rounded and without
/// intermediate overflow, so it matches upstream on every platform.
#[must_use]
pub fn hypot(x: f64, y: f64) -> f64 {
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    let (big, small) = if x.abs() < y.abs() {
        (y.abs(), x.abs())
    } else {
        (x.abs(), y.abs())
    };
    if big == 0.0 {
        return 0.0;
    }
    // Exact power of two that moves `big` into `[1, 2)`.
    let shift = {
        let biased = ((big.to_bits() >> 52) & 0x7ff) as i32;
        if biased == 0 {
            // Subnormal: an exact upscale by 2^52 first.
            let up = big * 4_503_599_627_370_496.0;
            (((up.to_bits() >> 52) & 0x7ff) as i32) - 1023 - 52
        } else {
            biased - 1023
        }
    };
    let factor = two_to_the(shift);
    // Exact, unless `small` underflows, in which case its square vanishes
    // as it should.
    let big = big / factor;
    let small = small / factor;
    // Exact sum of the scaled squares, as `sum + err`.
    let (square_big, err_big) = two_product(big, big);
    let (square_small, err_small) = two_product(small, small);
    let (sum, err_sum) = two_sum(square_big, square_small);
    let err = err_big + err_small + err_sum;
    // Correctly rounded square root, plus one Newton correction for `err`.
    let mut root = sum.sqrt();
    let (back, err_back) = two_product(root, root);
    root += ((sum - back) + (err - err_back)) / (root + root);
    // Exact, unless the true result overflows or underflows, which then
    // rounds correctly.
    root * factor
}

/// The exact power of two `2^n`, for `-1074 <= n <= 1023`.
fn two_to_the(n: i32) -> f64 {
    if n >= -1022 {
        f64::from_bits(((n + 1023) as u64) << 52)
    } else {
        f64::from_bits(1u64 << (n + 1074) as u32)
    }
}

/// Exact product `a * b`, as `(product, err)` without `mul_add`.
fn two_product(a: f64, b: f64) -> (f64, f64) {
    const SPLIT: f64 = 134_217_729.0; // 2^27 + 1
    let product = a * b;
    let a_big = SPLIT * a;
    let a_high = a_big - (a_big - a);
    let a_low = a - a_high;
    let b_big = SPLIT * b;
    let b_high = b_big - (b_big - b);
    let b_low = b - b_high;
    let err = ((a_high * b_high - product) + a_high * b_low + a_low * b_high) + a_low * b_low;
    (product, err)
}

/// Exact sum `a + b`, as `(sum, err)`.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let a_round = sum - b;
    let b_round = sum - a_round;
    (sum, (a - a_round) + (b - b_round))
}

/// Cube root.
#[inline]
#[must_use]
pub fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}

/// Remainder of `x` divided by `y`, with the quotient rounded to even.
///
/// This is exact, so the result matches the C library bit for bit.
#[inline]
#[must_use]
pub fn remainder(x: f64, y: f64) -> f64 {
    libm::remainder(x, y)
}

/// Remainder of `x` divided by `y` with the low bits of the quotient.
///
/// This is exact, so the result matches the C library bit for bit.
#[inline]
#[must_use]
pub fn remquo(x: f64, y: f64) -> (f64, i32) {
    libm::remquo(x, y)
}

/// Remainder of `x` divided by `y`, with the quotient truncated.
///
/// This is exact, so the result matches the C library bit for bit.
#[inline]
#[must_use]
pub fn fmod(x: f64, y: f64) -> f64 {
    libm::fmod(x, y)
}
