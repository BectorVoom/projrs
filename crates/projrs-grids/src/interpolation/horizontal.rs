// Upstream: PROJ/src/grids.cpp

use std::f64::consts::TAU;
use std::sync::Arc;

use projrs_core::{TransformError, normalize_longitude};

use super::bilinear_weights;
use crate::grid::{EDGE_TOLERANCE, Grid, GridKind, Horizontal};
use crate::list::{FoundGrid, GridList};

/// The inverse stops after this many steps.
const MAX_ITERATIONS: usize = 10;

/// The inverse stops when a step is smaller, in radians.
const PRECISION: f64 = 1e-12;

/// `Err` holds a grid whose file has changed.
type Attempt<T> = Result<Result<T, TransformError>, FoundGrid<Horizontal>>;

/// Returns from an [`Attempt`] with an error of the point.
macro_rules! check {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(error) => return Ok(Err(error.into())),
        }
    };
}

impl GridList<Horizontal> {
    /// Adds the shift of the grids to a longitude and latitude in radians, or takes
    /// it away (`pj_hgrid_apply`).
    ///
    /// # Errors
    /// Returns an error if no grid covers the point, a file cannot be read, or the
    /// inverse does not converge.
    pub fn apply(&self, point: [f64; 2], is_forward: bool) -> Result<[f64; 2], TransformError> {
        self.retry_after_change(|| self.try_apply(point, is_forward))
    }

    /// The shift at a longitude and latitude in radians (`pj_hgrid_value`). Files that
    /// count western longitudes as positive do so here too.
    ///
    /// # Errors
    /// Returns an error if no grid covers the point or a file cannot be read.
    pub fn shift_at(&self, point: [f64; 2]) -> Result<[f64; 2], TransformError> {
        self.retry_after_change(|| {
            let found = check!(self.find(point[0], point[1]));
            let found = check!(found.ok_or(TransformError::OutsideGrid));
            if !found.grid.extent().is_geographic {
                return Ok(Err(TransformError::UnusableGrid));
            }
            let tolerance = Horizontal::edge_tolerance(found.grid.extent());
            let local = to_local(&found.grid, tolerance, point);
            let shift = interpolate(&found.grid, local, false);
            if found.grid.has_changed() {
                return Err(found);
            }
            Ok(shift.and_then(|shift| shift.ok_or(TransformError::OutsideGrid)))
        })
    }

    fn try_apply(&self, point: [f64; 2], is_forward: bool) -> Attempt<[f64; 2]> {
        let found = check!(self.find(point[0], point[1]));
        let mut found = check!(found.ok_or(TransformError::OutsideGrid));
        if found.grid.is_null() {
            return Ok(Ok(point));
        }
        // Upstream keeps the tolerance of the first grid when it takes another one.
        let tolerance = Horizontal::edge_tolerance(found.grid.extent());
        let mut target = to_local(&found.grid, tolerance, point);
        let shift = interpolate(&found.grid, target, true);
        if found.grid.has_changed() {
            return Err(found);
        }
        let shift = check!(shift);
        let shift = check!(shift.ok_or(TransformError::OutsideGrid));
        if is_forward {
            return Ok(Ok([point[0] + shift[0], point[1] + shift[1]]));
        }
        let mut guess = [target[0] - shift[0], target[1] - shift[1]];
        let mut left = MAX_ITERATIONS;
        loop {
            let shift = interpolate(&found.grid, guess, true);
            if found.grid.has_changed() {
                return Err(found);
            }
            let is_done = if let Some(shift) = check!(shift) {
                let error = [
                    guess[0] + shift[0] - target[0],
                    guess[1] + shift[1] - target[1],
                ];
                guess[0] -= error[0];
                guess[1] -= error[1];
                let squared = error[0] * error[0] + error[1] * error[1];
                // NaN also ends the loop.
                !matches!(
                    squared.partial_cmp(&(PRECISION * PRECISION)),
                    Some(std::cmp::Ordering::Greater)
                )
            } else {
                // The guess is outside this grid, but another one may cover it.
                let extent = found.grid.extent();
                let place = [guess[0] + extent.west, guess[1] + extent.south];
                let other = check!(self.find(place[0], place[1]));
                let Some(other) = other.filter(|other| {
                    !other.grid.is_null() && !Arc::ptr_eq(&other.grid, &found.grid)
                }) else {
                    // At the edge of the grids, the first guess has to do.
                    break;
                };
                found = other;
                let extent = found.grid.extent();
                guess = [place[0] - extent.west, place[1] - extent.south];
                target = to_local(&found.grid, tolerance, point);
                false
            };
            left -= 1;
            if left == 0 {
                return Ok(Err(TransformError::OutsideGrid));
            }
            if is_done {
                break;
            }
        }
        let extent = found.grid.extent();
        Ok(Ok([
            normalize_longitude(guess[0] + extent.west),
            guess[1] + extent.south,
        ]))
    }
}

/// The position of a point from the south-western corner of a grid.
fn to_local(grid: &Grid<Horizontal>, tolerance: f64, point: [f64; 2]) -> [f64; 2] {
    let extent = grid.extent();
    let mut x = point[0] - extent.west;
    if x + tolerance < 0.0 {
        x += TAU;
    } else if x - tolerance > extent.east - extent.west {
        x -= TAU;
    }
    [x, point[1] - extent.south]
}

/// The shift at a position from the south-western corner, or `None` if it is outside.
fn interpolate(
    grid: &Grid<Horizontal>,
    local: [f64; 2],
    is_east_positive: bool,
) -> Result<Option<[f64; 2]>, TransformError> {
    let Some(values) = grid.values() else {
        return Ok(Some([0.0, 0.0]));
    };
    let extent = grid.extent();
    let (Some((column, x)), Some((row, y))) = (
        cell(local[0] / extent.step_x, grid.width()),
        cell(local[1] / extent.step_y, grid.height()),
    ) else {
        return Ok(None);
    };
    let nodes = [
        values.shift_at(column, row, is_east_positive)?,
        values.shift_at(column + 1, row, is_east_positive)?,
        values.shift_at(column, row + 1, is_east_positive)?,
        values.shift_at(column + 1, row + 1, is_east_positive)?,
    ];
    let [m00, m10, m01, m11] = bilinear_weights(x, y);
    let [f00, f10, f01, f11] = nodes.map(|shift| f64::from(shift.longitude));
    let longitude = m00 * f00 + m10 * f10 + m01 * f01 + m11 * f11;
    let [f00, f10, f01, f11] = nodes.map(|shift| f64::from(shift.latitude));
    let latitude = m00 * f00 + m10 * f10 + m01 * f01 + m11 * f11;
    Ok(Some([longitude, latitude]))
}

/// The first node of the cell for a position in steps, and the position in the cell.
/// A position just outside belongs to the outermost cell.
fn cell(position: f64, count: usize) -> Option<(usize, f64)> {
    let first = position.floor();
    let fraction = position - first;
    let last = count as f64 - 1.0;
    if first < 0.0 {
        (first == -1.0 && fraction > 1.0 - 10.0 * EDGE_TOLERANCE && count > 1).then_some((0, 0.0))
    } else if first + 1.0 > last {
        (first == last && fraction < 10.0 * EDGE_TOLERANCE && count > 1).then(|| (count - 2, 1.0))
    } else {
        // `first` is NaN if the position is.
        (first >= 0.0).then_some((first as usize, fraction))
    }
}
