//! Tests for building `proj.db` and reading its rows.

#![allow(clippy::unwrap_used)]

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

use projrs_db::DatabaseError;
use projrs_db::compact::CompactRows;
use projrs_db::row::{IndexId, Row, RowSource, TableId, Value};
use projrs_db::sqlite::SqliteRows;
use xtask::build_db;

/// The database, built once for all tests.
///
/// nextest runs each test in its own process, so a file lock decides which one
/// builds. The name contains the time at which this program was compiled, so a
/// change to the build code gives a new database.
fn database() -> &'static PathBuf {
    static DATABASE: OnceLock<PathBuf> = OnceLock::new();
    DATABASE.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("build-db");
        std::fs::create_dir_all(&directory).unwrap();
        let lock = std::fs::File::create(directory.join("lock")).unwrap();
        lock.lock().unwrap();
        let program = std::env::current_exe().unwrap();
        let compiled = program.metadata().unwrap().modified().unwrap();
        let compiled = compiled.duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = directory.join(format!("proj-{compiled}.db"));
        if !path.exists() {
            for entry in std::fs::read_dir(&directory).unwrap() {
                let old = entry.unwrap().path();
                if old.extension().is_some_and(|extension| extension == "db") {
                    std::fs::remove_file(old).unwrap();
                }
            }
            build_db::build(&path).unwrap();
        }
        path
    })
}

fn rows() -> SqliteRows {
    SqliteRows::open(database(), &[]).unwrap()
}

