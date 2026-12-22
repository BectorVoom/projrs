//! A context with its own files and its own file finder.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use projrs::{Access, Context, Error, File, FileSystem};
use projrs_core::crs::Crs;
use projrs_db::DatabaseError;
use projrs_db::compact::encode;
use projrs_db::row::{IndexId, Row, RowSource, TableId, Value};

/// A catalog that holds only one version number.
struct Version(&'static str);

impl RowSource for Version {
    fn row(&self, _: TableId, _: &[Value]) -> Result<Option<Row>, DatabaseError> {
        Ok(None)
    }

    fn rows_by(&self, _: IndexId, _: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        Ok(Vec::new())
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        Ok(match table {
            TableId::Metadata => vec![
                [Value::text("EPSG.VERSION"), Value::text(self.0)]
                    .into_iter()
                    .collect(),
            ],
            _ => Vec::new(),
        })
    }
}

fn catalog(version: &'static str) -> Vec<u8> {
    encode(&Version(version), [0; 16]).unwrap()
}

/// Files in memory. It records what is opened.
#[derive(Default)]
struct Memory {
    files: HashMap<PathBuf, Vec<u8>>,
    /// A path that cannot be reached.
    unreachable: Option<PathBuf>,
    opened: Mutex<Vec<PathBuf>>,
}

impl Memory {
    fn with(files: &[(&str, &[u8])]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, content)| (PathBuf::from(path), content.to_vec()))
                .collect(),
            ..Self::default()
        }
    }
}

impl FileSystem for Memory {
    fn open(&self, path: &Path, access: Access) -> io::Result<Box<dyn File>> {
        assert_eq!(access, Access::Read);
        self.opened.lock().unwrap().push(path.to_owned());
        let content = self.files.get(path).ok_or(io::ErrorKind::NotFound)?;
        Ok(Box::new(Cursor::new(content.clone())))
    }

    fn exists(&self, path: &Path) -> io::Result<bool> {
        if self.unreachable.as_deref() == Some(path) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(self.files.contains_key(path))
    }
}

fn path(folder: &str, name: &str) -> PathBuf {
    Path::new(folder).join(name)
}

fn file(folder: &str, name: &str) -> String {
    path(folder, name).to_string_lossy().into_owned()
}

fn version(context: &Context) -> Option<String> {
    context.database_info("EPSG.VERSION").unwrap()
}

fn open_error_path(context: &Context) -> PathBuf {
    match context.rows().map(|_| ()).unwrap_err() {
        Error::Database(DatabaseError::Open { path, .. }) => path,
        other => panic!("expected an open error, got {other:?}"),
    }
}

#[test]
fn the_catalog_is_found_and_read_through_the_file_system() {
    let files = Arc::new(Memory::with(&[(
        &file("two", "projrs.catalog"),
        &catalog("2.0"),
    )]));
    let context = Context::builder()
        .file_system(Arc::clone(&files) as Arc<dyn FileSystem>)
        .search_paths(vec!["one".into(), "two".into()])
        .build();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| assert_eq!(version(&context), Some("2.0".to_owned())));
        }
    });
    assert_eq!(
        context.database_path().unwrap(),
        Some(path("two", "projrs.catalog"))
    );
    assert_eq!(
        *files.opened.lock().unwrap(),
        [path("two", "projrs.catalog")]
    );
}

#[test]
fn an_explicit_path_is_looked_up_in_the_file_system() {
    #[cfg(not(feature = "sqlite"))]
    {
        let files = Memory::with(&[("own", &catalog("3.0"))]);
        let context = Context::builder()
            .file_system(Arc::new(files))
            .database_path("own".into())
            .build();
        assert_eq!(version(&context), Some("3.0".to_owned()));
    }
    let context = Context::builder()
        .file_system(Arc::new(Memory::default()))
        .database_path("missing".into())
        .build();
    assert_eq!(open_error_path(&context), Path::new("missing"));
}

