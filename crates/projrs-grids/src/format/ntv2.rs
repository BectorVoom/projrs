// Upstream: PROJ/src/grids.cpp

//! NTv2 files, with shifts of longitude and latitude and grids inside each other.

use std::f64::consts::PI;
use std::sync::Arc;

use projrs_core::DEG_TO_RAD;

use super::rows::Rows;
use super::{bytes, invalid};
use crate::grid::{Grid, Hierarchy, Horizontal, HorizontalValues, Shift};
use crate::{BlockCache, Extent, GridError, GridFile, GridSet, read_exact_at};

/// Size of the header of the file, and of the header of each grid.
const HEADER_SIZE: usize = 11 * 16;

/// Shifts of latitude and longitude, and the accuracy of both, as `f32`.
const NODE_SIZE: usize = 16;

struct Ntv2Values {
    rows: Rows,
    is_little_endian: bool,
}

pub(super) fn open(
    file: &Arc<dyn GridFile>,
    cache: &Arc<BlockCache>,
) -> Result<GridSet<Horizontal>, GridError> {
    let mut header = [0; HEADER_SIZE];
    read_exact_at(file.as_ref(), 0, &mut header)?;
    if !header[56..].starts_with(b"SECONDS") {
        return Err(invalid(file.as_ref(), "only GS_TYPE=SECONDS is supported"));
    }
    // The first number of the header is 11.
    let is_little_endian = header[8] == 11;
    let integer = |header: &[u8], start| {
        let bytes = bytes(header, start);
        if is_little_endian {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        }
    };
    let grid_count = integer(&header, 8 + 32);
    let file_number = cache.next_file();
    let mut grids = Hierarchy::default();
    let mut offset = HEADER_SIZE as u64;
    for index in 0..grid_count {
        read_exact_at(file.as_ref(), offset, &mut header)?;
        offset += HEADER_SIZE as u64;
        if !header.starts_with(b"SUB_NAME") {
            return Err(invalid(file.as_ref(), "a grid has no name"));
        }
        let extent = read_extent(&header, is_little_endian);
        if !extent.is_plausible() {
            return Err(invalid(file.as_ref(), "the extent of a grid is wrong"));
        }
        let (columns, rows) = extent.node_counts();
        let limit = f64::from(i32::MAX / 16);
        if columns > limit || rows > limit {
            return Err(invalid(file.as_ref(), "a grid is too large"));
        }
        let (width, height) = (columns as usize, rows as usize);
        let node_count = integer(&header, 8 + 16 * 10);
        if node_count as usize / width != height {
            return Err(invalid(
                file.as_ref(),
                "the number of nodes does not fit the extent",
            ));
        }
        let values: Box<dyn HorizontalValues> = Box::new(Ntv2Values {
            rows: Rows {
                file: Arc::clone(file),
                cache: Arc::clone(cache),
                file_number,
                grid: index,
                offset,
                width,
                height,
                node_size: NODE_SIZE,
            },
            is_little_endian,
        });
        let name = &header[8..16];
        let full_name = format!("{}, {}", file.name(), String::from_utf8_lossy(name));
        let grid = Grid::new(full_name, [width, height], extent, values);
        grids.add_named(name, &header[24..32], grid);
        offset += u64::from(node_count) * NODE_SIZE as u64;
    }
    Ok(GridSet::new(file.name().to_owned(), "ntv2", grids.finish()))
}

fn read_extent(header: &[u8], is_little_endian: bool) -> Extent {
    let number = |index: usize| {
        let bytes = bytes(header, 8 + 16 * (4 + index));
        if is_little_endian {
            f64::from_le_bytes(bytes)
        } else {
            f64::from_be_bytes(bytes)
        }
    };
    Extent::geographic(
        [
            -number(3) * DEG_TO_RAD / 3600.0,
            number(0) * DEG_TO_RAD / 3600.0,
            -number(2) * DEG_TO_RAD / 3600.0,
            number(1) * DEG_TO_RAD / 3600.0,
        ],
        [
            number(5) * DEG_TO_RAD / 3600.0,
            number(4) * DEG_TO_RAD / 3600.0,
        ],
    )
}

impl HorizontalValues for Ntv2Values {
    fn shift_at(&self, x: usize, y: usize, is_east_positive: bool) -> Result<Shift, GridError> {
        const SECOND: f64 = (PI / 180.0) / 3600.0;
        // Rows go from east to west.
        let missing = GridError::NoSuchNode { x, y };
        let column = (self.rows.width - 1).checked_sub(x).ok_or(missing)?;
        let node: [u8; 8] = self.rows.node(column, y)?;
        let radians = |start| {
            let bytes = bytes(&node, start);
            let seconds = if self.is_little_endian {
                f32::from_le_bytes(bytes)
            } else {
                f32::from_be_bytes(bytes)
            };
            (f64::from(seconds) * SECOND) as f32
        };
        let longitude = radians(4);
        Ok(Shift {
            longitude: if is_east_positive {
                -longitude
            } else {
                longitude
            },
            latitude: radians(0),
        })
    }

    fn has_changed(&self) -> bool {
        self.rows.file.has_changed()
    }
}
