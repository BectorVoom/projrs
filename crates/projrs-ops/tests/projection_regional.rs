//! Tests of the projections for one region or one view: parameters, quirks of
//! upstream, and round trips. The expected coordinates are from upstream's `cct`.

#![allow(clippy::unwrap_used)]

mod gie_points;

use gie_points::{check, check_round_trip, create, error, point, transform};
use projrs_core::{IoUnits, Operation, TransformError};

#[test]
fn wrong_parameters_have_upstream_codes() {
    for (definition, code) in [
        ("proj=bonne R=1", 1027),
        ("proj=bonne R=1 lat_1=0", 1027),
        ("proj=cea R=1 lat_ts=100", 1027),
        ("proj=eqdc R=1 lat_1=30 lat_2=-30", 1027),
        ("proj=eqdc R=1", 1027),
        ("proj=eqdc R=1 lat_1=91 lat_2=30", 1027),
        ("proj=eqdc R=1 lat_1=30 lat_2=91", 1027),
        ("proj=geos R=1", 1027),
        ("proj=geos R=1 h=-1", 1027),
        ("proj=geos R=1 h=1e11", 1027),
        ("proj=geos R=1 h=35 sweep=z", 1027),
        ("proj=krovak lat_0=-90", 1027),
        ("proj=labrd ellps=intl", 1027),
        ("proj=ob_tran R=1", 1026),
        ("proj=ob_tran R=1 o_proj=ob_tran", 1026),
        ("proj=ob_tran R=1 o_proj=nothing", 1027),
        ("proj=ob_tran R=1 o_proj=merc o_alpha=1 o_lat_c=90", 1027),
        ("proj=ob_tran R=1 o_proj=merc o_lat_1=5 o_lat_2=5", 1027),
        ("proj=ob_tran R=1 o_proj=merc o_lat_1=0 o_lat_2=5", 1027),
        ("proj=ob_tran R=1 o_proj=merc o_lat_1=90 o_lat_2=5", 1027),
        ("proj=ob_tran R=1 o_proj=merc o_lat_1=5 o_lat_2=-90", 1027),
    ] {
        assert_eq!(error(definition).upstream_code(), code, "{definition}");
    }
}

#[test]
fn projections_return_to_the_start() {
    for (definition, longitude, latitude) in [
        ("proj=bonne ellps=GRS80 lat_1=45", 10.0, 50.0),
        ("proj=bonne R=6371000 lat_1=-30", 10.0, -50.0),
        ("proj=cea ellps=GRS80 lat_ts=30", 10.0, 50.0),
        ("proj=cea R=6371000", 10.0, -50.0),
        ("proj=eqdc ellps=GRS80 lat_1=55 lat_2=60", 10.0, 50.0),
        ("proj=eqdc R=6371000 lat_1=-20 lat_2=-60", 10.0, -50.0),
        ("proj=geos ellps=GRS80 h=35785831", 10.0, 50.0),
        ("proj=geos R=6371000 h=35785831 sweep=x", 10.0, -50.0),
        ("proj=gnom ellps=GRS80 lat_0=40", 10.0, 50.0),
        // Far from the center, the method solves for the inverse distance.
        ("proj=gnom ellps=GRS80 lat_0=-30", 10.0, 45.0),
        ("proj=gnom R=6371000 lat_0=90", 10.0, 50.0),
        ("proj=gnom R=6371000 lat_0=-90", 10.0, -50.0),
        ("proj=krovak ellps=bessel", 15.0, 50.0),
        ("proj=mod_krovak ellps=bessel", 15.0, 50.0),
        ("proj=mod_krovak czech ellps=bessel", 15.0, 50.0),
        (
            "proj=labrd ellps=intl lat_0=-18.9 lon_0=46.4 azi=18.9 k=0.9995",
            47.0,
            -19.0,
        ),
        ("proj=nzmg", 174.0, -40.0),
        (
            "proj=ortho ellps=GRS80 lat_0=40 alpha=20 k_0=0.9",
            10.0,
            50.0,
        ),
        ("proj=ortho ellps=GRS80", 10.0, 50.0),
        ("proj=ortho ellps=GRS80 lat_0=-90", 10.0, -50.0),
        ("proj=ortho R=6371000 lat_0=90", 10.0, 50.0),
        ("proj=poly ellps=GRS80 lat_0=20", 10.0, 50.0),
        ("proj=poly R=6371000 lat_0=20", 10.0, -50.0),
        (
            "proj=tmerczoned ellps=GRS80 lon_0=-180 width=6 x_0=500000",
            10.0,
            50.0,
        ),
        (
            "proj=ob_tran o_proj=merc ellps=GRS80 o_lat_p=50 o_lon_p=20",
            10.0,
            50.0,
        ),
        ("proj=ob_tran o_proj=eqc R=6371000 o_lat_p=0", 10.0, 50.0),
    ] {
        check_round_trip(&create(definition), &[longitude, latitude], 1e-6);
    }
}

