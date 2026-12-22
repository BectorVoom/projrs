//! The files of the settings: `StdFileSystem`, the finder, and resource files.

#![allow(clippy::unwrap_used)]

use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::Arc;

use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_core::settings::Settings;
use tempfile::TempDir;

#[test]
fn files_open_as_upstream_opens_them() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("a");
    let files = StdFileSystem;
    assert!(files.open(&path, Access::Read).is_err());
    assert!(files.open(&path, Access::Update).is_err());

    let mut file = files.open(&path, Access::Create).unwrap();
    file.write_all(b"abcdef").unwrap();
    assert_eq!(file.stream_position().unwrap(), 6);
    file.seek(SeekFrom::Start(1)).unwrap();
    let mut two = [0; 2];
    file.read_exact(&mut two).unwrap();
    assert_eq!(&two, b"bc");
    drop(file);

    let mut file = files.open(&path, Access::Update).unwrap();
    file.write_all(b"X").unwrap();
    drop(file);
    assert_eq!(files.read(&path).unwrap(), b"Xbcdef");
    assert!(
        files
            .open(&path, Access::Read)
            .unwrap()
            .write_all(b"y")
            .is_err()
    );

    drop(files.open(&path, Access::Create).unwrap());
    assert_eq!(files.read(&path).unwrap(), b"");
}

#[test]
fn folders_and_names_change() {
    let folder = TempDir::new().unwrap();
    let files = StdFileSystem;
    let inner = folder.path().join("inner");
    files.create_dir(&inner).unwrap();
    files.create_dir(&inner).unwrap();
    assert!(files.exists(&inner).unwrap());

    let first = inner.join("first");
    let second = inner.join("second");
    drop(files.open(&first, Access::Create).unwrap());
    assert!(files.create_dir(&first).is_err());
    files.rename(&first, &second).unwrap();
    assert!(!files.exists(&first).unwrap());
    files.remove_file(&second).unwrap();
    assert!(!files.exists(&second).unwrap());
}

/// A file system that only gives one fixed text, and takes the default writers.
struct Fixed;

impl FileSystem for Fixed {
    fn open(
        &self,
        path: &std::path::Path,
        _access: Access,
    ) -> std::io::Result<Box<dyn projrs_core::file_system::File>> {
        let name = path.to_string_lossy().into_owned().into_bytes();
        Ok(Box::new(std::io::Cursor::new(name)))
    }

    fn exists(&self, _path: &std::path::Path) -> std::io::Result<bool> {
        Ok(true)
    }
}

#[test]
fn a_file_system_without_writers_refuses_to_change_files() {
    let path = PathBuf::from("a");
    for answer in [
        Fixed.create_dir(&path),
        Fixed.remove_file(&path),
        Fixed.rename(&path, &path),
    ] {
        assert_eq!(answer.unwrap_err().kind(), ErrorKind::Unsupported);
    }
    assert_eq!(Fixed.read(&path).unwrap(), b"a");
}

#[test]
fn resource_files_come_from_the_finder_or_the_search_paths() {
    let mut settings = Settings::new();
    settings.set_file_system(Some(Arc::new(Fixed)));
    let found = |text: &str| Some(text.as_bytes().to_vec());

    assert_eq!(settings.read_file("name"), None);
    settings.set_search_paths(vec![PathBuf::from("one"), PathBuf::from("two")]);
    let joined = PathBuf::from("one").join("name");
    assert_eq!(settings.read_file("name"), found(&joined.to_string_lossy()));

    settings.set_file_finder(Some(Arc::new(|name: &str| {
        (name == "name").then(|| PathBuf::from("finder"))
    })));
    assert_eq!(settings.find_file("name"), Some(PathBuf::from("finder")));
    assert_eq!(settings.read_file("name"), found("finder"));
    assert_eq!(settings.find_file("other"), None);
    // A path is not a short name: the finder is not asked.
    assert_eq!(settings.read_file("./name"), found("./name"));
    settings.set_file_finder(None);
    assert_eq!(settings.find_file("name"), None);
}

#[test]
fn settings_are_equal_only_with_the_same_files() {
    let files: Arc<dyn FileSystem> = Arc::new(StdFileSystem);
    let mut first = Settings::new();
    first.set_file_system(Some(Arc::clone(&files)));
    assert_eq!(first, first.clone());
    assert_ne!(first, Settings::new());
    let mut second = Settings::new();
    second.set_file_system(Some(files));
    assert_eq!(first, second);
    first.set_file_system(None);
    assert_eq!(first, Settings::new());
}
