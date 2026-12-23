//! Other ways to read files than through the file system of the settings.

#[cfg(feature = "mmap")]
pub(crate) mod mmap;
