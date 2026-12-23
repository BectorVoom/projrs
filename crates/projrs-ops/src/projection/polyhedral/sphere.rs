// Upstream: PROJ/src/sphere.h

//! Geometry of unit vectors.

use projrs_core::float_math::{atan2, sin};

use super::vec3::Vec3;

pub(super) fn triple_product(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    a.dot(b.cross(c))
}

/// `dot(b, c × d) a - dot(a, c × d) b`, for the intersection of great circles.
pub(super) fn quadruple_product(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Vec3 {
    let cross_cd = c.cross(d);
    let tp_acd = a.dot(cross_cd);
    let tp_bcd = b.dot(cross_cd);
    b.scale(tp_acd).subtract(a.scale(tp_bcd))
}

pub(super) fn slerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    let gamma = a.angle(b);
    if gamma == 0.0 {
        return a.lerp(b, t);
    }
    let sin_gamma = sin(gamma);
    let wa = sin((1.0 - t) * gamma) / sin_gamma;
    let wb = sin(t * gamma) / sin_gamma;
    a.scale(wa).add(b.scale(wb))
}

/// Signed spherical excess of a triangle.
pub(super) fn triangle_area(v1: Vec3, v2: Vec3, v3: Vec3) -> f64 {
    let numerator = triple_product(v1, v2, v3);
    let denominator = 1.0 + v1.dot(v2) + v2.dot(v3) + v3.dot(v1);
    2.0 * atan2(numerator, denominator)
}
