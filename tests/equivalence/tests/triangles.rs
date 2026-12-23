//! Triangulations in GeoPackages give the same as in JSON files, also where upstream does
//! not find the nearest triangle.

#![allow(clippy::unwrap_used)]

use projrs_core::Coord;
use projrs_equivalence::{apply, build_operation};
use projrs_test_support::Direction;

#[test]
fn the_nearest_triangle_does_not_depend_on_the_format() {
    for name in ["nearest_centroid", "nearest_side"] {
        let open = |end| {
            let file = format!("tests/tinshift_fallback_{name}.{end}");
            build_operation(&format!("+proj=tinshift +file={file}")).unwrap()
        };
        let (json, package) = (open("json"), open("gpkg"));
        for direction in [Direction::Forward, Direction::Inverse] {
            for x in -20..=130 {
                for y in -20..=20 {
                    // Not on an edge: there, only the rule for GeoPackages allows for
                    // rounding, as in upstream.
                    let point = Coord::from_xy(f64::from(x) + 0.3, f64::from(y) / 4.0 + 0.01);
                    let expected = apply(json.as_ref(), direction, point);
                    let found = apply(package.as_ref(), direction, point);
                    assert_eq!(found, expected, "{name} {direction:?} {point:?}");
                }
            }
        }
    }
    // The centroid of the first triangle is 9.9 away, and that of the second one 58.
    // Upstream uses the second one for the GeoPackage.
    let file = "tests/tinshift_fallback_nearest_centroid.gpkg";
    let operation = build_operation(&format!("+proj=tinshift +file={file}")).unwrap();
    let point = Coord::from_xy(10.0, -3.0);
    let found = apply(operation.as_ref(), Direction::Forward, point);
    assert_eq!(found, Ok(point));
}
