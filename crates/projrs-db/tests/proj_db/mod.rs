//! The real database, opened through both row sources.

#![allow(dead_code, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use projrs_db::DatabaseError;
use projrs_db::compact::CompactRows;
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::row::{IndexId, Row, RowSource, TableId, Value};
use projrs_db::sqlite::SqliteRows;
use tempfile::TempDir;

/// The database, built once for all tests.
///
/// Nextest runs each test in its own process, so a lock decides which one
/// builds. Each test program has its own file, because another program may
/// still use an older one. The build time in the name replaces old files.
pub fn database() -> &'static PathBuf {
    static DATABASE: OnceLock<PathBuf> = OnceLock::new();
    DATABASE.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("catalog");
        std::fs::create_dir_all(&directory).unwrap();
        let lock = std::fs::File::create(directory.join("lock")).unwrap();
        lock.lock().unwrap();
        let program = std::env::current_exe().unwrap();
        let compiled = program.metadata().unwrap().modified().unwrap();
        let stamp = compiled
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // Cargo adds `-` and a hash to the name of the test.
        let name = program.file_stem().unwrap().to_str().unwrap();
        let name = name.rsplit_once('-').unwrap().0;
        let path = directory.join(format!("{name}-{stamp}.db"));
        if !path.exists() {
            for entry in std::fs::read_dir(&directory).unwrap() {
                let old = entry.unwrap().path();
                let old_name = old.file_name().unwrap().to_str().unwrap();
                let owner = old_name.rsplit_once('-').map(|(owner, _)| owner);
                if owner == Some(name) {
                    std::fs::remove_file(old).unwrap();
                }
            }
            xtask::build_db::build(&path).unwrap();
        }
        path
    })
}

/// Rows of any source, so that one test can run with both.
/// Also keeps the folder of the file, if it is a temporary one.
pub struct Rows(Box<dyn RowSource>, Option<Arc<TempDir>>);

impl RowSource for Rows {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        self.0.row(table, key)
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        self.0.rows_by(index, key)
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        self.0.scan(table)
    }
}

pub fn sqlite() -> ObjectCatalog<Rows> {
    let rows = SqliteRows::open(database(), &[]).unwrap();
    ObjectCatalog::new(Rows(Box::new(rows), None))
}

pub fn compact() -> ObjectCatalog<Rows> {
    static CATALOG: OnceLock<PathBuf> = OnceLock::new();
    let path = CATALOG.get_or_init(|| {
        let path = database().with_extension("catalog");
        // The same lock as for the database: only one process writes the file.
        let lock = std::fs::File::create(path.with_file_name("lock")).unwrap();
        lock.lock().unwrap();
        if !path.exists() {
            xtask::build_db::build_catalog(database(), &path).unwrap();
        }
        path
    });
    ObjectCatalog::new(Rows(Box::new(CompactRows::open(path).unwrap()), None))
}

/// The same catalog over each row source.
pub fn catalogs() -> [ObjectCatalog<Rows>; 2] {
    [sqlite(), compact()]
}

/// Opens both sources over a copy of the database with changes in SQL.
///
/// The copy has no triggers and checks, so the SQL can add broken rows.
pub fn changed(sql: &str) -> [ObjectCatalog<Rows>; 2] {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("changed.db");
    std::fs::copy(database(), &path).unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    let triggers: Vec<String> = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys = OFF; PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    for trigger in triggers {
        let sql = format!("DROP TRIGGER \"{trigger}\"");
        connection.execute_batch(&sql).unwrap();
    }
    connection.execute_batch(sql).unwrap();
    drop(connection);
    // SQLite may open the file again, so it must outlive this function.
    open_both_in(&path, Some(Arc::new(directory)))
}

/// Opens a database file with both row sources. The compact catalog is written
/// next to it.
pub fn open_both(path: &std::path::Path) -> [ObjectCatalog<Rows>; 2] {
    open_both_in(path, None)
}

fn open_both_in(path: &std::path::Path, folder: Option<Arc<TempDir>>) -> [ObjectCatalog<Rows>; 2] {
    let compact = path.with_extension("catalog");
    xtask::build_db::build_catalog(path, &compact).unwrap();
    let sqlite = SqliteRows::open(path, &[]).unwrap();
    let compact = CompactRows::open(&compact).unwrap();
    [
        ObjectCatalog::new(Rows(Box::new(sqlite), folder.clone())),
        ObjectCatalog::new(Rows(Box::new(compact), folder)),
    ]
}
