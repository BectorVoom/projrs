use thiserror::Error;

use crate::coordinate_system::{AxisProblem, CoordinateSystemKind};
use crate::datum::EnsembleProblem;

/// Errors from creating core objects.
#[allow(clippy::enum_variant_names)]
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
    /// A bound is NaN, or the southern bound is above the northern one.
    #[error("invalid bounding box: west {west}, south {south}, east {east}, north {north}")]
    InvalidBoundingBox {
        /// Western bound in degrees.
        west: f64,
        /// Southern bound in degrees.
        south: f64,
        /// Eastern bound in degrees.
        east: f64,
        /// Northern bound in degrees.
        north: f64,
    },
    /// The datums do not fit together.
    #[error("invalid datum ensemble: {problem}")]
    InvalidDatumEnsemble {
        /// The reason.
        problem: EnsembleProblem,
    },
    /// The axes do not fit the kind of coordinate system.
    #[error("invalid {} coordinate system: {problem}", kind.name())]
    InvalidCoordinateSystem {
        /// The kind that was requested.
        kind: CoordinateSystemKind,
        /// The reason.
        problem: AxisProblem,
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
