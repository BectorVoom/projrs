// Upstream: PROJ/src/projections/lcc.cpp
//! `lcc`, as in `projrs_ops::projection::lcc`.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use cubecl::prelude::*;
use projrs_core::TransformError;

use crate::bits::{abs, copysign};
use crate::latitude::{exp_neg_isometric, latitude_from_exp_neg_isometric};
use crate::point::{Point, failed_if, moved};
use crate::status;
use crate::transcendental::{atan, atan2, hypot, pow, sin, sin_cos, tan};

/// Angles closer than this are treated as equal, in radians.
const ANGLE_TOLERANCE: f64 = 1e-10;

#[cube]
fn is_pole(latitude: f64) -> bool {
    abs(abs(latitude) - FRAC_PI_2) < ANGLE_TOLERANCE
}

#[cube]
pub fn project(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let e = parameters[at + 1];
    let n = parameters[at + 2];
    let origin_radius = parameters[at + 3];
    let radius_factor = parameters[at + 4];
    let at_pole = is_pole(point.y);
    let t = exp_neg_isometric(point.y, sin(point.y), e);
    let radius = select(at_pole, 0.0f64, radius_factor * pow(t, n));
    let angle = sin_cos(point.x * n);
    failed_if(
        moved(
            point,
            scale * (radius * angle.sin),
            scale * fma(radius, -angle.cos, origin_radius),
        ),
        at_pole && point.y * n <= 0.0f64,
        comptime!(status::code(TransformError::OutsideDomain)),
    )
}

#[cube]
pub fn unproject(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let e = parameters[at + 1];
    let n = parameters[at + 2];
    let origin_radius = parameters[at + 3];
    let radius_factor = parameters[at + 4];
    let sign = parameters[at + 5];
    let x = point.x / scale;
    let y = origin_radius - point.y / scale;
    let radius = hypot(x, y);
    // A negative cone mirrors the plane, as on the CPU.
    let radius = radius * sign;
    let x = x * sign;
    let y = y * sign;
    let t = pow(radius / radius_factor, 1.0f64 / n);
    let latitude = latitude_from_exp_neg_isometric(t, e);
    let is_zero = radius == 0.0f64;
    moved(
        point,
        select(is_zero, 0.0f64, atan2(x, y) / n),
        select(is_zero, copysign(FRAC_PI_2, n), latitude),
    )
}

#[cube]
pub fn project_sphere(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let n = parameters[at + 1];
    let origin_radius = parameters[at + 2];
    let radius_factor = parameters[at + 3];
    let at_pole = is_pole(point.y);
    let half = fma(0.5f64, point.y, FRAC_PI_4);
    let radius = select(at_pole, 0.0f64, radius_factor * pow(tan(half), -n));
    let angle = sin_cos(point.x * n);
    failed_if(
        moved(
            point,
            scale * (radius * angle.sin),
            scale * fma(radius, -angle.cos, origin_radius),
        ),
        at_pole && point.y * n <= 0.0f64,
        comptime!(status::code(TransformError::OutsideDomain)),
    )
}

#[cube]
pub fn unproject_sphere(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let n = parameters[at + 1];
    let origin_radius = parameters[at + 2];
    let radius_factor = parameters[at + 3];
    let sign = parameters[at + 4];
    let x = point.x / scale;
    let y = origin_radius - point.y / scale;
    let radius = hypot(x, y);
    let radius = radius * sign;
    let x = x * sign;
    let y = y * sign;
    let latitude = fma(
        atan(pow(
            radius_factor / select(radius == 0.0f64, 1.0f64, radius),
            1.0f64 / n,
        )),
        2.0f64,
        -FRAC_PI_2,
    );
    let is_zero = radius == 0.0f64;
    moved(
        point,
        select(is_zero, 0.0f64, atan2(x, y) / n),
        select(is_zero, copysign(FRAC_PI_2, n), latitude),
    )
}
