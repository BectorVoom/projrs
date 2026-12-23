// Upstream: PROJ/src/filemanager.cpp
// Upstream: PROJ/src/iso19111/factory.cpp
// Upstream: PROJ/src/networkfilemanager.cpp

//! Finding grid files: on this computer, under their old or new names, and on the
//! server.

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use projrs_core::settings::is_path;
use projrs_db::search::GridRecord;
#[cfg(feature = "mmap")]
use projrs_grids::MappedFile;
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, LocalFile};

use crate::{Context, Error};

/// The server that the addresses in the catalog name.
const CATALOG_ENDPOINT: &str = "https://cdn.proj.org/";

pub(crate) fn is_url(name: &str) -> bool {
    name.starts_with("http://") || name.starts_with("https://")
}

impl Context {
    /// Opens a file that is on this computer.
    fn open_local(&self, name: &str) -> Option<LocalFile> {
        let (path, file) = self.settings().open_file(name)?;
        Some(LocalFile::new(path.to_string_lossy().into_owned(), file))
    }

    /// The path of a grid file on this computer, also if it has its other name.
    fn local_path(&self, name: &str) -> Option<PathBuf> {
        let file = self.open_local(name).or_else(|| {
            let other = self.other_grid_name(name)?;
            self.open_local(&other)
        })?;
        Some(PathBuf::from(file.name()))
    }

    fn other_grid_name(&self, name: &str) -> Option<String> {
        if is_path(name) || is_url(name) {
            return None;
        }
        // Files can be used without a catalog.
        self.catalog().ok()?.search("").other_grid_name(name).ok()?
    }

    /// Joins the server of the settings and the name of a file.
    pub(crate) fn server_address(&self, name: &str) -> Option<String> {
        let endpoint = self.settings().network().endpoint.as_str();
        let separator = if endpoint.ends_with('/') { "" } else { "/" };
        (!endpoint.is_empty()).then(|| format!("{endpoint}{separator}{name}"))
    }

    /// Where the server has a file.
    fn remote_address(&self, name: &str) -> Option<String> {
        let record = self.catalog().ok().and_then(|catalog| {
            let record = catalog.search("").grid(name, &|_| None);
            record.ok().flatten()
        });
        match record {
            Some(record)
                if record.direct_download
                    && !record.url.is_empty()
                    && !record.url.starts_with(CATALOG_ENDPOINT) =>
            {
                Some(record.url)
            }
            _ => self.server_address(name),
        }
    }

    /// Finds and opens a grid file (`FileManager::open_resource_file`).
    pub(crate) fn open_grid_file(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let not_found = || GridError::NotFound {
            name: name.to_owned(),
        };
        let has_network = self.uses_network();
        if is_url(name) {
            return if has_network {
                self.open_remote(name)
            } else {
                Err(not_found())
            };
        }
        if let Some(file) = self.open_local(name) {
            return Ok(self.map_file(file));
        }
        let other = self.other_grid_name(name);
        if let Some(file) = other.as_deref().and_then(|other| self.open_local(other)) {
            return Ok(self.map_file(file));
        }
        if !has_network || is_path(name) {
            return Err(not_found());
        }
        // The server only has the new names.
        let remote_name = other
            .as_deref()
            .filter(|_| !name.contains(".tif"))
            .unwrap_or(name);
        let address = self.remote_address(remote_name).ok_or_else(not_found)?;
        self.open_remote(&address)
    }

    /// What is known about a grid file, such as where it is and who offers it.
    ///
    /// With access to the network, a file that is only on the server is available too.
    /// The result is kept, so files that appear later are not seen.
    ///
    /// Upstream: `proj_coordoperation_get_grid_used` and `lookForGridInfo`.
    ///
    /// # Errors
    /// Returns an error if a catalog is there but cannot be read.
    pub fn grid_record(&self, name: &str) -> Result<GridRecord, Error> {
        if let Some(record) = self.known_grids().get(name) {
            return Ok(record.clone());
        }
        let record = self.find_grid_record(name)?;
        self.known_grids().insert(name.to_owned(), record.clone());
        Ok(record)
    }

    pub(crate) fn known_grids(
        &self,
    ) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, GridRecord>> {
        let known = &self.shared().known_grids;
        known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn find_grid_record(&self, name: &str) -> Result<GridRecord, Error> {
        let find = |name: &str| self.local_path(name);
        let known = match self.catalog() {
            Ok(catalog) => catalog.search("").grid(name, &find)?,
            Err(Error::CatalogUnavailable) => None,
            Err(error) => return Err(error),
        };
        let is_in_catalog = known.is_some();
        let mut record = known.unwrap_or_else(|| {
            let full_name = find(name);
            GridRecord {
                is_available: full_name.is_some(),
                full_name,
                ..GridRecord::default()
            }
        });
        if let Some(path) = record.url.strip_prefix(CATALOG_ENDPOINT)
            && let Some(address) = self.server_address(path)
        {
            record.url = address;
        }
        if !record.is_available
            && self.uses_network()
            && let Ok(file) = self.open_grid_file(name)
        {
            record.is_available = true;
            if is_in_catalog {
                record.full_name = Some(PathBuf::from(file.name()));
            } else {
                file.name().clone_into(&mut record.url);
            }
        }
        Ok(record)
    }

    /// Whether a grid file is on this computer, or on the server if that may be used.
    pub(crate) fn has_grid(&self, name: &str) -> bool {
        self.grid_record(name)
            .is_ok_and(|record| record.is_available)
    }

    /// Whether a grid can be used. If the network is enabled, the word of the catalog
    /// is enough, and nothing is loaded.
    pub(crate) fn can_use_grid(&self, name: &str) -> bool {
        if name == "null" {
            return true;
        }
        if self.uses_network()
            && let Ok(catalog) = self.catalog()
            && let Ok(Some(record)) = catalog.search("").grid(name, &|_| None)
            && (!record.package_name.is_empty() || !record.url.is_empty() && record.open_license)
        {
            return true;
        }
        self.has_grid(name)
    }

    /// Maps a file if the settings say so. If that fails, the file is read.
    #[cfg_attr(not(feature = "mmap"), allow(clippy::unused_self))]
    fn map_file(&self, file: LocalFile) -> Arc<dyn GridFile> {
        #[cfg(feature = "mmap")]
        if self.shared().maps_grids
            && let Ok(mapped) = MappedFile::open(Path::new(file.name()))
        {
            return Arc::new(mapped);
        }
        Arc::new(file)
    }

    /// The path of a grid file on this computer, or `None`.
    pub(crate) fn find_grid(&self, name: &str) -> Option<PathBuf> {
        self.local_path(name)
            .filter(|path| path.as_path() != Path::new(""))
    }
}

impl GridFiles for Context {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        self.open_grid_file(name)
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.shared().grid_cache
    }
}
