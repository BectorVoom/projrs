// Upstream: PROJ/src/projections/aea.cpp
//! `aea` and `leac`, as in `projrs_ops::projection::aea`.
//!
//! The parameters are the cone, the constant, the unit, the radius at the origin, the
//! value of `q` that counts as a pole or the doubled cone of a sphere, and the numbers
//! of the authalic latitude.

use std::f64::consts::FRAC_PI_2;

use cubecl::prelude::*;

use crate::bits::abs;
use crate::latitude::{authalic_quotient, latitude_from_authalic};
use crate::point::{Point, left_to_cpu_if, outside_if};
use crate::transcendental::{asin, atan2, hypot, sin, sin_cos};

const INVERSE_TOLERANCE: f64 = 1e-7;

/// Where a square root or an arcsine makes rounding errors large, the result is mostly
/// noise, which differs from that of the CPU. These points are left to it.
const NEAR_TIP: f64 = 1e-7;

/// The same for the arcsine of a latitude: those within 9 km of a pole.
const NEAR_POLE: f64 = 1e-6;

#[cube]
pub fn project(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] is_sphere: bool,
) -> Point {
    let cone = parameters[at];
    let constant = parameters[at + 1];
    let unit = parameters[at + 2];
    let sinphi = sin(point.y);
    let squared = if comptime!(is_sphere) {
        fma(-parameters[at + 4], sinphi, constant)
    } else {
        let quotient = authalic_quotient(sinphi, parameters, comptime!(at + 5));
        fma(-cone, quotient, constant)
    };
    let is_outside = squared < 0.0f64;
    let rho = unit * Sqrt::sqrt(select(is_outside, 0.0f64, squared));
    let angle = sin_cos(point.x * cone);
    let y = fma(-rho, angle.cos, parameters[at + 3]);
    let moved = left_to_cpu_if(point, abs(squared) < NEAR_TIP, rho * angle.sin, y);
    outside_if(moved, is_outside && abs(squared) >= NEAR_TIP)
}

/// A place in the plane, seen from the tip of the cone.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct FromTip {
    is_tip: bool,
    longitude: f64,
    /// The latitude of the tip.
    pole: f64,
    /// The constant minus the squared distance.
    squared: f64,
}

#[cube]
fn from_tip(point: Point, parameters: &[f64], #[comptime] at: usize) -> FromTip {
    let cone = parameters[at];
    let y = parameters[at + 3] - point.y;
    let rho = hypot(point.x, y);
    let is_tip = rho == 0.0f64;
    let is_mirrored = cone < 0.0f64;
    let longitude = atan2(
        select(is_mirrored, -point.x, point.x),
        select(is_mirrored, -y, y),
    ) / cone;
    let phi = rho / parameters[at + 2];
    FromTip {
        is_tip,
        longitude: select(is_tip, 0.0f64, longitude),
        pole: select(is_mirrored, -FRAC_PI_2, FRAC_PI_2),
        squared: fma(-phi, phi, parameters[at + 1]),
    }
}

#[cube]
pub fn unproject_sphere(point: Point, parameters: &[f64], #[comptime] at: usize) -> Point {
    let place = from_tip(point, parameters, at);
    let sine = place.squared / parameters[at + 4];
    let pole = select(sine < 0.0f64, -FRAC_PI_2, FRAC_PI_2);
    let latitude = select(abs(sine) <= 1.0f64, asin(sine), pole);
    left_to_cpu_if(
        point,
        !place.is_tip && abs(abs(sine) - 1.0f64) < NEAR_POLE,
        place.longitude,
        select(place.is_tip, place.pole, latitude),
    )
}

#[cube]
pub fn unproject(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] has_series: bool,
) -> Point {
    let place = from_tip(point, parameters, at);
    let quotient = place.squared / parameters[at];
    let size = abs(quotient);
    let is_pole = abs(parameters[at + 4] - size) <= INVERSE_TOLERANCE;
    let pole = select(quotient < 0.0f64, -FRAC_PI_2, FRAC_PI_2);
    let sine = quotient / parameters[at + 7];
    // NaN for a sine above 1, which the CPU gets too.
    let latitude = latitude_from_authalic(asin(sine), parameters, comptime!(at + 5), has_series);
    let is_exact = place.is_tip || is_pole;
    let moved = left_to_cpu_if(
        point,
        !is_exact && abs(abs(sine) - 1.0f64) < NEAR_POLE,
        place.longitude,
        select(place.is_tip, place.pole, select(is_pole, pole, latitude)),
    );
    outside_if(moved, !is_exact && size > 2.0f64)
}
