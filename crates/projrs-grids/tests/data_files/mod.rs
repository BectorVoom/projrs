//! Opens the grid files of `PROJ/data`.

use std::sync::Arc;

use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, LocalFile};

#[derive(Default)]
pub struct DataFiles(Arc<BlockCache>);

impl GridFiles for DataFiles {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let not_found = || GridError::NotFound {
            name: name.to_owned(),
        };
        let path = projrs_test_support::data_file(name).ok_or_else(not_found)?;
        let file = StdFileSystem.open(&path, Access::Read);
        let file = file.map_err(|_| not_found())?;
        Ok(Arc::new(LocalFile::new(name.to_owned(), file)))
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.0
    }
}
