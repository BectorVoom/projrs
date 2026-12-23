// Upstream: PROJ/test/unit/test_c_api.cpp

//! The areas that transformed areas cover, with real CRSs.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

mod database;

use projrs::{Bounds, Context, Direction, Transformer};

use Direction::{Forward, Inverse};

/// A Lambert azimuthal equal-area projection on a sphere.
const LAEA: &str = "+proj=laea +lat_0=45 +lon_0=-100 +x_0=0 +y_0=0 +a=6370997 +b=6370997 \
                    +units=m +no_defs";

fn context() -> Context {
    Context::builder()
        .database_path(database::database("transform-bounds").clone())
        .build()
}

fn between(source: &str, target: &str) -> Transformer {
    Transformer::new(&context(), source, target).unwrap()
}

#[track_caller]
fn check(
    transformer: &Transformer,
    direction: Direction,
    points: usize,
    [min_x, min_y, max_x, max_y]: [f64; 4],
    expected: [f64; 4],
    limit: f64,
) {
    let area = Bounds::from_xy(min_x, min_y, max_x, max_y);
    let result = transformer
        .transform_bounds(direction, area, false, points)
        .unwrap();
    let actual = [result.min[0], result.min[1], result.max[0], result.max[1]];
    for (actual, expected) in actual.into_iter().zip(expected) {
        assert!(
            (actual - expected).abs() <= limit,
            "{result:?}, but expected {expected}"
        );
    }
}

/// Swaps the axes of an area.
fn swap([a, b, c, d]: [f64; 4]) -> [f64; 4] {
    [b, a, d, c]
}

#[test]
fn without_extra_points() {
    let laea = between("EPSG:4326", LAEA);
    let expected = [
        -1_684_649.413_38,
        -350_356.813_77,
        1_684_649.413_38,
        2_234_551.185_59,
    ];
    check(
        &laea,
        Forward,
        0,
        [40.0, -120.0, 64.0, -80.0],
        expected,
        1.0,
    );
}

#[test]
fn with_many_extra_points() {
    let laea = between("EPSG:4326", LAEA);
    let area = [40.0, -120.0, 64.0, -80.0];
    let expected = [
        -1_684_649.413_38,
        -555_777.792_10,
        1_684_649.413_38,
        2_234_551.185_59,
    ];
    check(&laea, Forward, 100, area, expected, 1.0);
    let normalized = laea.normalize_axis_order().unwrap();
    check(&normalized, Forward, 100, swap(area), expected, 1.0);
}

#[test]
fn over_the_antimeridian() {
    let transformer = between("EPSG:4167", "EPSG:3851");
    let normalized = transformer.normalize_axis_order().unwrap();
    let area = [160.6, -55.95, -171.2, -25.88];
    let there = [
        1_722_483.900_174_921,
        5_228_058.614_342_093_5,
        4_624_385.494_808_555,
        8_692_574.544_944_234,
    ];
    let back = [153.279_992_2, -56.747_124_9, -162.181_387_3, -24.614_819_4];
    check(&normalized, Forward, 21, area, there, 1.0);
    check(&normalized, Inverse, 21, there, back, 1.0);
    check(&transformer, Forward, 21, swap(area), swap(there), 1.0);
    check(&transformer, Inverse, 21, swap(there), swap(back), 1.0);
}

#[test]
fn the_same_geographic_crs() {
    let same = between("EPSG:4284", "EPSG:4284");
    let area = [19.57, 35.14, -168.97, 81.91];
    check(&same, Forward, 21, area, area, 0.0);
}

#[track_caller]
fn check_pole(crs: &str, there: [f64; 4], degrees: [f64; 4]) {
    let area = [
        -1_371_213.762_542_935_6,
        -1_405_880.717_371_31,
        5_371_213.762_542_935,
        5_405_880.717_371_31,
    ];
    let transformer = between(crs, "EPSG:4326");
    let normalized = transformer.normalize_axis_order().unwrap();
    check(&normalized, Forward, 21, area, there, 1.0);
    check(&normalized, Inverse, 21, degrees, area, 1.0);
    check(&transformer, Forward, 21, swap(area), swap(there), 1.0);
    check(&transformer, Inverse, 21, swap(degrees), swap(area), 1.0);
}

