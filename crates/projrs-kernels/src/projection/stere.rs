// Upstream: PROJ/src/projections/stere.cpp
//! The stereographic projection, as in `projrs_ops::projection`.
//!
//! The parameters are the scale, the sine and cosine of the center, the latitude
//! of origin, and the eccentricity.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use cubecl::prelude::*;
use projrs_core::device_program::Aspect;

use crate::bits::{abs, is_nan, nan};
use crate::latitude::exp_neg_isometric;
use crate::point::{Point, left_to_cpu_if, moved, outside_if};
use crate::transcendental::{asin, atan, atan2, hypot, pow, sin, sin_cos, tan};

/// As in `projrs_ops::projection::stere`.
const MODE_TOLERANCE: f64 = 1e-10;
const POLE_TOLERANCE: f64 = 1e-8;
const MAX_ITERATIONS: u32 = 8;
const CONVERGENCE: f64 = 1e-10;
/// Below this `1 + cos(distance from the center)`, about 29 km from the antipode,
/// the result is mostly rounding noise, which differs from that of the CPU. The CPU
/// transforms such points, and reports those outside the domain.
const NEAR_ANTIPODE: f64 = 1e-5;

/// The `ssfn_` factor of the setup.
#[cube]
fn conformal_factor(latitude: f64, sinphi: f64, eccentricity: f64) -> f64 {
    let scaled = sinphi * eccentricity;
    tan(0.5f64 * (FRAC_PI_2 + latitude))
        * pow((1.0f64 - scaled) / (1.0f64 + scaled), 0.5f64 * eccentricity)
}

#[cube]
pub fn project(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    match aspect {
        Aspect::Oblique => project_oblique(point, parameters, at),
        Aspect::Equatorial => project_equatorial(point, parameters, at),
        Aspect::NorthPole => project_polar(point, parameters, at, false),
        Aspect::SouthPole => project_polar(point, parameters, at, true),
    }
}

#[cube]
fn project_oblique(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let sin_center = parameters[at + 1];
    let cos_center = parameters[at + 2];
    let e = parameters[at + 4];
    let longitude = sin_cos(point.x);
    let sinphi = sin(point.y);
    let chi = fma(
        2.0f64,
        atan(conformal_factor(point.y, sinphi, e)),
        -FRAC_PI_2,
    );
    let x = sin_cos(chi);
    let sum = fma(
        cos_center * x.cos,
        longitude.cos,
        fma(sin_center, x.sin, 1.0f64),
    );
    let is_near = sum < NEAR_ANTIPODE;
    let a = scale / select(is_near, 1.0f64, cos_center * sum);
    let northing = a * fma(cos_center, x.sin, -(sin_center * x.cos * longitude.cos));
    left_to_cpu_if(point, is_near, a * x.cos * longitude.sin, northing)
}

#[cube]
fn project_equatorial(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let e = parameters[at + 4];
    let longitude = sin_cos(point.x);
    let sinphi = sin(point.y);
    let chi = fma(
        2.0f64,
        atan(conformal_factor(point.y, sinphi, e)),
        -FRAC_PI_2,
    );
    let x = sin_cos(chi);
    let sum = fma(x.cos, longitude.cos, 1.0f64);
    let is_near = sum < NEAR_ANTIPODE;
    let a = scale / select(is_near, 1.0f64, sum);
    left_to_cpu_if(point, is_near, a * x.cos * longitude.sin, a * x.sin)
}

#[cube]
fn project_polar(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] is_south: bool,
) -> Point {
    let scale = parameters[at];
    let e = parameters[at + 4];
    let longitude = sin_cos(point.x);
    let sinlat = sin(point.y);
    let phi = if comptime!(is_south) {
        -point.y
    } else {
        point.y
    };
    let coslam = if comptime!(is_south) {
        -longitude.cos
    } else {
        longitude.cos
    };
    let sinphi = if comptime!(is_south) { -sinlat } else { sinlat };
    let x = select(
        abs(phi - FRAC_PI_2) < 1e-15f64,
        0.0f64,
        scale * exp_neg_isometric(phi, sinphi, e),
    );
    moved(point, x * longitude.sin, -x * coslam)
}

