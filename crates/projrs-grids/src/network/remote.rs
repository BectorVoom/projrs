// Upstream: PROJ/src/networkfilemanager.cpp

//! Remote files that are read in chunks.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use projrs_core::chunk_store::{CHUNK_BYTES, ChunkStore, FileProperties};

use super::cache::{ChunkCache, MAX_CHUNKS};
use super::client::{NetworkClient, RemoteHandle};
use crate::{GridError, GridFile};

/// From this number of chunks on, requests do not grow any more.
const LARGE_REQUEST: u64 = 100;

/// Opens files on servers, and keeps the parts that were read.
pub struct RemoteFiles {
    client: Arc<dyn NetworkClient>,
    cache: Arc<ChunkCache>,
}

impl RemoteFiles {
    /// Opens files through `client`. A `store` keeps the parts longer than the program
    /// runs.
    #[must_use]
    pub fn new(client: Arc<dyn NetworkClient>, store: Option<Arc<dyn ChunkStore>>) -> Self {
        Self {
            client,
            cache: Arc::new(ChunkCache::new(store)),
        }
    }

    /// Opens a file. If its start is known from before, the server is not asked.
    ///
    /// # Errors
    /// Returns an error if the server does not give the start of the file.
    pub fn open(&self, url: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let known = self.cache.properties(url);
        let known = known.filter(|_| self.cache.chunk(url, 0).is_some());
        let (properties, handle, end) = if let Some(properties) = known {
            (properties, None, u64::MAX)
        } else {
            let (handle, content) = self
                .client
                .open(url, 0, CHUNK_BYTES)
                .map_err(|error| failure(url, error.to_string()))?;
            let properties = properties_of(handle.as_ref())
                .ok_or_else(|| failure(url, "the server does not give the size".to_owned()))?;
            self.cache.put_properties(url, &properties);
            self.cache.put_chunk(url, 0, &content);
            (properties, Some(handle), content.len() as u64)
        };
        Ok(Arc::new(RemoteFile {
            url: url.to_owned(),
            properties,
            requests: Mutex::new(Requests {
                handle,
                chunk_count: 1,
                end,
            }),
            client: Arc::clone(&self.client),
            cache: Arc::clone(&self.cache),
            has_changed: AtomicBool::new(false),
        }))
    }

    /// Forgets what is in memory. The store is not changed.
    pub fn clear_memory(&self) {
        self.cache.clear();
    }
}

impl fmt::Debug for RemoteFiles {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RemoteFiles")
            .finish_non_exhaustive()
    }
}

/// A file on a server.
pub struct RemoteFile {
    url: String,
    properties: FileProperties,
    requests: Mutex<Requests>,
    client: Arc<dyn NetworkClient>,
    cache: Arc<ChunkCache>,
    has_changed: AtomicBool,
}

struct Requests {
    /// `None` until the first request, if the start of the file was known.
    handle: Option<Box<dyn RemoteHandle>>,
    /// The number of chunks of the last request.
    chunk_count: u64,
    /// Where the last response ended.
    end: u64,
}

impl RemoteFile {
    /// Loads the chunk with a number, and keeps it. `end` is where the bytes end that
    /// are needed. Returns also the chunks that follow, if the request had more than one.
    fn load(&self, requests: &mut Requests, number: u64, end: u64) -> Result<Vec<u8>, GridError> {
        let start = number * CHUNK_BYTES;
        if start == requests.end {
            // The file is read from start to end, so ask for more to need less requests.
            if requests.chunk_count < LARGE_REQUEST {
                requests.chunk_count *= 2;
            }
        } else {
            requests.chunk_count = 1;
        }
        let needed = (end - start).div_ceil(CHUNK_BYTES);
        requests.chunk_count = requests.chunk_count.max(needed);
        let known = (1..requests.chunk_count.min(MAX_CHUNKS))
            .find(|next| self.cache.chunk(&self.url, number + next).is_some());
        requests.chunk_count = known.unwrap_or(requests.chunk_count).min(MAX_CHUNKS);

        let size = requests.chunk_count * CHUNK_BYTES;
        let content = if let Some(handle) = &mut requests.handle {
            handle.read_range(start, size)
        } else {
            let opened = self.client.open(&self.url, start, size);
            opened.map(|(handle, content)| {
                requests.handle = Some(handle);
                content
            })
        };
        let content = content.map_err(|error| self.failure(error.to_string()))?;
        let least = CHUNK_BYTES.min(self.properties.size - start);
        if content.is_empty() || (content.len() as u64) < least {
            return Err(self.short_response(start, content.len(), least));
        }
        if !self.has_changed()
            && let Some(handle) = &requests.handle
            && let Some(properties) = properties_of(handle.as_ref())
            && properties != self.properties
        {
            self.cache.put_properties(&self.url, &properties);
            self.cache.clear_chunks();
            self.has_changed.store(true, Ordering::Relaxed);
        }
        requests.end = start + content.len() as u64;
        for (next, chunk) in (number..).zip(content.chunks(CHUNK_BYTES as usize)) {
            self.cache.put_chunk(&self.url, next, chunk);
        }
        Ok(content)
    }

    fn failure(&self, reason: String) -> GridError {
        failure(&self.url, reason)
    }

    fn short_response(&self, start: u64, size: usize, least: u64) -> GridError {
        self.failure(format!(
            "got {size} bytes from {start} on, but expected at least {least}"
        ))
    }
}

impl fmt::Debug for RemoteFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("RemoteFile")
            .field(&self.url)
            .finish()
    }
}

impl GridFile for RemoteFile {
    fn name(&self) -> &str {
        &self.url
    }

    fn size(&self) -> Result<u64, GridError> {
        Ok(self.properties.size)
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, GridError> {
        let end = self
            .properties
            .size
            .min(offset.saturating_add(buffer.len() as u64));
        let mut requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        let mut count = 0;
        while offset + (count as u64) < end {
            let position = offset + count as u64;
            let number = position / CHUNK_BYTES;
            let start = number * CHUNK_BYTES;
            let content = match self.cache.chunk(&self.url, number) {
                Some(content) => content,
                None => self.load(&mut requests, number, end)?.into(),
            };
            let skipped = (position - start) as usize;
            let rest = content.get(skipped..).filter(|rest| !rest.is_empty());
            let least = (end - start).min(CHUNK_BYTES);
            let rest = rest.ok_or_else(|| self.short_response(start, content.len(), least))?;
            let copied = rest.len().min((end - position) as usize);
            buffer[count..count + copied].copy_from_slice(&rest[..copied]);
            count += copied;
            if (content.len() as u64) < least {
                return Err(self.short_response(start, content.len(), least));
            }
        }
        Ok(count)
    }

    fn has_changed(&self) -> bool {
        self.has_changed.load(Ordering::Relaxed)
    }
}

/// What the server said about a file in its last response. `None` if there is no size.
#[must_use]
pub fn properties_of(handle: &dyn RemoteHandle) -> Option<FileProperties> {
    let range = handle.header("Content-Range")?;
    let (_, size) = range.split_once('/')?;
    Some(FileProperties {
        size: size.trim().parse().ok()?,
        last_modified: handle.header("Last-Modified").unwrap_or_default(),
        etag: handle.header("ETag").unwrap_or_default(),
    })
}

fn failure(url: &str, reason: String) -> GridError {
    GridError::Network {
        name: url.to_owned(),
        reason,
    }
}
