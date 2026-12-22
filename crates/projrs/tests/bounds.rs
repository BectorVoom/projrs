//! Areas, compared with `proj_trans_bounds` of upstream's library.

#![allow(clippy::unwrap_used)]

use projrs::testing::bounds::{Bounds, BoundsTransform, HorizontalAxes};
use projrs::{Coord, Error, Operation, ProjOperation, TransformError};

const UTM: &str = "+proj=utm +zone=31 +ellps=GRS80";
const MERCATOR: &str = "+proj=merc +lon_0=180 +ellps=GRS80";
const TRANSVERSE: &str = "+proj=tmerc +ellps=GRS80";
const CONIC: &str = "+proj=lcc +lat_1=30 +lat_2=60 +lon_0=170 +ellps=GRS80";

struct Case {
    projection: &'static str,
    is_forward: bool,
    /// West, south, east, north, or the same for projected coordinates.
    area: [f64; 4],
    points: usize,
    expected: [f64; 4],
}

const fn case(
    projection: &'static str,
    is_forward: bool,
    area: [f64; 4],
    points: usize,
    expected: [f64; 4],
) -> Case {
    Case {
        projection,
        is_forward,
        area,
        points,
        expected,
    }
}

/// Written by a C program that calls upstream's library.
const CASES: [Case; 9] = [
    case(
        UTM,
        true,
        [1.0, 40.0, 6.0, 50.0],
        21,
        [
            329_274.505_727_727_1,
            4_427_758.207_911_813,
            756_099.647_972_017_8,
            5_542_944.018_526_015,
        ],
    ),
    case(
        UTM,
        false,
        [400_000.0, 4_000_000.0, 800_000.0, 6_000_000.0],
        21,
        [
            1.469_298_743_620_250_7,
            36.098_349_196_454_585,
            7.584_881_842_036_585,
            54.148_023_667_836_35,
        ],
    ),
    case(
        UTM,
        false,
        [400_000.0, 4_000_000.0, 800_000.0, 6_000_000.0],
        2,
        [
            1.469_298_743_620_250_7,
            36.098_349_196_454_585,
            7.584_881_842_036_585,
            54.147_022_696_508_62,
        ],
    ),
    case(
        MERCATOR,
        false,
        [-2_000_000.0, -3_000_000.0, 2_000_000.0, 4_000_000.0],
        21,
        [
            162.033_694_317_609_6,
            -26.159_363_872_624_958,
            -162.033_694_317_609_6,
            33.963_262_678_977_08,
        ],
    ),
    case(
        MERCATOR,
        true,
        [170.0, -20.0, -160.0, 30.0],
        21,
        [
            -1_113_194.907_932_734_3,
            -2_258_423.649_024_879,
            2_226_389.815_865_468_7,
            3_482_189.085_304_029,
        ],
    ),
    case(
        TRANSVERSE,
        false,
        [-1_000_000.0, 9_500_000.0, 1_000_000.0, 10_500_000.0],
        21,
        [-180.0, 80.021_845_862_567_56, 180.0, 90.0],
    ),
    case(
        TRANSVERSE,
        false,
        [-1_000_000.0, -10_500_000.0, 1_000_000.0, -9_500_000.0],
        21,
        [-180.0, -90.0, 180.0, -80.021_845_862_567_56],
    ),
    case(
        CONIC,
        false,
        [-1_000_000.0, 3_000_000.0, 3_000_000.0, 6_000_000.0],
        21,
        [
            155.386_237_364_873_24,
            19.365_867_564_089_132,
            -149.511_131_900_115_12,
            51.310_207_821_569_406,
        ],
    ),
    case(
        CONIC,
        true,
        [150.0, 20.0, -170.0, 70.0],
        0,
        [
            -2_190_806.359_079_182,
            2_830_863.446_794_613,
            2_190_806.359_079_179_4,
            8_207_809.325_619_782,
        ],
    ),
];

fn swapped(coord: Coord) -> Coord {
    Coord {
        x: coord.y,
        y: coord.x,
        ..coord
    }
}

fn degrees(coord: Coord) -> Coord {
    Coord {
        x: coord.x.to_degrees(),
        y: coord.y.to_degrees(),
        ..coord
    }
}

fn radians(coord: Coord) -> Coord {
    Coord {
        x: coord.x.to_radians(),
        y: coord.y.to_radians(),
        ..coord
    }
}

/// The area in the order of the axes.
fn ordered([a, b, c, d]: [f64; 4], axes: HorizontalAxes) -> Bounds {
    if axes == HorizontalAxes::LatitudeLongitude {
        Bounds::from_xy(b, a, d, c)
    } else {
        Bounds::from_xy(a, b, c, d)
    }
}

