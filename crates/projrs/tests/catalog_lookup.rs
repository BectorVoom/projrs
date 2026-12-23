//! Tests for the catalog search.
//!
//! The steps follow `docs/design/quint/catalog_lookup.qnt`, the same way
//! `crates/projrs-db/tests/connection_pool.rs` replays its own model.
//! Temporary directories hold every file, and the environment is never
//! changed: `Context::from_env` reads it, so it has no test.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};

use projrs::{Context, Error};
use projrs_db::DatabaseError;
#[cfg(feature = "embedded-db")]
use projrs_db::compact::CompactRows;
use projrs_db::compact::encode;
use projrs_db::row::{IndexId, Row, RowSource, TableId, Value, sort_rows};
use tempfile::TempDir;

/// The lookup failure, dropping the rows so no `Debug` bound is needed.
fn lookup_error(context: &Context) -> Error {
    context.rows().map(|_| ()).unwrap_err()
}

/// The original database error behind a lookup failure, if it has one.
fn original_cause(error: &Error) -> Option<&DatabaseError> {
    use std::error::Error as _;
    let mut next = error.source();
    while let Some(current) = next {
        if let Some(found) = current.downcast_ref::<DatabaseError>() {
            return Some(found);
        }
        next = current.source();
    }
    None
}

/// Rows of a tiny catalog with only a `metadata` table.
struct Fixture {
    rows: Vec<Row>,
}

impl Fixture {
    fn new(entries: &[(&str, &str)]) -> Self {
        let mut rows: Vec<Row> = entries
            .iter()
            .map(|(key, value)| [Value::text(key), Value::text(value)].into_iter().collect())
            .collect();
        sort_rows(TableId::Metadata, &mut rows);
        Self { rows }
    }
}

impl RowSource for Fixture {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        let expected = table.key_columns().len();
        if expected > 0 && key.len() != expected {
            return Err(DatabaseError::InvalidKey {
                table,
                expected,
                found: key.len(),
            });
        }
        Ok(self
            .rows
            .iter()
            .find(|row| {
                key.iter()
                    .enumerate()
                    .all(|(position, value)| row.value(position) == value)
            })
            .cloned())
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        if key.is_empty() || key.len() > index.columns().len() {
            return Err(DatabaseError::InvalidKey {
                table: index.table(),
                expected: index.columns().len(),
                found: key.len(),
            });
        }
        self.scan(index.table())
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        if table == TableId::Metadata {
            Ok(self.rows.clone())
        } else {
            Ok(Vec::new())
        }
    }
}

fn compact_bytes(entries: &[(&str, &str)]) -> Vec<u8> {
    encode(&Fixture::new(entries), [0; 16]).unwrap()
}

fn place() -> TempDir {
    TempDir::new().unwrap()
}

fn write_compact(dir: &Path, name: &str, entries: &[(&str, &str)]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, compact_bytes(entries)).unwrap();
    path
}

fn copy_fixture(file: &str, dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::copy(Path::new("tests/data").join(file), &path).unwrap();
    path
}