#[cube]
pub fn project_sphere(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    match aspect {
        Aspect::Equatorial => project_sphere_equatorial(point, parameters, at),
        Aspect::Oblique => project_sphere_oblique(point, parameters, at),
        Aspect::NorthPole => project_sphere_polar(point, parameters, at, true),
        Aspect::SouthPole => project_sphere_polar(point, parameters, at, false),
    }
}

#[cube]
fn project_sphere_equatorial(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let latitude = sin_cos(point.y);
    let longitude = sin_cos(point.x);
    let denom = fma(latitude.cos, longitude.cos, 1.0f64);
    let is_near = denom < NEAR_ANTIPODE;
    let y = scale / select(is_near, 1.0f64, denom);
    left_to_cpu_if(
        point,
        is_near,
        y * latitude.cos * longitude.sin,
        y * latitude.sin,
    )
}

#[cube]
fn project_sphere_oblique(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let scale = parameters[at];
    let sin_center = parameters[at + 1];
    let cos_center = parameters[at + 2];
    let latitude = sin_cos(point.y);
    let longitude = sin_cos(point.x);
    let denom = fma(
        cos_center * latitude.cos,
        longitude.cos,
        fma(sin_center, latitude.sin, 1.0f64),
    );
    let is_near = denom < NEAR_ANTIPODE;
    let y = scale / select(is_near, 1.0f64, denom);
    let northing = y * fma(
        cos_center,
        latitude.sin,
        -(sin_center * latitude.cos * longitude.cos),
    );
    left_to_cpu_if(point, is_near, y * latitude.cos * longitude.sin, northing)
}

#[cube]
fn project_sphere_polar(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] is_north: bool,
) -> Point {
    let scale = parameters[at];
    let longitude = sin_cos(point.x);
    let phi = if comptime!(is_north) {
        -point.y
    } else {
        point.y
    };
    let coslam = if comptime!(is_north) {
        -longitude.cos
    } else {
        longitude.cos
    };
    let is_outside = abs(phi - FRAC_PI_2) < POLE_TOLERANCE;
    let y = scale * tan(fma(0.5f64, phi, FRAC_PI_4));
    outside_if(moved(point, longitude.sin * y, y * coslam), is_outside)
}

/// The inverse on the ellipsoid: the iteration that all aspects share.
#[cube]
fn iterate(
    point: Point,
    e: f64,
    tp: f64,
    start: f64,
    xx: f64,
    yy: f64,
    #[comptime] aspect: Aspect,
) -> Point {
    let is_polar = comptime!(matches!(aspect, Aspect::NorthPole | Aspect::SouthPole));
    let halfpi = if comptime!(is_polar) {
        -FRAC_PI_2
    } else {
        FRAC_PI_2
    };
    let halfe = if comptime!(is_polar) {
        -0.5f64 * e
    } else {
        0.5f64 * e
    };
    let mut phi_l = start;
    let mut is_done = false;
    let mut count = 0u32;
    while !is_done && count < MAX_ITERATIONS {
        let sinphi = e * sin(phi_l);
        let power = pow((1.0f64 + sinphi) / (1.0f64 - sinphi), halfe);
        let phi = fma(2.0f64, atan(tp * power), -halfpi);
        is_done = abs(phi_l - phi) < CONVERGENCE;
        phi_l = phi;
        count += 1u32;
    }
    let phi = if comptime!(matches!(aspect, Aspect::SouthPole)) {
        -phi_l
    } else {
        phi_l
    };
    let is_origin = xx == 0.0f64 && yy == 0.0f64;
    let lam = select(is_origin, 0.0f64, atan2(xx, yy));
    // A NaN goes to the CPU.
    let is_outside = !is_done && !is_nan(phi);
    let latitude = select(is_done, phi, nan());
    outside_if(moved(point, lam, latitude), is_outside)
}

