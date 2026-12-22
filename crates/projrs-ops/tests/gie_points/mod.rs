//! Points as `gie` reads them: degrees for angles, and 0 for what is left out.

#![allow(dead_code, clippy::unwrap_used)]

use projrs_core::{Coord, DEG_TO_RAD, IoUnits, Operation};
use projrs_ops::{OperationError, ProjOperation};

pub fn create(definition: &str) -> ProjOperation {
    ProjOperation::new(definition).unwrap()
}

pub fn error(definition: &str) -> OperationError {
    ProjOperation::new(definition).unwrap_err()
}

pub fn point(values: &[f64]) -> Coord {
    let value = |index| values.get(index).copied().unwrap_or(0.0);
    Coord::new(value(0), value(1), value(2), value(3))
}

fn to_radians(coord: Coord, units: IoUnits) -> Coord {
    if units == IoUnits::Radians {
        Coord {
            x: coord.x * DEG_TO_RAD,
            y: coord.y * DEG_TO_RAD,
            ..coord
        }
    } else {
        coord
    }
}

/// Transforms a point given in the units of `gie`, and returns it in them.
pub fn transform(operation: &ProjOperation, is_forward: bool, values: &[f64]) -> Coord {
    let (input, output) = if is_forward {
        (operation.input_units(), operation.output_units())
    } else {
        (operation.output_units(), operation.input_units())
    };
    let coord = to_radians(point(values), input);
    let mut result = if is_forward {
        operation.forward(coord)
    } else {
        operation.inverse(coord)
    }
    .unwrap();
    if output == IoUnits::Radians {
        result.x /= DEG_TO_RAD;
        result.y /= DEG_TO_RAD;
    }
    result
}

/// Checks one `accept` and `expect` of `gie`. Only the components of `expected`
/// are compared, each with `tolerance`.
#[track_caller]
pub fn check(
    operation: &ProjOperation,
    is_forward: bool,
    accept: &[f64],
    expected: &[f64],
    tolerance: f64,
) {
    let actual = transform(operation, is_forward, accept);
    let components = [actual.x, actual.y, actual.z, actual.t];
    for (actual_value, expected_value) in components.iter().zip(expected) {
        assert!(
            (actual_value - expected_value).abs() <= tolerance,
            "{accept:?} gives {actual:?} instead of {expected:?}"
        );
    }
}

/// Goes forward and back and expects the start.
#[track_caller]
pub fn check_round_trip(operation: &ProjOperation, accept: &[f64], tolerance: f64) {
    let output = transform(operation, true, accept);
    let back = [output.x, output.y, output.z, output.t];
    check(operation, false, &back, accept, tolerance);
}
