// Upstream: PROJ/src/filemanager.cpp
// Upstream: PROJ/src/proj.h

//! The interface for files, and the finder of resource files.
//!
//! [`FileSystem`] stands for upstream's `PROJ_FILE_API`
//! (`proj_context_set_fileapi`), and [`FileFinder`] for the callback of
//! `proj_context_set_file_finder`. Both belong to
//! [`Settings`](crate::settings::Settings).
//!
//! The read, write, seek, tell, and close callbacks of upstream are the
//! methods of [`Read`], [`Write`], [`Seek`], and `Drop` of an open [`File`].

use std::fmt;
use std::fs::OpenOptions;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

/// How to open a file, as upstream's `PROJ_OPEN_ACCESS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Read only.
    Read,
    /// Read and write an existing file.
    Update,
    /// Read and write a new file. An existing file is emptied.
    Create,
}

/// An open file. Dropping it closes it.
///
/// A file that was opened with [`Access::Read`] may refuse to write.
pub trait File: Read + Write + Seek + Send {}

impl<T: Read + Write + Seek + Send> File for T {}

/// The files that projrs reads and writes.
///
/// One value is shared by all clones of a context, so it can be used from
/// several threads at once. Paths are those of the search paths, the finder,
/// and the settings, joined with file names.
///
/// `SQLite` does not use this interface: it opens `proj.db` itself. See
/// `docs/design/phase1.md` section 5.7.
pub trait FileSystem: Send + Sync {
    /// Opens a file.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened.
    fn open(&self, path: &Path, access: Access) -> io::Result<Box<dyn File>>;

    /// Whether a file or folder exists.
    ///
    /// # Errors
    /// Returns an error if that cannot be found out. A catalog search stops
    /// there, so a missing file must be `Ok(false)`.
    fn exists(&self, path: &Path) -> io::Result<bool>;

    /// Makes a folder. A folder that exists already is not an error.
    ///
    /// # Errors
    /// Returns an error if there is no folder afterwards. Without an own
    /// version, the file system is read only.
    fn create_dir(&self, _path: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// Removes a file.
    ///
    /// # Errors
    /// As [`Self::create_dir`].
    fn remove_file(&self, _path: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// Gives a file another name.
    ///
    /// # Errors
    /// As [`Self::create_dir`].
    fn rename(&self, _from: &Path, _to: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// The whole content of a file.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened or read.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let mut content = Vec::new();
        self.open(path, Access::Read)?.read_to_end(&mut content)?;
        Ok(content)
    }
}

/// The files of the operating system, through `std::fs`. The default.
#[derive(Clone, Copy, Debug, Default)]
pub struct StdFileSystem;

impl FileSystem for StdFileSystem {
    fn open(&self, path: &Path, access: Access) -> io::Result<Box<dyn File>> {
        let mut options = OpenOptions::new();
        options.read(true);
        match access {
            Access::Read => {}
            Access::Update => {
                options.write(true);
            }
            Access::Create => {
                options.write(true).create(true).truncate(true);
            }
        }
        Ok(Box::new(options.open(path)?))
    }

    fn exists(&self, path: &Path) -> io::Result<bool> {
        // `Path::exists` would report an unreachable file as missing.
        path.try_exists()
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        match std::fs::create_dir(path) {
            Err(problem) if !path.is_dir() => Err(problem),
            _ => Ok(()),
        }
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        // Asks for the size first, so large files are read at once.
        std::fs::read(path)
    }
}

/// Gives the path of a resource file from its short name, such as `proj.db`,
/// or `None` to use the search paths.
///
/// Any function of this shape is a finder.
pub trait FileFinder: Send + Sync {
    /// The path to use for `name`.
    fn find(&self, name: &str) -> Option<PathBuf>;
}

impl<F: Fn(&str) -> Option<PathBuf> + Send + Sync> FileFinder for F {
    fn find(&self, name: &str) -> Option<PathBuf> {
        self(name)
    }
}

/// A value that settings share. It is equal only to itself.
pub(crate) struct Handle<T: ?Sized>(pub(crate) std::sync::Arc<T>);

impl<T: ?Sized> Clone for Handle<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: ?Sized> fmt::Debug for Handle<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("custom")
    }
}

impl<T: ?Sized> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(
            std::sync::Arc::as_ptr(&self.0),
            std::sync::Arc::as_ptr(&other.0),
        )
    }
}

impl<T: ?Sized> Eq for Handle<T> {}
