// Upstream: PROJ/src/grids.cpp

//! NTv1 files, with shifts of longitude and latitude.

use std::f64::consts::PI;
use std::sync::Arc;

use projrs_core::DEG_TO_RAD;

use super::rows::Rows;
use super::{bytes, invalid};
use crate::grid::{Grid, Horizontal, HorizontalValues, Shift};
use crate::{BlockCache, Extent, GridError, GridFile, GridSet, read_exact_at};

const HEADER_SIZE: usize = 192;

struct Ntv1Values(Rows);

pub(super) fn open(
    file: &Arc<dyn GridFile>,
    cache: &Arc<BlockCache>,
) -> Result<GridSet<Horizontal>, GridError> {
    let mut header = [0; HEADER_SIZE];
    read_exact_at(file.as_ref(), 0, &mut header)?;
    if i32::from_be_bytes(bytes(&header, 8)) != 12 {
        return Err(invalid(file.as_ref(), "the number of records is wrong"));
    }
    let number = |start| f64::from_be_bytes(bytes(&header, start));
    let extent = Extent::geographic(
        [
            -number(72) * DEG_TO_RAD,
            number(24) * DEG_TO_RAD,
            -number(56) * DEG_TO_RAD,
            number(40) * DEG_TO_RAD,
        ],
        [number(104) * DEG_TO_RAD, number(88) * DEG_TO_RAD],
    );
    if !extent.is_plausible() {
        return Err(invalid(file.as_ref(), "the extent in the header is wrong"));
    }
    let (columns, rows) = extent.node_counts();
    if columns * rows > f64::from(i32::MAX) {
        return Err(invalid(file.as_ref(), "the grid is too large"));
    }
    let (width, height) = (columns as usize, rows as usize);
    let values: Box<dyn HorizontalValues> = Box::new(Ntv1Values(Rows {
        file: Arc::clone(file),
        cache: Arc::clone(cache),
        file_number: cache.next_file(),
        grid: 0,
        offset: HEADER_SIZE as u64,
        width,
        height,
        node_size: 16,
    }));
    let name = file.name().to_owned();
    let grid = Grid::new(name.clone(), [width, height], extent, values);
    Ok(GridSet::new(name, "ntv1", vec![Arc::new(grid)]))
}

impl HorizontalValues for Ntv1Values {
    fn shift_at(&self, x: usize, y: usize, is_east_positive: bool) -> Result<Shift, GridError> {
        const SECOND: f64 = (PI / 180.0) / 3600.0;
        // Rows go from east to west.
        let missing = GridError::NoSuchNode { x, y };
        let column = (self.0.width - 1).checked_sub(x).ok_or(missing)?;
        let node: [u8; 16] = self.0.node(column, y)?;
        let latitude = (f64::from_be_bytes(bytes(&node, 0)) * SECOND) as f32;
        let longitude = (f64::from_be_bytes(bytes(&node, 8)) * SECOND) as f32;
        Ok(Shift {
            longitude: if is_east_positive {
                -longitude
            } else {
                longitude
            },
            latitude,
        })
    }

    fn has_changed(&self) -> bool {
        self.0.file.has_changed()
    }
}
