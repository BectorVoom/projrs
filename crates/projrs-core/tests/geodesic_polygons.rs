//! Tests for geodesic polygons. Expected values come from upstream.

// Upstream: PROJ/src/tests/geodtest.c

#![allow(clippy::panic, clippy::unwrap_used)]
// Expected values below copy upstream's geodtest digits one by one,
// including digits past what f64 can hold.
#![allow(clippy::excessive_precision)]

use projrs_core::geodesic::{AreaFlags, Geodesic, GeodesicPolygon};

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

/// Perimeter and signed area of the polygon through the given points.
fn planimeter(geodesic: &Geodesic, points: &[[f64; 2]]) -> (f64, f64) {
    let mut polygon = GeodesicPolygon::polygon();
    for point in points {
        polygon.add_point(geodesic, point[0], point[1]);
    }
    let totals = polygon.compute(geodesic, AreaFlags::SIGNED);
    (totals.perimeter, totals.area.unwrap())
}

/// Length of the polyline through the given points.
fn polylength(geodesic: &Geodesic, points: &[[f64; 2]]) -> f64 {
    let mut polygon = GeodesicPolygon::polyline();
    for point in points {
        polygon.add_point(geodesic, point[0], point[1]);
    }
    polygon.compute(geodesic, AreaFlags::SIGNED).perimeter
}

#[test]
fn polygon_circles_the_pole() {
    let geodesic = wgs84();
    let north = [[89.0, 0.0], [89.0, 90.0], [89.0, 180.0], [89.0, 270.0]];
    let (perimeter, area) = planimeter(&geodesic, &north);
    close(perimeter, 631_819.874_5, 1e-4);
    close(area, 24_952_305_678.0, 1.0);

    let south = [[-89.0, 0.0], [-89.0, 90.0], [-89.0, 180.0], [-89.0, 270.0]];
    let (perimeter, area) = planimeter(&geodesic, &south);
    close(perimeter, 631_819.874_5, 1e-4);
    close(area, -24_952_305_678.0, 1.0);

    let diamond = [[0.0, -1.0], [-1.0, 0.0], [0.0, 1.0], [1.0, 0.0]];
    let (perimeter, area) = planimeter(&geodesic, &diamond);
    close(perimeter, 627_598.273_1, 1e-4);
    close(area, 24_619_419_146.0, 1.0);

    let triangle = [[90.0, 0.0], [0.0, 0.0], [0.0, 90.0]];
    let (perimeter, area) = planimeter(&geodesic, &triangle);
    close(perimeter, 30_022_685.0, 1.0);
    close(area, 63_758_202_715_511.0, 1.0);
    close(polylength(&geodesic, &triangle), 20_020_719.0, 1.0);
}

#[test]
fn polygon_crosses_the_pole() {
    let geodesic = wgs84();
    let points = [[89.0, 0.1], [89.0, 90.1], [89.0, -179.9]];
    let (perimeter, area) = planimeter(&geodesic, &points);
    close(perimeter, 539_297.0, 1.0);
    close(area, 12_476_152_838.5, 1.0);
}

#[test]
fn polygon_rounds_longitudes() {
    let geodesic = wgs84();
    for points in [
        [[9.0, -0.00000000000001], [9.0, 180.0], [9.0, 0.0]],
        [[9.0, 0.00000000000001], [9.0, 0.0], [9.0, 180.0]],
        [[9.0, 0.00000000000001], [9.0, 180.0], [9.0, 0.0]],
        [[9.0, -0.00000000000001], [9.0, 0.0], [9.0, 180.0]],
    ] {
        let (perimeter, area) = planimeter(&geodesic, &points);
        close(perimeter, 36_026_861.0, 1.0);
        close(area, 0.0, 1.0);
    }
}

#[test]
fn polygon_covers_the_arctic_circle() {
    let geodesic = wgs84();
    let points = [
        [66.562222222, 0.0],
        [66.562222222, 180.0],
        [66.562222222, 360.0],
    ];
    let (perimeter, area) = planimeter(&geodesic, &points);
    close(perimeter, 10_465_729.0, 1.0);
    close(area, 0.0, 1.0);
    let points = [
        [66.562222222, -0.0],
        [66.562222222, -180.0],
        [66.562222222, -360.0],
    ];
    let (perimeter, area) = planimeter(&geodesic, &points);
    close(perimeter, 10_465_729.0, 1.0);
    close(area, 0.0, 1.0);
}

#[test]
fn polygon_encircles_the_pole_twice() {
    let geodesic = wgs84();
    let points = [
        [89.0, -360.0],
        [89.0, -240.0],
        [89.0, -120.0],
        [89.0, 0.0],
        [89.0, 120.0],
        [89.0, 240.0],
    ];
    let (perimeter, area) = planimeter(&geodesic, &points);
    close(perimeter, 1_160_741.0, 1.0);
    close(area, 32_415_230_256.0, 1.0);
}

