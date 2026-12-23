//! Opens the grid files of `PROJ/data`.

#![allow(dead_code)]

use std::sync::Arc;

use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, LocalFile};
use projrs_ops::Resources;

/// The files of `PROJ/data`, such as `tests/conus`.
#[derive(Clone, Debug, Default)]
pub struct TestFiles(Arc<BlockCache>);

impl GridFiles for TestFiles {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let path = projrs_test_support::data_file(name).unwrap_or_default();
        match StdFileSystem.open(&path, Access::Read) {
            Ok(file) => Ok(Arc::new(LocalFile::new(name.to_owned(), file))),
            Err(_) => Err(GridError::NotFound {
                name: name.to_owned(),
            }),
        }
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.0
    }
}

impl Resources for TestFiles {
    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(self.clone())
    }
}
