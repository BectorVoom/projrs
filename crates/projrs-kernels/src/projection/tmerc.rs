// Upstream: PROJ/src/projections/tmerc.cpp

use std::f64::consts::FRAC_PI_2;

use cubecl::prelude::*;
use projrs_core::TransformError;

use crate::bits::{abs, copysign};
use crate::latitude::convert_latitude;
use crate::point::{Point, failed_if, moved};
use crate::status;
use crate::transcendental::{asinh, atan2, exp, hypot, sin_cos, sinh};

/// Largest easting of the Poder/Engsager series, about 150° of longitude.
const MAX_NORMALIZED_EASTING: f64 = 2.623_395_162_778;

/// The point with new coordinates, or outside the domain.
#[cube]
fn moved_or_outside(point: Point, x: f64, y: f64, is_outside: bool) -> Point {
    let code = comptime!(status::code(TransformError::OutsideDomain));
    failed_if(moved(point, x, y), is_outside, code)
}

#[cube]
pub fn project_sphere(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at + 1];
    let latitude = sin_cos(point.y);
    let longitude = sin_cos(point.x);
    let b = latitude.cos * longitude.sin;
    let is_outside = abs(abs(b) - 1.0f64) <= 1e-10f64;
    let tangent = latitude.sin / latitude.cos;
    let x = scale * asinh(longitude.sin / hypot(tangent, longitude.cos));
    let y = atan2(latitude.sin, latitude.cos * longitude.cos);
    moved_or_outside(point, x, scale * (y - parameters[at]), is_outside)
}

#[cube]
pub fn unproject_sphere(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at + 1];
    let g = sinh(point.x / scale);
    let d = sin_cos(parameters[at] + point.y / scale);
    // An infinite `g` makes both angles NaN, so that the CPU decides.
    moved(point, atan2(g, d.cos), atan2(d.sin, hypot(g, d.cos)))
}

#[cube]
pub fn project_approximate(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let es = parameters[at + 1];
    let latitude = sin_cos(point.y);
    let is_outside = abs(point.x) > FRAC_PI_2;
    let is_pole = abs(latitude.cos) <= 1e-10f64;
    let tangent = select(
        is_pole,
        0.0f64,
        latitude.sin / select(is_pole, 1.0f64, latitude.cos),
    );
    let t = tangent * tangent;
    let flat = latitude.cos * point.x;
    let als = flat * flat;
    let al = flat / Sqrt::sqrt(fma(-es * latitude.sin, latitude.sin, 1.0f64));
    let n = parameters[at + 2] * latitude.cos * latitude.cos;

    let x7 = als / 42.0f64 * fma(t, fma(t, 179.0f64 - t, -479.0f64), 61.0f64);
    let x5 = 0.05f64 * als * (fma(t, t - 18.0f64, 5.0f64) + fma(n, fma(-58.0f64, t, 14.0f64), x7));
    let x3 = als / 6.0f64 * (1.0f64 - t + n + x5);
    let x = scale * fma(al, x3, al);

    let y8 = als / 56.0f64 * fma(t, fma(t, 543.0f64 - t, -3111.0f64), 1385.0f64);
    let y6 =
        als / 30.0f64 * (fma(t, t - 58.0f64, 61.0f64) + fma(n, fma(-330.0f64, t, 270.0f64), y8));
    let y4 = als / 12.0f64 * (5.0f64 - t + fma(n, fma(4.0f64, n, 9.0f64), y6));
    let rectifying = convert_latitude(
        point.y,
        latitude.sin,
        latitude.cos,
        parameters,
        comptime!(at + 5),
    );
    let bend = latitude.sin * al * point.x * 0.5f64;
    let distance = fma(parameters[at + 4], rectifying, -parameters[at + 3]);
    let y = scale * (distance + fma(bend, y4, bend));
    moved_or_outside(point, x, y, is_outside)
}

