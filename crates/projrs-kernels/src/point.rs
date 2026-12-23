use cubecl::prelude::*;
use projrs_core::TransformError;

use crate::bits::nan;
use crate::status;

/// A point while a kernel works on it.
#[derive(CubeType, CubeTypeMut, Clone, Copy)]
#[expand(derive(Clone, Copy))]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub t: f64,
    /// One of the numbers in [`status`].
    pub status: u32,
}

/// The number itself, and not the variable that holds it.
#[cube]
fn read(x: f64) -> f64 {
    f64::reinterpret(u64::reinterpret(x))
}

/// The values of a point at this moment.
///
/// `CubeCL` puts a `let mut` variable into a structure without reading it. A point made
/// from the fields of `point` would change while it is assigned to `point`.
#[cube]
pub fn snapshot(point: Point) -> Point {
    Point {
        x: read(point.x),
        y: read(point.y),
        z: read(point.z),
        t: read(point.t),
        status: point.status,
    }
}

/// The point with other horizontal coordinates.
#[cube]
pub fn moved(point: Point, x: f64, y: f64) -> Point {
    Point {
        x,
        y,
        z: point.z,
        t: point.t,
        status: point.status,
    }
}

/// The point with other coordinates in space.
#[cube]
pub fn moved_in_space(point: Point, x: f64, y: f64, z: f64) -> Point {
    Point {
        x,
        y,
        z,
        t: point.t,
        status: point.status,
    }
}

/// The point with `code` as its status if `is_failed`.
#[cube]
pub fn failed_if(point: Point, is_failed: bool, code: u32) -> Point {
    Point {
        x: point.x,
        y: point.y,
        z: point.z,
        t: point.t,
        status: select(
            is_failed && point.status == status::READY,
            code,
            point.status,
        ),
    }
}

/// The point, which has no place in the projection if `is_outside`.
#[cube]
pub fn outside_if(point: Point, is_outside: bool) -> Point {
    let code = comptime!(status::code(TransformError::OutsideDomain));
    failed_if(point, is_outside, code)
}

/// The point at `(x, y)`, or NaN for the CPU.
#[cube]
pub fn left_to_cpu_if(point: Point, is_left: bool, x: f64, y: f64) -> Point {
    moved(point, select(is_left, nan(), x), select(is_left, nan(), y))
}
