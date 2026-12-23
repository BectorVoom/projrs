// Upstream: PROJ/src/projections/laea.cpp
//! `laea`, as in `projrs_ops::projection::laea`.
//!
//! On an ellipsoid, the parameters are the scaled radius, the factors for the distance,
//! `x`, and `y`, the sine and cosine of the authalic latitude of origin, the latitude of
//! origin, and the numbers of the authalic latitude. On a sphere, they are the sine and
//! cosine of the latitude of origin, and that latitude.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use cubecl::prelude::*;
use projrs_core::device_program::Aspect;

use crate::bits::abs;
use crate::latitude::{authalic_from_latitude, latitude_from_authalic};
use crate::point::{Point, left_to_cpu_if, moved, outside_if};
use crate::transcendental::{asin, atan2, hypot, sin, sin_cos};

const POLE_TOLERANCE: f64 = 1e-10;

/// Below these numbers, a square root or an arcsine makes rounding errors larger than
/// `gpu-strict`, and they differ from those of the CPU. It gets such points: those
/// within 130 km of the antipode, some within 9 km of a pole, and those at the rim of
/// the map.
const NEAR_ANTIPODE: f64 = 2e-4;
const NEAR_RIM: f64 = 1e-7;
const NEAR_POLE: f64 = 1e-6;

#[cube]
pub fn project(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
    #[comptime] has_series: bool,
) -> Point {
    let longitude = sin_cos(point.x);
    let authalic = authalic_from_latitude(point.y, parameters, comptime!(at + 7), has_series);
    let beta = sin_cos(authalic);
    if comptime!(matches!(aspect, Aspect::NorthPole | Aspect::SouthPole)) {
        project_from_pole(
            point,
            parameters[at + 9],
            beta.sin,
            comptime!(matches!(aspect, Aspect::SouthPole)),
        )
    } else {
        let x_factor = parameters[at + 2];
        let y_factor = parameters[at + 3];
        let toward = beta.cos * longitude.cos;
        if comptime!(matches!(aspect, Aspect::Equatorial)) {
            let b = 1.0f64 + toward;
            let root = Sqrt::sqrt(2.0f64 / b);
            let x = x_factor * root * beta.cos * longitude.sin;
            left_to_cpu_if(point, b < NEAR_ANTIPODE, x, root * beta.sin * y_factor)
        } else {
            let sin_beta = parameters[at + 4];
            let cos_beta = parameters[at + 5];
            let b = fma(cos_beta, toward, fma(sin_beta, beta.sin, 1.0f64));
            let root = Sqrt::sqrt(2.0f64 / b);
            let x = x_factor * root * beta.cos * longitude.sin;
            let up = fma(cos_beta, beta.sin, -(sin_beta * toward));
            left_to_cpu_if(point, b < NEAR_ANTIPODE, x, y_factor * root * up)
        }
    }
}

/// `sine` is that of the authalic latitude.
#[cube]
fn project_from_pole(
    point: Point,
    quotient_at_pole: f64,
    sine: f64,
    #[comptime] is_south: bool,
) -> Point {
    let longitude = sin_cos(point.x);
    let toward = if comptime!(is_south) { -sine } else { sine };
    let quotient = fma(-toward, quotient_at_pole, quotient_at_pole);
    let is_pole = quotient < 1e-15f64;
    let rho = Sqrt::sqrt(select(is_pole, 0.0f64, quotient));
    let y = if comptime!(is_south) {
        rho * longitude.cos
    } else {
        -rho * longitude.cos
    };
    let result = left_to_cpu_if(
        point,
        !is_pole && quotient < NEAR_RIM,
        select(is_pole, 0.0f64, rho * longitude.sin),
        select(is_pole, 0.0f64, y),
    );
    let from_other_pole = if comptime!(is_south) {
        point.y - FRAC_PI_2
    } else {
        FRAC_PI_2 + point.y
    };
    outside_if(result, abs(from_other_pole) < POLE_TOLERANCE)
}

