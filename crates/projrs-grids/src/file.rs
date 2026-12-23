// Upstream: PROJ/src/filemanager.hpp
// Upstream: PROJ/src/filemanager.cpp

//! Files that hold grids.

use std::fmt;
use std::io::{self, SeekFrom};
use std::sync::{Arc, Mutex, PoisonError};

use projrs_core::file_system::File;

use crate::{BlockCache, GridError};

/// An open file that several threads can read at once.
pub trait GridFile: Send + Sync + fmt::Debug {
    /// The path or address of the file.
    fn name(&self) -> &str;

    /// The number of bytes.
    ///
    /// # Errors
    /// Returns an error if the size cannot be found out.
    fn size(&self) -> Result<u64, GridError>;

    /// Reads bytes from `offset` on and returns how many were read. Fewer than
    /// requested means that the file ends there.
    ///
    /// # Errors
    /// Returns an error if the file cannot be read.
    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, GridError>;

    /// Whether a remote file is no longer the one that was opened. Values that were
    /// read can then be wrong, and the file must be opened again.
    fn has_changed(&self) -> bool {
        false
    }
}

/// Opens the files that operations name, and keeps the parts that were read.
pub trait GridFiles: Send + Sync {
    /// Opens a file by the name in a `+grids` parameter.
    ///
    /// # Errors
    /// Returns [`GridError::NotFound`] if there is no such file, or another error if
    /// it cannot be opened.
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError>;

    /// The cache for the values of all grids.
    fn cache(&self) -> &Arc<BlockCache>;
}

/// Fills the whole buffer from `offset` on.
///
/// # Errors
/// Returns [`GridError::Truncated`] if the file is too short.
pub fn read_exact_at(file: &dyn GridFile, offset: u64, buffer: &mut [u8]) -> Result<(), GridError> {
    if file.read_at(offset, buffer)? == buffer.len() {
        Ok(())
    } else {
        Err(GridError::Truncated {
            name: file.name().to_owned(),
        })
    }
}

/// Reads a whole file of at most `limit` bytes.
///
/// # Errors
/// Returns an error if the file is larger or cannot be read.
pub fn read_whole(file: &dyn GridFile, limit: usize) -> Result<Vec<u8>, GridError> {
    let size = usize::try_from(file.size()?).unwrap_or(usize::MAX);
    if size > limit {
        return Err(GridError::Invalid {
            name: file.name().to_owned(),
            problem: "the file is too large",
        });
    }
    let mut content = vec![0; size];
    read_exact_at(file, 0, &mut content)?;
    Ok(content)
}

/// A file of a [`FileSystem`](projrs_core::file_system::FileSystem).
pub struct LocalFile {
    name: String,
    file: Mutex<Box<dyn File>>,
}

impl LocalFile {
    /// Wraps an open file.
    #[must_use]
    pub fn new(name: String, file: Box<dyn File>) -> Self {
        Self {
            name,
            file: Mutex::new(file),
        }
    }

    fn with_file<T>(
        &self,
        action: impl FnOnce(&mut dyn File) -> io::Result<T>,
    ) -> Result<T, GridError> {
        // Every use starts with a seek, so an interrupted one does no harm.
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        action(file.as_mut()).map_err(|error| GridError::Unreadable {
            name: self.name.clone(),
            kind: error.kind(),
        })
    }
}

impl fmt::Debug for LocalFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("LocalFile")
            .field(&self.name)
            .finish()
    }
}

impl GridFile for LocalFile {
    fn name(&self) -> &str {
        &self.name
    }

    fn size(&self) -> Result<u64, GridError> {
        self.with_file(|file| file.seek(SeekFrom::End(0)))
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, GridError> {
        self.with_file(|file| {
            file.seek(SeekFrom::Start(offset))?;
            let mut count = 0;
            while count < buffer.len() {
                match file.read(&mut buffer[count..]) {
                    Ok(0) => break,
                    Ok(read) => count += read,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => return Err(error),
                }
            }
            Ok(count)
        })
    }
}

/// Copies bytes from `offset` on, and returns how many there were.
pub(crate) fn read_slice_at(content: &[u8], offset: u64, buffer: &mut [u8]) -> usize {
    let start = usize::try_from(offset).unwrap_or(usize::MAX);
    let rest = content.get(start..).unwrap_or_default();
    let count = rest.len().min(buffer.len());
    buffer[..count].copy_from_slice(&rest[..count]);
    count
}

/// A file whose content is in memory.
pub struct MemoryFile {
    name: String,
    content: Vec<u8>,
}

impl MemoryFile {
    /// Creates a file with this content.
    #[must_use]
    pub const fn new(name: String, content: Vec<u8>) -> Self {
        Self { name, content }
    }
}

impl fmt::Debug for MemoryFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("MemoryFile")
            .field(&self.name)
            .finish()
    }
}

impl GridFile for MemoryFile {
    fn name(&self) -> &str {
        &self.name
    }

    fn size(&self) -> Result<u64, GridError> {
        Ok(self.content.len() as u64)
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, GridError> {
        Ok(read_slice_at(&self.content, offset, buffer))
    }
}
