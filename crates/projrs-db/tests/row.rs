//! Tests for values, their order, and the list of tables.

#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use std::cmp::Ordering;

use projrs_db::row::{IndexId, RowSource, TableId, Value};

#[test]
fn values_sort_as_in_sqlite() {
    let ordered = [
        Value::Null,
        Value::Integer(-5),
        Value::Real(-4.5),
        Value::Integer(3),
        Value::Real(3.5),
        Value::Integer(20),
        Value::text("10"),
        Value::text("9"),
        Value::text("EPSG"),
        Value::text("a"),
        Value::text("é"),
    ];
    for (i, a) in ordered.iter().enumerate() {
        for (j, b) in ordered.iter().enumerate() {
            assert_eq!(a.compare(b), i.cmp(&j), "{a:?} {b:?}");
        }
    }
    // Not equal as `f64`, so the comparison must not convert the integer.
    let large = 9_007_199_254_740_993;
    assert_eq!(
        Value::Integer(large).compare(&Value::Real(9_007_199_254_740_992.0)),
        Ordering::Greater
    );
}

#[test]
fn the_largest_integers_are_compared_exactly() {
    let limit = 9_223_372_036_854_775_808.0;
    let compare = |integer, real| Value::Integer(integer).compare(&Value::Real(real));
    assert_eq!(compare(i64::MAX, limit), Ordering::Less);
    assert_eq!(compare(i64::MIN, -limit), Ordering::Equal);
    assert_eq!(compare(i64::MIN, -2.0 * limit), Ordering::Greater);
}

#[test]
fn tables_and_indexes_are_described() {
    assert_eq!(TableId::ProjectedCrs.name(), "projected_crs");
    assert_eq!(
        TableId::ProjectedCrs.columns()[..3],
        ["auth_name", "code", "name"]
    );
    assert_eq!(TableId::ProjectedCrs.key_columns(), ["auth_name", "code"]);
    assert_eq!(TableId::Metadata.key_columns(), ["key"]);
    assert_eq!(IndexId::UsageByObject.table(), TableId::Usage);
    assert_eq!(
        IndexId::UsageByObject.columns(),
        ["object_table_name", "object_auth_name", "object_code"]
    );
    for table in TableId::ALL {
        for column in table.key_columns() {
            assert!(table.columns().contains(column), "{table:?} {column}");
        }
        assert_eq!(TableId::from_name(table.name()), Some(*table));
    }
    for index in IndexId::ALL {
        for column in index.columns() {
            assert!(
                index.table().columns().contains(column),
                "{index:?} {column}"
            );
        }
    }
}

#[test]
fn rows_with_equal_keys_keep_database_order() {
    // `alias_name` has no key. Rows with equal index keys keep the order of
    // the database: the main database first, then each additional one, each
    // by `rowid`.
    use projrs_db::sqlite::SqliteRows;

    let directory = tempfile::tempdir().unwrap();
    let main = directory.path().join("main.db");
    let extra = directory.path().join("extra.db");
    let layout = "CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT); \
        INSERT INTO metadata VALUES('DATABASE.LAYOUT.VERSION.MAJOR', 1), \
        ('DATABASE.LAYOUT.VERSION.MINOR', 7)";
    let table = "CREATE TABLE alias_name(table_name TEXT, auth_name TEXT, \
        code INTEGER, alt_name TEXT, source TEXT)";
    let insert = "INSERT INTO alias_name VALUES('geodetic_datum', 'EPSG', 6326, ?1, 'EPSG')";
    let connection = rusqlite::Connection::open(&main).unwrap();
    connection
        .execute_batch(&format!("{layout}; {table}"))
        .unwrap();
    connection.execute(insert, ["b"]).unwrap();
    connection.execute(insert, ["a"]).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE unit_of_measure(auth_name TEXT, code INTEGER, \
            name TEXT, type TEXT, conv_factor REAL, proj_short_name TEXT, \
            deprecated INTEGER, PRIMARY KEY(auth_name, code)) WITHOUT ROWID; \
            INSERT INTO unit_of_measure VALUES('EPSG', 9002, 'b', 'length', 1.0, NULL, 0), \
            ('EPSG', 9001, 'a', 'length', 1.0, NULL, 0)",
        )
        .unwrap();
    drop(connection);
    let connection = rusqlite::Connection::open(&extra).unwrap();
    connection.execute_batch(table).unwrap();
    connection.execute(insert, ["d"]).unwrap();
    connection.execute(insert, ["c"]).unwrap();
    drop(connection);

    let rows = SqliteRows::open(&main, &[extra]).unwrap();
    let names = |rows: &[projrs_db::row::Row]| {
        rows.iter()
            .map(|row| row.value(3).clone())
            .collect::<Vec<_>>()
    };
    let expected = [
        Value::text("b"),
        Value::text("a"),
        Value::text("d"),
        Value::text("c"),
    ];
    assert_eq!(names(&rows.scan(TableId::AliasName).unwrap()), expected);
    let key = [
        Value::text("geodetic_datum"),
        Value::text("EPSG"),
        Value::Integer(6326),
    ];
    assert_eq!(
        names(&rows.rows_by(IndexId::AliasByObject, &key).unwrap()),
        expected
    );
    // Rows with unique keys come back in ascending key order.
    let units = rows.scan(TableId::UnitOfMeasure).unwrap();
    assert_eq!(units.len(), 2);
    assert_eq!(units[0].value(1), &Value::Integer(9001));
    assert_eq!(units[1].value(1), &Value::Integer(9002));
}
