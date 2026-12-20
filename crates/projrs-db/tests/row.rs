//! Tests for values, their order, and the list of tables.

use std::cmp::Ordering;

use projrs_db::row::{IndexId, TableId, Value};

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
