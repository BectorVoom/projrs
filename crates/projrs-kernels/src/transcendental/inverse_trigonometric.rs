use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use cubecl::prelude::*;

use crate::bits::{abs, copysign, is_finite, is_nan, is_sign_negative, nan};

/// π/2 minus its nearest f64.
const PIO2_LOW: f64 = 6.123_233_995_736_766e-17;

/// The odd part of the arctangent, for arguments up to 7/16.
#[cube]
fn atan_rest(x: f64) -> f64 {
    let z = x * x;
    let mut p = 1.628_582_011_536_578_2e-2f64;
    p = fma(p, z, -3.653_157_274_421_691_6e-2f64);
    p = fma(p, z, 4.976_877_994_615_932_4e-2f64);
    p = fma(p, z, -5.833_570_133_790_573e-2f64);
    p = fma(p, z, 6.661_073_137_387_531e-2f64);
    p = fma(p, z, -7.691_876_205_044_83e-2f64);
    p = fma(p, z, 9.090_887_133_436_507e-2f64);
    p = fma(p, z, -1.111_111_040_546_235_6e-1f64);
    p = fma(p, z, 1.428_571_427_250_346_6e-1f64);
    p = fma(p, z, -1.999_999_999_987_648_3e-1f64);
    p = fma(p, z, 3.333_333_333_333_293e-1f64);
    -(p * z * x)
}

/// Arctangent of `y / x` for two numbers that are not negative.
#[cube]
fn atan_of_ratio(y: f64, x: f64) -> f64 {
    // Moves the ratio into the range from -7/16 to 7/16.
    let mut top = y;
    let mut bottom = x;
    let mut high = 0.0f64;
    let mut low = 0.0f64;
    if y > 2.4375f64 * x {
        top = -x;
        bottom = y;
        high = FRAC_PI_2;
        low = PIO2_LOW;
    } else if y > 1.1875f64 * x {
        top = fma(x, -1.5f64, y);
        bottom = fma(y, 1.5f64, x);
        high = 9.827_937_232_473_29e-1f64;
        low = 1.390_331_103_123_099_8e-17f64;
    } else if y > 0.6875f64 * x {
        top = y - x;
        bottom = y + x;
        high = FRAC_PI_4;
        low = 3.061_616_997_868_383e-17f64;
    } else if y > 0.4375f64 * x {
        top = fma(y, 2.0f64, -x);
        bottom = fma(x, 2.0f64, y);
        high = 4.636_476_090_008_061e-1f64;
        low = 2.269_877_745_296_168_7e-17f64;
    }
    let ratio = top / bottom;
    high + (ratio + (atan_rest(ratio) + low))
}

/// Arctangent.
#[cube]
pub fn atan(x: f64) -> f64 {
    let size = abs(x);
    let is_large = size > 1.0e17f64;
    let value = atan_of_ratio(select(is_large, 1.0f64, size), 1.0f64);
    let value = copysign(select(is_large, FRAC_PI_2, value), x);
    select(is_nan(x), x, value)
}

/// Angle of the point `(x, y)`, from -π to π. NaN if a value is infinite, so that the
/// CPU decides.
#[cube]
pub fn atan2(y: f64, x: f64) -> f64 {
    let height = abs(y);
    let width = abs(x);
    let is_origin = height == 0.0f64 && width == 0.0f64;
    // Only the ratio counts, and a scale keeps the products away from the limits.
    let big = select(height > width, height, width);
    let scale = 1.0f64 / select(is_origin, 1.0f64, big);
    let is_tiny = big < 1.0e-290f64;
    let scale = select(is_tiny, 1.0f64, scale);
    let bottom = select(is_origin, 1.0f64, width * scale);
    let angle = atan_of_ratio(height * scale, bottom);
    let angle = select(
        is_sign_negative(x),
        PI - (angle - 1.224_646_799_147_353_2e-16f64),
        angle,
    );
    let is_usable = is_finite(x) && is_finite(y);
    select(is_usable, copysign(angle, y), nan())
}

/// `(asin(x) - x) / x` for `z = x * x` up to 1/4.
#[cube]
fn asin_rest(z: f64) -> f64 {
    let mut p = 3.479_331_075_960_212e-5f64;
    p = fma(p, z, 7.915_349_942_898_145e-4f64);
    p = fma(p, z, -4.005_553_450_067_941e-2f64);
    p = fma(p, z, 2.012_125_321_348_629_3e-1f64);
    p = fma(p, z, -3.255_658_186_224_009e-1f64);
    p = fma(p, z, 1.666_666_666_666_666_6e-1f64);
    let mut q = 7.703_815_055_590_194e-2f64;
    q = fma(q, z, -6.882_839_716_054_533e-1f64);
    q = fma(q, z, 2.020_945_760_233_505_7f64);
    q = fma(q, z, -2.403_394_911_734_414f64);
    q = fma(q, z, 1.0f64);
    z * p / q
}

/// Arcsine. NaN outside -1 to 1.
#[cube]
pub fn asin(x: f64) -> f64 {
    let size = abs(x);
    let is_inner = size < 0.5f64;
    let half = (1.0f64 - size) * 0.5f64;
    let z = select(is_inner, size * size, half);
    let root = select(
        is_inner,
        size,
        Sqrt::sqrt(select(half < 0.0f64, 0.0f64, half)),
    );
    let part = fma(root, asin_rest(z), root);
    let value = select(is_inner, part, FRAC_PI_2 - fma(2.0f64, part, -PIO2_LOW));
    let is_usable = size <= 1.0f64 && !is_nan(x);
    select(is_usable, copysign(value, x), nan())
}

/// Arccosine. NaN outside -1 to 1.
#[cube]
pub fn acos(x: f64) -> f64 {
    let size = abs(x);
    let is_inner = size < 0.5f64;
    let half = (1.0f64 - size) * 0.5f64;
    let z = select(is_inner, size * size, half);
    let root = select(is_inner, x, Sqrt::sqrt(select(half < 0.0f64, 0.0f64, half)));
    let part = fma(root, asin_rest(z), root);
    let outer = select(is_sign_negative(x), fma(-2.0f64, part, PI), 2.0f64 * part);
    let value = select(is_inner, FRAC_PI_2 - (part - PIO2_LOW), outer);
    let is_usable = size <= 1.0f64 && !is_nan(x);
    select(is_usable, value, nan())
}
