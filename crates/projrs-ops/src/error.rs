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
    /// A parameter has a text that cannot be read.
    #[error("invalid text `{text}` for {parameter}")]
    InvalidText {
        /// Name of the parameter, as in a PROJ string.
        parameter: &'static str,
        /// The rejected text.
        text: String,
    },
    /// The parameters need a point that is outside the projection domain.
    #[error("{parameter} needs a point outside the projection domain")]
    OutsideDomain {
        /// Name of the parameter, as in a PROJ string.
        parameter: &'static str,
    },
    /// A required parameter is missing.
    #[error("missing parameter {parameter}")]
    MissingParameter {
        /// Name of the parameter, as in a PROJ string.
        parameter: &'static str,
    },
    /// Two parameters exclude each other, or one of two is required.
    #[error("exactly one of {first} and {second} must be given")]
    ExclusiveParameters {
        /// Name of one parameter.
        first: &'static str,
        /// Name of the other parameter.
        second: &'static str,
    },
    /// No operation has this name.
    #[error("unknown operation `{name}`")]
    UnknownOperation {
        /// The value of `+proj`.
        name: String,
    },
    /// The definition is not a valid list of parameters or steps.
    #[error("invalid definition: {problem}")]
    InvalidDefinition {
        /// What is wrong.
        problem: &'static str,
    },
    /// The output of one step does not fit the input of the next one.
    #[error("the units between steps {step} and {} do not match", step + 1)]
    MismatchedUnits {
        /// Number of the first of the two steps, counted from 1.
        step: usize,
    },
    /// A step is used in a direction that it does not have.
    #[error("operation `{name}` has no inverse")]
    NoInverse {
        /// The value of `+proj`.
        name: &'static str,
    },
    /// An `+init` file or section, or a grid, cannot be found.
    #[error("cannot find `{name}`")]
    ResourceNotFound {
        /// Name of the file, or `file:section`.
        name: String,
    },
    /// The ellipsoid is too eccentric for the projection.
    #[error("squared eccentricity {eccentricity_squared} is too close to 1")]
    UnsupportedEccentricity {
        /// Squared eccentricity of the ellipsoid.
        eccentricity_squared: f64,
    },
    /// A grid cannot be used.
    #[error(transparent)]
    Grid(#[from] projrs_grids::GridError),
    /// The model in a JSON file is wrong.
    #[error("the model in `{file}` is wrong: {problem}")]
    InvalidModel {
        /// The value of the parameter that names the file.
        file: String,
        /// What is wrong.
        problem: String,
    },
    /// An error from `projrs-core`.
    #[error(transparent)]
    Core(#[from] projrs_core::CoreError),
}

impl OperationError {
    /// The `PROJ_ERR_*` value that upstream reports for the same failure.
    #[must_use]
    pub const fn upstream_code(&self) -> i32 {
        match self {
            Self::InvalidDefinition { .. } | Self::MismatchedUnits { .. } => 1025,
            Self::MissingParameter { .. } => 1026,
            Self::InvalidParameter { .. }
            | Self::InvalidText { .. }
            | Self::UnknownOperation { .. }
            | Self::UnsupportedEccentricity { .. }
            | Self::Core(_) => 1027,
            Self::ExclusiveParameters { .. } => 1028,
            // Upstream's constructors replace any error of a grid, also one of the network.
            Self::ResourceNotFound { .. } | Self::InvalidModel { .. } | Self::Grid(_) => 1029,
            Self::OutsideDomain { .. } => 2050,
            Self::NoInverse { .. } => 4098,
        }
    }
}
