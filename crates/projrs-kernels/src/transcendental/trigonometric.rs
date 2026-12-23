use cubecl::prelude::*;

use crate::bits::{abs, is_nan, nan};

/// Larger angles give NaN, so that the CPU transforms them. Up to here, the first two
/// products of the range reduction are exact.
const MAX_ANGLE: f64 = 1.0e5;

const TWO_OVER_PI: f64 = std::f64::consts::FRAC_2_PI;
/// π/2 in three parts. The first two have 33 bits each.
const PIO2_1: f64 = 1.570_796_326_734_125_6;
const PIO2_2: f64 = 6.077_100_506_303_966e-11;
const PIO2_3: f64 = 2.022_266_248_795_950_7e-21;

/// Sine and cosine of the same angle.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
pub struct SinCos {
    pub sin: f64,
    pub cos: f64,
}

/// Sine between -π/4 and π/4.
#[cube]
fn sin_near_zero(x: f64) -> f64 {
    let z = x * x;
    let mut p = 1.589_690_995_211_55e-10f64;
    p = fma(p, z, -2.505_076_025_340_686_3e-8f64);
    p = fma(p, z, 2.755_731_370_707_007e-6f64);
    p = fma(p, z, -1.984_126_982_985_795e-4f64);
    p = fma(p, z, 8.333_333_333_322_49e-3f64);
    p = fma(p, z, -1.666_666_666_666_663_2e-1f64);
    // The sum would lose the sign of -0.
    select(z == 0.0f64, x, fma(z * x, p, x))
}

/// Cosine between -π/4 and π/4.
#[cube]
fn cos_near_zero(x: f64) -> f64 {
    let z = x * x;
    let mut p = fma(
        z,
        -1.135_964_755_778_819_5e-11f64,
        2.087_572_321_298_175e-9f64,
    );
    p = fma(p, z, -2.755_731_435_139_066_3e-7f64);
    p = fma(p, z, 2.480_158_728_947_673e-5f64);
    p = fma(p, z, -1.388_888_888_887_411e-3f64);
    p = fma(p, z, 4.166_666_666_666_66e-2f64);
    fma(z * z, p, fma(z, -0.5f64, 1.0f64))
}

/// Sine and cosine. NaN beyond ±100,000.
#[cube]
pub fn sin_cos(x: f64) -> SinCos {
    let turns = Floor::floor(fma(x, TWO_OVER_PI, 0.5f64));
    let mut rest = fma(turns, -PIO2_1, x);
    rest = fma(turns, -PIO2_2, rest);
    rest = fma(turns, -PIO2_3, rest);
    let s = sin_near_zero(rest);
    let c = cos_near_zero(rest);
    // Large and invalid values do not fit into an integer.
    let is_usable = abs(x) <= MAX_ANGLE && !is_nan(x);
    let quadrant = i32::cast_from(select(is_usable, turns, 0.0f64)) & 3i32;
    let is_swapped = (quadrant & 1i32) == 1i32;
    let sin = select(is_swapped, c, s);
    let cos = select(is_swapped, s, c);
    SinCos {
        sin: select(is_usable, select(quadrant >= 2i32, -sin, sin), nan()),
        cos: select(
            is_usable,
            select(quadrant == 1i32 || quadrant == 2i32, -cos, cos),
            nan(),
        ),
    }
}

/// Sine. NaN beyond ±100,000.
#[cube]
pub fn sin(x: f64) -> f64 {
    sin_cos(x).sin
}

/// Cosine. NaN beyond ±100,000.
#[cube]
pub fn cos(x: f64) -> f64 {
    sin_cos(x).cos
}

/// Tangent. NaN beyond ±100,000.
#[cube]
pub fn tan(x: f64) -> f64 {
    let both = sin_cos(x);
    both.sin / both.cos
}
