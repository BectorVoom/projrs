// Upstream: PROJ/test/unit/gie_self_tests.cpp gie.cart_selftest
// Upstream: PROJ/test/unit/gie_self_tests.cpp gie.io_predicates

//! Creating operations from strings and moving points through them.
//!
//! Expected values come from upstream, with only the parts that need no CRS.

#![allow(clippy::unwrap_used)]

use projrs_core::float_math::hypot;
use projrs_core::{Coord, DEG_TO_RAD, IoUnits, Operation};
use projrs_ops::{NoResources, Parameters, ProjOperation, read_ellipsoid};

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

// Upstream: gie_self_tests.cpp gie.cart_selftest
#[test]
fn utm_keeps_a_point_on_a_round_trip() {
    let operation = operation("+proj=utm; +zone=32; +ellps=GRS80");
    let start = degrees(12.0, 55.0);
    let there = operation.forward(start).unwrap();
    let back = operation.inverse(there).unwrap();
    let again = operation.forward(back).unwrap();
    assert!(xy_gap(again, there) <= 2e-9);
}

// Upstream: gie_self_tests.cpp gie.cart_selftest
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
    let start = operation.forward(start).unwrap();
    let mut there = start;
    for _ in 0..10_000 {
        there = operation
            .forward(operation.inverse(there).unwrap())
            .unwrap();
    }
    let gap = hypot(xy_gap(there, start), there.z - start.z);
    assert!(gap <= 4e-9, "{gap}");
}

// Upstream: gie_self_tests.cpp gie.cart_selftest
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

// Upstream: gie_self_tests.cpp gie.io_predicates
#[test]
fn cart_reads_angles_and_writes_lengths() {
    let operation = operation("+proj=cart +ellps=GRS80");
    assert_eq!(operation.input_units(), IoUnits::Radians);
    assert_eq!(operation.output_units(), IoUnits::Cartesian);
    let angles = self::operation(
        "+proj=molodensky +a=6378160 +rf=298.25 +da=-23 +df=-8.120449e-8 +dx=-134 +dy=-48 \
         +dz=149 +abridged",
    );
    assert_eq!(angles.input_units(), IoUnits::Radians);
    assert_eq!(angles.output_units(), IoUnits::Radians);
    let lengths = self::operation(
        "+proj=helmert +x=0.0127 +y=0.0065 +z=-0.0209 +s=0.00195 +rx=-0.00039 +ry=0.00080 \
         +rz=-0.00114 +dx=-0.0029 +dy=-0.0002 +dz=-0.0006 +ds=0.00001 +drx=-0.00011 \
         +dry=-0.00019 +drz=0.00007 +t_epoch=1988.0 +convention=coordinate_frame",
    );
    assert_ne!(lengths.input_units(), IoUnits::Radians);
    assert_ne!(lengths.output_units(), IoUnits::Radians);
    // The default is GRS80.
    let ellipsoid = lengths.ellipsoid();
    assert_eq!(ellipsoid.semi_major(), 6_378_137.0);
    assert_eq!(ellipsoid.flattening(), 1.0 / 298.257_222_101);
}

// Upstream: gie_self_tests.cpp gie.io_predicates
#[test]
fn nan_stays_nan() {
    let operation = operation("+proj=merc +ellps=WGS84");
    let point = Coord::NAN;
    let there = operation.forward(point).unwrap();
    assert!(there.x.is_nan() && there.y.is_nan() && there.z.is_nan() && there.t.is_nan());
    let back = operation.inverse(point).unwrap();
    assert!(back.x.is_nan() && back.y.is_nan() && back.z.is_nan() && back.t.is_nan());
}

// Upstream: gie_self_tests.cpp gie.list_functions
#[test]
fn operations_are_listed_once() {
    let names: Vec<_> = projrs_ops::operations().map(|found| found.name).collect();
    let unique: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
    assert!(names.contains(&"merc") && names.contains(&"helmert"));
    assert!(projrs_ops::operations().all(|found| !found.description.is_empty()));
}

#[test]
fn parameter_usage_says_what_is_read() {
    let usage = ProjOperation::parameter_usage("+proj=merc +ellps=GRS80 +foo=1", &NoResources);
    let usage = usage.unwrap();
    let is_used = |wanted: &str| usage.iter().find(|(word, _)| word == wanted).map(|w| w.1);
    assert_eq!(is_used("proj=merc"), Some(true));
    assert_eq!(is_used("ellps=GRS80"), Some(true));
    assert_eq!(is_used("foo=1"), Some(false));
}

#[test]
fn an_ellipsoid_is_read_on_its_own() {
    let read = |words: &[&str]| read_ellipsoid(&Parameters::from_words(words.iter().copied()));
    assert_eq!(read(&["a=1000"]).unwrap().semi_major(), 1000.0);
    assert_eq!(read(&["R=5"]).unwrap().eccentricity_squared(), 0.0);
    // There is no default ellipsoid.
    assert!(read(&["units=m"]).is_err());
}

// Upstream: the special case of `proj.cpp` for issue 1782.
#[test]
fn oblique_angles_can_be_plane_coordinates() {
    let definition = "+proj=ob_tran +o_proj=latlon +o_lat_p=90 +ellps=WGS84 +to_meter=2";
    let mut oblique = operation(definition);
    let point = degrees(2.0, 49.0);
    let angles = oblique.forward(point).unwrap();
    oblique.use_oblique_angles_as_plane();
    let halved = oblique.forward(point).unwrap();
    assert!(hypot(halved.x - angles.x / 2.0, halved.y - angles.y / 2.0) < 1e-15);
}

#[test]
fn parameter_usage_includes_the_turned_projection() {
    let definition = "+proj=ob_tran +o_proj=eqdc +o_lat_p=40 +lat_1=20 +lat_2=30 +ellps=WGS84";
    let usage = ProjOperation::parameter_usage(definition, &NoResources).unwrap();
    assert!(usage.iter().all(|(_, is_used)| *is_used), "{usage:?}");
}
