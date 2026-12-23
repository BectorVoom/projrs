// Upstream: PROJ/src/networkfilemanager.cpp

//! Loading files from a server: in parts, or as a whole.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use projrs_core::chunk_store::{ChunkStore, FileProperties};
use projrs_core::file_system::Access;
use projrs_core::settings::is_path;
#[cfg(feature = "sqlite")]
use projrs_db::chunk_database::ChunkDatabase;
use projrs_grids::network::{NetworkClient, RemoteFiles, properties_of};
use projrs_grids::{GridError, GridFile};

use crate::grid_files::is_url;
use crate::{Context, Error};

/// Bytes of one request when a whole file is loaded.
const DOWNLOAD_BYTES: u64 = 1024 * 1024;

/// What loads files, and what keeps them.
pub(crate) struct Network {
    client: Arc<dyn NetworkClient>,
    files: RemoteFiles,
    #[cfg(feature = "sqlite")]
    database: Option<Arc<ChunkDatabase>>,
}

impl Context {
    /// Whether files may be loaded from a server, and there is a client for that.
    pub(crate) fn uses_network(&self) -> bool {
        let has_client = cfg!(feature = "network") || self.shared().network_client.is_some();
        self.settings().network().is_enabled && has_client
    }

    fn network(&self) -> Result<&Network, String> {
        let network = self.shared().network.get_or_init(|| {
            let client = match &self.shared().network_client {
                Some(client) => Arc::clone(client),
                None => self.default_client()?,
            };
            #[cfg(feature = "sqlite")]
            let database = self.chunk_database().map(Arc::new);
            #[cfg(feature = "sqlite")]
            let store = database
                .clone()
                .map(|database| database as Arc<dyn ChunkStore>);
            #[cfg(not(feature = "sqlite"))]
            let store: Option<Arc<dyn ChunkStore>> = None;
            Ok(Network {
                files: RemoteFiles::new(Arc::clone(&client), store),
                client,
                #[cfg(feature = "sqlite")]
                database,
            })
        });
        network.as_ref().map_err(Clone::clone)
    }

    #[cfg(feature = "network")]
    fn default_client(&self) -> Result<Arc<dyn NetworkClient>, String> {
        let mut client = projrs_grids::network::HttpClient::builder();
        if let Some(path) = &self.settings().network().ca_bundle {
            client = client.ca_bundle(path.clone());
        }
        let client = client.build().map_err(|error| error.to_string())?;
        Ok(Arc::new(client))
    }

    #[cfg(not(feature = "network"))]
    #[allow(clippy::unused_self)]
    fn default_client(&self) -> Result<Arc<dyn NetworkClient>, String> {
        Err("this build has no network client".to_owned())
    }

    /// The database with parts of remote files, if the settings allow one.
    #[cfg(feature = "sqlite")]
    fn chunk_database(&self) -> Option<ChunkDatabase> {
        let cache = &self.settings().network().cache;
        if !cache.is_enabled {
            return None;
        }
        let folder = self.settings().user_writable_directory();
        let path = cache.file.clone();
        let path = path.or_else(|| Some(folder?.join("projrs_cache.db")))?;
        Some(ChunkDatabase::new(
            path,
            cache.max_bytes,
            cache.time_to_live,
        ))
    }

    /// Opens a file on a server. Its parts are loaded when they are needed.
    pub(crate) fn open_remote(&self, address: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let network = self.network().map_err(|reason| GridError::Network {
            name: address.to_owned(),
            reason,
        })?;
        network.files.open(address)
    }

    /// Forgets the parts of remote files that were kept in memory and on disk. Files that
    /// were downloaded as a whole stay.
    ///
    /// Upstream: `proj_grid_cache_clear`.
    ///
    /// # Errors
    /// Returns an error if the file of the cache cannot be removed.
    pub fn clear_download_cache(&self) -> Result<(), Error> {
        if let Some(Ok(network)) = self.shared().network.get() {
            network.files.clear_memory();
        }
        #[cfg(feature = "sqlite")]
        if let Some(database) = self.chunk_database() {
            database.clear()?;
        }
        Ok(())
    }

    /// Whether [`Self::download_file`] has to load a file: it is not in the folder for
    /// downloaded resources, or the server has another version.
    ///
    /// The server is asked if the last time was longer ago than the settings allow, but
    /// not with `ignore_time_to_live`.
    ///
    /// Upstream: `proj_is_download_needed`.
    ///
    /// # Errors
    /// Returns an error if the network is not enabled, or if the server does not answer.
    pub fn is_download_needed(&self, name: &str, ignore_time_to_live: bool) -> Result<bool, Error> {
        let target = self.download_target(name)?;
        self.is_target_outdated(&target, ignore_time_to_live)
    }

