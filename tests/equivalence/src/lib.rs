//! Runs projrs on upstream reference files.

#![deny(unsafe_code)]

mod definition;
mod resources;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use projrs_core::{Coord, DEG_TO_RAD, IoUnits, Operation, TransformError};
use projrs_test_support::{
    Deviation, Direction, Reference, Tolerance, linear_tolerance_scale, longitude_difference,
};

pub use definition::build_operation;

/// Directory that holds the reference files.
#[must_use]
pub fn reference_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/reference")
}

/// Loads all reference files, sorted by name.
///
/// # Errors
/// Returns an error if a file cannot be read.
pub fn load_references() -> Result<Vec<(String, Reference)>> {
    let directory = reference_directory();
    let mut paths = std::fs::read_dir(&directory)
        .with_context(|| format!("cannot list {}", directory.display()))?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<Vec<_>>>()?;
    // The directories hold texts, not coordinates.
    paths.retain(|path| path.is_file());
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let name = path.file_stem().context("file has no name")?;
            Ok((name.to_string_lossy().into_owned(), Reference::load(&path)?))
        })
        .collect()
}

/// Applies an operation in the direction of a reference file.
///
/// # Errors
/// Returns the error of the operation.
pub fn apply(
    operation: &dyn Operation,
    direction: Direction,
    input: Coord,
) -> Result<Coord, TransformError> {
    match direction {
        Direction::Forward => operation.forward(input),
        Direction::Inverse => operation.inverse(input),
    }
}

/// The components of a coordinate that a reference file holds.
#[must_use]
pub fn components(reference: &Reference, coord: Coord) -> Vec<f64> {
    let mut values = vec![coord.x, coord.y];
    if reference.is_four_dimensional {
        values.extend([coord.z, coord.t]);
    }
    values
}

/// Compares two finite results of an operation.
///
/// The units of the result choose the limit: angles have the angular one, and
/// all other values, also heights, the linear one. Times must be equal.
#[must_use]
pub fn deviations(
    reference: &Reference,
    operation: &dyn Operation,
    actual: Coord,
    expected: Coord,
) -> Vec<Deviation> {
    let tolerance = reference.tolerance;
    let units = match reference.direction {
        Direction::Forward => operation.output_units(),
        Direction::Inverse => operation.input_units(),
    };
    let mut deviations = match units {
        IoUnits::Radians => {
            let limit = tolerance.angular_limit() * DEG_TO_RAD;
            let longitude = longitude_difference(actual.x, expected.x, expected.y, limit);
            vec![
                tolerance.angular_deviation(longitude),
                tolerance.angular_deviation(actual.y - expected.y),
            ]
        }
        _ => vec![
            tolerance.linear_deviation(actual.x, expected.x),
            tolerance.linear_deviation(actual.y, expected.y),
        ],
    };
    if reference.is_four_dimensional {
        deviations.push(tolerance.linear_deviation(actual.z, expected.z));
        // `topocentric` mixes all components, so rounding depends on the
        // largest one. See docs/TOLERANCES.md.
        if reference.definition.contains("+proj=topocentric") {
            let largest = [expected.x, expected.y, expected.z, actual.x, actual.y]
                .into_iter()
                .fold(0.0_f64, |largest, value| largest.max(value.abs()));
            let allowed = tolerance.linear_limit() * linear_tolerance_scale(tolerance, largest);
            for deviation in &mut deviations {
                deviation.allowed = allowed;
            }
        }
        // Infinity stands for "no time".
        if expected.t.is_finite() {
            deviations.push(Tolerance::Exact.linear_deviation(actual.t, expected.t));
        }
    }
    deviations
}
