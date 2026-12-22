// Upstream: PROJ/src/apps/gie.cpp

//! Distances and tolerances that compare coordinates, as `gie.cpp` does.

use projrs_core::geodesic::Geodesic;
use projrs_core::{Coord, Ellipsoid};
use projrs_test_support::{column, read_number};

/// Reads a tolerance with units, as `strtod_scaled` in `gie.cpp` does. The
/// units are the second word, so `1mm` without a space has none. Returns
/// infinity if there is no number.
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
        "rad" => METRES_PER_DEGREE * value.to_degrees(),
        "deg" => METRES_PER_DEGREE * value,
        _ => value,
    }
}

/// Converts the angular components of a value, as `torad_coord` and
/// `todeg_coord` in `gie.cpp` do with the `axis` parameter.
pub fn convert_angles(mut values: [f64; 4], axis: &str, to_radians: bool) -> [f64; 4] {
    for (index, value) in values.iter_mut().enumerate() {
        let direction = axis.as_bytes().get(index).copied().unwrap_or(b'u');
        if matches!(direction, b'n' | b'e' | b'w' | b's') {
            *value = if to_radians {
                value.to_radians()
            } else {
                value.to_degrees()
            };
        }
    }
    values
}

/// The four numbers as a coordinate.
pub fn to_coord(values: [f64; 4]) -> Coord {
    Coord::new(values[0], values[1], values[2], values[3])
}

/// Euclidean distance of the first three components.
pub fn xyz_distance(a: &Coord, b: &Coord) -> f64 {
    a.distance_xyz(b)
}

/// Length of the geodesic on the ellipsoid, combined with the difference in
/// height.
pub fn surface_distance(a: &Coord, b: &Coord, ellipsoid: &Ellipsoid) -> f64 {
    Geodesic::new(ellipsoid.semi_major(), ellipsoid.flattening()).lpz_distance(*a, *b)
}
