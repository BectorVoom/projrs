// Upstream: PROJ/src/grids.cpp

//! Grids whose rows follow each other in the file.

use std::sync::Arc;

use crate::{BlockCache, BlockKey, GridError, GridFile, read_exact_at};

/// The rows of one grid. They are read one at a time and kept in the cache.
#[derive(Debug)]
pub(super) struct Rows {
    pub(super) file: Arc<dyn GridFile>,
    pub(super) cache: Arc<BlockCache>,
    /// Number of the file in the cache.
    pub(super) file_number: u64,
    /// Number of the grid in the file.
    pub(super) grid: u32,
    /// Where the first row starts.
    pub(super) offset: u64,
    pub(super) width: usize,
    pub(super) height: usize,
    /// Bytes per node.
    pub(super) node_size: usize,
}

impl Rows {
    /// The bytes of the node in a column and row, as the file counts them.
    pub(super) fn node<const N: usize>(
        &self,
        column: usize,
        row: usize,
    ) -> Result<[u8; N], GridError> {
        let missing = GridError::NoSuchNode { x: column, y: row };
        if column >= self.width || row >= self.height {
            return Err(missing);
        }
        let key = BlockKey {
            file: self.file_number,
            grid: self.grid,
            block: row as u64,
        };
        let content = self.cache.get_or_load(key, || {
            let size = self.width * self.node_size;
            let mut content = vec![0; size];
            let offset = self.offset + size as u64 * row as u64;
            read_exact_at(self.file.as_ref(), offset, &mut content)?;
            Ok(content)
        })?;
        let start = column * self.node_size;
        let node = content.get(start..start + N).ok_or(missing)?;
        node.try_into()
            .map_err(|_| GridError::NoSuchNode { x: column, y: row })
    }
}