#[cube]
pub fn unproject(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
    #[comptime] has_series: bool,
) -> Point {
    let origin = parameters[at + 6];
    if comptime!(matches!(aspect, Aspect::NorthPole | Aspect::SouthPole)) {
        let is_south = comptime!(matches!(aspect, Aspect::SouthPole));
        let y = if comptime!(is_south) {
            point.y
        } else {
            -point.y
        };
        let quotient = fma(point.x, point.x, y * y);
        let is_origin = quotient == 0.0f64;
        let north = 1.0f64 - quotient / parameters[at + 9];
        let sine = if comptime!(is_south) { -north } else { north };
        let latitude =
            latitude_from_authalic(asin(sine), parameters, comptime!(at + 7), has_series);
        // The noise is only at the other pole, which is the rim of the map.
        left_to_cpu_if(
            point,
            abs(north + 1.0f64) < NEAR_POLE,
            select(is_origin, 0.0f64, atan2(point.x, y)),
            select(is_origin, origin, latitude),
        )
    } else {
        let distance = parameters[at + 1];
        let x = point.x / distance;
        let y = point.y * distance;
        let rho = hypot(x, y);
        let is_origin = rho < POLE_TOLERANCE;
        let divisor = select(is_origin, 1.0f64, rho);
        let argument = 0.5f64 * rho / parameters[at];
        let angle = sin_cos(2.0f64 * asin(argument));
        let is_oblique = comptime!(matches!(aspect, Aspect::Oblique));
        let sine = if comptime!(is_oblique) {
            let up = y * angle.sin * parameters[at + 5] / divisor;
            fma(angle.cos, parameters[at + 4], up)
        } else {
            y * angle.sin / divisor
        };
        let along = if comptime!(is_oblique) {
            let down = y * parameters[at + 4] * angle.sin;
            fma(rho * parameters[at + 5], angle.cos, -down)
        } else {
            rho * angle.cos
        };
        let latitude =
            latitude_from_authalic(asin(sine), parameters, comptime!(at + 7), has_series);
        let is_noisy = abs(argument - 1.0f64) < NEAR_RIM || abs(abs(sine) - 1.0f64) < NEAR_POLE;
        let result = left_to_cpu_if(
            point,
            !is_origin && is_noisy,
            select(is_origin, 0.0f64, atan2(x * angle.sin, along)),
            select(is_origin, origin, latitude),
        );
        outside_if(result, argument >= 1.0f64 + NEAR_RIM)
    }
}

#[cube]
pub fn project_sphere(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    let longitude = sin_cos(point.x);
    if comptime!(matches!(aspect, Aspect::NorthPole | Aspect::SouthPole)) {
        let half = sin_cos(fma(-0.5f64, point.y, FRAC_PI_4));
        let is_south = comptime!(matches!(aspect, Aspect::SouthPole));
        let rho = if comptime!(is_south) {
            2.0f64 * half.cos
        } else {
            2.0f64 * half.sin
        };
        let y = if comptime!(is_south) {
            rho * longitude.cos
        } else {
            -rho * longitude.cos
        };
        outside_if(
            moved(point, rho * longitude.sin, y),
            abs(point.y + parameters[at + 2]) < POLE_TOLERANCE,
        )
    } else {
        let latitude = sin_cos(point.y);
        let toward = latitude.cos * longitude.cos;
        if comptime!(matches!(aspect, Aspect::Equatorial)) {
            let b = 1.0f64 + toward;
            let root = Sqrt::sqrt(2.0f64 / b);
            let x = root * latitude.cos * longitude.sin;
            left_to_cpu_if(point, b < NEAR_ANTIPODE, x, root * latitude.sin)
        } else {
            let sin_origin = parameters[at];
            let cos_origin = parameters[at + 1];
            let b = fma(cos_origin, toward, fma(sin_origin, latitude.sin, 1.0f64));
            let root = Sqrt::sqrt(2.0f64 / b);
            let x = root * latitude.cos * longitude.sin;
            let up = fma(cos_origin, latitude.sin, -(sin_origin * toward));
            left_to_cpu_if(point, b < NEAR_ANTIPODE, x, root * up)
        }
    }
}

#[cube]
pub fn unproject_sphere(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    let rho = hypot(point.x, point.y);
    let argument = rho * 0.5f64;
    let distance = 2.0f64 * asin(argument);
    let is_rim = abs(argument - 1.0f64) < NEAR_RIM;
    let result = if comptime!(matches!(aspect, Aspect::SouthPole)) {
        let longitude = atan2(point.x, point.y);
        left_to_cpu_if(point, is_rim, longitude, distance - FRAC_PI_2)
    } else if comptime!(matches!(aspect, Aspect::NorthPole)) {
        let longitude = atan2(point.x, -point.y);
        left_to_cpu_if(point, is_rim, longitude, FRAC_PI_2 - distance)
    } else {
        let angle = sin_cos(distance);
        let is_origin = rho <= POLE_TOLERANCE;
        let up = point.y * angle.sin / select(is_origin, 1.0f64, rho);
        if comptime!(matches!(aspect, Aspect::Equatorial)) {
            let along = angle.cos * rho;
            let longitude = atan2(point.x * angle.sin, along);
            left_to_cpu_if(
                point,
                is_rim || abs(abs(up) - 1.0f64) < NEAR_POLE,
                select(along == 0.0f64, 0.0f64, longitude),
                select(is_origin, 0.0f64, asin(up)),
            )
        } else {
            let sin_origin = parameters[at];
            let cos_origin = parameters[at + 1];
            let sine = fma(angle.cos, sin_origin, up * cos_origin);
            let latitude = select(is_origin, parameters[at + 2], asin(sine));
            let along = fma(-sin(latitude), sin_origin, angle.cos) * rho;
            let longitude = atan2(point.x * angle.sin * cos_origin, along);
            left_to_cpu_if(
                point,
                is_rim || !is_origin && abs(abs(sine) - 1.0f64) < NEAR_POLE,
                select(along == 0.0f64, 0.0f64, longitude),
                latitude,
            )
        }
    };
    outside_if(result, argument >= 1.0f64 + NEAR_RIM)
}
