// Upstream: PROJ/src/networkfilemanager.cpp

//! The interface for a cache of remote files that outlives the program.

/// The bytes of a chunk. Only the last chunk of a file can be shorter.
pub const CHUNK_BYTES: u64 = 16 * 1024;

/// What a server says about a file. Another value means that the file has changed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FileProperties {
    /// The number of bytes.
    pub size: u64,
    /// The header `Last-Modified`, or an empty text.
    pub last_modified: String,
    /// The header `ETag`, or an empty text.
    pub etag: String,
}

/// Keeps parts of remote files.
///
/// No method can fail: if something goes wrong, nothing is kept or found, and the
/// server is asked instead.
pub trait ChunkStore: Send + Sync {
    /// The chunk that starts at `number` times [`CHUNK_BYTES`].
    fn chunk(&self, url: &str, number: u64) -> Option<Vec<u8>>;

    /// Keeps a chunk. The properties of the file must have been kept before.
    fn put_chunk(&self, url: &str, number: u64, content: &[u8]);

    /// The properties of a file, unless the server must be asked again.
    fn properties(&self, url: &str) -> Option<FileProperties>;

    /// Keeps the properties of a file. If they are not those from before, the chunks of
    /// the file are forgotten.
    fn put_properties(&self, url: &str, properties: &FileProperties);
}
