// Upstream: PROJ/src/projections/merc.cpp

use cubecl::prelude::*;

use crate::latitude::tan_latitude_from_sinh_isometric;
use crate::point::{Point, moved};
use crate::transcendental::{asinh, atan, atanh, sin_cos, sinh, tan};

#[cube]
pub fn project(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let e = parameters[at + 1];
    let latitude = sin_cos(point.y);
    let isometric = fma(
        -e,
        atanh(e * latitude.sin),
        asinh(latitude.sin / latitude.cos),
    );
    moved(point, scale * point.x, scale * isometric)
}

#[cube]
pub fn unproject(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let tangent = tan_latitude_from_sinh_isometric(sinh(point.y / scale), parameters[at + 1]);
    moved(point, point.x / scale, atan(tangent))
}

#[cube]
pub fn project_sphere(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    moved(point, scale * point.x, scale * asinh(tan(point.y)))
}

#[cube]
pub fn unproject_sphere(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    moved(point, point.x / scale, atan(sinh(point.y / scale)))
}