#[test]
fn a_damaged_or_unreachable_file_stops_the_search() {
    let good = catalog("2.0");
    let files = Memory::with(&[
        (&file("one", "projrs.catalog"), b"damaged"),
        (&file("two", "projrs.catalog"), &good),
    ]);
    let context = Context::builder()
        .file_system(Arc::new(files))
        .search_paths(vec!["one".into(), "two".into()])
        .build();
    assert_eq!(open_error_path(&context), path("one", "projrs.catalog"));

    let mut files = Memory::with(&[(&file("two", "projrs.catalog"), &good)]);
    files.unreachable = Some(path("one", "projrs.catalog"));
    let context = Context::builder()
        .file_system(Arc::new(files))
        .search_paths(vec!["one".into(), "two".into()])
        .build();
    assert_eq!(open_error_path(&context), path("one", "projrs.catalog"));
}

/// The file system says that `proj.db` is there, but `SQLite` opens it itself.
#[cfg(feature = "sqlite")]
#[test]
fn sqlite_does_not_read_through_the_file_system() {
    let files = Arc::new(Memory::with(&[(&file("one", "proj.db"), b"anything")]));
    let context = Context::builder()
        .file_system(Arc::clone(&files) as Arc<dyn FileSystem>)
        .search_paths(vec!["one".into()])
        .build();
    assert_eq!(open_error_path(&context), path("one", "proj.db"));
    assert!(files.opened.lock().unwrap().is_empty());
}

#[test]
fn a_path_of_the_finder_comes_before_the_search_paths() {
    let files = Memory::with(&[
        ("found", &catalog("1.0")),
        (&file("one", "projrs.catalog"), &catalog("2.0")),
    ]);
    let context = Context::builder()
        .file_system(Arc::new(files))
        .search_paths(vec!["one".into()])
        .file_finder(Arc::new(|name: &str| {
            (name == "projrs.catalog").then(|| PathBuf::from("found"))
        }))
        .build();
    assert_eq!(version(&context), Some("1.0".to_owned()));
}

/// As upstream, a path from the finder replaces the search paths for that name,
/// also if nothing is there.
#[cfg(not(feature = "embedded-db"))]
#[test]
fn a_wrong_path_of_the_finder_is_not_replaced() {
    let files = Memory::with(&[(&file("one", "projrs.catalog"), &catalog("2.0"))]);
    let context = Context::builder()
        .file_system(Arc::new(files))
        .search_paths(vec!["one".into()])
        .file_finder(Arc::new(|name: &str| Some(path("nowhere", name))))
        .build();
    assert!(matches!(
        context.rows().map(|_| ()),
        Err(Error::CatalogUnavailable)
    ));
}

// Upstream: proj_context_test.cpp proj_context.proj_context_set_file_finder
// Partial: the init file holds a CRS, because pipelines are not read yet.
#[test]
fn the_finder_gives_init_files() {
    let init = b"<MY_CRS> +proj=longlat +ellps=GRS80 +type=crs <>\n";
    let files = Memory::with(&[(&file("own", "temp_proj_dic1"), init)]);
    let context = Context::builder()
        .file_system(Arc::new(files))
        .file_finder(Arc::new(|name: &str| Some(path("own", name))))
        .build();
    let crs = context
        .read_proj_string("+init=temp_proj_dic1:MY_CRS +type=crs")
        .unwrap();
    assert!(matches!(&crs.value, Crs::Geodetic(crs) if crs.is_geographic()));
}

// Upstream: proj_context_test.cpp proj_context.proj_context_set_search_paths
// Partial: as above.
#[test]
fn init_files_of_the_search_paths_are_read_through_the_file_system() {
    let init = b"<MY_CRS> +proj=longlat +ellps=GRS80 +type=crs <>\n";
    let files = Memory::with(&[(&file("own", "temp_proj_dic2"), init)]);
    let context = Context::builder()
        .file_system(Arc::new(files))
        .search_paths(vec!["own".into()])
        .build();
    let text = "+init=temp_proj_dic2:MY_CRS +type=crs";
    let crs = context.read_proj_string(text).unwrap().value;
    assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
    assert!(context.create_from_user_input(text).is_ok());
}
