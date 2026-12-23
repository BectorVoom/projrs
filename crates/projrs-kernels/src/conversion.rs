// Upstream: PROJ/src/conversions/cart.cpp
// Upstream: PROJ/src/conversions/axisswap.cpp
// Upstream: PROJ/src/fwd.cpp
// Upstream: PROJ/src/inv.cpp

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use cubecl::prelude::*;
use projrs_core::TransformError;

use crate::bits::{abs, copysign, is_positive_infinity, nan};
use crate::point::{Point, failed_if, moved, moved_in_space};
use crate::status;
use crate::transcendental::{atan, atan2, sin_cos, tan};

/// As in `projrs_ops::step`.
const LATITUDE_TOLERANCE: f64 = 1e-12;
const MAX_LONGITUDE: f64 = 10.0;

/// The point with another time.
#[cube]
fn with_time(point: Point, t: f64) -> Point {
    Point {
        x: point.x,
        y: point.y,
        z: point.z,
        t,
        status: point.status,
    }
}

#[cube]
pub fn component(point: Point, #[comptime] component: u8) -> f64 {
    match component {
        0 => point.x,
        1 => point.y,
        2 => point.z,
        _ => point.t,
    }
}

#[cube]
pub fn with_component(point: Point, #[comptime] component: u8, value: f64) -> Point {
    match component {
        0 => moved(point, value, point.y),
        1 => moved(point, point.x, value),
        2 => moved_in_space(point, point.x, point.y, value),
        _ => with_time(point, value),
    }
}

#[cube]
pub fn set_time(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    with_time(point, parameters[at])
}

#[cube]
pub fn zero_infinite_time(point: Point) -> Point {
    with_time(
        point,
        select(is_positive_infinity(point.t), 0.0f64, point.t),
    )
}

/// Beyond this longitude, the rounding of a turn could be seen in the result.
const MAX_TURNED_LONGITUDE: f64 = 1000.0;

/// The longitude between -π and π. NaN beyond ±1000, so that the CPU decides.
#[cube]
pub fn in_range(longitude: f64) -> f64 {
    let shifted = longitude + PI;
    let moved = fma(-TAU, Floor::floor(shifted / TAU), shifted) - PI;
    let moved = select(abs(longitude) > MAX_TURNED_LONGITUDE, nan(), moved);
    select(abs(longitude) < PI + 1e-12f64, longitude, moved)
}

#[cube]
pub fn check_geographic(point: Point, #[comptime] keeps_range: bool) -> Point {
    let size = abs(point.y);
    let is_invalid = size - FRAC_PI_2 > LATITUDE_TOLERANCE
        || abs(point.x) > MAX_LONGITUDE
        || is_positive_infinity(point.z);
    let latitude = select(size > FRAC_PI_2, copysign(FRAC_PI_2, point.y), point.y);
    let longitude = if keeps_range {
        point.x
    } else {
        select(abs(point.x) > PI, in_range(point.x), point.x)
    };
    failed_if(
        moved(point, longitude, latitude),
        is_invalid,
        comptime!(status::code(TransformError::InvalidCoordinate)),
    )
}

#[cube]
pub fn normalize_longitude(point: Point) -> Point {
    moved(point, in_range(point.x), point.y)
}

#[cube]
pub fn center_longitude(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let center = parameters[at];
    moved(point, center + in_range(point.x - center), point.y)
}

#[cube]
pub fn scale_latitude(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let is_at_pole = abs(point.y) > FRAC_PI_2 - 1e-9f64;
    let latitude = atan(parameters[at] * tan(point.y));
    moved(point, point.x, select(is_at_pole, point.y, latitude))
}

#[cube]
pub fn add_then_scale(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    moved_in_space(
        point,
        parameters[at + 3] * (point.x + parameters[at]),
        parameters[at + 4] * (point.y + parameters[at + 1]),
        parameters[at + 5] * (point.z + parameters[at + 2]),
    )
}

