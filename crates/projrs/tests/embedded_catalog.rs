//! The catalog that is compiled into the binary with `embedded-db`.

#![cfg(feature = "embedded-db")]
#![allow(clippy::panic, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use projrs::{Context, Error};
use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_core::crs::Crs;
use projrs_db::DatabaseError;
use projrs_db::row::{RowSource, TableId};
use tempfile::TempDir;

/// The databases are large, so they do not go to the folder of the system.
fn place() -> TempDir {
    TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

/// A compact catalog file that is built now from the SQL files.
fn built_file(folder: &Path) -> PathBuf {
    let database = folder.join("build.db");
    let catalog = folder.join("projrs.catalog");
    xtask::build_db::build(&database).unwrap();
    xtask::build_db::build_catalog(&database, &catalog).unwrap();
    catalog
}

#[test]
fn it_is_used_without_a_call() {
    let context = Context::builder().build();
    assert_eq!(context.database_path().unwrap(), None);
    let crs = context
        .catalog()
        .unwrap()
        .crs(&AuthorityCode::new("EPSG", "4326"))
        .unwrap();
    assert_eq!(crs.properties().name(), "WGS 84");
    assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
    assert!(context.create_from_user_input("EPSG:4326").is_ok());
}

#[test]
fn it_gives_the_same_rows_and_objects_as_the_file() {
    let folder = place();
    let path = built_file(folder.path());
    let file = Context::builder()
        .search_paths(vec![folder.path().to_owned()])
        .build();
    assert_eq!(file.database_path().unwrap(), Some(path));
    let embedded = Context::builder().build();

    let (from_file, from_binary) = (file.rows().unwrap(), embedded.rows().unwrap());
    for table in TableId::ALL {
        assert!(
            from_file.scan(*table).unwrap() == from_binary.scan(*table).unwrap(),
            "{table:?}"
        );
    }
    let (from_file, from_binary) = (file.catalog().unwrap(), embedded.catalog().unwrap());
    for code in ["4326", "4978", "32631", "3857", "5773", "9518", "7415"] {
        let id = AuthorityCode::new("EPSG", code);
        assert_eq!(
            from_file.crs(&id).unwrap(),
            from_binary.crs(&id).unwrap(),
            "{code}"
        );
    }
}

#[test]
fn files_come_before_it() {
    let folder = place();
    let path = built_file(folder.path());
    let context = Context::builder()
        .search_paths(vec![folder.path().to_owned()])
        .build();
    assert_eq!(context.database_path().unwrap(), Some(path.clone()));
    let found = path.clone();
    let context = Context::builder()
        .file_finder(Arc::new(move |name: &str| {
            (name == "projrs.catalog").then(|| found.clone())
        }))
        .build();
    assert_eq!(context.database_path().unwrap(), Some(path));
    // Folders without a catalog leave the embedded one.
    let empty = place();
    let context = Context::builder()
        .search_paths(vec![empty.path().to_owned()])
        .build();
    assert_eq!(context.database_path().unwrap(), None);
}

#[test]
fn it_does_not_replace_a_wrong_file() {
    let folder = place();
    let damaged = folder.path().join("projrs.catalog");
    std::fs::write(&damaged, b"damaged").unwrap();
    for context in [
        Context::builder()
            .search_paths(vec![folder.path().to_owned()])
            .build(),
        Context::builder()
            .database_path(folder.path().join("missing"))
            .build(),
    ] {
        assert!(matches!(
            context.rows().map(|_| ()),
            Err(Error::Database(DatabaseError::Open { .. }))
        ));
    }
}