    /// Loads a whole file into the folder for downloaded resources, if that is needed,
    /// and returns its path. `name` is an address, or a name on the server.
    ///
    /// To be found by its name later, the folder must be one of the search paths.
    /// `progress` gets the part that was loaded, from 0 to 1. It can stop the download by
    /// returning `false`.
    ///
    /// Upstream: `proj_download_file`.
    ///
    /// # Errors
    /// Returns an error if the network is not enabled, if the file cannot be loaded or
    /// written, or if `progress` stopped it. A file from before stays as it was then.
    pub fn download_file(
        &self,
        name: &str,
        ignore_time_to_live: bool,
        progress: &mut dyn FnMut(f64) -> bool,
    ) -> Result<PathBuf, Error> {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let target = self.download_target(name)?;
        if !self.is_target_outdated(&target, ignore_time_to_live)? {
            return Ok(target.path);
        }
        let files = self.settings().file_system();
        if let Some(folder) = target.path.parent() {
            let created = files.create_dir(folder);
            created.map_err(|error| target.failure(error))?;
        }
        // Another process or thread can load the same file.
        let mut part = target.path.clone().into_os_string();
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        part.push(format!(".{}_{number}.part", std::process::id()));
        let part = PathBuf::from(part);
        let loaded = self.load(&target, &part, progress);
        let renamed = loaded.and_then(|properties| {
            let renamed = files.rename(&part, &target.path);
            renamed.map_err(|error| target.failure(error))?;
            Ok(properties)
        });
        if renamed.is_err() {
            let _ = files.remove_file(&part);
        }
        let properties = renamed?;
        // The file may have been looked for before.
        self.known_grids().clear();
        self.remember(&target, &properties)?;
        Ok(target.path)
    }

    fn download_target<'a>(&'a self, name: &'a str) -> Result<Target<'a>, Error> {
        let failure = |problem: String| Error::Download {
            name: name.to_owned(),
            problem,
        };
        if !self.uses_network() {
            return Err(failure("the network is not enabled".to_owned()));
        }
        let address = if is_url(name) {
            Some(name.to_owned())
        } else if is_path(name) {
            None
        } else {
            self.server_address(name)
        };
        let address = address.ok_or_else(|| failure("it has no address".to_owned()))?;
        let file_name = address.rsplit('/').next().unwrap_or_default();
        // A colon could name a drive.
        if ["", ".", ".."].contains(&file_name) || file_name.contains(['\\', ':']) {
            return Err(failure("the address has no file name".to_owned()));
        }
        let folder = self.settings().user_writable_directory();
        let folder =
            folder.ok_or_else(|| failure("there is no folder for downloads".to_owned()))?;
        Ok(Target {
            name,
            path: folder.join(file_name),
            address,
            network: self.network().map_err(failure)?,
        })
    }

    fn is_target_outdated(
        &self,
        target: &Target<'_>,
        ignore_time_to_live: bool,
    ) -> Result<bool, Error> {
        if !self.exists(&target.path) {
            return Ok(true);
        }
        #[cfg(feature = "sqlite")]
        if let Some(database) = &target.network.database {
            let Some(known) = database.download(&target.address)? else {
                return Ok(true);
            };
            if known.is_expired && !ignore_time_to_live {
                let opened = target.network.client.open(&target.address, 0, 1);
                let (handle, _) = opened.map_err(|error| target.failure(error))?;
                let properties = properties_of(handle.as_ref())
                    .ok_or_else(|| target.failure("the server does not give the size"))?;
                if properties != known.properties {
                    return Ok(true);
                }
                database.put_download(&target.address, &properties)?;
            }
        }
        #[cfg(not(feature = "sqlite"))]
        let _ = ignore_time_to_live;
        // As in upstream, a file stays if nothing is known about it.
        Ok(false)
    }

    fn exists(&self, path: &Path) -> bool {
        self.settings().file_system().exists(path).unwrap_or(false)
    }

    #[cfg_attr(not(feature = "sqlite"), allow(clippy::unused_self))]
    fn remember(&self, target: &Target<'_>, properties: &FileProperties) -> Result<(), Error> {
        #[cfg(feature = "sqlite")]
        if let Some(database) = &target.network.database {
            database.put_download(&target.address, properties)?;
        }
        #[cfg(not(feature = "sqlite"))]
        let _ = (target, properties);
        Ok(())
    }

    /// Writes the file of a server to `path`.
    fn load(
        &self,
        target: &Target<'_>,
        path: &Path,
        progress: &mut dyn FnMut(f64) -> bool,
    ) -> Result<FileProperties, Error> {
        let file = self.settings().file_system().open(path, Access::Create);
        let mut file = file.map_err(|error| target.failure(error))?;
        let opened = target
            .network
            .client
            .open(&target.address, 0, DOWNLOAD_BYTES);
        let (mut handle, mut content) = opened.map_err(|error| target.failure(error))?;
        let properties = properties_of(handle.as_ref())
            .ok_or_else(|| target.failure("the server does not give the size"))?;
        let mut expected = 1;
        let mut count = 0;
        loop {
            if (content.len() as u64) < expected {
                return Err(target.failure("the server gave less than it should"));
            }
            let written = file.write_all(&content);
            written.map_err(|error| target.failure(error))?;
            count += content.len() as u64;
            if !progress(count as f64 / properties.size as f64) {
                return Err(target.failure("it was stopped"));
            }
            if count >= properties.size {
                break;
            }
            expected = DOWNLOAD_BYTES.min(properties.size - count);
            let read = handle.read_range(count, expected);
            content = read.map_err(|error| target.failure(error))?;
            // Parts of two versions do not make a file.
            if properties_of(handle.as_ref()).is_some_and(|now| now != properties) {
                return Err(target.failure("it has changed on the server"));
            }
        }
        file.flush().map_err(|error| target.failure(error))?;
        Ok(properties)
    }
}

/// A file to download.
struct Target<'a> {
    /// The name that the caller gave.
    name: &'a str,
    address: String,
    path: PathBuf,
    network: &'a Network,
}

impl Target<'_> {
    fn failure(&self, problem: impl ToString) -> Error {
        Error::Download {
            name: self.name.to_owned(),
            problem: problem.to_string(),
        }
    }
}
