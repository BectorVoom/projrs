use thiserror::Error;

/// Errors from creating core objects.
#[derive(Clone, Copy, Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum CoreError {
    /// The semi-major axis is not a positive finite number.
    #[error("semi-major axis {semi_major} must be positive and finite")]
    InvalidSemiMajorAxis {
        /// The rejected value, in metres.
        semi_major: f64,
    },
    /// The shape parameter does not describe an oblate ellipsoid or sphere.
    #[error("squared eccentricity {eccentricity_squared} must be in [0, 1)")]
    InvalidEccentricity {
        /// The squared eccentricity that resulted from the parameters.
        eccentricity_squared: f64,
    },
}

/// Errors from transforming one coordinate.
///
/// The type is `Copy` and never allocates, because it is created per point.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum TransformError {
    /// The input is not a valid coordinate, such as a latitude above 90°.
    #[error("invalid coordinate")]
    InvalidCoordinate,
    /// The point cannot be represented by the projection.
    #[error("point is outside the projection domain")]
    OutsideDomain,
    /// The operation works in one direction only.
    #[error("operation has no inverse")]
    NoInverse,
    /// Newton's method for the geographic latitude did not converge.
    #[error("latitude iteration did not converge")]
    LatitudeNotConverged,
}

impl TransformError {
    /// The `PROJ_ERR_*` value that upstream reports for the same failure.
    #[must_use]
    pub const fn upstream_code(self) -> i32 {
        match self {
            Self::InvalidCoordinate => 2049,
            Self::OutsideDomain => 2050,
            Self::NoInverse => 4098,
            // Upstream reports `PROJ_ERR_INVALID_OP_ILLEGAL_ARG_VALUE` here,
            // not `PROJ_ERR_COORD_TRANSFM_NO_CONVERGENCE`.
            Self::LatitudeNotConverged => 1027,
        }
    }
}
