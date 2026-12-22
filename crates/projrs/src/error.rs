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
    /// No catalog was found: no file on the search paths, and no embedded copy.
    ///
    /// The `Catalog` trait and the object builder that read from the catalog
    /// are not ported yet; lookups stop at the opened rows.
    #[error("no CRS catalog was found")]
    CatalogUnavailable,
}