#[cube]
pub fn scale_then_add(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    moved_in_space(
        point,
        fma(parameters[at], point.x, parameters[at + 3]),
        fma(parameters[at + 1], point.y, parameters[at + 4]),
        fma(parameters[at + 2], point.z, parameters[at + 5]),
    )
}

/// The component that an entry of `SwapAxes` names.
#[cube]
fn swapped(point: Point, #[comptime] source: i8) -> f64 {
    let value = component(point, comptime!(source.unsigned_abs() - 1));
    if comptime!(source < 0) { -value } else { value }
}

#[cube]
pub fn swap_axes(point: Point, #[comptime] sources: [i8; 4]) -> Point {
    Point {
        x: swapped(point, comptime!(sources[0])),
        y: swapped(point, comptime!(sources[1])),
        z: swapped(point, comptime!(sources[2])),
        t: swapped(point, comptime!(sources[3])),
        status: point.status,
    }
}

/// Radius of curvature in the prime vertical.
#[cube]
fn normal_radius(a: f64, es: f64, sin: f64) -> f64 {
    a / Sqrt::sqrt(fma(-es * sin, sin, 1.0f64))
}

#[cube]
pub fn cartesian_forward(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let a = parameters[at];
    let es = parameters[at + 1];
    let latitude = sin_cos(point.y);
    let longitude = sin_cos(point.x);
    let normal = normal_radius(a, es, latitude.sin);
    let distance = (normal + point.z) * latitude.cos;
    moved_in_space(
        point,
        distance * longitude.cos,
        distance * longitude.sin,
        fma(normal, 1.0f64 - es, point.z) * latitude.sin,
    )
}

/// Distance from the center to the surface.
#[cube]
fn geocentric_radius(a: f64, axis_ratio: f64, cos: f64, sin: f64) -> f64 {
    let ratio_squared = axis_ratio * axis_ratio;
    let cos_squared = cos * cos;
    let scaled_sin_squared = ratio_squared * sin * sin;
    a * Sqrt::sqrt(
        fma(ratio_squared, scaled_sin_squared, cos_squared) / (cos_squared + scaled_sin_squared),
    )
}

#[cube]
pub fn cartesian_inverse(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let a = parameters[at];
    let es = parameters[at + 1];
    let axis_ratio = 1.0f64 - parameters[at + 2];
    let e2s = parameters[at + 3];
    let per_axis = 1.0f64 / a;
    let x = point.x * per_axis;
    let y = point.y * per_axis;
    let z = point.z * per_axis;
    let axis_distance = Sqrt::sqrt(fma(x, x, y * y));

    let scaled_distance = axis_distance * axis_ratio;
    let length = Sqrt::sqrt(fma(z, z, scaled_distance * scaled_distance));
    let is_center = length == 0.0f64;
    let per_length = 1.0f64 / select(is_center, 1.0f64, length);
    let c = select(is_center, 1.0f64, scaled_distance * per_length);
    let s = select(is_center, 0.0f64, z * per_length);

    let y_latitude = fma(e2s * axis_ratio * s * s, s, z);
    let x_latitude = fma(-es * c * c, c, axis_distance);
    let length = Sqrt::sqrt(fma(y_latitude, y_latitude, x_latitude * x_latitude));
    let is_center = length == 0.0f64;
    let per_length = 1.0f64 / select(is_center, 1.0f64, length);
    // Close to the center there is no single solution.
    let is_inner = x_latitude <= 0.0f64;
    let sign = select(point.z >= 0.0f64, 1.0f64, -1.0f64);
    let cos = select(is_inner, 0.0f64, x_latitude * per_length);
    let sin = select(is_inner, sign, y_latitude * per_length);
    let tangent = y_latitude / select(is_inner, 1.0f64, x_latitude);
    let latitude = select(is_inner, sign * FRAC_PI_2, atan(tangent));

    let is_polar = cos < 1e-6f64;
    let polar = abs(point.z) - geocentric_radius(a, axis_ratio, cos, sin);
    let usual = a * axis_distance / select(is_polar, 1.0f64, cos) - normal_radius(a, es, sin);
    moved_in_space(point, atan2(y, x), latitude, select(is_polar, polar, usual))
}
