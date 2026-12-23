// Upstream: PROJ/src/grids.cpp

//! GTX files, with shifts of the height.

use std::sync::Arc;

use projrs_core::DEG_TO_RAD;

use super::rows::Rows;
use super::{bytes, invalid};
use crate::grid::{Grid, Vertical, VerticalValues};
use crate::{BlockCache, Extent, GridError, GridFile, GridSet, read_exact_at};

const HEADER_SIZE: usize = 40;

/// The official value for no data.
const MISSING: f32 = -88.8888;

struct GtxValues(Rows);

pub(super) fn open(
    file: &Arc<dyn GridFile>,
    cache: &Arc<BlockCache>,
) -> Result<GridSet<Vertical>, GridError> {
    let mut header = [0; HEADER_SIZE];
    read_exact_at(file.as_ref(), 0, &mut header)?;
    let number = |start| f64::from_be_bytes(bytes(&header, start));
    let (south, mut west, step_y, step_x) = (number(0), number(8), number(16), number(24));
    let rows = i32::from_be_bytes(bytes(&header, 32));
    let columns = i32::from_be_bytes(bytes(&header, 36));
    if columns <= 0
        || rows <= 0
        || !(-360.0..=360.0).contains(&west)
        || !(-90.0..=90.0).contains(&south)
    {
        return Err(invalid(file.as_ref(), "the extent in the header is wrong"));
    }
    // Some files count longitudes from 0 to 360.
    if west >= 180.0 {
        west -= 360.0;
    }
    let extent = Extent::geographic(
        [
            west * DEG_TO_RAD,
            south * DEG_TO_RAD,
            (west + step_x * f64::from(columns - 1)) * DEG_TO_RAD,
            (south + step_y * f64::from(rows - 1)) * DEG_TO_RAD,
        ],
        [step_x * DEG_TO_RAD, step_y * DEG_TO_RAD],
    );
    let (width, height) = (
        columns.unsigned_abs() as usize,
        rows.unsigned_abs() as usize,
    );
    let values: Box<dyn VerticalValues> = Box::new(GtxValues(Rows {
        file: Arc::clone(file),
        cache: Arc::clone(cache),
        file_number: cache.next_file(),
        grid: 0,
        offset: HEADER_SIZE as u64,
        width,
        height,
        node_size: 4,
    }));
    let name = file.name().to_owned();
    let grid = Grid::new(name.clone(), [width, height], extent, values);
    Ok(GridSet::new(name, "gtx", vec![Arc::new(grid)]))
}

impl VerticalValues for GtxValues {
    fn value_at(&self, x: usize, y: usize) -> Result<f32, GridError> {
        self.0.node(x, y).map(f32::from_be_bytes)
    }

    fn is_missing(&self, value: f32, multiplier: f64) -> bool {
        // Some files use other large values for no data.
        let scaled = f64::from(value) * multiplier;
        #[allow(clippy::float_cmp)]
        let is_mark = value == MISSING;
        scaled > 1000.0 || scaled < -1000.0 || is_mark
    }

    fn has_changed(&self) -> bool {
        self.0.file.has_changed()
    }
}