fn compare_by(table: TableId, columns: &[&str], a: &Row, b: &Row) -> Ordering {
    columns
        .iter()
        .map(|column| {
            let position = table
                .columns()
                .iter()
                .position(|name| name == column)
                .unwrap();
            a.value(position).compare(b.value(position))
        })
        .find(|order| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

#[test]
fn sql_matches_the_upstream_checksum() {
    assert_eq!(
        build_db::sql_md5().unwrap(),
        "1e4f124f4feb448575779d36fd998800"
    );
}

#[test]
fn all_tables_can_be_read_in_key_order() {
    let source = rows();
    let mut total = 0;
    for &table in TableId::ALL {
        let rows = source.scan(table).unwrap();
        total += rows.len();
        assert!(
            rows.iter().all(|row| row.len() == table.columns().len()),
            "{table:?}"
        );
        let keys = table.key_columns();
        for pair in rows.windows(2) {
            let order = compare_by(table, keys, &pair[0], &pair[1])
                .then_with(|| compare_by(table, table.columns(), &pair[0], &pair[1]));
            assert_ne!(order, Ordering::Greater, "{table:?} {pair:?}");
        }
    }
    assert!(total > 50_000, "{total}");
}

#[test]
fn single_rows_are_found_by_key() {
    let source = rows();
    let key = |code: Value| [Value::text("EPSG"), code];
    let row = source
        .row(TableId::GeodeticCrs, &key(Value::Integer(4326)))
        .unwrap()
        .unwrap();
    assert_eq!(row.value(2), &Value::text("WGS 84"));
    // A code column stores numbers as integers, so the text form finds nothing.
    assert_eq!(
        source
            .row(TableId::GeodeticCrs, &key(Value::text("4326")))
            .unwrap(),
        None
    );
    assert_eq!(
        source
            .row(TableId::GeodeticCrs, &key(Value::Integer(1)))
            .unwrap(),
        None
    );
    let wrong_length = source.row(TableId::GeodeticCrs, &[Value::text("EPSG")]);
    assert!(matches!(
        wrong_length,
        Err(DatabaseError::InvalidKey { .. })
    ));
}

#[test]
fn indexes_agree_with_a_full_scan() {
    let source = rows();
    for &index in IndexId::ALL {
        let table = index.table();
        let all = source.scan(table).unwrap();
        let positions: Vec<_> = index
            .columns()
            .iter()
            .map(|column| {
                table
                    .columns()
                    .iter()
                    .position(|name| name == column)
                    .unwrap()
            })
            .collect();
        // Every 97th row is enough, and keeps the test fast.
        for sample in all.iter().step_by(97) {
            let key: Vec<_> = positions.iter().map(|&p| sample.value(p).clone()).collect();
            if key.iter().any(|value| matches!(value, Value::Null)) {
                continue;
            }
            let expected: Vec<_> = all
                .iter()
                .filter(|row| positions.iter().zip(&key).all(|(&p, k)| row.value(p) == k))
                .cloned()
                .collect();
            assert_eq!(
                source.rows_by(index, &key).unwrap(),
                expected,
                "{index:?} {key:?}"
            );
        }
    }
}

#[test]
fn unusable_files_are_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing.db");
    assert!(matches!(
        SqliteRows::open(&missing, &[]),
        Err(DatabaseError::Open { .. })
    ));
    assert!(!missing.exists(), "opening must not create a file");

    let text = directory.path().join("text.db");
    std::fs::write(
        &text,
        "this is not a database, but long enough to be read as one",
    )
    .unwrap();
    assert!(SqliteRows::open(&text, &[]).is_err());

    let old = directory.path().join("old.db");
    std::fs::copy(database(), &old).unwrap();
    let connection = rusqlite::Connection::open(&old).unwrap();
    connection
        .execute(
            "UPDATE metadata SET value = 6 WHERE key = 'DATABASE.LAYOUT.VERSION.MINOR'",
            [],
        )
        .unwrap();
    drop(connection);
    assert!(matches!(
        SqliteRows::open(&old, &[]),
        Err(DatabaseError::UnsupportedLayout { .. })
    ));
}

/// Creates a database with the same tables and only the given rows.
fn small_database(directory: &Path, sql: &str) -> PathBuf {
    let path = directory.join("small.db");
    let connection = rusqlite::Connection::open(&path).unwrap();
    let structure = rows().structure().unwrap().join("\n");
    connection.execute_batch(&(structure + sql)).unwrap();
    path
}

const PACE: &str =
    "INSERT INTO unit_of_measure VALUES ('MINE', 'PACE', 'pace', 'length', 0.75, NULL, 0);";

#[test]
fn rows_of_additional_databases_are_included() {
    let directory = tempfile::tempdir().unwrap();
    let sql = format!(
        "{PACE}
         DROP TRIGGER conversion_method_insert_trigger;
         INSERT INTO unit_of_measure VALUES ('EPSG', 9001, 'other', 'length', 2, NULL, 0);
         INSERT INTO conversion_method VALUES ('EPSG', 9807, 'Transverse Mercator');
         INSERT INTO conversion_method VALUES ('MINE', 1, 'My method');
         ATTACH '{}' AS whole;
         INSERT INTO unit_of_measure SELECT * FROM whole.unit_of_measure
             WHERE auth_name = 'EPSG' AND code = 9002;",
        database().display()
    );
    let extra = small_database(directory.path(), &sql);
    let combined = SqliteRows::open(database(), &[extra]).unwrap();
    let unit = |source: &SqliteRows, name: &str, code| {
        let key = [Value::text(name), code];
        source.row(TableId::UnitOfMeasure, &key).unwrap().unwrap()
    };
    assert_eq!(
        unit(&combined, "MINE", Value::text("PACE")).value(4),
        &Value::Real(0.75)
    );
    // The main database comes first.
    let metre = unit(&rows(), "EPSG", Value::Integer(9001));
    assert_eq!(unit(&combined, "EPSG", Value::Integer(9001)), metre);
    // Only repeated methods are removed, as in upstream. The foot stays twice.
    let added = |table| combined.scan(table).unwrap().len() - rows().scan(table).unwrap().len();
    assert_eq!(added(TableId::UnitOfMeasure), 3);
    assert_eq!(added(TableId::ConversionMethod), 1);
}

#[test]
fn main_databases_need_a_supported_layout() {
    let update = |part: &str, value: u32| {
        format!("UPDATE metadata SET value = {value} WHERE key = 'DATABASE.LAYOUT.VERSION.{part}';")
    };
    let open = |sql: &str| {
        let directory = tempfile::tempdir().unwrap();
        SqliteRows::open(&small_database(directory.path(), sql), &[]).map(|_| ())
    };
    assert!(open("").is_ok());
    assert!(open(&update("MINOR", 8)).is_ok());
    for sql in [update("MINOR", 6), update("MAJOR", 2), update("MAJOR", 0)] {
        let result = open(&sql);
        assert!(
            matches!(result, Err(DatabaseError::UnsupportedLayout { .. })),
            "{sql}"
        );
    }
    let result = open("DELETE FROM metadata WHERE key LIKE '%MINOR';");
    assert!(matches!(result, Err(DatabaseError::MissingLayout { .. })));
}

#[test]
fn additional_databases_may_be_incomplete() {
    let open = |sql: &str| {
        let directory = tempfile::tempdir().unwrap();
        let extra = small_database(directory.path(), sql);
        let source = SqliteRows::open(database(), &[extra])?;
        source.scan(TableId::UnitOfMeasure).map(|units| units.len())
    };
    let expected = rows().scan(TableId::UnitOfMeasure).unwrap().len() + 1;
    assert_eq!(
        open(&format!("{PACE} DELETE FROM metadata;")).unwrap(),
        expected
    );
    assert_eq!(
        open(&format!("{PACE} DROP TABLE metadata;")).unwrap(),
        expected
    );
    assert_eq!(open("DROP TABLE unit_of_measure;").unwrap(), expected - 1);
    // A layout version must be the one of the main database.
    for minor in [6, 8] {
        let sql = format!("UPDATE metadata SET value = {minor} WHERE key LIKE '%MINOR';");
        assert!(matches!(
            open(&sql),
            Err(DatabaseError::UnsupportedLayout { .. })
        ));
    }
}

#[test]
fn additional_databases_follow_a_newer_main_database() {
    let directories = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let newer = "UPDATE metadata SET value = 8 WHERE key LIKE '%MINOR';";
    let [main, newer_extra] =
        [&directories[0], &directories[1]].map(|directory| small_database(directory.path(), newer));
    assert!(SqliteRows::open(&main, &[newer_extra]).is_ok());
    let result = SqliteRows::open(&main, &[database().to_owned()]);
    assert!(matches!(
        result,
        Err(DatabaseError::UnsupportedLayout { minor: 7, .. })
    ));
}

#[test]
fn the_version_of_proj_is_filled_in() {
    let row = rows()
        .row(TableId::Metadata, &[Value::text("PROJ.VERSION")])
        .unwrap()
        .unwrap();
    assert_eq!(row.value(1), &Value::text("9.10.0"));
}

#[test]
fn a_failed_build_leaves_nothing_behind() {
    let directory = tempfile::tempdir().unwrap();
    // A directory with content cannot be replaced by a file.
    let output = directory.path().join("output");
    std::fs::create_dir_all(output.join("content")).unwrap();
    assert!(build_db::build(&output).is_err());
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn file_lists_follow_the_conditions() {
    let files = build_db::sql_files(
        "set(SQL_DIR \"x\")
         set(CHECKS \"${SQL_DIR}/check.sql\") # comment (with) brackets
         set(SQL_FILES \"${SQL_DIR}/a.sql\")
         if (PROJ_DB_EXTRA_VALIDATION)
           list(APPEND SQL_FILES ${CHECKS})
         else()
           list(APPEND SQL_FILES \"${SQL_DIR}/b.sql\")
         endif()
         if (NOT PROJ_DB_EXTRA_VALIDATION)
           list(APPEND SQL_FILES ${CHECKS})
         endif()",
    );
    assert_eq!(files.unwrap(), ["a.sql", "b.sql", "check.sql"]);
    assert!(build_db::sql_files("foreach(A)").is_err());
    assert!(build_db::sql_files("set(SQL_FILES ${UNKNOWN})").is_err());
}

#[test]
fn indexes_accept_a_part_of_the_key() {
    let source = rows();
    let epsg = || Value::text("EPSG");
    let index = IndexId::HelmertByCrs;
    let from_source = source
        .rows_by(index, &[epsg(), Value::Integer(4267)])
        .unwrap();
    let key = [epsg(), Value::Integer(4267), epsg(), Value::Integer(4326)];
    let both = source.rows_by(index, &key).unwrap();
    assert!(!both.is_empty() && both.len() < from_source.len());
    assert!(both.iter().all(|row| from_source.contains(row)));
    for wrong_length in [&[][..], &[(); 5].map(|()| epsg())] {
        let result = source.rows_by(index, wrong_length);
        assert!(matches!(result, Err(DatabaseError::InvalidKey { .. })));
    }
}

#[test]
fn both_files_give_the_same_rows() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("projrs.catalog");
    build_db::build_catalog(database(), &path).unwrap();
    let (sqlite, compact) = (rows(), CompactRows::open(&path).unwrap());
    let md5: String = compact
        .sql_md5()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(md5, build_db::sql_md5().unwrap());

    // Different keys of about `count` rows. Many rows can share one key.
    let keys = |table: TableId, columns: &[&str], rows: &[Row], count: usize| {
        let position = |name| table.columns().iter().position(|column| *column == name);
        let mut keys: Vec<Vec<Value>> = Vec::new();
        for row in rows.iter().step_by(rows.len() / count + 1) {
            let values = columns
                .iter()
                .map(|column| row.value(position(*column).unwrap()).clone());
            let key = values.collect();
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    };
    for &table in TableId::ALL {
        let expected = sqlite.scan(table).unwrap();
        assert!(compact.scan(table).unwrap() == expected, "{table:?}");
        if !table.key_columns().is_empty() {
            for key in keys(table, table.key_columns(), &expected, 500) {
                let found = compact.row(table, &key).unwrap();
                assert_eq!(found, sqlite.row(table, &key).unwrap(), "{table:?}");
                assert!(found.is_some());
            }
        }
        for &index in IndexId::ALL.iter().filter(|index| index.table() == table) {
            // A short key can find most of the table, so few are tried.
            for length in 1..=index.columns().len() {
                let is_full = length == index.columns().len();
                let count = if is_full { 200 } else { 2 };
                for key in keys(table, &index.columns()[..length], &expected, count) {
                    assert!(
                        compact.rows_by(index, &key).unwrap()
                            == sqlite.rows_by(index, &key).unwrap(),
                        "{index:?} {key:?}"
                    );
                }
            }
        }
    }
}
