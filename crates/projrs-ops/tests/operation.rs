// Upstream: PROJ/test/unit/gie_self_tests.cpp gie.cart_selftest
// Upstream: PROJ/test/unit/gie_self_tests.cpp gie.io_predicates

//! Creating operations from strings and moving points through them.
//!
//! Expected values come from upstream, with only the parts that need no CRS.

#![allow(clippy::unwrap_used)]

use projrs_core::float_math::hypot;
use projrs_core::{Coord, DEG_TO_RAD, IoUnits, Operation};
use projrs_ops::ProjOperation;

fn operation(definition: &str) -> ProjOperation {
    ProjOperation::new(definition).unwrap()
}

fn degrees(longitude: f64, latitude: f64) -> Coord {
    Coord::from_xy(longitude * DEG_TO_RAD, latitude * DEG_TO_RAD)
}

/// Euclidean distance of the horizontal components.
fn xy_gap(first: Coord, second: Coord) -> f64 {
    hypot(first.x - second.x, first.y - second.y)
}

#[test]
fn utm_keeps_a_point_on_a_round_trip() {
    let operation = operation("+proj=utm; +zone=32; +ellps=GRS80");
    let start = degrees(12.0, 55.0);
    let there = operation.forward(start).unwrap();
    let back = operation.inverse(there).unwrap();
    let again = operation.forward(back).unwrap();
    assert!(xy_gap(again, there) <= 2e-9);
}

#[test]
fn cart_keeps_height_on_a_round_trip() {
    let operation = operation("+proj=cart +ellps=GRS80");
    let start = Coord::new(12.0 * DEG_TO_RAD, 55.0 * DEG_TO_RAD, 100.0, 0.0);
    let mut back = start;
    for _ in 0..10_000 {
        let there = operation.forward(back).unwrap();
        back = operation.inverse(there).unwrap();
    }
    let major = operation.ellipsoid().semi_major();
    assert!(major * (back.x - start.x).abs() <= 4e-9);
    assert!(major * (back.y - start.y).abs() <= 4e-9);
    assert!((back.z - start.z).abs() <= 4e-9);
}

#[test]
fn cart_survives_the_poles() {
    let operation = operation("+proj=cart +ellps=GRS80");
    let north = Coord::new(0.0, std::f64::consts::FRAC_PI_2, 100.0, 0.0);
    let back = operation
        .inverse(operation.forward(north).unwrap())
        .unwrap();
    assert!((back.z - north.z).abs() <= 1e-9);
    let south = Coord::new(0.0, -std::f64::consts::FRAC_PI_2, 100.0, 0.0);
    let back = operation
        .inverse(operation.forward(south).unwrap())
        .unwrap();
    assert!((back.z - south.z).abs() <= 4e-9);
}

#[test]
fn cart_reads_angles_and_writes_lengths() {
    let operation = operation("+proj=cart +ellps=GRS80");
    assert_eq!(operation.input_units(), IoUnits::Radians);
    assert_eq!(operation.output_units(), IoUnits::Cartesian);
}

#[test]
fn nan_stays_nan() {
    let operation = operation("+proj=merc +ellps=WGS84");
    let point = Coord::NAN;
    let there = operation.forward(point).unwrap();
    assert!(there.x.is_nan() && there.y.is_nan() && there.z.is_nan() && there.t.is_nan());
    let back = operation.inverse(point).unwrap();
    assert!(back.x.is_nan() && back.y.is_nan() && back.z.is_nan() && back.t.is_nan());
}

#[test]
fn operations_are_listed_once() {
    let names: Vec<_> = projrs_ops::operations().map(|found| found.name).collect();
    let unique: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
    assert!(names.contains(&"merc") && names.contains(&"helmert"));
    assert!(projrs_ops::operations().all(|found| !found.description.is_empty()));
}
