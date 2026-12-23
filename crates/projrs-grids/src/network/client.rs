// Upstream: PROJ/src/networkfilemanager.cpp

//! The callbacks that open remote files and read ranges of bytes.

use thiserror::Error;

/// A failure to open a remote file or read from it.
#[derive(Clone, Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum NetworkError {
    /// The file could not be opened.
    #[error("cannot open `{url}`: {reason}")]
    Open {
        /// The address of the file.
        url: String,
        /// What went wrong.
        reason: String,
    },
    /// A range of bytes could not be read.
    #[error("cannot read {size} bytes at offset {offset} of `{url}`: {reason}")]
    Read {
        /// The address of the file.
        url: String,
        /// The first byte that was asked for.
        offset: u64,
        /// The number of bytes that were asked for.
        size: u64,
        /// What went wrong.
        reason: String,
    },
    /// The client was not set up correctly.
    #[error("the network client is not usable: {reason}")]
    Setup {
        /// What is wrong.
        reason: String,
    },
}

/// An open remote file. The headers are those of the last response.
pub trait RemoteHandle: Send {
    /// Reads `size` bytes from `offset` on.
    ///
    /// # Errors
    /// Returns an error if other bytes than asked arrive, or if the file
    /// cannot be read.
    fn read_range(&mut self, offset: u64, size: u64) -> Result<Vec<u8>, NetworkError>;

    /// The value of a response header, ignoring the case of the name.
    fn header(&self, name: &str) -> Option<String>;
}

/// Opens remote files and reads ranges of bytes from them.
///
/// This is the Rust form of upstream's network callbacks
/// (`proj_context_set_network_callbacks`). A custom client works without the
/// `network` feature.
pub trait NetworkClient: Send + Sync {
    /// Opens the file at `url` and reads `size` bytes from `offset` on. The
    /// returned bytes are the start of the file as far as the caller is
    /// concerned; a shorter answer means the file ends there.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened.
    fn open(
        &self,
        url: &str,
        offset: u64,
        size: u64,
    ) -> Result<(Box<dyn RemoteHandle>, Vec<u8>), NetworkError>;
}