/// Model run: `damagedFileStopsTest`. A damaged file is an error, even when a
/// good file comes later.
#[cfg(feature = "sqlite")]
#[test]
fn a_damaged_proj_db_is_an_error_not_a_reason_to_continue() {
    let first = place();
    let damaged = first.path().join("proj.db");
    std::fs::write(&damaged, b"this is not a database").unwrap();
    write_compact(first.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    let second = place();
    write_compact(second.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);

    let context = Context::builder()
        .search_paths(vec![first.path().to_owned(), second.path().to_owned()])
        .build();
    let problem = lookup_error(&context);
    let Error::Database(DatabaseError::Open { path, .. }) = &problem else {
        panic!("expected an open error, got {problem:?}");
    };
    assert_eq!(path, &damaged);
    // The answer does not change when the files do.
    std::fs::remove_file(&damaged).unwrap();
    assert!(matches!(
        lookup_error(&context),
        Error::Database(DatabaseError::Open { .. })
    ));
}

/// Without `sqlite`, the damaged compact file stops the search the same way.
#[cfg(not(feature = "sqlite"))]
#[test]
fn a_damaged_compact_file_is_an_error_not_a_reason_to_continue() {
    let first = place();
    let damaged = first.path().join("projrs.catalog");
    std::fs::write(&damaged, b"this is not a catalog").unwrap();
    let second = place();
    write_compact(second.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);

    let context = Context::builder()
        .search_paths(vec![first.path().to_owned(), second.path().to_owned()])
        .build();
    let problem = lookup_error(&context);
    let Error::Database(DatabaseError::Open { path, .. }) = &problem else {
        panic!("expected an open error, got {problem:?}");
    };
    assert_eq!(path, &damaged);
    std::fs::remove_file(&damaged).unwrap();
    assert!(matches!(
        lookup_error(&context),
        Error::Database(DatabaseError::Open { .. })
    ));
}

/// Model run: `laterChangesAreIgnoredTest`. The search runs once, at the first
/// lookup; later files and deletions change nothing.
#[test]
fn later_changes_are_ignored_after_the_first_lookup() {
    let dir = place();
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    // With `embedded-db`, the first answer is the catalog in the binary.
    let nothing_on_disk = |context: &Context| {
        if cfg!(feature = "embedded-db") {
            assert_eq!(context.database_path().unwrap(), None);
        } else {
            assert!(matches!(lookup_error(context), Error::CatalogUnavailable));
        }
    };
    nothing_on_disk(&context);
    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    nothing_on_disk(&context);

    let found = place();
    write_compact(found.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    let context = Context::builder()
        .search_paths(vec![found.path().to_owned()])
        .build();
    let first = context.rows().unwrap();
    std::fs::remove_file(found.path().join("projrs.catalog")).unwrap();
    let second = context.rows().unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("9.9".to_owned())
    );
}

/// An explicit path is used alone: a missing one is an error, even when the
/// search paths hold a good file.
#[test]
fn an_explicit_path_is_never_replaced() {
    let dir = place();
    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    let missing = dir.path().join("no-such-file.db");

    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .database_path(missing.clone())
        .build();
    let problem = lookup_error(&context);
    let Error::Database(DatabaseError::Open { path, .. }) = &problem else {
        panic!("expected an open error, got {problem:?}");
    };
    assert_eq!(path, &missing);
}

/// The first file that exists is used: an earlier search path wins, and in one
/// path `proj.db` comes before the compact file.
#[test]
fn the_first_file_that_exists_wins() {
    let first = place();
    write_compact(first.path(), "projrs.catalog", &[("EPSG.VERSION", "1.0")]);
    let second = place();
    write_compact(second.path(), "projrs.catalog", &[("EPSG.VERSION", "2.0")]);

    let context = Context::builder()
        .search_paths(vec![first.path().to_owned(), second.path().to_owned()])
        .build();
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("1.0".to_owned())
    );
    assert_eq!(
        context.database_path().unwrap(),
        Some(first.path().join("projrs.catalog"))
    );
}

/// With `sqlite`, `proj.db` is tried before the compact file in one path.
#[cfg(feature = "sqlite")]
#[test]
fn proj_db_comes_before_the_compact_file() {
    let dir = place();
    copy_fixture("mini-proj.db", dir.path(), "proj.db");
    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);

    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("13.111".to_owned())
    );
    assert_eq!(
        context.database_path().unwrap(),
        Some(dir.path().join("proj.db"))
    );
}

/// Without `sqlite`, `proj.db` files are ignored, even damaged ones.
#[cfg(not(feature = "sqlite"))]
#[test]
fn the_minimal_build_ignores_proj_db() {
    let dir = place();
    std::fs::write(dir.path().join("proj.db"), b"this is not a database").unwrap();
    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);

    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("9.9".to_owned())
    );
}

// Upstream: test_c_api.cpp CApi.concurrent_context
// Partial: upstream creates objects on many threads; this shares one lookup.
#[test]
fn many_threads_share_the_first_lookup() {
    let dir = place();
    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();

    let (send, recv) = std::sync::mpsc::channel();
    let gate = Arc::new(Barrier::new(9));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            let (context, gate, send) = (context.clone(), Arc::clone(&gate), send.clone());
            scope.spawn(move || {
                gate.wait();
                send.send(context.rows()).unwrap();
            });
        }
        gate.wait();
    });
    drop(send);
    let found: Vec<_> = recv.iter().map(|found| found.unwrap()).collect();
    assert_eq!(found.len(), 8);
    let (first, rest) = found.split_first().unwrap();
    for other in rest {
        assert!(Arc::ptr_eq(first, other));
    }
}

// Upstream: test_c_api.cpp CApi.proj_context_clone
#[test]
fn clones_share_the_result() {
    let dir = place();
    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .use_proj4_init_rules(Some(true))
        .build();
    let clone = context.clone();
    // The clone keeps the settings, as upstream's clone keeps the init rules.
    assert_eq!(clone.settings().use_proj4_init_rules(), Some(true));
    assert!(Arc::ptr_eq(
        &context.rows().unwrap(),
        &clone.rows().unwrap()
    ));
    std::fs::remove_file(dir.path().join("projrs.catalog")).unwrap();
    assert!(Arc::ptr_eq(
        &context.rows().unwrap(),
        &clone.rows().unwrap()
    ));
}

