//! The measures of the `.gie` runner itself.

#![allow(clippy::unwrap_used)]

use projrs_core::{Coord, Ellipsoid};
use projrs_equivalence::gie::compare::{read_tolerance, surface_distance};

#[test]
fn tolerances_have_units() {
    for (text, metres) in [
        ("1 mm", 1.0 / 1000.0),
        ("0.1  mm", 0.1 / 1000.0),
        (" 10 nm", 10.0 / 1e9),
        ("2 cm", 0.02),
        ("3 km", 3000.0),
        ("0.5", 0.5),
        // The unit is a word of its own.
        ("1mm", 1.0),
    ] {
        assert_eq!(read_tolerance(text), metres, "{text}");
    }
}

#[test]
fn distances_are_geodesics() {
    let ellipsoid = Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_222_101).unwrap();
    let distance = |lat1: f64, lon1: f64, lat2: f64, lon2: f64| {
        let point = |lat: f64, lon: f64| Coord::from_xy(lon.to_radians(), lat.to_radians());
        surface_distance(&point(lat1, lon1), &point(lat2, lon2), &ellipsoid)
    };
    // From GeographicLib.
    for ((a, b, c, d), metres) in [
        ((44.5, 0.0, 45.5, 0.0), 111131.777652),
        ((0.0, 0.0, 0.0, 1.0), 111319.490793),
        ((40.6, -73.8, 51.6, -0.5), 5551759.400361),
        ((-30.0, 170.0, 20.0, -170.0), 5933344.623297),
        ((50.0, 10.0, 50.00000001, 10.00000001), 0.001323),
    ] {
        let actual = distance(a, b, c, d);
        assert!(
            (actual - metres).abs() < 1e-4,
            "{actual}, expected {metres}"
        );
    }
    assert!(distance(10.0, 20.0, 10.0, 20.0) < 1e-9);
}
