use anyhow::Result;
use projrs_core::Operation;
use projrs_ops::ProjOperation;

use crate::resources::UpstreamFiles;

/// Builds the operation for a PROJ string in a reference file.
///
/// # Errors
/// Returns an error if the string is wrong.
pub fn build_operation(definition: &str) -> Result<Box<dyn Operation>> {
    Ok(Box::new(ProjOperation::with_resources(
        definition,
        &UpstreamFiles::new(),
    )?))
}
