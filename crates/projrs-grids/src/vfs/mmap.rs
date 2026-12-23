//! Files that are mapped into memory.

use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;

use memmap2::Mmap;

use crate::file::read_slice_at;
use crate::{GridError, GridFile};

/// A local file that is mapped into memory. Threads read it without waiting for each
/// other.
///
/// The file must not get shorter while it is open. If another process shortens it, the
/// operating system can stop this process.
pub struct MappedFile {
    name: String,
    map: Mmap,
}

impl MappedFile {
    /// Maps a file, read-only.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened or mapped.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        // SAFETY: the map is read-only, and its bytes are only copied out. The remaining
        // condition, that nobody shortens the file, is in the documentation of this type
        // and of the setting that turns maps on, which is off by default.
        #[allow(unsafe_code)]
        let map = unsafe { Mmap::map(&file) }?;
        Ok(Self {
            name: path.to_string_lossy().into_owned(),
            map,
        })
    }
}

impl fmt::Debug for MappedFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("MappedFile")
            .field(&self.name)
            .finish()
    }
}

impl GridFile for MappedFile {
    fn name(&self) -> &str {
        &self.name
    }

    fn size(&self) -> Result<u64, GridError> {
        Ok(self.map.len() as u64)
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, GridError> {
        Ok(read_slice_at(&self.map, offset, buffer))
    }
}