#[cube]
pub fn unproject(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    match aspect {
        Aspect::Oblique => unproject_inclined(point, parameters, at, aspect),
        Aspect::Equatorial => unproject_inclined(point, parameters, at, aspect),
        Aspect::NorthPole => unproject_polar(point, parameters, at, aspect),
        Aspect::SouthPole => unproject_polar(point, parameters, at, aspect),
    }
}

/// Oblique and equatorial.
#[cube]
fn unproject_inclined(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    let scale = parameters[at];
    let sin_center = parameters[at + 1];
    let cos_center = parameters[at + 2];
    let e = parameters[at + 4];
    let rho = hypot(point.x, point.y);
    let c = 2.0f64 * atan2(rho * cos_center, scale);
    let angle = sin_cos(c);
    let is_origin = rho == 0.0f64;
    let beside = point.y * angle.sin * cos_center / select(is_origin, 1.0f64, rho);
    let start = asin(select(
        is_origin,
        angle.cos * sin_center,
        fma(angle.cos, sin_center, beside),
    ));
    let tp = tan(0.5f64 * (FRAC_PI_2 + start));
    let xx = point.x * angle.sin;
    let yy = fma(
        rho * cos_center,
        angle.cos,
        -(point.y * sin_center * angle.sin),
    );
    iterate(point, e, tp, start, xx, yy, aspect)
}

#[cube]
fn unproject_polar(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    let scale = parameters[at];
    let e = parameters[at + 4];
    let rho = hypot(point.x, point.y);
    let yy = if comptime!(matches!(aspect, Aspect::NorthPole)) {
        -point.y
    } else {
        point.y
    };
    let tp = -rho / scale;
    let start = fma(-2.0f64, atan(tp), FRAC_PI_2);
    iterate(point, e, tp, start, point.x, yy, aspect)
}

#[cube]
pub fn unproject_sphere(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] aspect: Aspect,
) -> Point {
    let scale = parameters[at];
    let sin_center = parameters[at + 1];
    let cos_center = parameters[at + 2];
    let origin = parameters[at + 3];
    let x = point.x;
    let y = point.y;
    let rh = hypot(x, y);
    let c = 2.0f64 * atan(rh / scale);
    let angle = sin_cos(c);
    let sinc = angle.sin;
    let cosc = angle.cos;
    let is_center = abs(rh) <= MODE_TOLERANCE;
    let divisor = select(is_center, 1.0f64, rh);
    match aspect {
        Aspect::Equatorial => {
            let phi = select(is_center, 0.0f64, asin(y * sinc / divisor));
            let has_angle = cosc != 0.0f64 || x != 0.0f64;
            let lam = select(has_angle, atan2(x * sinc, cosc * rh), 0.0f64);
            moved(point, lam, phi)
        }
        Aspect::Oblique => {
            let sine = fma(cosc, sin_center, y * sinc * cos_center / divisor);
            let phi = select(is_center, origin, asin(sine));
            let c = fma(-sin_center, sin(phi), cosc);
            let has_angle = c != 0.0f64 || x != 0.0f64;
            let lam = select(has_angle, atan2(x * sinc * cos_center, c * rh), 0.0f64);
            moved(point, lam, phi)
        }
        Aspect::NorthPole => {
            let phi = select(is_center, origin, asin(cosc));
            let is_origin = x == 0.0f64 && y == 0.0f64;
            moved(point, select(is_origin, 0.0f64, atan2(x, -y)), phi)
        }
        Aspect::SouthPole => {
            let phi = select(is_center, origin, asin(-cosc));
            let is_origin = x == 0.0f64 && y == 0.0f64;
            moved(point, select(is_origin, 0.0f64, atan2(x, y)), phi)
        }
    }
}
