//! The interface shared by all coordinate operations.

use crate::{Coord, TransformError};

/// Units of the coordinates an operation reads or writes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum IoUnits {
    /// The operation does not depend on units.
    Any,
    /// Longitude and latitude in radians.
    Radians,
    /// Longitude and latitude in degrees.
    Degrees,
    /// Projected coordinates in metres.
    Projected,
    /// Geocentric coordinates in metres.
    Cartesian,
}

/// A coordinate operation.
///
/// Implementations validate their parameters on construction and are immutable
/// afterwards, so one value can be shared between threads.
pub trait Operation: Send + Sync + std::fmt::Debug {
    /// Transforms a point in the forward direction.
    ///
    /// # Errors
    /// Returns an error if the point cannot be transformed.
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError>;

    /// Transforms a point in the inverse direction.
    ///
    /// # Errors
    /// Returns [`TransformError::NoInverse`] if the operation is one-way, or
    /// another error if the point cannot be transformed.
    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError>;

    /// Returns true if [`Operation::inverse`] is available.
    fn has_inverse(&self) -> bool;

    /// Units read by [`Operation::forward`].
    fn input_units(&self) -> IoUnits;

    /// Units written by [`Operation::forward`].
    fn output_units(&self) -> IoUnits;
}
