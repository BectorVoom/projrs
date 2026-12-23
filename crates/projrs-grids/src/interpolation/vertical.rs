// Upstream: PROJ/src/grids.cpp

use std::f64::consts::TAU;

use projrs_core::TransformError;
use projrs_core::float_math::fmod;

use crate::grid::Vertical;
use crate::list::{FoundGrid, GridList};

impl GridList<Vertical> {
    /// The value at a longitude and latitude in radians, times `multiplier`
    /// (`pj_vgrid_value`). Nodes without data do not count.
    ///
    /// # Errors
    /// Returns an error if no grid covers the point, all nodes around it have no data,
    /// or a file cannot be read.
    pub fn value_at(&self, point: [f64; 2], multiplier: f64) -> Result<f64, TransformError> {
        self.retry_after_change(|| {
            let found = match self.find(point[0], point[1]) {
                Ok(Some(found)) => found,
                Ok(None) => return Ok(Err(TransformError::OutsideGrid)),
                Err(error) => return Ok(Err(error.into())),
            };
            let value = interpolate(&found, point, multiplier);
            if found.grid.has_changed() {
                return Err(found);
            }
            Ok(value)
        })
    }
}

fn interpolate(
    found: &FoundGrid<Vertical>,
    point: [f64; 2],
    multiplier: f64,
) -> Result<f64, TransformError> {
    let grid = &found.grid;
    let Some(values) = grid.values() else {
        return Ok(0.0);
    };
    let extent = grid.extent();
    if !extent.is_geographic {
        return Err(TransformError::UnusableGrid);
    }
    let (width, height) = (grid.width(), grid.height());
    let mut x = (point[0] - extent.west) * extent.per_step_x;
    let is_west = point[0] < extent.west;
    if is_west || point[0] > extent.east {
        if extent.is_full_circle() {
            let width = width as f64;
            x = fmod(fmod(x + width, width) + width, width);
        } else if is_west {
            x = (point[0] + TAU - extent.west) * extent.per_step_x;
        } else {
            x = (point[0] - TAU - extent.west) * extent.per_step_x;
        }
    }
    let y = (point[1] - extent.south) * extent.per_step_y;
    let (first_x, first_y) = (x.floor(), y.floor());
    if !(first_x >= 0.0 && first_x < width as f64 && first_y >= 0.0 && first_y < height as f64) {
        return Err(TransformError::OutsideGrid);
    }
    let (x, y) = (x - first_x, y - first_y);
    let (column, row) = (first_x as usize, first_y as usize);
    let next_column = if column + 1 < width {
        column + 1
    } else if extent.is_full_circle() {
        0
    } else {
        width - 1
    };
    let next_row = (row + 1).min(height - 1);
    let nodes = [
        values.value_at(column, row)?,
        values.value_at(next_column, row)?,
        values.value_at(column, next_row)?,
        values.value_at(next_column, next_row)?,
    ];
    let both = x * y;
    let weights = [1.0 - x - y + both, x - both, y - both, both];
    let (mut value, mut total, mut count) = (0.0, 0.0, 0);
    for (node, weight) in nodes.into_iter().zip(weights) {
        if !values.is_missing(node, multiplier) {
            value += f64::from(node) * weight;
            total += weight;
            count += 1;
        }
    }
    match count {
        0 => return Err(TransformError::GridWithoutValue),
        4 => {}
        _ => value /= total,
    }
    Ok(value * multiplier)
}