#[test]
fn polygon_combines_reverse_and_sign() {
    let geodesic = wgs84();
    let latitudes = [2.0, 1.0, 3.0];
    let longitudes = [1.0, 2.0, 3.0];
    let small = 18_454_562_325.451_19;
    let whole = 510_065_621_724_088.509_3;
    let mut polygon = GeodesicPolygon::polygon();
    polygon.add_point(&geodesic, latitudes[0], longitudes[0]);
    polygon.add_point(&geodesic, latitudes[1], longitudes[1]);
    let probe = polygon.test_point(&geodesic, latitudes[2], longitudes[2], AreaFlags::SIGNED);
    close(probe.area.unwrap(), small, 0.5);
    let probe = polygon.test_point(&geodesic, latitudes[2], longitudes[2], AreaFlags::NONE);
    close(probe.area.unwrap(), small, 0.5);
    let probe = polygon.test_point(
        &geodesic,
        latitudes[2],
        longitudes[2],
        AreaFlags::REVERSE | AreaFlags::SIGNED,
    );
    close(probe.area.unwrap(), -small, 0.5);
    let probe = polygon.test_point(&geodesic, latitudes[2], longitudes[2], AreaFlags::REVERSE);
    close(probe.area.unwrap(), -small + whole, 0.5);

    let edge = geodesic.inverse(latitudes[1], longitudes[1], latitudes[2], longitudes[2]);
    let probe = polygon.test_edge(&geodesic, edge.azimuth1, edge.distance, AreaFlags::SIGNED);
    close(probe.unwrap().area.unwrap(), small, 0.5);
    let probe = polygon.test_edge(&geodesic, edge.azimuth1, edge.distance, AreaFlags::NONE);
    close(probe.unwrap().area.unwrap(), small, 0.5);
    let probe = polygon.test_edge(
        &geodesic,
        edge.azimuth1,
        edge.distance,
        AreaFlags::REVERSE | AreaFlags::SIGNED,
    );
    close(probe.unwrap().area.unwrap(), -small, 0.5);
    let probe = polygon.test_edge(&geodesic, edge.azimuth1, edge.distance, AreaFlags::REVERSE);
    close(probe.unwrap().area.unwrap(), -small + whole, 0.5);

    polygon.add_point(&geodesic, latitudes[2], longitudes[2]);
    close(
        polygon.compute(&geodesic, AreaFlags::SIGNED).area.unwrap(),
        small,
        0.5,
    );
    close(
        polygon.compute(&geodesic, AreaFlags::NONE).area.unwrap(),
        small,
        0.5,
    );
    close(
        polygon
            .compute(&geodesic, AreaFlags::REVERSE | AreaFlags::SIGNED)
            .area
            .unwrap(),
        -small,
        0.5,
    );
    close(
        polygon.compute(&geodesic, AreaFlags::REVERSE).area.unwrap(),
        -small + whole,
        0.5,
    );
    close(
        geodesic.polygon_area(&latitudes, &longitudes).area.unwrap(),
        small,
        0.5,
    );
}

#[test]
fn polygon_handles_empty_shapes() {
    let geodesic = wgs84();
    let mut polygon = GeodesicPolygon::polygon();
    let totals = polygon.compute(&geodesic, AreaFlags::SIGNED);
    assert_eq!(totals.area.unwrap(), 0.0);
    assert_eq!(totals.perimeter, 0.0);
    let probe = polygon.test_point(&geodesic, 1.0, 1.0, AreaFlags::SIGNED);
    assert_eq!(probe.area.unwrap(), 0.0);
    assert_eq!(probe.perimeter, 0.0);
    assert!(
        polygon
            .test_edge(&geodesic, 90.0, 1000.0, AreaFlags::SIGNED)
            .is_none()
    );

    polygon.add_point(&geodesic, 1.0, 1.0);
    let totals = polygon.compute(&geodesic, AreaFlags::SIGNED);
    assert_eq!(totals.area.unwrap(), 0.0);
    assert_eq!(totals.perimeter, 0.0);

    let mut line = GeodesicPolygon::polyline();
    let totals = line.compute(&geodesic, AreaFlags::SIGNED);
    assert!(totals.area.is_none());
    assert_eq!(totals.perimeter, 0.0);
    let probe = line.test_point(&geodesic, 1.0, 1.0, AreaFlags::SIGNED);
    assert!(probe.area.is_none());
    assert_eq!(probe.perimeter, 0.0);
    assert!(
        line.test_edge(&geodesic, 90.0, 1000.0, AreaFlags::SIGNED)
            .is_none()
    );

    line.add_point(&geodesic, 1.0, 1.0);
    let totals = line.compute(&geodesic, AreaFlags::SIGNED);
    assert!(totals.area.is_none());
    assert_eq!(totals.perimeter, 0.0);
    line.add_point(&geodesic, 1.0, 1.0);
    let probe = line.test_edge(&geodesic, 90.0, 1000.0, AreaFlags::SIGNED);
    close(probe.unwrap().perimeter, 1000.0, 1e-10);
    let probe = line.test_point(&geodesic, 2.0, 2.0, AreaFlags::SIGNED);
    close(probe.perimeter, 156_876.149, 0.5e-3);

    polygon.clear();
    assert_eq!(polygon.point_count(), 0);
    let totals = polygon.compute(&geodesic, AreaFlags::SIGNED);
    assert_eq!(totals.area.unwrap(), 0.0);
}

