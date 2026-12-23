//! Values between the nodes of a grid.

mod horizontal;
mod three_samples;
mod vertical;

use projrs_core::TransformError;

use crate::grid::GridKind;
use crate::list::{FoundGrid, GridList};

/// How often a file may change during one point before it counts as broken.
const MAX_REOPENS: usize = 8;

impl<K: GridKind> GridList<K> {
    /// Runs `action`, and runs it again if a file has changed while it was read.
    ///
    /// `action` returns `Err` with the grid if that has a changed file.
    ///
    /// # Errors
    /// Returns the error of `action`, or an error if the file keeps changing or cannot
    /// be opened again.
    pub fn retry_after_change<T>(
        &self,
        mut action: impl FnMut() -> Result<Result<T, TransformError>, FoundGrid<K>>,
    ) -> Result<T, TransformError> {
        for _ in 0..MAX_REOPENS {
            match action() {
                Ok(result) => return result,
                Err(changed) => self.reopen(&changed)?,
            }
        }
        Err(TransformError::NetworkFailure)
    }
}

/// The weights of the nodes 00, 10, 01, and 11, where the first digit is the column.
fn bilinear_weights(x: f64, y: f64) -> [f64; 4] {
    let (other_x, other_y) = (1.0 - x, 1.0 - y);
    [other_x * other_y, x * other_y, other_x * y, x * y]
}
