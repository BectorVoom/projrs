/// Any error from projrs.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// An error from creating a core object.
    #[error(transparent)]
    Core(#[from] projrs_core::CoreError),
    /// An error from creating an operation.
    #[error(transparent)]
    Operation(#[from] projrs_ops::OperationError),
    /// An error from searching for the operations between two CRSs.
    #[error(transparent)]
    Planner(#[from] projrs_ops::planner::PlannerError),
    /// No operation between two CRSs fits the options.
    #[error("no operation between the CRSs fits the options")]
    NoOperation,
    /// A text describes something else than it should.
    #[error("not a {expected}: {text}")]
    WrongObject {
        /// What the text should describe.
        expected: &'static str,
        /// The text.
        text: String,
    },
    /// An error from transforming a coordinate.
    #[error(transparent)]
    Transform(#[from] projrs_core::TransformError),
    /// An error from reading a text.
    #[error(transparent)]
    Parse(#[from] projrs_core::ParseError),
    /// An error from reading a text of a user.
    #[error(transparent)]
    UserInput(#[from] projrs_core::user_input::UserInputError),
    /// An error from opening or reading a catalog.
    #[error(transparent)]
    Database(#[from] projrs_db::DatabaseError),
    /// An error from a grid file.
    #[error(transparent)]
    Grid(#[from] projrs_grids::GridError),
    /// A file could not be downloaded.
    #[error("cannot download `{name}`: {problem}")]
    Download {
        /// The name or address of the file.
        name: String,
        /// What went wrong.
        problem: String,
    },
    /// An area cannot be transformed as it was asked for.
    #[error("wrong bounds: {0}")]
    InvalidBounds(&'static str),
    /// A variable of the environment has a value that it cannot have.
    #[error(transparent)]
    InvalidVariable(#[from] projrs_core::compute_settings::InvalidVariable),
    /// No catalog was found: no file on the search paths, and no embedded copy.
    #[error("no CRS catalog was found")]
    CatalogUnavailable,
}
