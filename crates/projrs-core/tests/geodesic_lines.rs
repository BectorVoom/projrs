//! Tests for geodesic lines. Expected values come from upstream.

// Upstream: PROJ/src/tests/geodtest.c

#![allow(clippy::panic, clippy::unwrap_used)]
// Expected values below copy upstream's digits one by one,
// including digits past what f64 can hold.
#![allow(clippy::excessive_precision)]

use projrs_core::geodesic::{Caps, GenFlags, Geodesic, GeodesicLine};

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
fn line_reports_unrolled_longitude() {
    let geodesic = wgs84();
    let full = geodesic.gen_direct(40.0, -75.0, -10.0, GenFlags::LONG_UNROLL, 20_000_000.0);
    close(full.latitude, -39.0, 1.0);
    close(full.longitude, -254.0, 1.0);
    close(full.azimuth, -170.0, 1.0);
    let line = GeodesicLine::new(&geodesic, 40.0, -75.0, -10.0, Caps::NONE);
    let point = line.gen_position(GenFlags::LONG_UNROLL, 20_000_000.0);
    close(point.latitude, -39.0, 1.0);
    close(point.longitude.unwrap(), -254.0, 1.0);
    close(point.azimuth, -170.0, 1.0);
    let rolled = geodesic.direct(40.0, -75.0, -10.0, 20_000_000.0);
    close(rolled.latitude, -39.0, 1.0);
    close(rolled.longitude, 105.0, 1.0);
    close(rolled.azimuth, -170.0, 1.0);
    let same = line.position(20_000_000.0).unwrap();
    close(same.latitude, -39.0, 1.0);
    close(same.longitude, 105.0, 1.0);
    close(same.azimuth, -170.0, 1.0);
}

#[test]
fn line_keeps_west_going_azimuth() {
    let geodesic = wgs84();
    let full = geodesic.gen_direct(
        45.0,
        0.0,
        -0.000000000000000003,
        GenFlags::LONG_UNROLL,
        10_000_000.0,
    );
    close(full.latitude, 45.30632, 0.5e-5);
    close(full.longitude, -180.0, 0.5e-5);
    close(full.azimuth.abs(), 180.0, 0.5e-5);
    let line = GeodesicLine::inverse(
        &geodesic,
        45.0,
        0.0,
        80.0,
        -0.000000000000000003,
        Caps::NONE,
    );
    let point = line.gen_position(GenFlags::LONG_UNROLL, 10_000_000.0);
    close(point.latitude, 45.30632, 0.5e-5);
    close(point.longitude.unwrap(), -180.0, 0.5e-5);
    close(point.azimuth.abs(), 180.0, 0.5e-5);
}

#[test]
fn line_tracks_sign_changes() {
    let geodesic = wgs84();
    let line = GeodesicLine::inverse(
        &geodesic,
        30.0,
        -0.000000000000000001,
        -31.0,
        180.0,
        Caps::ALL,
    );
    let first = line.gen_position(GenFlags::LONG_UNROLL, 10_000_000.0);
    close(first.latitude, -60.23169, 0.5e-5);
    close(first.longitude.unwrap(), -0.0, 0.5e-5);
    close(first.azimuth.abs(), 180.0, 0.5e-5);
    close(first.distance.unwrap(), 10_000_000.0, 0.5);
    close(first.arc, 90.06544, 0.5e-5);
    close(first.reduced_length.unwrap(), 6_363_636.0, 0.5);
    close(first.scale12.unwrap(), -0.0012834, 0.5e-7);
    close(first.scale21.unwrap(), 0.0013749, 0.5e-7);
    close(first.area.unwrap(), 0.0, 0.5);
    let second = line.gen_position(GenFlags::LONG_UNROLL, 20_000_000.0);
    close(second.latitude, -30.03547, 0.5e-5);
    close(second.longitude.unwrap(), -180.0, 0.5e-5);
    close(second.azimuth, -0.0, 0.5e-5);
    close(second.distance.unwrap(), 20_000_000.0, 0.5);
    close(second.arc, 179.96459, 0.5e-5);
    close(second.reduced_length.unwrap(), 54_342.0, 0.5);
    close(second.scale12.unwrap(), -1.0045592, 0.5e-7);
    close(second.scale21.unwrap(), -0.9954339, 0.5e-7);
    close(second.area.unwrap(), 127_516_405_431_022.0, 0.5);
}

#[test]
fn line_holds_southern_reference() {
    let geodesic = wgs84();
    let line = GeodesicLine::inverse(
        &geodesic,
        -5.0,
        -0.000000000000002,
        -10.0,
        180.0,
        Caps::NONE,
    );
    let far = line.gen_position(GenFlags::LONG_UNROLL, 20_000_000.0);
    close(far.latitude, 4.96445, 0.5e-5);
    close(far.longitude.unwrap(), -180.0, 0.5e-5);
    close(far.azimuth, -0.0, 0.5e-5);
    let half = line.gen_position(GenFlags::LONG_UNROLL, 0.5 * line.reference_distance());
    close(half.latitude, -87.52461, 0.5e-5);
    close(half.longitude.unwrap(), -0.0, 0.5e-5);
    close(half.azimuth, -180.0, 0.5e-5);
}

#[test]
fn direct_line_sets_reference() {
    let geodesic = wgs84();
    let line = GeodesicLine::direct(&geodesic, 1.0, 2.0, 45.0, 10_000_000.0, Caps::NONE);
    let middle = line.position(0.5 * line.reference_distance()).unwrap();
    close(middle.latitude, 30.92625, 0.5e-5);
    close(middle.longitude, 37.54640, 0.5e-5);
    close(middle.azimuth, 55.43104, 0.5e-5);
}

#[test]
fn line_leaves_the_pole_forward() {
    let result = wgs84().direct(90.0, 10.0, 180.0, -1_000_000.0);
    close(result.latitude, 81.04623, 0.5e-5);
    close(result.longitude, -170.0, 0.5e-5);
    assert_eq!(result.azimuth, 0.0);
    assert!((1.0 / result.azimuth) > 0.0);
}

#[test]
fn line_capabilities_gate_positions() {
    let geodesic = wgs84();
    let line = GeodesicLine::new(&geodesic, 40.0, -75.0, -10.0, Caps::NONE);
    assert_eq!(line.start_latitude(), 40.0);
    assert_eq!(line.start_longitude(), -75.0);
    assert_eq!(line.start_azimuth(), -10.0);
    assert!(line.position(1_000_000.0).is_some());

    let bare = GeodesicLine::new(&geodesic, 1.0, 2.0, 90.0, Caps::LATITUDE);
    assert!(bare.position(1000.0).is_none());
    let blocked = bare.gen_position(GenFlags::NONE, 1000.0);
    assert!(blocked.longitude.is_none());
    assert!(blocked.distance.is_none());

    let mut spanned =
        GeodesicLine::general_direct(&geodesic, 1.0, 2.0, 45.0, GenFlags::NONE, 0.0, Caps::ALL);
    spanned.set_span(GenFlags::NONE, 10_000_000.0);
    close(spanned.reference_distance(), 10_000_000.0, 0.0);
    spanned.set_span(GenFlags::ARC_MODE, 45.0);
    close(spanned.reference_arc(), 45.0, 0.0);
    assert!(spanned.reference_distance() > 0.0);
    spanned.set_distance(5_000_000.0);
    close(spanned.reference_distance(), 5_000_000.0, 0.0);
}