#[cube]
pub fn unproject_approximate(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let es = parameters[at + 1];
    let rectifying = (parameters[at + 3] + point.y / scale) / parameters[at + 4];
    let start = sin_cos(rectifying);
    let phi = convert_latitude(
        rectifying,
        start.sin,
        start.cos,
        parameters,
        comptime!(at + 11),
    );
    let is_polar = abs(phi) >= FRAC_PI_2;
    let both = sin_cos(phi);
    let is_pole = abs(both.cos) <= 1e-10f64;
    let cos = select(is_pole, 1.0f64, both.cos);
    let tangent = select(is_pole, 0.0f64, both.sin / cos);
    let n = parameters[at + 2] * both.cos * both.cos;
    let remaining = fma(-es * both.sin, both.sin, 1.0f64);
    let d = point.x * Sqrt::sqrt(remaining) / scale;
    let con = remaining * tangent;
    let t = tangent * tangent;
    let ds = d * d;

    let p8 = ds / 56.0f64
        * fma(
            t,
            fma(t, fma(1575.0f64, t, 4095.0f64), 3633.0f64),
            1385.0f64,
        );
    let p6 = ds / 30.0f64
        * (fma(t, fma(45.0f64, t, fma(-252.0f64, n, 90.0f64)), 61.0f64) + fma(46.0f64, n, -p8));
    let p4 = ds / 12.0f64
        * (fma(t, fma(-9.0f64, n, 3.0f64), 5.0f64) + fma(n, fma(-4.0f64, n, 1.0f64), -p6));
    let latitude = fma(-(con * ds / (1.0f64 - es)) * 0.5f64, 1.0f64 - p4, phi);

    let l7 = ds / 42.0f64 * fma(t, fma(t, fma(720.0f64, t, 1320.0f64), 662.0f64), 61.0f64);
    let l5 = 0.05f64
        * ds
        * (fma(t, fma(24.0f64, t, fma(8.0f64, n, 28.0f64)), 5.0f64) + fma(6.0f64, n, -l7));
    let l3 = ds / 6.0f64 * (fma(2.0f64, t, 1.0f64) + n - l5);
    // At a pole within rounding, the CPU divides by a cosine near 0.
    let longitude = d * (1.0f64 - l3) / both.cos;
    moved(
        point,
        select(is_polar, 0.0f64, longitude),
        select(is_polar, copysign(FRAC_PI_2, point.y), latitude),
    )
}

/// The real and the imaginary part of a sum.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Complex {
    real: f64,
    imaginary: f64,
}

/// One step of the summation: `-before + factor * last + coefficient`.
#[cube]
fn clenshaw_step(before: Complex, last: Complex, factor: Complex, coefficient: f64) -> Complex {
    let real = fma(
        factor.real,
        last.real,
        fma(-factor.imaginary, last.imaginary, coefficient - before.real),
    );
    let imaginary = fma(
        factor.imaginary,
        last.real,
        fma(factor.real, last.imaginary, -before.imaginary),
    );
    Complex { real, imaginary }
}

/// Clenshaw summation of a sine series with a complex argument. `sine` and `cosine`
/// are for the real part of the argument, and the other two for the imaginary part.
#[cube]
fn complex_clenshaw(
    coefficients: &[f64],
    #[comptime] at: usize,
    sine: f64,
    cosine: f64,
    sinh: f64,
    cosh: f64,
) -> Complex {
    let factor = Complex {
        real: 2.0f64 * cosine * cosh,
        imaginary: -2.0f64 * sine * sinh,
    };
    let zero = Complex {
        real: 0.0f64,
        imaginary: 0.0f64,
    };
    let s5 = clenshaw_step(zero, zero, factor, coefficients[at + 5]);
    let s4 = clenshaw_step(zero, s5, factor, coefficients[at + 4]);
    let s3 = clenshaw_step(s5, s4, factor, coefficients[at + 3]);
    let s2 = clenshaw_step(s4, s3, factor, coefficients[at + 2]);
    let s1 = clenshaw_step(s3, s2, factor, coefficients[at + 1]);
    let s0 = clenshaw_step(s2, s1, factor, coefficients[at]);
    let r = sine * cosh;
    let i = cosine * sinh;
    Complex {
        real: fma(r, s0.real, -(i * s0.imaginary)),
        imaginary: fma(r, s0.imaginary, i * s0.real),
    }
}

