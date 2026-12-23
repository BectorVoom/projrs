//! The state of a point as a number, because a kernel cannot return a `Result`.

use projrs_core::TransformError;

/// The point has a result, or gets one from the next instructions.
pub const READY: u32 = 0;
/// The input had a NaN, so the result is NaN, and no instruction runs.
pub const NAN_INPUT: u32 = 254;
/// The kernel cannot tell the result. The CPU has to transform the batch.
pub const NEEDS_CPU: u32 = 255;

/// The errors with the numbers 1, 2, and so on.
const ERRORS: [TransformError; 12] = [
    TransformError::InvalidCoordinate,
    TransformError::OutsideDomain,
    TransformError::NoInverse,
    TransformError::LatitudeNotConverged,
    TransformError::NoOperation,
    TransformError::PolynomialNotConverged,
    TransformError::OutsideGrid,
    TransformError::GridWithoutValue,
    TransformError::GridNotConverged,
    TransformError::MissingTime,
    TransformError::UnusableGrid,
    TransformError::NetworkFailure,
];

/// The number of an error. An error without a number leaves the point to the CPU.
#[must_use]
pub fn code(error: TransformError) -> u32 {
    let numbers = 1u32..;
    let known = numbers.zip(ERRORS).find(|(_, known)| *known == error);
    known.map_or(NEEDS_CPU, |(number, _)| number)
}

/// The error with a number, or `None` if the point did not fail.
#[must_use]
pub fn error(code: u32) -> Option<TransformError> {
    let index = usize::try_from(code).ok()?.checked_sub(1)?;
    ERRORS.get(index).copied()
}