// No file anywhere, and no embedded copy: lookups report it. With
// `embedded-db` there is always a copy; `embedded_catalog.rs` tests that.
#[cfg(not(feature = "embedded-db"))]
#[test]
fn nothing_found_is_unavailable() {
    let dir = place();
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    assert!(matches!(lookup_error(&context), Error::CatalogUnavailable));
    assert!(matches!(
        context
            .database_info("EPSG.VERSION")
            .map(|_| ())
            .unwrap_err(),
        Error::CatalogUnavailable
    ));
    assert!(matches!(
        context.database_path().map(|_| ()).unwrap_err(),
        Error::CatalogUnavailable
    ));
    assert!(matches!(
        context.database_structure().map(|_| ()).unwrap_err(),
        Error::CatalogUnavailable
    ));
}

// Upstream: test_c_api.cpp CApi.proj_context_get_database_metadata
#[test]
fn database_metadata_reports_known_keys_only() {
    let dir = place();
    write_compact(
        dir.path(),
        "projrs.catalog",
        &[("IGNF.VERSION", "3.1.0"), ("EPSG.VERSION", "13.111")],
    );
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    assert_eq!(
        context.database_info("IGNF.VERSION").unwrap(),
        Some("3.1.0".to_owned())
    );
    assert_eq!(context.database_info("FOO").unwrap(), None);
}

// The explicit path is opened as a compact catalog without `sqlite`.
#[cfg(not(feature = "sqlite"))]
#[test]
fn an_explicit_compact_path_is_used() {
    let dir = place();
    let path = write_compact(dir.path(), "custom.catalog", &[("EPSG.VERSION", "13.111")]);
    let context = Context::builder().database_path(path.clone()).build();
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("13.111".to_owned())
    );
    assert_eq!(context.database_path().unwrap(), Some(path));
}

// The explicit path is opened as `proj.db` with `sqlite`.
#[cfg(feature = "sqlite")]
#[test]
fn an_explicit_database_path_is_used() {
    let dir = place();
    let path = copy_fixture("mini-proj.db", dir.path(), "custom.db");
    let context = Context::builder().database_path(path.clone()).build();
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("13.111".to_owned())
    );
    assert_eq!(context.database_path().unwrap(), Some(path));
}

// Upstream: test_c_api.cpp CApi.proj_context_set_database_path_aux
// Partial: upstream also reads EPSG:4326 and OTHER:OTHER_4326 as CRS objects;
// this only reads metadata rows.
#[cfg(feature = "sqlite")]
#[test]
fn auxiliary_databases_join_the_main_one() {
    let dir = place();
    let main = copy_fixture("mini-proj.db", dir.path(), "main.db");
    let aux = copy_fixture("mini-aux.db", dir.path(), "aux.db");
    let context = Context::builder()
        .database_path(main)
        .auxiliary_database_paths(vec![aux])
        .build();
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("13.111".to_owned())
    );
    assert_eq!(
        context.database_info("AUX.KEY").unwrap(),
        Some("aux-yes".to_owned())
    );
}

// A missing explicit path, or a missing auxiliary database, is an error.
#[cfg(feature = "sqlite")]
#[test]
fn missing_explicit_paths_are_errors() {
    let dir = place();
    let missing = dir.path().join("no-such-file.db");
    let context = Context::builder().database_path(missing.clone()).build();
    let problem = lookup_error(&context);
    let Error::Database(DatabaseError::Open { path, .. }) = &problem else {
        panic!("expected an open error, got {problem:?}");
    };
    assert_eq!(path, &missing);

    let main = copy_fixture("mini-proj.db", dir.path(), "main.db");
    let context = Context::builder()
        .database_path(main)
        .auxiliary_database_paths(vec![missing.clone()])
        .build();
    let problem = lookup_error(&context);
    let Error::Database(DatabaseError::Open { path, .. }) = &problem else {
        panic!("expected an open error, got {problem:?}");
    };
    assert_eq!(path, &missing);
}

