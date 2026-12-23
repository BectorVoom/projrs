// Upstream: PROJ/src/grids.cpp

//! The grids of a list as numbers, for a device.

use std::sync::Arc;

use projrs_core::device_program::{GridTable, grid_header};

use crate::GridError;
use crate::grid::{Grid, GridKind, Horizontal, Vertical};
use crate::list::{GridList, GridSet};

/// The most values of a table.
const MAX_VALUES: usize = 64 * 1024 * 1024;

/// Why the grids of a list cannot be put on a device.
#[derive(Clone, Debug, thiserror::Error)]
pub enum DeviceTableError {
    /// The whole file would have to be loaded from the server.
    #[error("`{name}` is remote")]
    Remote {
        /// The address of the file.
        name: String,
    },
    /// A grid has no longitudes and latitudes.
    #[error("`{name}` is not geographic")]
    NotGeographic {
        /// The name of the grid.
        name: String,
    },
    /// The values need too much memory.
    #[error("the grids have more than {MAX_VALUES} values")]
    TooLarge,
    /// A value is NaN, but does not stand for no data.
    #[error("`{name}` has a NaN that is a value")]
    NanValue {
        /// The name of the grid.
        name: String,
    },
    /// A file cannot be read.
    #[error(transparent)]
    Unreadable(#[from] GridError),
}

/// A table while it is built.
#[derive(Default)]
struct Builder {
    headers: Vec<f64>,
    nodes: Vec<f32>,
}

impl Builder {
    /// Adds a grid and then those inside it. `read` adds the values of one grid.
    fn add<K: GridKind>(
        &mut self,
        grid: &Grid<K>,
        per_node: usize,
        read: &impl Fn(&Grid<K>, &K::Values, &mut Vec<f32>) -> Result<(), DeviceTableError>,
    ) -> Result<(), DeviceTableError> {
        let extent = grid.extent();
        if !extent.is_geographic {
            return Err(DeviceTableError::NotGeographic {
                name: grid.name().to_owned(),
            });
        }
        let flag = |is_set| if is_set { 1.0 } else { 0.0 };
        let mut header = [0.0; grid_header::LENGTH];
        header[grid_header::WEST] = extent.west;
        header[grid_header::SOUTH] = extent.south;
        header[grid_header::EAST] = extent.east;
        header[grid_header::NORTH] = extent.north;
        header[grid_header::STEP_X] = extent.step_x;
        header[grid_header::STEP_Y] = extent.step_y;
        header[grid_header::PER_STEP_X] = extent.per_step_x;
        header[grid_header::PER_STEP_Y] = extent.per_step_y;
        header[grid_header::TOLERANCE] = K::edge_tolerance(extent);
        header[grid_header::IS_FULL_CIRCLE] = flag(extent.is_full_circle());
        header[grid_header::IS_NULL] = flag(grid.is_null());
        header[grid_header::WIDTH] = grid.width() as f64;
        header[grid_header::HEIGHT] = grid.height() as f64;
        header[grid_header::FIRST_NODE] = self.nodes.len() as f64;
        let index = self.headers.len() / grid_header::LENGTH;
        self.headers.extend_from_slice(&header);
        if let Some(values) = grid.values() {
            let count = grid
                .width()
                .checked_mul(grid.height())
                .and_then(|count| count.checked_mul(per_node));
            let used = self.headers.len() + self.nodes.len();
            if count.is_none_or(|count| count > MAX_VALUES.saturating_sub(used)) {
                return Err(DeviceTableError::TooLarge);
            }
            read(grid, values, &mut self.nodes)?;
        }
        for child in grid.children() {
            self.add(child, per_node, read)?;
        }
        if self.headers.len() + self.nodes.len() > MAX_VALUES {
            return Err(DeviceTableError::TooLarge);
        }
        let next = self.headers.len() / grid_header::LENGTH;
        self.headers[index * grid_header::LENGTH + grid_header::NEXT] = next as f64;
        Ok(())
    }

    fn build<K: GridKind>(
        sets: &[Arc<GridSet<K>>],
        per_node: usize,
        read: impl Fn(&Grid<K>, &K::Values, &mut Vec<f32>) -> Result<(), DeviceTableError>,
    ) -> Result<GridTable, DeviceTableError> {
        let mut builder = Self::default();
        for set in sets {
            let name = set.name();
            if name.starts_with("http://") || name.starts_with("https://") {
                return Err(DeviceTableError::Remote {
                    name: name.to_owned(),
                });
            }
            for grid in set.grids() {
                builder.add(grid, per_node, &read)?;
            }
        }
        Ok(GridTable::new(builder.headers, builder.nodes))
    }
}

impl GridList<Horizontal> {
    /// The grids for a device, with the shifts that [`GridList::apply`] uses.
    ///
    /// # Errors
    /// Returns an error if a file is remote or unreadable, a grid is not geographic,
    /// or the grids are too large.
    pub fn device_table(&self) -> Result<GridTable, DeviceTableError> {
        Builder::build(&self.sets()?, 2, |grid, values, nodes| {
            for row in 0..grid.height() {
                for column in 0..grid.width() {
                    let shift = values.shift_at(column, row, true)?;
                    nodes.extend([shift.longitude, shift.latitude]);
                }
            }
            Ok(())
        })
    }
}

impl GridList<Vertical> {
    /// The grids for a device. `multiplier` is the factor of the operation, which
    /// some formats need to find nodes without data.
    ///
    /// # Errors
    /// As for horizontal grids, or if a value is NaN but stands for data.
    pub fn device_table(&self, multiplier: f64) -> Result<GridTable, DeviceTableError> {
        Builder::build(&self.sets()?, 1, |grid, values, nodes| {
            for row in 0..grid.height() {
                for column in 0..grid.width() {
                    let value = values.value_at(column, row)?;
                    nodes.push(if values.is_missing(value, multiplier) {
                        f32::NAN
                    } else if value.is_nan() {
                        return Err(DeviceTableError::NanValue {
                            name: grid.name().to_owned(),
                        });
                    } else {
                        value
                    });
                }
            }
            Ok(())
        })
    }
}
