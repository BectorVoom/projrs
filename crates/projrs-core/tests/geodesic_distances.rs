//! Tests for planar and geodesic distances. Values follow upstream.

// Upstream: PROJ/src/dist.cpp
// Upstream: PROJ/src/tests/geodtest.c

#![allow(clippy::panic, clippy::unwrap_used)]
// Expected values below copy upstream's digits one by one,
// including digits past what f64 can hold.
#![allow(clippy::excessive_precision)]

use projrs_core::geodesic::{Caps, GenFlags, Geodesic, GeodesicLine};
use projrs_core::{Coord, DEG_TO_RAD};
use proptest::prelude::*;

const WGS84_A: f64 = 6_378_137.0;
const WGS84_F: f64 = 1.0 / 298.257_223_563;

fn wgs84() -> Geodesic {
    Geodesic::new(WGS84_A, WGS84_F)
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected} +/- {tolerance}"
    );
}

#[test]
fn distance_xy_ignores_height() {
    let first = Coord::from_xy(0.0, 0.0);
    let second = Coord::from_xy(3.0, 4.0);
    assert_eq!(first.distance_xy(&second), 5.0);
    assert_eq!(second.distance_xy(&first), 5.0);
    let raised = Coord::new(3.0, 4.0, 100.0, 0.0);
    assert_eq!(first.distance_xy(&raised), 5.0);
    assert_eq!(first.distance_xy(&first), 0.0);
}

#[test]
fn distance_xyz_combines_height() {
    let first = Coord::new(0.0, 0.0, 0.0, 0.0);
    let second = Coord::new(1.0, 2.0, 2.0, 0.0);
    assert_eq!(first.distance_xyz(&second), 3.0);
    assert_eq!(first.distance_xyz(&first), 0.0);
}

#[test]
fn lp_distance_converts_radians() {
    let geodesic = wgs84();
    let first = Coord::from_xy(-73.8 * DEG_TO_RAD, 40.6 * DEG_TO_RAD);
    let second = Coord::from_xy(2.55 * DEG_TO_RAD, 49.01666667 * DEG_TO_RAD);
    close(geodesic.lp_distance(first, second), 5_853_226.0, 0.5);
    close(geodesic.lp_distance(first, first), 0.0, 1e-8);
}

#[test]
fn lpz_distance_combines_vertical_offset() {
    let geodesic = wgs84();
    let first = Coord::new(-73.8 * DEG_TO_RAD, 40.6 * DEG_TO_RAD, 0.0, 0.0);
    let second = Coord::new(2.55 * DEG_TO_RAD, 49.01666667 * DEG_TO_RAD, 300.0, 0.0);
    let flat = geodesic.lp_distance(first, second);
    close(
        geodesic.lpz_distance(first, second),
        (flat * flat + 300.0 * 300.0).sqrt(),
        1e-6,
    );
    let missing = Coord::new(f64::INFINITY, 0.0, 0.0, 0.0);
    assert_eq!(geodesic.lpz_distance(missing, second), f64::INFINITY);
    assert_eq!(geodesic.lpz_distance(first, missing), f64::INFINITY);
}

#[test]
fn inverse_coords_reports_degrees() {
    let geodesic = wgs84();
    let first = Coord::from_xy(-73.8 * DEG_TO_RAD, 40.6 * DEG_TO_RAD);
    let second = Coord::from_xy(2.55 * DEG_TO_RAD, 49.01666667 * DEG_TO_RAD);
    let result = geodesic.inverse_coords(first, second);
    close(result.x, 5_853_226.0, 0.5);
    close(result.y, 53.47022, 0.5e-5);
    close(result.z, 111.59367, 0.5e-5);
    assert_eq!(result.t, 0.0);
}

#[test]
fn direct_coords_reports_radians() {
    let geodesic = wgs84();
    let start = Coord::from_xy(-73.77888889 * DEG_TO_RAD, 40.63972222 * DEG_TO_RAD);
    let end = geodesic.direct_coords(start, 53.5 * DEG_TO_RAD, 5_850_000.0);
    close(end.x / DEG_TO_RAD, 2.56106, 0.5e-5);
    close(end.y / DEG_TO_RAD, 49.01467, 0.5e-5);
    close(end.z / DEG_TO_RAD, 111.62947, 0.5e-5);
    assert_eq!(end.t, 0.0);
}

#[test]
fn polygon_area_stops_at_the_shorter_slice() {
    let geodesic = wgs84();
    let latitudes = [2.0, 1.0, 3.0, 4.0];
    let longitudes = [1.0, 2.0, 3.0];
    let totals = geodesic.polygon_area(&latitudes, &longitudes);
    assert_eq!(totals.points, 3);
    close(totals.area.unwrap(), 18_454_562_325.451_19, 0.5);
    let empty = geodesic.polygon_area(&[], &[]);
    assert_eq!(empty.points, 0);
    assert_eq!(empty.area.unwrap(), 0.0);
    assert_eq!(empty.perimeter, 0.0);
}

fn ellipsoids() -> [Geodesic; 3] {
    [
        Geodesic::new(WGS84_A, WGS84_F),
        Geodesic::new(6_371_000.0, 0.0),
        Geodesic::new(6_400_000.0, -1.0 / 150.0),
    ]
}

proptest! {
    #[test]
    fn direct_then_inverse_round_trips(
        latitude in -89.0..89.0f64,
        longitude in -179.0..179.0f64,
        azimuth in -179.0..179.0f64,
        distance in 1000.0..15_000_000.0f64,
    ) {
        for (index, geodesic) in ellipsoids().iter().enumerate() {
            let end = geodesic.direct(latitude, longitude, azimuth, distance);
            let back = geodesic.inverse(latitude, longitude, end.latitude, end.longitude);
            prop_assert!(
                (back.distance - distance).abs() <= 1e-6 * distance,
                "shape {index}: {distance} became {}",
                back.distance,
            );
            let turn = projrs_core::float_math::remainder(back.azimuth1 - azimuth, 360.0);
            prop_assert!(
                turn.abs() <= 1e-7,
                "shape {index}: {azimuth} became {}",
                back.azimuth1,
            );
            let line =
                GeodesicLine::direct(geodesic, latitude, longitude, azimuth, distance, Caps::ALL);
            let point = line
                .gen_position(GenFlags::NONE, distance)
                .distance
                .unwrap();
            prop_assert!(
                (point - distance).abs() <= 1e-6 * distance,
                "shape {index}: line lost {distance}, kept {point}",
            );
            let back_line = GeodesicLine::inverse(
                geodesic,
                latitude,
                longitude,
                end.latitude,
                end.longitude,
                Caps::ALL,
            );
            prop_assert!(
                (back_line.reference_distance() - distance).abs() <= 1e-6 * distance,
                "shape {index}: inverse line lost {distance}",
            );
        }
    }
}
