// Upstream: PROJ/src/crs_to_crs.cpp
// Upstream: PROJ/src/trans.cpp

//! Points between 500 fixed pairs of CRSs, compared with upstream.
//!
//! `cargo xtask gen-reference` writes the expected coordinates, and the names
//! of the operations that made them, for the pairs in
//! `tests/data/crs_pairs.txt` and `tests/data/epoch_pairs.txt`.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

mod database;

use std::path::Path;

use projrs::{Context, Coord, Direction, Transformer};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::user_input::UserObject;

const REFERENCE: &str = "../../tests/data/reference/transforms";
const TIME: f64 = 2010.5;

fn point(text: &str) -> Option<[f64; 3]> {
    if text == "-" {
        return None;
    }
    let values = text.split(' ');
    let values = values.map(|bits| f64::from_bits(u64::from_str_radix(bits, 16).unwrap()));
    Some(values.collect::<Vec<_>>().try_into().unwrap())
}

fn coord([x, y, z]: [f64; 3]) -> Coord {
    Coord::new(x, y, z, TIME)
}

/// The largest difference as a part of what is allowed: 1e-11 of the value, at
/// least 1e-11, and 5 units in the last place of a geocentric coordinate for
/// heights, because these come from geocentric coordinates.
fn difference(actual: Coord, expected: [f64; 3]) -> f64 {
    const HEIGHT_LIMIT: f64 = 5.0 * 9.313_225_746_154_785e-10;
    let limit = |value: f64| 1e-11 * value.abs().max(1.0);
    let [x, y, z] = expected;
    let differences = [
        (actual.x - x).abs() / limit(x),
        (actual.y - y).abs() / limit(y),
        (actual.z - z).abs() / limit(z).max(HEIGHT_LIMIT),
    ];
    differences.into_iter().fold(0.0, f64::max)
}

/// Projections that are not ported yet.
const WAITING: [&str; 3] = ["cea", "krovak", "tmerczoned"];

/// Whether a CRS needs an operation that is not ported yet.
fn is_waiting(context: &Context, crs: &str) -> bool {
    let UserObject::Crs(crs) = context.create_from_user_input(crs).unwrap() else {
        return false;
    };
    let text = crs.to_proj_string(&ProjStringOptions::new());
    text.is_ok_and(|text| {
        let mut words = text.split(' ');
        words.any(|word| {
            word.strip_prefix("+proj=")
                .is_some_and(|name| WAITING.contains(&name))
        })
    })
}

fn check(line: &str, transformer: &Transformer) -> Result<f64, String> {
    let mut fields = line.split('\t');
    let input = coord(point(fields.next().unwrap()).unwrap());
    let name = fields.next().unwrap();
    let there = point(fields.next().unwrap());
    let back = point(fields.next().unwrap());
    let actual = transformer.transform_with_operation(Direction::Forward, input);
    let (actual, expected) = match (actual, there) {
        (Err(_), None) => return Ok(0.0),
        (Ok((actual, operation)), Some(expected)) if operation.name() == name => (actual, expected),
        (actual, _) => {
            let actual = actual.map(|(coord, operation)| (coord, operation.name()));
            return Err(format!("expected {line}\n  got {actual:?}"));
        }
    };
    let there = difference(actual, expected);
    let back = match (
        transformer.transform(Direction::Inverse, coord(expected)),
        back,
    ) {
        (Err(_), None) => 0.0,
        (Ok(actual), Some(expected)) => difference(actual, expected),
        (actual, _) => return Err(format!("expected {line}\n  got back {actual:?}")),
    };
    Ok(there.max(back))
}

fn check_file(file: &str) {
    let context = Context::builder()
        .database_path(database::database("transformer-pairs").clone())
        .build();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(REFERENCE)
        .join(file);
    let text = std::fs::read_to_string(path).unwrap();
    let mut transformer = None;
    let mut problems = Vec::new();
    let mut largest: f64 = 0.0;
    let mut waiting = 0;
    let mut pair = "";
    for line in text.lines() {
        if let Some(header) = line.strip_prefix("# ") {
            pair = header;
            let fields: Vec<&str> = header.split('\t').collect();
            transformer = None;
            if fields[..2].iter().any(|crs| is_waiting(&context, crs)) {
                waiting += 1;
                continue;
            }
            let found = Transformer::new(&context, fields[0], fields[1]);
            if found.is_ok() != (fields[2] != "-") {
                problems.push(format!("{header}: {:?}", found.as_ref().err()));
            }
            transformer = found.ok();
        } else if let Some(transformer) = &transformer {
            match check(line, transformer) {
                Ok(difference) if difference <= 1.0 => largest = largest.max(difference),
                Ok(difference) => problems.push(format!("{pair}: {difference:e} for {line}")),
                Err(problem) => problems.push(format!("{pair}: {problem}")),
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{} problems\n{}",
        problems.len(),
        problems.join("\n")
    );
    println!("{waiting} pairs wait, {largest} of the limit");
}

#[test]
fn points_match_upstream_part_1() {
    check_file("part-1.txt");
}

#[test]
fn points_match_upstream_part_2() {
    check_file("part-2.txt");
}

#[test]
fn points_match_upstream_part_3() {
    check_file("part-3.txt");
}

#[test]
fn points_match_upstream_part_4() {
    check_file("part-4.txt");
}

#[test]
fn points_with_epochs_match_upstream_part_1() {
    check_file("epochs-1.txt");
}

#[test]
fn points_with_epochs_match_upstream_part_2() {
    check_file("epochs-2.txt");
}