#[cube]
pub fn project_exact(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let latitude = sin_cos(point.y);
    let conformal = convert_latitude(
        point.y,
        latitude.sin,
        latitude.cos,
        parameters,
        comptime!(at + 8),
    );
    let cn = sin_cos(conformal);
    let ce = sin_cos(point.x);
    let cos_cos = cn.cos * ce.cos;
    let northing = atan2(cn.sin, cos_cos);

    let inv_denom = 1.0f64 / hypot(cn.sin, cos_cos);
    let tan_ce = ce.sin * cn.cos * inv_denom;
    let easting = asinh(tan_ce);

    // Sines and cosines of twice the angles, from the values above.
    let two_inv_denom = 2.0f64 * inv_denom;
    let two_inv_denom_square = two_inv_denom * inv_denom;
    let r = cos_cos * two_inv_denom_square;
    let change = complex_clenshaw(
        parameters,
        comptime!(at + 20),
        cn.sin * r,
        fma(cos_cos, r, -1.0f64),
        tan_ce * two_inv_denom,
        two_inv_denom_square - 1.0f64,
    );
    let easting = easting + change.imaginary;
    let northing = northing + change.real;
    moved_or_outside(
        point,
        scale * easting,
        fma(scale, northing, parameters[at + 1]),
        abs(easting) > MAX_NORMALIZED_EASTING,
    )
}

#[cube]
pub fn unproject_exact(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let northing = (point.y - parameters[at + 1]) / scale;
    let easting = point.x / scale;
    let is_outside = abs(easting) > MAX_NORMALIZED_EASTING;
    let easting = select(is_outside, 0.0f64, easting);
    let half_exp = 0.5f64 * exp(2.0f64 * easting);
    let half_inv_exp = 0.25f64 / half_exp;
    let double = sin_cos(2.0f64 * northing);
    let change = complex_clenshaw(
        parameters,
        comptime!(at + 14),
        double.sin,
        double.cos,
        half_exp - half_inv_exp,
        half_exp + half_inv_exp,
    );
    let cn = sin_cos(northing + change.real);
    let sinh_ce = sinh(easting + change.imaginary);
    let longitude = atan2(sinh_ce, cn.cos);
    let modulus = hypot(sinh_ce, cn.cos);
    let radius = hypot(cn.sin, modulus);
    let latitude = convert_latitude(
        atan2(cn.sin, modulus),
        cn.sin / radius,
        modulus / radius,
        parameters,
        comptime!(at + 2),
    );
    moved_or_outside(point, longitude, latitude, is_outside)
}

/// The number of parameters of the approximate form.
const APPROXIMATE_PARAMETERS: usize = 17;

/// Both forms, and one of them for each point.
#[cube]
fn either(is_exact: bool, exact: Point, approximate: Point) -> Point {
    Point {
        x: select(is_exact, exact.x, approximate.x),
        y: select(is_exact, exact.y, approximate.y),
        z: exact.z,
        t: exact.t,
        status: select(is_exact, exact.status, approximate.status),
    }
}

#[cube]
pub fn project_auto(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let exact = project_exact(point, parameters, comptime!(at + APPROXIMATE_PARAMETERS));
    let approximate = project_approximate(point, parameters, at);
    either(
        abs(point.x) > 3.0f64 * projrs_core::DEG_TO_RAD,
        exact,
        approximate,
    )
}

#[cube]
pub fn unproject_auto(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let exact = unproject_exact(point, parameters, comptime!(at + APPROXIMATE_PARAMETERS));
    let approximate = unproject_approximate(point, parameters, at);
    // A parabola close to the meridian 3° from the center.
    let is_far = abs(point.x) > fma(-0.022f64 * point.y, point.y, 0.053f64);
    either(is_far, exact, approximate)
}