#[test]
fn around_the_north_pole() {
    check_pole(
        "EPSG:32661",
        [-180.0, 48.656, 180.0, 90.0],
        [-180.0, 60.0, 180.0, 90.0],
    );
}

#[test]
fn around_the_south_pole() {
    check_pole(
        "EPSG:32761",
        [-180.0, -90.0, 180.0, -48.656],
        [-180.0, -90.0, 180.0, -60.0],
    );
}

#[test]
fn to_a_compound_crs() {
    let transformer = between("EPSG:4326", "EPSG:9707");
    let area = [40.0, -120.0, 64.0, -80.0];
    check(&transformer, Forward, 0, area, area, 1e-8);
}

/// The axis order of a pipeline without CRSs comes from its steps.
#[test]
fn pipelines_without_crs() {
    const TO_DEGREES: &str = "+step +inv +proj=sterea +lat_0=46 +lon_0=25 +k=0.99975 +x_0=500000 \
        +y_0=500000 +ellps=krass +step +proj=push +v_3 +step +proj=cart +ellps=krass +step \
        +proj=helmert +x=2.329 +y=-147.042 +z=-92.08 +rx=0.309 +ry=-0.325 +rz=-0.497 +s=5.69 \
        +convention=coordinate_frame +step +inv +proj=cart +ellps=WGS84 +step +proj=pop +v_3 \
        +step +proj=unitconvert +xy_in=rad +xy_out=deg";
    const FROM_DEGREES: &str = "+step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push \
        +v_3 +step +proj=cart +ellps=WGS84 +step +inv +proj=helmert +x=2.329 +y=-147.042 \
        +z=-92.08 +rx=0.309 +ry=-0.325 +rz=-0.497 +s=5.69 +convention=coordinate_frame +step \
        +inv +proj=cart +ellps=krass +step +proj=pop +v_3 +step +proj=sterea +lat_0=46 \
        +lon_0=25 +k=0.99975 +x_0=500000 +y_0=500000 +ellps=krass";
    const SWAP: &str = "+step +proj=axisswap +order=2,1";
    let metres = [4e5, 4e5, 4.5e5, 4.5e5];
    let degrees = [23.717_708, 45.092_624, 24.363_125, 45.547_942];
    let latitude_first = swap(degrees);
    for (steps, to_degrees, degrees) in [
        (TO_DEGREES.to_owned(), Forward, degrees),
        (FROM_DEGREES.to_owned(), Inverse, degrees),
        (
            format!("{SWAP} {TO_DEGREES} {SWAP}"),
            Forward,
            latitude_first,
        ),
        (
            format!("{SWAP} {FROM_DEGREES} {SWAP}"),
            Inverse,
            latitude_first,
        ),
    ] {
        let text = format!("+proj=pipeline {steps}");
        let pipeline = Transformer::from_operation(&context(), &text).unwrap();
        check(&pipeline, to_degrees, 21, metres, degrees, 1e-6);
        check(&pipeline, to_degrees.opposite(), 21, degrees, metres, 1e3);
    }
}

#[track_caller]
fn check_3d(
    transformer: &Transformer,
    direction: Direction,
    points: usize,
    area: Bounds,
    expected: Bounds,
    limits: [f64; 3],
) {
    let actual = transformer
        .transform_bounds(direction, area, true, points)
        .unwrap();
    for axis in 0..3 {
        let is_near = |a: [f64; 3], b: [f64; 3]| (a[axis] - b[axis]).abs() <= limits[axis];
        assert!(
            is_near(actual.min, expected.min) && is_near(actual.max, expected.max),
            "{actual:?}, but expected {expected:?}"
        );
    }
}

#[test]
fn areas_with_heights() {
    let laea = between("EPSG:4979", LAEA);
    let area = Bounds {
        min: [40.0, -120.0, 0.0],
        max: [64.0, -80.0, 100.0],
    };
    let expected = Bounds {
        min: [-1_684_649.413_38, -350_356.813_77, 0.0],
        max: [1_684_649.413_38, 2_234_551.185_59, 100.0],
    };
    check_3d(&laea, Forward, 0, area, expected, [1.0, 1.0, 0.0]);
    let same = between("EPSG:4979", "EPSG:4979");
    check_3d(&same, Forward, 0, area, area, [0.0; 3]);
}