#[test]
fn polygon_circles_the_pole_repeatedly() {
    let geodesic = wgs84();
    let whole = 510_065_621_724_088.509_3;
    let circuit = 39_433_884_866_571.427_7;
    let azimuth = 39.2144607176828184218;
    let span = 8_420_705.40957178156285;
    let mut polygon = GeodesicPolygon::polygon();
    polygon.add_point(&geodesic, 45.0, 60.0);
    polygon.add_point(&geodesic, 45.0, 180.0);
    polygon.add_point(&geodesic, 45.0, -60.0);
    polygon.add_point(&geodesic, 45.0, 60.0);
    polygon.add_point(&geodesic, 45.0, 180.0);
    polygon.add_point(&geodesic, 45.0, -60.0);
    for circuits in 3..=4 {
        polygon.add_point(&geodesic, 45.0, 60.0);
        polygon.add_point(&geodesic, 45.0, 180.0);
        let rounds = f64::from(circuits);
        let probe = polygon.test_point(&geodesic, 45.0, -60.0, AreaFlags::SIGNED);
        close(probe.area.unwrap(), rounds * circuit, 0.5);
        let probe = polygon.test_point(&geodesic, 45.0, -60.0, AreaFlags::NONE);
        close(probe.area.unwrap(), rounds * circuit, 0.5);
        let probe = polygon.test_point(
            &geodesic,
            45.0,
            -60.0,
            AreaFlags::REVERSE | AreaFlags::SIGNED,
        );
        close(probe.area.unwrap(), -rounds * circuit, 0.5);
        let probe = polygon.test_point(&geodesic, 45.0, -60.0, AreaFlags::REVERSE);
        close(probe.area.unwrap(), -rounds * circuit + whole, 0.5);
        let probe = polygon.test_edge(&geodesic, azimuth, span, AreaFlags::SIGNED);
        close(probe.unwrap().area.unwrap(), rounds * circuit, 0.5);
        let probe = polygon.test_edge(&geodesic, azimuth, span, AreaFlags::NONE);
        close(probe.unwrap().area.unwrap(), rounds * circuit, 0.5);
        let probe = polygon.test_edge(
            &geodesic,
            azimuth,
            span,
            AreaFlags::REVERSE | AreaFlags::SIGNED,
        );
        close(probe.unwrap().area.unwrap(), -rounds * circuit, 0.5);
        let probe = polygon.test_edge(&geodesic, azimuth, span, AreaFlags::REVERSE);
        close(probe.unwrap().area.unwrap(), -rounds * circuit + whole, 0.5);
        polygon.add_point(&geodesic, 45.0, -60.0);
        close(
            polygon.compute(&geodesic, AreaFlags::SIGNED).area.unwrap(),
            rounds * circuit,
            0.5,
        );
        close(
            polygon.compute(&geodesic, AreaFlags::NONE).area.unwrap(),
            rounds * circuit,
            0.5,
        );
        close(
            polygon
                .compute(&geodesic, AreaFlags::REVERSE | AreaFlags::SIGNED)
                .area
                .unwrap(),
            -rounds * circuit,
            0.5,
        );
        close(
            polygon.compute(&geodesic, AreaFlags::REVERSE).area.unwrap(),
            -rounds * circuit + whole,
            0.5,
        );
    }
}

#[test]
fn polygon_counts_transit_consistently() {
    let geodesic = wgs84();
    let mut polygon = GeodesicPolygon::polygon();
    polygon.add_point(&geodesic, 0.0, 0.0);
    polygon.add_edge(&geodesic, 90.0, 1000.0);
    polygon.add_edge(&geodesic, 0.0, 1000.0);
    polygon.add_edge(&geodesic, -90.0, 1000.0);
    let totals = polygon.compute(&geodesic, AreaFlags::SIGNED);
    close(totals.area.unwrap(), 1_000_000.0, 0.01);
}
