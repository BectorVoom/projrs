// Upstream: PROJ/src/geodesic.c

//! Compares geodesics with values of upstream's own code.
//!
//! `xtask/reference-driver/geodesic.c` writes `geodesic_points.txt`. Half of
//! the pairs are nearly antipodal, which takes the astroid path, and some
//! latitudes lie beyond the poles.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::geodesic::{GenFlags, Geodesic};

const SHAPES: [(f64, f64); 5] = [
    (6_378_137.0, 1.0 / 298.257_223_563),
    (6_371_000.0, 0.0),
    (6.4e6, -1.0 / 150.0),
    (6.4e6, 0.1),
    (6.4e6, -0.01),
];

fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace()
        .map(|word| word.parse().unwrap())
        .collect()
}

/// The largest error of each value: metres, degrees, a scale, or an area.
#[track_caller]
fn compare(line: &str, actual: &[f64], expected: &[f64], limits: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{line}");
    for ((actual, expected), limit) in actual.iter().zip(expected).zip(limits) {
        let is_same = (actual.is_nan() && expected.is_nan()) || (actual - expected).abs() <= *limit;
        assert!(is_same, "{actual} instead of {expected} in {line}");
    }
}

const METRES: f64 = 1e-7;
const DEGREES: f64 = 1e-11;
const SCALE: f64 = 1e-12;
const SQUARE_METRES: f64 = 1000.0;

#[test]
fn points_match_upstream() {
    let solvers = SHAPES.map(|(semi_major, flattening)| Geodesic::new(semi_major, flattening));
    let mut count = 0;
    for line in include_str!("geodesic_points.txt").lines() {
        let (input, expected) = line.split_once('|').unwrap();
        let (kind, input) = input.split_once(' ').unwrap();
        let (input, expected) = (numbers(input), numbers(expected));
        match (kind, input.as_slice()) {
            ("I", &[shape, lat1, lon1, lat2, lon2]) => {
                let found = solver(&solvers, shape).gen_inverse(lat1, lon1, lat2, lon2);
                let actual = [
                    found.arc,
                    found.distance,
                    found.azimuth1,
                    found.azimuth2,
                    found.reduced_length,
                    found.scale12,
                    found.scale21,
                    found.area,
                ];
                let limits = [
                    DEGREES,
                    METRES,
                    DEGREES,
                    DEGREES,
                    METRES,
                    SCALE,
                    SCALE,
                    SQUARE_METRES,
                ];
                compare(line, &actual, &expected, &limits);
            }
            ("D", &[shape, mode, lat1, lon1, azimuth, length]) => {
                let mut flags = GenFlags::NONE;
                if mode == 1.0 || mode == 3.0 {
                    flags |= GenFlags::ARC_MODE;
                }
                if mode >= 2.0 {
                    flags |= GenFlags::LONG_UNROLL;
                }
                let found = solver(&solvers, shape).gen_direct(lat1, lon1, azimuth, flags, length);
                let actual = [
                    found.latitude,
                    found.longitude,
                    found.azimuth,
                    found.distance,
                    found.reduced_length,
                    found.scale12,
                    found.scale21,
                    found.area,
                    found.arc,
                ];
                let limits = [
                    DEGREES,
                    DEGREES,
                    DEGREES,
                    METRES,
                    METRES,
                    SCALE,
                    SCALE,
                    SQUARE_METRES,
                    DEGREES,
                ];
                compare(line, &actual, &expected, &limits);
            }
            _ => panic!("unknown line {line}"),
        }
        count += 1;
    }
    assert_eq!(count, 600);
}

fn solver(solvers: &[Geodesic], shape: f64) -> &Geodesic {
    let index = SHAPES
        .iter()
        .zip(0_u8..)
        .find(|(_, i)| f64::from(*i) == shape);
    &solvers[usize::from(index.unwrap().1)]
}
