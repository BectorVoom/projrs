//! Every short list of operations, joined, compared with the table that Lean
//! writes. See `docs/design/lean/Projrs/Join.lean`.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::join::join_operations;
use projrs_core::conversion::{CoordinateOperation, HelmertConvention, Transformation};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::object::{Criterion, ObjectProperties};

const TABLE: &str = include_str!("../../../tests/data/models/joined.txt");

const NUMBERS: [i32; 4] = [1, -1, 2, -2];

/// An operation for each number. The inverse has the opposite number.
fn operation(number: i32) -> CoordinateOperation {
    let crs = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let forward = CoordinateOperation::Transformation(
        Transformation::helmert(
            ObjectProperties::new(format!("operation {}", number.abs())),
            Arc::clone(&crs),
            crs,
            HelmertConvention::PositionVector,
            &[f64::from(number.abs()), 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
        )
        .unwrap(),
    );
    if number > 0 {
        forward
    } else {
        forward.inverse().unwrap()
    }
}

#[test]
fn joined_operations_match_the_model() {
    let operations = NUMBERS.map(|number| (number, operation(number)));
    let find = |number: &str| {
        let number: i32 = number.parse().unwrap();
        let mut all = operations.iter();
        all.find(|(other, _)| *other == number).unwrap().1.clone()
    };
    let mut count = 0;
    for line in TABLE.lines().filter(|line| !line.starts_with('#')) {
        let (list, expected) = line.split_once(' ').unwrap();
        let joined = join_operations(list.split(',').map(find).collect(), true).unwrap();
        let left = joined.steps().unwrap_or(std::slice::from_ref(&joined));
        let left: Vec<String> = left
            .iter()
            .map(|step| {
                let mut all = operations.iter();
                let same = |(_, other): &&(i32, CoordinateOperation)| {
                    step.is_equivalent_to(other, Criterion::Equivalent)
                };
                all.find(same).unwrap().0.to_string()
            })
            .collect();
        assert_eq!(left.join(","), expected, "{list}");
        count += 1;
    }
    assert_eq!(count, 4 + 16 + 64 + 256 + 1024);
}