#[test]
fn krovak_inverse_divides_by_the_given_ellipsoid() {
    // The formulas use Bessel's ellipsoid, but not the first step of the inverse.
    for (ellipsoid, longitude, latitude) in [
        ("GRS80", 14.938748744, 50.523845216),
        ("bessel", 14.937824924, 50.522716588),
    ] {
        let operation = create(&format!("proj=krovak ellps={ellipsoid}"));
        let result = transform(&operation, false, &[-700_000.0, -1_000_000.0]);
        assert!(
            (result.x - longitude).abs() < 1e-9,
            "{ellipsoid}: {result:?}"
        );
        assert!(
            (result.y - latitude).abs() < 1e-9,
            "{ellipsoid}: {result:?}"
        );
    }
}

#[test]
fn zones_are_in_front_of_the_easting() {
    let operation = create("proj=tmerczoned ellps=WGS84 lon_0=-180 width=6 k_0=0.9996 x_0=500000");
    let utm = create("proj=utm zone=33 ellps=WGS84");
    let zoned = transform(&operation, true, &[13.0, 52.0]);
    let expected = transform(&utm, true, &[13.0, 52.0]);
    assert!(
        (zoned.x - 33_000_000.0 - expected.x).abs() < 1e-6,
        "{zoned:?}"
    );
    assert!((zoned.y - expected.y).abs() < 1e-6, "{zoned:?}");
    // The border belongs to the eastern zone.
    let border = transform(&operation, true, &[12.0, 52.0]);
    assert_eq!((border.x / 1e6).floor(), 33.0);
}

#[test]
fn hidden_points_fail() {
    for (definition, longitude) in [
        ("proj=ortho R=1", 91.0),
        ("proj=ortho ellps=GRS80 lat_0=10", 120.0),
        ("proj=gnom R=1", 90.0),
        ("proj=gnom ellps=GRS80", 100.0),
        ("proj=geos ellps=GRS80 h=35785831", 85.0),
    ] {
        let operation = create(definition);
        let coord = point(&[f64::to_radians(longitude), 0.0]);
        assert_eq!(
            operation.forward(coord),
            Err(TransformError::OutsideDomain),
            "{definition}"
        );
    }
}

#[test]
fn an_oblique_operation_needs_a_projection_inside() {
    // `helmert` can be created, but it takes no longitude and latitude.
    let operation = create("proj=ob_tran o_proj=helmert o_lat_p=0");
    let coord = point(&[0.0, 0.0]);
    assert_eq!(operation.inverse(coord), Err(TransformError::NoInverse));
    assert!(!operation.has_inverse());
}

#[test]
fn an_oblique_longlat_gives_radians_without_units() {
    // Upstream's `cct` prints these radians, because the output has no units.
    let operation =
        create("proj=ob_tran o_proj=longlat R=6371229 o_lon_p=-162 o_lat_p=39 lon_0=180");
    assert_eq!(operation.output_units(), IoUnits::Any);
    let expected = [2.940159419390, 1.342432275740];
    check(&operation, true, &[10.0, 50.0], &expected, 1e-11);
}