/// Transforms the area of a case, with this order of the geographic axes.
fn transform(case: &Case, axes: HorizontalAxes, has_height: bool) -> Result<Bounds, Error> {
    let operation = ProjOperation::new(case.projection).unwrap();
    let order = |coord| {
        if axes == HorizontalAxes::LatitudeLongitude {
            swapped(coord)
        } else {
            coord
        }
    };
    let project = |coord| operation.forward(radians(order(coord)));
    let unproject = |coord| operation.inverse(coord).map(degrees).map(order);
    let (bounds, area) = if case.is_forward {
        let bounds = BoundsTransform {
            forward: &project,
            inverse: &unproject,
            input: axes,
            output: HorizontalAxes::Other,
        };
        (bounds, ordered(case.area, axes))
    } else {
        let bounds = BoundsTransform {
            forward: &unproject,
            inverse: &project,
            input: HorizontalAxes::Other,
            output: axes,
        };
        (bounds, ordered(case.area, HorizontalAxes::Other))
    };
    bounds.transform(area, has_height, case.points)
}

#[test]
fn areas_match_upstream() {
    for case in &CASES {
        for axes in [
            HorizontalAxes::LongitudeLatitude,
            HorizontalAxes::LatitudeLongitude,
        ] {
            let (output, limit) = if case.is_forward {
                (HorizontalAxes::Other, 1e-6) // metres
            } else {
                (axes, 1e-10) // degrees
            };
            let expected = ordered(case.expected, output);
            for has_height in [false, true] {
                let actual = transform(case, axes, has_height).unwrap();
                let pairs = actual.min.iter().chain(&actual.max);
                let mut pairs = pairs.zip(expected.min.iter().chain(&expected.max));
                assert!(
                    pairs.all(|(a, b)| (a - b).abs() < limit),
                    "{} {axes:?}: {actual:?}, expected {expected:?}",
                    case.projection
                );
            }
        }
    }
}

#[test]
fn wrong_requests_are_errors() {
    let error = |projection, is_forward, area, points| {
        let case = case(projection, is_forward, area, points, [0.0; 4]);
        transform(&case, HorizontalAxes::LongitudeLatitude, false).unwrap_err()
    };
    let wrong_latitudes = error(UTM, true, [1.0, 50.0, 6.0, 40.0], 21);
    assert!(matches!(wrong_latitudes, Error::InvalidBounds(_)));
    for points in [0, 1, 10_001] {
        let wrong_points = error(UTM, false, [4e5, 4e6, 5e5, 5e6], points);
        assert!(matches!(wrong_points, Error::InvalidBounds(_)), "{points}");
    }
    // All latitudes are above 90°.
    let nowhere = error(CONIC, true, [1.0, 100.0, 2.0, 110.0], 5);
    assert!(matches!(
        nowhere,
        Error::Transform(TransformError::OutsideDomain)
    ));
}

#[test]
fn points_outside_the_domain_do_not_count() {
    let forward = |coord: Coord| {
        if coord.y > 7.5 {
            Err(TransformError::OutsideDomain)
        } else {
            Ok(coord)
        }
    };
    let bounds = BoundsTransform {
        forward: &forward,
        inverse: &forward,
        input: HorizontalAxes::Other,
        output: HorizontalAxes::Other,
    };
    let area = Bounds::from_xy(0.0, 0.0, 10.0, 10.0);
    // The edges have points at 0, 1, 2, and so on.
    let result = bounds.transform(area, false, 9).unwrap();
    assert_eq!(result, Bounds::from_xy(0.0, 0.0, 10.0, 7.0));
}

#[test]
fn a_geocentric_box_uses_all_its_edges() {
    let cart = ProjOperation::new("+proj=cart +ellps=GRS80").unwrap();
    let to_degrees = |coord| cart.inverse(coord).map(degrees);
    let from_degrees = |coord| cart.forward(radians(coord));
    let bounds = BoundsTransform {
        forward: &to_degrees,
        inverse: &from_degrees,
        input: HorizontalAxes::Geocentric,
        output: HorizontalAxes::LongitudeLatitude,
    };
    let area = Bounds {
        min: [4.0e6, 1.0e5, 4.7e6],
        max: [4.2e6, 3.0e5, 4.9e6],
    };
    let result = bounds.transform(area, true, 21).unwrap();
    let corner = |x, y, z| to_degrees(Coord::new(x, y, z, 0.0)).unwrap();
    // The extremes of a box this far from the axis are at its corners.
    let west = corner(4.2e6, 1.0e5, 4.7e6).x;
    let east = corner(4.0e6, 3.0e5, 4.7e6).x;
    let low = corner(4.0e6, 1.0e5, 4.7e6).z;
    assert!((result.min[0] - west).abs() < 1e-9, "{result:?}");
    // The largest corner is not among the points of the ring, but of an edge.
    assert!((result.max[0] - east).abs() < 1e-9, "{result:?}");
    assert!((result.min[2] - low).abs() < 1e-6, "{result:?}");
}
