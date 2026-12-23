// Upstream: PROJ/src/grids.cpp

use std::f64::consts::TAU;

use projrs_core::TransformError;

use super::bilinear_weights;
use crate::grid::{Generic, Grid};

impl Grid<Generic> {
    /// Interpolates three samples at a longitude and latitude in radians
    /// (`pj_bilinear_interpolation_three_samples`). The point must be inside the grid.
    ///
    /// The caller checks [`Grid::has_changed`] afterwards.
    ///
    /// # Errors
    /// Returns an error if the grid is not geographic or the file cannot be read.
    pub fn three_samples(
        &self,
        point: [f64; 2],
        samples: [usize; 3],
    ) -> Result<[f64; 3], TransformError> {
        let Some(values) = self.values() else {
            return Ok([0.0; 3]);
        };
        let extent = self.extent();
        if !extent.is_geographic {
            return Err(TransformError::UnusableGrid);
        }
        let mut x = (point[0] - extent.west) * extent.per_step_x;
        if point[0] < extent.west {
            x = (point[0] + TAU - extent.west) * extent.per_step_x;
        } else if point[0] > extent.east {
            x = (point[0] - TAU - extent.west) * extent.per_step_x;
        }
        let y = (point[1] - extent.south) * extent.per_step_y;
        // Towards zero, so a point just outside belongs to the first cell.
        let (column, row) = (x as usize, y as usize);
        let next_column = (column + 1).min(self.width() - 1);
        let next_row = (row + 1).min(self.height() - 1);
        let [m00, m10, m01, m11] = bilinear_weights(x - column as f64, y - row as f64);
        let mut result = [0.0; 3];
        for (value, sample) in result.iter_mut().zip(samples) {
            let f00 = f64::from(values.value_at(column, row, sample)?);
            let f10 = f64::from(values.value_at(next_column, row, sample)?);
            let f01 = f64::from(values.value_at(column, next_row, sample)?);
            let f11 = f64::from(values.value_at(next_column, next_row, sample)?);
            *value = m00 * f00 + m10 * f10 + m01 * f01 + m11 * f11;
        }
        Ok(result)
    }
}
