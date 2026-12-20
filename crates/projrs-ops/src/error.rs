use thiserror::Error;

/// Errors from creating coordinate operations.
#[derive(Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum OperationError {
    /// A parameter value is outside its valid range.
    #[error("invalid value {value} for {parameter}: {requirement}")]
    InvalidParameter {
        /// Name of the parameter, as in a PROJ string.
        parameter: &'static str,
        /// The rejected value, in radians for angles.
        value: f64,
        /// The condition the value must meet.
        requirement: &'static str,
    },
    /// The ellipsoid is too eccentric for the projection.
    #[error("squared eccentricity {eccentricity_squared} is too close to 1")]
    UnsupportedEccentricity {
        /// Squared eccentricity of the ellipsoid.
        eccentricity_squared: f64,
    },
    /// An error from `projrs-core`.
    #[error(transparent)]
    Core(#[from] projrs_core::CoreError),
}
