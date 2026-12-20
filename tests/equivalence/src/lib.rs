//! Runs projrs on upstream reference files.

#![deny(unsafe_code)]

mod definition;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use projrs_core::{Coord, DEG_TO_RAD, Operation, TransformError};
use projrs_test_support::{Deviation, Direction, Reference, longitude_difference};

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
    // `crs/` holds hashes of CRS texts, not coordinates.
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

/// Compares the horizontal components of two finite coordinates.
#[must_use]
pub fn deviations(reference: &Reference, actual: Coord, expected: Coord) -> [Deviation; 2] {
    let tolerance = reference.tolerance;
    match reference.direction {
        Direction::Forward => [
            tolerance.linear_deviation(actual.x, expected.x),
            tolerance.linear_deviation(actual.y, expected.y),
        ],
        Direction::Inverse => {
            let limit = tolerance.angular_limit() * DEG_TO_RAD;
            let longitude = longitude_difference(actual.x, expected.x, expected.y, limit);
            [
                tolerance.angular_deviation(longitude),
                tolerance.angular_deviation(actual.y - expected.y),
            ]
        }
    }
}
