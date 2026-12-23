use projrs_core::TransformError;
use thiserror::Error;

/// Errors from opening and reading grids.
#[derive(Clone, Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum GridError {
    /// There is no such file.
    #[error("cannot find the grid `{name}`")]
    NotFound {
        /// The name of the file.
        name: String,
    },
    /// The file exists but cannot be read.
    #[error("cannot read the grid `{name}`: {kind}")]
    Unreadable {
        /// The name of the file.
        name: String,
        /// What the system reported.
        kind: std::io::ErrorKind,
    },
    /// The file is of a format that is unknown or not in this build.
    #[error("`{name}` is not a grid of a known format")]
    UnknownFormat {
        /// The name of the file.
        name: String,
    },
    /// The content of the file is wrong.
    #[error("invalid grid `{name}`: {problem}")]
    Invalid {
        /// The name of the file.
        name: String,
        /// What is wrong.
        problem: &'static str,
    },
    /// The file ends before the data.
    #[error("the grid `{name}` is too short")]
    Truncated {
        /// The name of the file.
        name: String,
    },
    /// A node was requested that the grid does not have.
    #[error("no node {x}, {y} in the grid")]
    NoSuchNode {
        /// Column, counted from the west.
        x: usize,
        /// Row, counted from the south.
        y: usize,
    },
    /// A remote file could not be loaded.
    #[error("cannot load `{name}`: {reason}")]
    Network {
        /// The address of the file.
        name: String,
        /// What went wrong.
        reason: String,
    },
}

impl GridError {
    /// The `PROJ_ERR_*` value that upstream reports for the same failure.
    #[must_use]
    pub const fn upstream_code(&self) -> i32 {
        match self {
            Self::Network { .. } => 4099,
            _ => 1029,
        }
    }
}

impl From<GridError> for TransformError {
    fn from(error: GridError) -> Self {
        match error {
            GridError::Network { .. } => Self::NetworkFailure,
            GridError::NoSuchNode { .. } => Self::OutsideGrid,
            _ => Self::UnusableGrid,
        }
    }
}