// A file that cannot be reached stops the search: `try_exists` reports an
// error instead of a missing file. A symbolic link loop fails for every user,
// unlike an unreadable file.
#[cfg(unix)]
#[test]
fn an_unreachable_file_stops_the_search() {
    let dir = place();
    std::os::unix::fs::symlink("loop_b", dir.path().join("loop_a")).unwrap();
    std::os::unix::fs::symlink("loop_a", dir.path().join("loop_b")).unwrap();
    #[cfg(feature = "sqlite")]
    let broken = "proj.db";
    #[cfg(not(feature = "sqlite"))]
    let broken = "projrs.catalog";
    std::os::unix::fs::symlink("loop_a", dir.path().join(broken)).unwrap();
    // A good file later does not matter: the error stops the search.
    let later = place();
    write_compact(later.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);

    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned(), later.path().to_owned()])
        .build();
    let problem = lookup_error(&context);
    let Error::Database(DatabaseError::Open { path, .. }) = &problem else {
        panic!("expected an open error, got {problem:?}");
    };
    assert_eq!(path, &dir.path().join(broken));
    assert!(
        matches!(original_cause(&problem), Some(DatabaseError::Open { .. })),
        "unexpected cause: {problem:?}"
    );
}

// A damaged file reports its original error, so a caller can tell it from an
// unsupported layout.
#[test]
fn a_damaged_file_reports_its_original_error() {
    let dir = place();
    std::fs::write(dir.path().join("projrs.catalog"), b"this is not a catalog").unwrap();
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    let problem = lookup_error(&context);
    assert!(
        matches!(
            original_cause(&problem),
            Some(DatabaseError::Damaged { .. })
        ),
        "unexpected cause: {problem:?}"
    );
}

// An unknown catalog format reports its original error, not a generic open
// failure.
#[test]
fn an_unknown_format_reports_its_original_error() {
    let dir = place();
    let mut bytes = compact_bytes(&[("EPSG.VERSION", "9.9")]);
    // The format version is the u32 at offset 8; the version check runs
    // before the checksum check.
    bytes[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    std::fs::write(dir.path().join("projrs.catalog"), bytes).unwrap();
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    let problem = lookup_error(&context);
    assert!(
        matches!(
            original_cause(&problem),
            Some(DatabaseError::UnsupportedFormat { .. })
        ),
        "unexpected cause: {problem:?}"
    );
}

// Upstream: test_c_api.cpp CApi.proj_context_get_database_structure
#[cfg(feature = "sqlite")]
#[test]
fn database_structure_lists_the_tables() {
    let dir = place();
    copy_fixture("mini-proj.db", dir.path(), "proj.db");
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    let structure = context.database_structure().unwrap();
    assert!(!structure.is_empty());
    assert!(
        structure
            .iter()
            .any(|statement| statement.contains("metadata"))
    );
}

// A compact catalog holds no SQL statements.
#[cfg(not(feature = "sqlite"))]
#[test]
fn a_compact_catalog_has_no_database_structure() {
    let dir = place();
    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .build();
    assert!(matches!(
        context.database_structure().map(|_| ()).unwrap_err(),
        Error::Database(DatabaseError::Structure { .. })
    ));
}

// With `embedded-db`, the embedded copy is used when no file is found, and it
// stays when files appear later.
#[cfg(feature = "embedded-db")]
#[test]
fn the_embedded_copy_is_used_when_no_file_exists() {
    let embedded =
        Arc::new(CompactRows::from_bytes(compact_bytes(&[("EPSG.VERSION", "0.0")])).unwrap());
    let dir = place();
    let context = Context::builder()
        .search_paths(vec![dir.path().to_owned()])
        .embedded_rows(Arc::clone(&embedded) as Arc<dyn RowSource>)
        .build();
    let first = context.rows().unwrap();
    assert!(Arc::ptr_eq(
        &first,
        &(Arc::clone(&embedded) as Arc<dyn RowSource>)
    ));
    assert_eq!(context.database_path().unwrap(), None);

    write_compact(dir.path(), "projrs.catalog", &[("EPSG.VERSION", "9.9")]);
    let second = context.rows().unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("0.0".to_owned())
    );
}

// The built context keeps the plain settings for later phases.
#[test]
fn the_builder_keeps_plain_settings() {
    let context = Context::builder()
        .search_paths(vec![PathBuf::from("/a")])
        .use_proj4_init_rules(Some(true))
        .user_writable_directory(Some(PathBuf::from("/b")))
        .build();
    assert_eq!(context.settings().search_paths(), [PathBuf::from("/a")]);
    assert_eq!(context.settings().use_proj4_init_rules(), Some(true));
    assert_eq!(
        context.settings().user_writable_directory(),
        Some(&PathBuf::from("/b"))
    );
    if cfg!(feature = "embedded-db") {
        assert_eq!(context.database_path().unwrap(), None);
    } else {
        assert!(matches!(lookup_error(&context), Error::CatalogUnavailable));
    }
}