#[test]
fn geocentric_areas() {
    let degrees = Bounds {
        min: [49.0, 2.0, 0.0],
        max: [50.0, 3.0, 100.0],
    };
    let metres = Bounds {
        min: [4_102_234.41, 143_362.39, 4_790_558.75],
        max: [4_189_946.59, 219_418.53, 4_862_865.64],
    };
    let to_geocentric = between("EPSG:4979", "EPSG:4978");
    check_3d(&to_geocentric, Forward, 0, degrees, metres, [1.0; 3]);
    let from_geocentric = between("EPSG:4978", "EPSG:4979");
    check_3d(&from_geocentric, Inverse, 0, degrees, metres, [1.0; 3]);
    // A box around the geocentric points holds points far below and above them.
    let heights = [-57_187.0, 56_862.2];
    let mut expected = Bounds {
        min: [49.0, 2.0, heights[0]],
        max: [50.0, 3.0, heights[1]],
    };
    let limits = [0.15, 0.15, 1.0];
    check_3d(&from_geocentric, Forward, 2, metres, expected, limits);
    let longitude_first = between("EPSG:4978", "+proj=longlat +datum=WGS84 +type=crs");
    expected.min.swap(0, 1);
    expected.max.swap(0, 1);
    check_3d(&longitude_first, Forward, 2, metres, expected, limits);
}

/// The horizon of the gnomonic projection cuts the area. Points beyond it do not count.
#[test]
fn points_beyond_the_horizon_do_not_count() {
    let gnomonic = between("OGC:CRS84", "ESRI:102036");
    let area = [-180.0, -90.0, 180.0, 1.3];
    let expected = [-49_621_755.4, -116_576_598.5, 49_621_755.4, 50_132_027.2];
    check(&gnomonic, Forward, 21, area, expected, 1.0);
    let flat = |[a, b, c, d]: [f64; 4]| Bounds {
        min: [a, b, 0.0],
        max: [c, d, 0.0],
    };
    let limits = [1.0; 3];
    check_3d(&gnomonic, Forward, 21, flat(area), flat(expected), limits);
}

#[test]
fn the_whole_world() {
    let spilhaus = between("OGC:CRS84", "ESRI:54099");
    let expected = [-16_336_432.4, -16_605_405.9, 16_574_104.3, 16_640_152.9];
    let area = [-180.0, -90.0, 180.0, 90.0];
    check(&spilhaus, Forward, 21, area, expected, 1.0);

    let ease_grid = between("EPSG:6933", "EPSG:4326")
        .normalize_axis_order()
        .unwrap();
    let (x, y) = (17_367_531.320_312_5, 7_314_541.199_218_75);
    let (longitude, latitude) = (180.0, 85.044_599_411_309_9);
    let expected = [-longitude, -latitude, longitude, latitude];
    check(&ease_grid, Forward, 21, [-x, -y, x, y], expected, 1.0);
}

/// Part of the area lies between two lobes of the map.
#[test]
fn an_area_at_an_interruption() {
    let goode = between(
        "PROJCS[\"Interrupted_Goode_Homolosine\",\
         GEOGCS[\"GCS_unnamed ellipse\",DATUM[\"D_unknown\",\
         SPHEROID[\"Unknown\",6378137,298.257223563]],\
         PRIMEM[\"Greenwich\",0],UNIT[\"Degree\",0.0174532925199433]],\
         PROJECTION[\"Interrupted_Goode_Homolosine\"],\
         UNIT[\"metre\",1,AUTHORITY[\"EPSG\",\"9001\"]],\
         AXIS[\"Easting\",EAST],AXIS[\"Northing\",NORTH]]",
        "OGC:CRS84",
    );
    let area = [-15_028_000.0, 7_515_000.0, -14_975_000.0, 7_556_000.0];
    let expected = [-179.2133, 70.9345, -177.9054, 71.4364];
    check(&goode, Forward, 21, area, expected, 1.0);
}
