//! The files of upstream that operations read.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_core::triangulation::TriangleTables;
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, LocalFile};
use projrs_ops::{OperationError, Resources};
use projrs_test_support::data_file;

/// Files that `+init=` and `+grids=` read: `PROJ/data` and `PROJ/test`.
#[derive(Clone, Debug, Default)]
pub(crate) struct UpstreamFiles {
    roots: Vec<PathBuf>,
    cache: Arc<BlockCache>,
}

impl GridFiles for UpstreamFiles {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        if let Some(path) = data_file(name)
            && let Ok(file) = StdFileSystem.open(&path, Access::Read)
        {
            return Ok(Arc::new(LocalFile::new(name.to_owned(), file)));
        }
        Err(GridError::NotFound {
            name: name.to_owned(),
        })
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.cache
    }
}

impl UpstreamFiles {
    pub(crate) fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ");
        Self {
            roots: vec![root.join("data"), root.join("test")],
            cache: Arc::default(),
        }
    }
}

impl Resources for UpstreamFiles {
    fn read_definition(&self, text: &str) -> Option<UserObject> {
        // These tests have no database. Only the kind of the CRS matters here.
        let text = match text {
            "EPSG:2193" => "+proj=tmerc +lon_0=173 +k=0.9996 +ellps=GRS80 +type=crs",
            text => text,
        };
        UserInputReader::new().read(text).ok()
    }

    fn read_geopackage(&self, content: &[u8]) -> Result<TriangleTables, String> {
        projrs_db::geopackage::read_triangulation(content).map_err(|error| error.to_string())
    }

    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(self.clone())
    }

    fn init_words(&self, name: &str) -> Result<Vec<String>, OperationError> {
        let missing = || OperationError::ResourceNotFound {
            name: name.to_owned(),
        };
        let (file, section) = name.split_once(':').ok_or_else(missing)?;
        for root in &self.roots {
            let path = root.join(file);
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Some(words) = projrs_core::proj_string::init_file_words(&content, section) {
                return Ok(words);
            }
        }
        Err(missing())
    }
}
