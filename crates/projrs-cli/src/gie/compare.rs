// Upstream: PROJ/src/apps/gie.cpp

//! Distances and tolerances that compare coordinates, as `gie.cpp` does.

use projrs::projrs_core::geodesic::Geodesic;
use projrs::{Coord, Ellipsoid};

use super::reader::column;
use crate::numbers::{self, read_number, to_degrees};

/// Reads a tolerance with units, as `strtod_scaled` in `gie.cpp` does. The
/// units are the second word, so `1mm` without a space has none. Returns
/// infinity if there is no number.
#[must_use]
pub fn read_tolerance(args: &str) -> f64 {
    const METRES_PER_DEGREE: f64 = 111319.4908;
    let (value, end) = read_number(args);
    if end.as_ptr() == args.as_ptr() {
        return f64::INFINITY;
    }
    match column(args, 2) {
        "km" => value * 1000.0,
        "m" => value,
        "dm" => value / 10.0,
        "cm" => value / 100.0,
        "mm" => value / 1000.0,
        "um" => value / 1e6,
        "nm" => value / 1e9,
        "rad" => METRES_PER_DEGREE * to_degrees(value),
        "deg" => METRES_PER_DEGREE * value,
        _ => value,
    }
}

/// Converts the angular components of a value, as `torad_coord` and
/// `todeg_coord` in `gie.cpp` do with the `axis` parameter.
pub(super) fn convert_angles(mut values: [f64; 4], axis: &str, to_radians: bool) -> [f64; 4] {
    for (index, value) in values.iter_mut().enumerate() {
        let direction = axis.as_bytes().get(index).copied().unwrap_or(b'u');
        if matches!(direction, b'n' | b'e' | b'w' | b's') {
            *value = if to_radians {
                numbers::to_radians(*value)
            } else {
                to_degrees(*value)
            };
        }
    }
    values
}

/// Length of the geodesic on the ellipsoid, combined with the difference in
/// height.
#[must_use]
pub fn surface_distance(a: &Coord, b: &Coord, ellipsoid: &Ellipsoid) -> f64 {
    Geodesic::new(ellipsoid.semi_major(), ellipsoid.flattening()).lpz_distance(*a, *b)
}
