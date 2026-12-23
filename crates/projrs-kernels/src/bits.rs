//! Tests on the bits of a number.
//!
//! Drivers fold `x != x` to false, so comparisons cannot find a NaN.

use cubecl::prelude::*;

const WITHOUT_SIGN: u64 = 0x7fff_ffff_ffff_ffff;
const SIGN: u64 = 0x8000_0000_0000_0000;
const INFINITY: u64 = 0x7ff0_0000_0000_0000;
const NAN: u64 = 0x7ff8_0000_0000_0000;

#[cube]
pub fn is_nan(x: f64) -> bool {
    (u64::reinterpret(x) & WITHOUT_SIGN) > INFINITY
}

/// Whether `x` is neither NaN nor infinite.
#[cube]
pub fn is_finite(x: f64) -> bool {
    (u64::reinterpret(x) & WITHOUT_SIGN) < INFINITY
}

#[cube]
pub fn is_positive_infinity(x: f64) -> bool {
    u64::reinterpret(x) == INFINITY
}

/// Whether the sign bit is set, also for -0.
#[cube]
pub fn is_sign_negative(x: f64) -> bool {
    (u64::reinterpret(x) & SIGN) != 0u64
}

#[cube]
pub fn infinity() -> f64 {
    f64::reinterpret(INFINITY)
}

#[cube]
pub fn nan() -> f64 {
    f64::reinterpret(NAN)
}

/// The size of `size` with the sign of `sign`.
#[cube]
pub fn copysign(size: f64, sign: f64) -> f64 {
    f64::reinterpret((u64::reinterpret(size) & WITHOUT_SIGN) | (u64::reinterpret(sign) & SIGN))
}

#[cube]
pub fn abs(x: f64) -> f64 {
    f64::reinterpret(u64::reinterpret(x) & WITHOUT_SIGN)
}

#[cube]
pub fn is_nan_f32(x: f32) -> bool {
    (u32::reinterpret(x) & 0x7fff_ffffu32) > 0x7f80_0000u32
}
