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
}
