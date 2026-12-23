//! Additional databases, from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

mod proj_db;

use std::path::PathBuf;

use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::sqlite::SqliteRows;
use rusqlite::Connection;

// Upstream: test_c_api.cpp CApi.proj_context_set_database_path_aux
#[test]
fn an_additional_database_adds_a_crs() {
    let main = proj_db::database().clone();
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("c-api-aux");
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join(format!("aux-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let structure = SqliteRows::open(&main, &[]).unwrap().structure().unwrap();
    let auxiliary = Connection::open(&path).unwrap();
    // Upstream opens it with SQLite's own default, without foreign keys.
    auxiliary
        .execute_batch("PRAGMA foreign_keys = OFF; BEGIN")
        .unwrap();
    for sql in structure {
        auxiliary.execute_batch(&sql).unwrap();
    }
    auxiliary
        .execute_batch(
            "INSERT INTO geodetic_crs VALUES('OTHER','OTHER_4326','WGS 84',NULL,\
             'geographic 2D','EPSG','6422','EPSG','6326',NULL,0); COMMIT",
        )
        .unwrap();
    drop(auxiliary);

    let rows = SqliteRows::open(&main, std::slice::from_ref(&path)).unwrap();
    let catalog = ObjectCatalog::new(rows);
    assert!(catalog.crs(&AuthorityCode::new("EPSG", "4326")).is_ok());
    assert!(
        catalog
            .crs(&AuthorityCode::new("OTHER", "OTHER_4326"))
            .is_ok()
    );
    // Windows does not remove an open file.
    drop(catalog);
    std::fs::remove_file(path).unwrap();
}
