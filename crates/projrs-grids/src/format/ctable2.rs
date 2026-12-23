// Upstream: PROJ/src/grids.cpp

//! `CTable2` files, with shifts of longitude and latitude.

use std::f64::consts::PI;
use std::sync::Arc;

use super::rows::Rows;
use super::{bytes, invalid};
use crate::grid::{Grid, Horizontal, HorizontalValues, Shift};
use crate::{BlockCache, Extent, GridError, GridFile, GridSet, read_exact_at};

const HEADER_SIZE: usize = 160;

struct CTable2Values(Rows);

pub(super) fn open(
    file: &Arc<dyn GridFile>,
    cache: &Arc<BlockCache>,
) -> Result<GridSet<Horizontal>, GridError> {
    let mut header = [0; HEADER_SIZE];
    read_exact_at(file.as_ref(), 0, &mut header)?;
    let number = |start| f64::from_le_bytes(bytes(&header, start));
    let (west, south, step_x, step_y) = (number(96), number(104), number(112), number(120));
    if !(west.abs() <= 4.0 * PI && south.abs() <= PI + 1e-5 && step_x > 1e-10 && step_y > 1e-10) {
        return Err(invalid(file.as_ref(), "the extent in the header is wrong"));
    }
    let width = i32::from_le_bytes(bytes(&header, 128));
    let height = i32::from_le_bytes(bytes(&header, 132));
    if width <= 0 || height <= 0 {
        return Err(invalid(file.as_ref(), "the size in the header is wrong"));
    }
    let extent = Extent::geographic(
        [
            west,
            south,
            west + f64::from(width - 1) * step_x,
            // Upstream uses the step of the columns here too.
            south + f64::from(height - 1) * step_x,
        ],
        [step_x, step_y],
    );
    let size = [
        width.unsigned_abs() as usize,
        height.unsigned_abs() as usize,
    ];
    let values: Box<dyn HorizontalValues> = Box::new(CTable2Values(Rows {
        file: Arc::clone(file),
        cache: Arc::clone(cache),
        file_number: cache.next_file(),
        grid: 0,
        offset: HEADER_SIZE as u64,
        width: size[0],
        height: size[1],
        node_size: 8,
    }));
    let name = file.name().to_owned();
    let grid = Grid::new(name.clone(), size, extent, values);
    Ok(GridSet::new(name, "ctable2", vec![Arc::new(grid)]))
}

impl HorizontalValues for CTable2Values {
    fn shift_at(&self, x: usize, y: usize, is_east_positive: bool) -> Result<Shift, GridError> {
        let node: [u8; 8] = self.0.node(x, y)?;
        let longitude = f32::from_le_bytes(bytes(&node, 0));
        Ok(Shift {
            longitude: if is_east_positive {
                -longitude
            } else {
                longitude
            },
            latitude: f32::from_le_bytes(bytes(&node, 4)),
        })
    }

    fn has_changed(&self) -> bool {
        self.0.file.has_changed()
    }
}
