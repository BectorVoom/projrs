//! Tests for insert statement generation.
//!
//! The model replay follows `docs/design/quint/insert_session.qnt`. The
//! upstream blocks port `TEST(factory, objectInsertion)` in
//! `PROJ/test/unit/test_factory.cpp` and `TEST_F(CApi,
//! proj_get_insert_statements)` in `PROJ/test/unit/test_c_api.cpp`, comparing
//! the exact SQL texts.

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use std::sync::Arc;

use projrs_core::crs::{
    BoundCrs, CompoundCrs, Crs, DatumRef, GeodeticCrs, ProjectedCrs, VerticalCrs,
};
use projrs_core::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, GeodeticDatum, PrimeMeridian, VerticalDatum,
};
use projrs_core::metadata::{Extent, GeographicBoundingBox, Identifier, PositionalAccuracy};
use projrs_core::object::{Criterion, ObjectDomain, ObjectProperties};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_db::insert::{
    InsertObject, InsertSession, ObjectKind, SqlArg, find_free_code, format_number,
    format_statement, get_insert_statements_for, get_insert_statements_for_compound_crs,
    get_insert_statements_for_crs, get_insert_statements_for_datum,
    get_insert_statements_for_datum_ensemble, get_insert_statements_for_geodetic_datum,
    get_insert_statements_for_vertical_datum, identify_or_insert_unit, identify_or_insert_usages,
    suggests_code_for,
};
use projrs_db::row::{Row, RowSource, TableId, Value};

/// The authorities that upstream allows when the caller passes none.
fn default_allowed() -> Vec<String> {
    vec!["EPSG".to_owned(), "PROJ".to_owned()]
}

#[derive(Default)]
struct MemSource {
    rows: Vec<(TableId, Row)>,
}

impl MemSource {
    fn push(&mut self, table: TableId, row: Row) {
        self.rows.push((table, row));
    }
}

impl RowSource for MemSource {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, projrs_db::DatabaseError> {
        let wanted = table.key_columns().len();
        if key.len() != wanted {
            return Err(projrs_db::DatabaseError::InvalidKey {
                table,
                expected: wanted,
                found: key.len(),
            });
        }
        let key_cols = table.key_columns();
        Ok(self
            .rows
            .iter()
            .filter(|(t, _)| *t == table)
            .map(|(_, row)| row.clone())
            .find(|row| {
                key_cols.iter().zip(key).all(|(name, wanted)| {
                    let col = table.columns().iter().position(|c| c == name).unwrap();
                    row.value(col).compare(wanted).is_eq()
                })
            }))
    }

    fn rows_by(
        &self,
        index: projrs_db::row::IndexId,
        key: &[Value],
    ) -> Result<Vec<Row>, projrs_db::DatabaseError> {
        let wanted = index.columns().len();
        if key.len() > wanted {
            return Err(projrs_db::DatabaseError::InvalidKey {
                table: index.table(),
                expected: wanted,
                found: key.len(),
            });
        }
        let cols = index.columns();
        Ok(self
            .rows
            .iter()
            .filter(|(t, _)| *t == index.table())
            .map(|(_, row)| row.clone())
            .filter(|row| {
                cols.iter().zip(key).all(|(name, wanted)| {
                    let col = index
                        .table()
                        .columns()
                        .iter()
                        .position(|c| c == name)
                        .unwrap();
                    row.value(col).compare(wanted).is_eq()
                })
            })
            .collect())
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, projrs_db::DatabaseError> {
        Ok(self
            .rows
            .iter()
            .filter(|(t, _)| *t == table)
            .map(|(_, row)| row.clone())
            .collect())
    }
}

fn domain(scope: Option<&str>, bbox: Option<(f64, f64, f64, f64)>) -> ObjectDomain {
    let extent = bbox.map(|(s, n, w, e)| {
        Extent::new(
            None,
            vec![GeographicBoundingBox::new(w, s, e, n).unwrap()],
            Vec::new(),
            Vec::new(),
        )
    });
    ObjectDomain::new(scope.map(str::to_owned), extent)
}

#[test]
fn quoting_matches_upstream_percent_q_and_q() {
    assert_eq!(projrs_db::insert::quote_q("O'Reilly"), "O''Reilly");
    assert_eq!(
        projrs_db::insert::quote_q_or_null(Some("O'Reilly")),
        "'O''Reilly'"
    );
    assert_eq!(projrs_db::insert::quote_q_or_null(None), "NULL");
}

#[test]
fn format_statement_formats_like_upstream() {
    let sql = format_statement(
        "INSERT INTO t VALUES('%q',%Q,%f,%d);",
        &[
            SqlArg::Text("a'b"),
            SqlArg::OptionalText(None),
            SqlArg::Float(1.5),
            SqlArg::Int(7),
        ],
    )
    .unwrap();
    assert_eq!(sql, "INSERT INTO t VALUES('a''b',NULL,1.5,7);");
}

#[test]
fn format_number_uses_upstream_style() {
    assert_eq!(format_number(2023.0), "2023");
    assert_eq!(format_number(1.5), "1.5");
}

#[test]
fn find_free_code_uses_suffixes() {
    let mut source = MemSource::default();
    source.push(
        TableId::UnitOfMeasure,
        Row::from_iter([Value::text("HOBU"), Value::text("MY_UNIT")]),
    );
    source.push(
        TableId::UnitOfMeasure,
        Row::from_iter([Value::text("HOBU"), Value::text("MY_UNIT_2")]),
    );
    let code = find_free_code(&source, TableId::UnitOfMeasure, "HOBU", "MY_UNIT").unwrap();
    assert_eq!(code, "MY_UNIT_3");
}

// The code column has INTEGER affinity: numeric codes are integers and
// `MAX(code)` compares them as numbers. Text codes with letters are left out.
#[test]
fn suggested_numeric_code_follows_the_largest_number() {
    let mut source = MemSource::default();
    for code in [9, 10] {
        source.push(
            TableId::PrimeMeridian,
            Row::from_iter([Value::text("HOBU"), Value::Integer(code)]),
        );
    }
    source.push(
        TableId::PrimeMeridian,
        Row::from_iter([Value::text("HOBU"), Value::text("PM_X")]),
    );
    let code = suggests_code_for(&source, ObjectKind::PrimeMeridian, "x", "HOBU", true).unwrap();
    assert_eq!(code, "11");
}

// The bounds become numbers, and SQL puts text after all numbers, so a text
// code without letters, such as `12-3`, never counts.
#[test]
fn suggested_numeric_code_skips_text_codes() {
    let mut source = MemSource::default();
    source.push(
        TableId::PrimeMeridian,
        Row::from_iter([Value::text("HOBU"), Value::Integer(500)]),
    );
    source.push(
        TableId::PrimeMeridian,
        Row::from_iter([Value::text("HOBU"), Value::text("12-3")]),
    );
    let code = suggests_code_for(&source, ObjectKind::PrimeMeridian, "x", "HOBU", true).unwrap();
    assert_eq!(code, "501");
}

#[test]
fn session_rows_overlay_base_rows() {
    let mut base = MemSource::default();
    base.push(
        TableId::Scope,
        Row::from_iter([
            Value::text("EPSG"),
            Value::text("1"),
            Value::text("base"),
            Value::Integer(0),
        ]),
    );
    let mut session = InsertSession::new(&base);
    session.push_row(
        TableId::Scope,
        Row::from_iter([
            Value::text("HOBU"),
            Value::text("2"),
            Value::text("new"),
            Value::Integer(0),
        ]),
    );
    // New row is visible.
    assert!(
        session
            .row(TableId::Scope, &[Value::text("HOBU"), Value::text("2")])
            .unwrap()
            .is_some()
    );
    // Base row remains visible.
    assert!(
        session
            .row(TableId::Scope, &[Value::text("EPSG"), Value::text("1")])
            .unwrap()
            .is_some()
    );
}

#[test]
fn base_rows_win_over_session_rows_for_same_key() {
    let mut base = MemSource::default();
    base.push(
        TableId::Scope,
        Row::from_iter([
            Value::text("EPSG"),
            Value::text("1"),
            Value::text("base"),
            Value::Integer(0),
        ]),
    );
    let mut session = InsertSession::new(&base);
    session.push_row(
        TableId::Scope,
        Row::from_iter([
            Value::text("EPSG"),
            Value::text("1"),
            Value::text("session"),
            Value::Integer(0),
        ]),
    );
    let row = session
        .row(TableId::Scope, &[Value::text("EPSG"), Value::text("1")])
        .unwrap()
        .unwrap();
    assert_eq!(row.value(2), &Value::text("base"));
}

#[test]
fn usage_code_grows_per_domain_like_upstream() {
    let base = MemSource::default();
    let mut session = InsertSession::new(&base);
    let domains = vec![
        domain(Some("scope one"), Some((1.0, 2.0, 3.0, 4.0))),
        domain(Some("scope two"), Some((5.0, 6.0, 7.0, 8.0))),
    ];
    let sql =
        identify_or_insert_usages(&mut session, "HOBU", "CODE", "geodetic_crs", &[], &domains)
            .unwrap();
    // Upstream mutates usageCode in the loop: first gets "_1", second appends "_2"
    // resulting in "..._CODE_1" and "..._CODE_1_2".
    assert!(
        sql.iter()
            .any(|s| s.contains("'USAGE_GEODETIC_CRS_CODE_1',"))
    );
    assert!(
        sql.iter()
            .any(|s| s.contains("'USAGE_GEODETIC_CRS_CODE_1_2',"))
    );
}

// Model run: sharedParentsAreWrittenOnceTest
#[test]
fn model_shared_parents_are_written_once() {
    // This is the replay of insert_session.qnt sharedParentsAreWrittenOnceTest.
    // We model the abstract objects as code assignments.
    #[derive(Clone)]
    struct S {
        known: std::collections::BTreeSet<&'static str>,
        statements: Vec<(&'static str, i64)>,
    }
    fn parent(o: &'static str) -> &'static str {
        match o {
            "ellipsoid" => "",
            "datum" => "ellipsoid",
            "geographic" => "datum",
            "projected" => "geographic",
            _ => "",
        }
    }
    fn chain(object: &'static str) -> Vec<&'static str> {
        let mut next = object;
        let mut out = Vec::new();
        for _ in 0..4 {
            if next.is_empty() {
                break;
            }
            out.push(next);
            next = parent(next);
        }
        out.reverse();
        out
    }
    fn free_code(written: &[(&'static str, i64)]) -> i64 {
        let mut used = std::collections::BTreeSet::from([2i64, 3]);
        for (_, c) in written {
            used.insert(*c);
        }
        for c in 1..=8 {
            if !used.contains(&c) {
                return c;
            }
        }
        0
    }
    fn write(
        mut written: Vec<(&'static str, i64)>,
        object: &'static str,
        have: &std::collections::BTreeSet<&'static str>,
    ) -> Vec<(&'static str, i64)> {
        for part in chain(object) {
            if have.contains(part) || written.iter().any(|(o, _)| *o == part) {
                continue;
            }
            let code = free_code(&written);
            written.push((part, code));
        }
        written
    }

    let mut state = S {
        known: std::collections::BTreeSet::new(),
        statements: Vec::new(),
    };
    // init: known has ellipsoid
    state.known.insert("ellipsoid");
    state.statements = write(state.statements, "geographic", &state.known);
    assert_eq!(state.statements, vec![("datum", 1), ("geographic", 4)]);
    state.statements = write(state.statements, "projected", &state.known);
    assert_eq!(state.statements.len(), 3);
    assert_eq!(state.statements[2], ("projected", 5));
}

#[test]
fn quoted_names_keep_their_quotes() {
    // A quote in a name is doubled in SQL but kept as is in the row.
    let base = MemSource::default();
    let mut session = InsertSession::new(&base);
    // Upstream builds the unit code from the name by replacing only spaces,
    // so the quote stays in the code and is doubled in the SQL text.
    let unit = UnitOfMeasure::new("d'Artagnan", 2.0, projrs_core::unit::UnitKind::Linear);
    let (auth, code, sql) = identify_or_insert_unit(&mut session, &unit, "HOBU").unwrap();
    assert_eq!(auth, "HOBU");
    assert_eq!(code, "D'ARTAGNAN");
    assert_eq!(
        sql,
        vec!["INSERT INTO unit_of_measure VALUES('HOBU','D''ARTAGNAN','d''Artagnan','length',2,NULL,0);".to_owned()]
    );
    let rows: Vec<_> = session.rows().to_vec();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].row.value(2), &Value::text("d'Artagnan"));
}

#[test]
fn quoted_text_round_trip_property() {
    // Reading a quoted text returns the original, as in
    // docs/design/lean/Projrs/Quoting.lean: doubling quotes is undone by
    // halving them.
    fn unquote(doubled: &str) -> String {
        doubled.replace("''", "'")
    }
    proptest::proptest!(|(text in ".*")| {
        let quoted = projrs_db::insert::quote_q(&text);
        proptest::prop_assert_eq!(unquote(&quoted), text);
    });
}

/// A code as the database stores it: numbers are integers, the rest is text.
fn code_value(code: &str) -> Value {
    code.parse::<i64>()
        .map_or_else(|_| Value::text(code), Value::Integer)
}

/// Rows for WGS 84's ellipsoid and Greenwich: units, a body, and the two rows.
fn base_with_wgs84_ellipsoid_pm() -> MemSource {
    let mut base = MemSource::default();
    for (auth, code, name, kind, factor) in [
        ("EPSG", "9001", "metre", "length", 1.0),
        ("EPSG", "9102", "degree", "angle", 0.017_453_292_519_943_295),
    ] {
        base.push(
            TableId::UnitOfMeasure,
            Row::from_iter([
                Value::text(auth),
                code_value(code),
                Value::text(name),
                Value::text(kind),
                Value::Real(factor),
                Value::Null,
                Value::Integer(0),
            ]),
        );
    }
    base.push(
        TableId::CelestialBody,
        Row::from_iter([
            Value::text("PROJ"),
            Value::text("EARTH"),
            Value::text("Earth"),
            Value::Real(6378137.0),
        ]),
    );
    base.push(
        TableId::Ellipsoid,
        Row::from_iter([
            Value::text("EPSG"),
            code_value("7030"),
            Value::text("WGS 84"),
            Value::Null,
            Value::text("PROJ"),
            Value::text("EARTH"),
            Value::Real(6378137.0),
            Value::text("EPSG"),
            code_value("9001"),
            Value::Real(298.257223563),
            Value::Null,
            Value::Integer(0),
        ]),
    );
    base.push(
        TableId::PrimeMeridian,
        Row::from_iter([
            Value::text("EPSG"),
            code_value("8901"),
            Value::text("Greenwich"),
            Value::Real(0.0),
            Value::text("EPSG"),
            code_value("9102"),
            Value::Integer(0),
        ]),
    );
    base
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown datum, numeric code. The datum block is sql[0].
#[test]
fn insert_geodetic_datum_numeric_code_sql() {
    let base = base_with_wgs84_ellipsoid_pm();
    let mut session = InsertSession::new(&base);
    let datum = GeodeticDatum::new(
        ObjectProperties::new("my datum"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    )
    .with_anchor("my anchor")
    .with_anchor_epoch(Measure::new(2023.0, UnitOfMeasure::YEAR));

    let sql = get_insert_statements_for_geodetic_datum(
        &mut session,
        &datum,
        "HOBU",
        "1",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(
        sql,
        vec![
            "INSERT INTO geodetic_datum VALUES('HOBU','1','my datum','','EPSG','7030','EPSG','8901',NULL,NULL,NULL,'my anchor',2023.000,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_DATUM_1','geodetic_datum','HOBU','1','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
        ]
    );
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown datum, alpha code. The datum block is sql[0].
#[test]
fn insert_geodetic_datum_alpha_code_sql() {
    let base = base_with_wgs84_ellipsoid_pm();
    let mut session = InsertSession::new(&base);
    let datum = GeodeticDatum::new(
        ObjectProperties::new("my datum"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    );

    let sql = get_insert_statements_for_geodetic_datum(
        &mut session,
        &datum,
        "HOBU",
        "GEODETIC_DATUM_MY_EPSG_4326",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(
        sql,
        vec![
            "INSERT INTO geodetic_datum VALUES('HOBU','GEODETIC_DATUM_MY_EPSG_4326','my datum','','EPSG','7030','EPSG','8901',NULL,NULL,NULL,NULL,NULL,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_DATUM_MY_EPSG_4326','geodetic_datum','HOBU','GEODETIC_DATUM_MY_EPSG_4326','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
        ]
    );
}

// Upstream: test_factory.cpp factory.objectInsertion, vertical CRS with
// unknown vertical datum, alpha code. The datum block is sql[0].
#[test]
fn insert_vertical_datum_alpha_code_sql() {
    let base = MemSource::default();
    let mut session = InsertSession::new(&base);
    let datum = VerticalDatum::new(ObjectProperties::new("my datum")).with_anchor("my anchor");

    let sql = get_insert_statements_for_vertical_datum(
        &mut session,
        &datum,
        "HOBU",
        "VERTICAL_DATUM_XXXX",
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(
        sql,
        vec![
            "INSERT INTO vertical_datum VALUES('HOBU','VERTICAL_DATUM_XXXX','my datum','',NULL,NULL,NULL,'my anchor',NULL,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_VERTICAL_DATUM_XXXX','vertical_datum','HOBU','VERTICAL_DATUM_XXXX','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
        ]
    );
}

// Upstream: test_factory.cpp factory.objectInsertion, same with ANCHOR_EPOCH.
#[test]
fn insert_vertical_datum_anchor_epoch_sql() {
    let base = MemSource::default();
    let mut session = InsertSession::new(&base);
    let datum = VerticalDatum::new(ObjectProperties::new("my datum"))
        .with_anchor("my anchor")
        .with_anchor_epoch(Measure::new(2023.0, UnitOfMeasure::YEAR));

    let sql = get_insert_statements_for_vertical_datum(
        &mut session,
        &datum,
        "HOBU",
        "VERTICAL_DATUM_YYYY",
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(
        sql,
        vec![
            "INSERT INTO vertical_datum VALUES('HOBU','VERTICAL_DATUM_YYYY','my datum','',NULL,NULL,NULL,'my anchor',2023.000,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_VERTICAL_DATUM_YYYY','vertical_datum','HOBU','VERTICAL_DATUM_YYYY','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
        ]
    );
}

fn member_datum(name: &str) -> GeodeticDatum {
    GeodeticDatum::new(
        ObjectProperties::new(name),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    )
}

fn geodetic_ensemble(name: &str, accuracy: &str) -> DatumEnsemble {
    DatumEnsemble::new(
        ObjectProperties::new(name),
        vec![
            Datum::Geodetic(member_datum("member one")),
            Datum::Geodetic(member_datum("member two")),
        ],
        PositionalAccuracy::new(accuracy),
    )
    .unwrap()
}

// A geodetic ensemble goes through the session: the members are new, and the
// ellipsoid and prime meridian of the row come from the first member read
// back from the rows.
#[test]
fn insert_geodetic_datum_ensemble_sql() {
    let base = base_with_wgs84_ellipsoid_pm();
    let mut session = InsertSession::new(&base);
    let ensemble = geodetic_ensemble("my ensemble", "0.5");

    let sql = get_insert_statements_for_datum_ensemble(
        &mut session,
        &ensemble,
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(
        sql,
        vec![
            "INSERT INTO geodetic_datum VALUES('HOBU','MEMBER_1_OF_XXXX','member one','','EPSG','7030','EPSG','8901',NULL,NULL,NULL,NULL,NULL,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_DATUM_MEMBER_1_OF_XXXX','geodetic_datum','HOBU','MEMBER_1_OF_XXXX','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
            "INSERT INTO geodetic_datum VALUES('HOBU','MEMBER_2_OF_XXXX','member two','','EPSG','7030','EPSG','8901',NULL,NULL,NULL,NULL,NULL,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_DATUM_MEMBER_2_OF_XXXX','geodetic_datum','HOBU','MEMBER_2_OF_XXXX','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
            "INSERT INTO geodetic_datum VALUES('HOBU','XXXX','my ensemble','','EPSG','7030','EPSG','8901',NULL,NULL,0.5,NULL,NULL,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_DATUM_XXXX','geodetic_datum','HOBU','XXXX','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
            "INSERT INTO geodetic_datum_ensemble_member VALUES('HOBU','XXXX','HOBU','MEMBER_1_OF_XXXX',1);".to_owned(),
            "INSERT INTO geodetic_datum_ensemble_member VALUES('HOBU','XXXX','HOBU','MEMBER_2_OF_XXXX',2);".to_owned(),
        ]
    );
}

#[test]
fn insert_datum_ensemble_bad_accuracy_is_an_error() {
    let base = base_with_wgs84_ellipsoid_pm();
    let mut session = InsertSession::new(&base);
    let ensemble = geodetic_ensemble("my ensemble", "not a number");

    let error = get_insert_statements_for_datum_ensemble(
        &mut session,
        &ensemble,
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap_err();
    assert!(matches!(error, projrs_db::DatabaseError::Invalid { .. }));
}

/// A copy of the database with insert statements run on it, so the new
/// objects can be read back with the object builder.
fn run_on_copy(
    statements: &[String],
) -> (
    tempfile::TempDir,
    projrs_db::object_builder::ObjectCatalog<projrs_db::sqlite::SqliteRows>,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("insert.db");
    std::fs::copy(proj_db::database(), &path).unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(&statements.join("\n"))
        .unwrap();
    let rows = projrs_db::sqlite::SqliteRows::open(&path, &[]).unwrap();
    let catalog = projrs_db::object_builder::ObjectCatalog::new(rows);
    (dir, catalog)
}

fn datum_ref_of(crs: &GeodeticCrs) -> DatumRef<GeodeticDatum> {
    match crs.datum() {
        DatumRef::Datum(datum) => DatumRef::Datum(Arc::clone(datum)),
        DatumRef::Ensemble(ensemble) => DatumRef::Ensemble(Arc::clone(ensemble)),
    }
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS.
#[test]
fn insert_geographic_2d_crs_sql() {
    let catalog = proj_db::sqlite();
    let base = catalog.geographic_crs("EPSG", "4326").unwrap();
    let crs = GeodeticCrs::new(
        ObjectProperties::new("my EPSG:4326"),
        datum_ref_of(&base),
        base.coordinate_system().clone(),
    )
    .unwrap();

    let mut session = InsertSession::new(catalog.rows());
    assert_eq!(
        suggests_code_for(
            &session,
            ObjectKind::GeodeticCrs,
            "my EPSG:4326",
            "HOBU",
            true
        )
        .unwrap(),
        "1"
    );
    assert_eq!(
        suggests_code_for(
            &session,
            ObjectKind::GeodeticCrs,
            "my EPSG:4326",
            "HOBU",
            false
        )
        .unwrap(),
        "MY_EPSG_4326"
    );

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "1234",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(
        sql,
        vec![
            "INSERT INTO geodetic_crs VALUES('HOBU','1234','my EPSG:4326','','geographic 2D','EPSG','6422','EPSG','6326',NULL,0);".to_owned(),
            "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_CRS_1234','geodetic_crs','HOBU','1234','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');".to_owned(),
        ]
    );
    assert_eq!(
        suggests_code_for(
            &session,
            ObjectKind::GeodeticCrs,
            "my EPSG:4326",
            "HOBU",
            true
        )
        .unwrap(),
        "1235"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "1234").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));
    assert_eq!(
        back.properties()
            .identifiers()
            .first()
            .map(|id| (id.code_space(), id.code())),
        Some((Some("HOBU"), "1234"))
    );

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "1234",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 3D CRS with
// known usage.
#[test]
fn insert_geographic_3d_crs_known_usage_sql() {
    let catalog = proj_db::sqlite();
    let base = catalog.geographic_crs("EPSG", "4979").unwrap();
    let mut crs = GeodeticCrs::new(
        ObjectProperties::new("my EPSG:4979"),
        datum_ref_of(&base),
        base.coordinate_system().clone(),
    )
    .unwrap();
    for domain in base.domains() {
        crs = crs.with_domain(domain.clone());
    }

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "4979",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 2);
    assert_eq!(
        sql[0],
        "INSERT INTO geodetic_crs VALUES('HOBU','4979','my EPSG:4979','','geographic 3D','EPSG','6423','EPSG','6326',NULL,0);"
    );
    assert_eq!(
        sql[1],
        "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_CRS_4979','geodetic_crs','HOBU','4979','EPSG','1262','EPSG','1176');"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "4979").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "4979",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, bound CRS of a
// geocentric CRS, with new usage. The base is inserted.
#[test]
fn insert_bound_geocentric_crs_sql() {
    let catalog = proj_db::sqlite();
    let base = catalog.geodetic_crs("EPSG", "4978").unwrap();
    let mut crs = GeodeticCrs::new(
        ObjectProperties::new("my EPSG:4978"),
        datum_ref_of(&base),
        base.coordinate_system().clone(),
    )
    .unwrap();
    crs = crs.with_domain(domain(Some("my scope"), Some((2.0, 4.0, 1.0, 3.0))));
    let bound = BoundCrs::from_towgs84(
        Arc::new(Crs::Geodetic(crs.clone())),
        &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
    )
    .unwrap();
    let bound = Crs::Bound(bound);

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for_crs(
        &mut session,
        &bound,
        "HOBU",
        "4978",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 4);
    assert_eq!(
        sql[0],
        "INSERT INTO geodetic_crs VALUES('HOBU','4978','my EPSG:4978','','geocentric','EPSG','6500','EPSG','6326',NULL,0);"
    );
    assert_eq!(
        sql[1],
        "INSERT INTO scope VALUES('HOBU','SCOPE_geodetic_crs_4978','my scope',0);"
    );
    assert_eq!(
        sql[2],
        "INSERT INTO extent VALUES('HOBU','EXTENT_geodetic_crs_4978','unknown','unknown',2,4,1,3,0);"
    );
    assert_eq!(
        sql[3],
        "INSERT INTO usage VALUES('HOBU','USAGE_GEODETIC_CRS_4978','geodetic_crs','HOBU','4978','HOBU','EXTENT_geodetic_crs_4978','HOBU','SCOPE_geodetic_crs_4978');"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "4978").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "4978",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

fn geodetic_crs_with_datum(
    catalog: &projrs_db::object_builder::ObjectCatalog<proj_db::Rows>,
    name: &str,
    datum: GeodeticDatum,
) -> GeodeticCrs {
    let cs = catalog.coordinate_system("EPSG", "6422").unwrap();
    GeodeticCrs::new(ObjectProperties::new(name), datum, cs).unwrap()
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown datum, numeric code.
#[test]
fn insert_geographic_2d_unknown_datum_numeric_sql() {
    let catalog = proj_db::sqlite();
    let datum = GeodeticDatum::new(
        ObjectProperties::new("my datum"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    )
    .with_anchor("my anchor")
    .with_anchor_epoch(Measure::new(2023.0, UnitOfMeasure::YEAR));
    let crs = geodetic_crs_with_datum(&catalog, "my EPSG:4326", datum);

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 4);
    assert_eq!(
        sql[0],
        "INSERT INTO geodetic_datum VALUES('HOBU','1','my datum','','EPSG','7030','EPSG','8901',NULL,NULL,NULL,'my anchor',2023.000,0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown datum, alpha code.
#[test]
fn insert_geographic_2d_unknown_datum_alpha_sql() {
    let catalog = proj_db::sqlite();
    let datum = GeodeticDatum::new(
        ObjectProperties::new("my datum"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    );
    let crs = geodetic_crs_with_datum(&catalog, "my EPSG:4326", datum);

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "MY_EPSG_4326",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(
        suggests_code_for(
            &session,
            ObjectKind::GeodeticCrs,
            "my EPSG:4326",
            "HOBU",
            false
        )
        .unwrap(),
        "MY_EPSG_4326_2"
    );
    assert_eq!(sql.len(), 4);
    assert_eq!(
        sql[0],
        "INSERT INTO geodetic_datum VALUES('HOBU','GEODETIC_DATUM_MY_EPSG_4326','my datum','','EPSG','7030','EPSG','8901',NULL,NULL,NULL,NULL,NULL,0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "MY_EPSG_4326").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "MY_EPSG_4326",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

fn wgs84_like_datum(ellipsoid: EllipsoidDefinition, pm: PrimeMeridian) -> GeodeticDatum {
    GeodeticDatum::new(ObjectProperties::new("my datum"), ellipsoid, pm)
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown ellipsoid, numeric code.
#[test]
fn insert_geographic_2d_unknown_ellipsoid_numeric_sql() {
    let catalog = proj_db::sqlite();
    let ellipsoid = EllipsoidDefinition::flattened(
        ObjectProperties::new("my ellipsoid"),
        Measure::new(6378137.0, UnitOfMeasure::METRE),
        295.0,
        projrs_core::datum::EARTH,
    );
    let datum = wgs84_like_datum(ellipsoid, PrimeMeridian::greenwich());
    let crs = geodetic_crs_with_datum(&catalog, "my EPSG:4326", datum);

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 5);
    assert_eq!(
        sql[0],
        "INSERT INTO ellipsoid VALUES('HOBU','1','my ellipsoid','','IAU_2015','399',6378137,'EPSG','9001',295,NULL,0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown ellipsoid, alpha code.
#[test]
fn insert_geographic_2d_unknown_ellipsoid_alpha_sql() {
    let catalog = proj_db::sqlite();
    let ellipsoid = EllipsoidDefinition::two_axis(
        ObjectProperties::new("my ellipsoid"),
        Measure::new(6378137.0, UnitOfMeasure::METRE),
        Measure::new(6378136.0, UnitOfMeasure::METRE),
        projrs_core::datum::EARTH,
    );
    let datum = wgs84_like_datum(ellipsoid, PrimeMeridian::greenwich());
    let crs = geodetic_crs_with_datum(&catalog, "my EPSG:4326", datum);

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 5);
    assert_eq!(
        sql[0],
        "INSERT INTO ellipsoid VALUES('HOBU','ELLPS_GEODETIC_DATUM_XXXX','my ellipsoid','','IAU_2015','399',6378137,'EPSG','9001',NULL,6378136,0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown prime meridian, numeric code.
#[test]
fn insert_geographic_2d_unknown_pm_numeric_sql() {
    let catalog = proj_db::sqlite();
    let pm = PrimeMeridian::new(
        ObjectProperties::new("My meridian"),
        Measure::new(10.0, UnitOfMeasure::DEGREE),
    );
    let datum = wgs84_like_datum(EllipsoidDefinition::wgs84(), pm);
    let crs = geodetic_crs_with_datum(&catalog, "my EPSG:4326", datum);

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 5);
    assert_eq!(
        sql[0],
        "INSERT INTO prime_meridian VALUES('HOBU','1','My meridian',10,'EPSG','9122',0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, geographic 2D CRS with
// unknown prime meridian, alpha code.
#[test]
fn insert_geographic_2d_unknown_pm_alpha_sql() {
    let catalog = proj_db::sqlite();
    let pm = PrimeMeridian::new(
        ObjectProperties::new("My meridian"),
        Measure::new(10.0, UnitOfMeasure::DEGREE),
    );
    let datum = wgs84_like_datum(EllipsoidDefinition::wgs84(), pm);
    let crs = geodetic_crs_with_datum(&catalog, "my EPSG:4326", datum);

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 5);
    assert_eq!(
        sql[0],
        "INSERT INTO prime_meridian VALUES('HOBU','PM_GEODETIC_DATUM_XXXX','My meridian',10,'EPSG','9122',0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.geodetic_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Geodetic((*back).clone()).is_equivalent_to(
        &Crs::Geodetic(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&crs),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, projected CRS with
// numeric code.
#[test]
fn insert_projected_crs_numeric_sql() {
    use projrs_core::conversion::Conversion;
    use projrs_core::coordinate_system::CoordinateSystem;

    let catalog = proj_db::sqlite();
    let base = catalog.geographic_crs("EPSG", "4807").unwrap();
    let conversion = Conversion::utm(ObjectProperties::new(""), 31, true).unwrap();
    let crs = ProjectedCrs::new(
        ObjectProperties::new("my projected CRS"),
        base,
        Arc::new(conversion),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap();

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::ProjectedCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 4);
    assert_eq!(
        sql[0],
        "INSERT INTO conversion VALUES('HOBU','1','UTM zone 31N','','EPSG','9807','Transverse Mercator',\
        'EPSG','8801','Latitude of natural origin',0,'EPSG','9122',\
        'EPSG','8802','Longitude of natural origin',3,'EPSG','9122',\
        'EPSG','8805','Scale factor at natural origin',0.9996,'EPSG','9201',\
        'EPSG','8806','False easting',500000,'EPSG','9001',\
        'EPSG','8807','False northing',0,'EPSG','9001',\
        NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0);"
    );
    assert_eq!(
        sql[1],
        "INSERT INTO usage VALUES('HOBU','USAGE_CONVERSION_1','conversion','HOBU','1',\
        'PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');"
    );
    assert_eq!(
        sql[2],
        "INSERT INTO projected_crs VALUES('HOBU','XXXX','my projected CRS','','EPSG','4400',\
        'EPSG','4807','HOBU','1',NULL,0);"
    );
    assert_eq!(
        sql[3],
        "INSERT INTO usage VALUES('HOBU','USAGE_PROJECTED_CRS_XXXX','projected_crs','HOBU','XXXX',\
        'PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.projected_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Projected((*back).clone()).is_equivalent_to(
        &Crs::Projected(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::ProjectedCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, vertical CRS with a
// known vertical datum and numeric code.
#[test]
fn insert_vertical_crs_known_datum_numeric_sql() {
    use projrs_core::coordinate_system::CoordinateSystem;

    let properties =
        ObjectProperties::new("Ordnance Datum Newlyn").with_id(Identifier::new("EPSG", 5101));
    let datum = VerticalDatum::new(properties);
    let unit = UnitOfMeasure::new("my unit", 3.0, projrs_core::unit::UnitKind::Linear);
    let crs = VerticalCrs::new(
        ObjectProperties::new("my height"),
        datum,
        CoordinateSystem::gravity_related_height(unit),
    )
    .unwrap();

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 5);
    assert_eq!(
        sql[0],
        "INSERT INTO coordinate_system VALUES('HOBU','CS_VERTICAL_CRS_XXXX','vertical',1);"
    );
    assert_eq!(
        sql[1],
        "INSERT INTO unit_of_measure VALUES('HOBU','MY_UNIT','my unit','length',3,NULL,0);"
    );
    assert_eq!(
        sql[2],
        "INSERT INTO axis VALUES('HOBU','CS_VERTICAL_CRS_XXXX_AXIS_1','Gravity-related height','H',\
        'up','HOBU','CS_VERTICAL_CRS_XXXX',1,'HOBU','MY_UNIT');"
    );
    assert_eq!(
        sql[3],
        "INSERT INTO vertical_crs VALUES('HOBU','XXXX','my height','','HOBU',\
        'CS_VERTICAL_CRS_XXXX','EPSG','5101',0);"
    );
    assert_eq!(
        sql[4],
        "INSERT INTO usage VALUES('HOBU','USAGE_VERTICAL_CRS_XXXX','vertical_crs','HOBU','XXXX',\
        'PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.vertical_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Vertical((*back).clone()).is_equivalent_to(
        &Crs::Vertical(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalCrs(&crs),
        "HOBU",
        "XXXX",
        true,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, vertical CRS with an
// unknown vertical datum and alpha code.
#[test]
fn insert_vertical_crs_unknown_datum_alpha_sql() {
    use projrs_core::coordinate_system::CoordinateSystem;

    let datum = VerticalDatum::new(ObjectProperties::new("my datum")).with_anchor("my anchor");
    let crs = VerticalCrs::new(
        ObjectProperties::new("my height"),
        datum,
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .unwrap();

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalCrs(&crs),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 4);
    assert_eq!(
        sql[0],
        "INSERT INTO vertical_datum VALUES('HOBU','VERTICAL_DATUM_XXXX','my datum','',\
        NULL,NULL,NULL,'my anchor',NULL,0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.vertical_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Vertical((*back).clone()).is_equivalent_to(
        &Crs::Vertical(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalCrs(&crs),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, same with ANCHOR_EPOCH.
#[test]
fn insert_vertical_crs_anchor_epoch_sql() {
    use projrs_core::coordinate_system::CoordinateSystem;

    let datum = VerticalDatum::new(ObjectProperties::new("my datum"))
        .with_anchor("my anchor")
        .with_anchor_epoch(Measure::new(2023.0, UnitOfMeasure::YEAR));
    let crs = VerticalCrs::new(
        ObjectProperties::new("my height"),
        datum,
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .unwrap();

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalCrs(&crs),
        "HOBU",
        "YYYY",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 4);
    assert_eq!(
        sql[0],
        "INSERT INTO vertical_datum VALUES('HOBU','VERTICAL_DATUM_YYYY','my datum','',\
        NULL,NULL,NULL,'my anchor',2023.000,0);"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.vertical_crs("HOBU", "YYYY").unwrap();
    assert!(Crs::Vertical((*back).clone()).is_equivalent_to(
        &Crs::Vertical(crs.clone()),
        Criterion::Equivalent,
        None
    ));

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalCrs(&crs),
        "HOBU",
        "YYYY",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, compound CRS.
#[test]
fn insert_compound_crs_sql() {
    use projrs_core::wkt::WktReader;

    let wkt = "COMPD_CS[\"unknown\",".to_owned()
        + "PROJCS[\"NAD_1983_2011_StatePlane_South_Carolina_FIPS_3900_USFT\","
        + "GEOGCS[\"NAD83(2011)\","
        + "DATUM[\"NAD83_National_Spatial_Reference_System_2011\","
        + "SPHEROID[\"GRS 1980\",6378137,298.257222101004,"
        + "AUTHORITY[\"EPSG\",\"7019\"]],AUTHORITY[\"EPSG\",\"1116\"]],"
        + "PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433,"
        + "AUTHORITY[\"EPSG\",\"9122\"]]],"
        + "PROJECTION[\"Lambert_Conformal_Conic_2SP\"],"
        + "PARAMETER[\"latitude_of_origin\",31.8333333333333],"
        + "PARAMETER[\"central_meridian\",-81],"
        + "PARAMETER[\"standard_parallel_1\",32.5],"
        + "PARAMETER[\"standard_parallel_2\",34.8333333333333],"
        + "PARAMETER[\"false_easting\",1999996],"
        + "PARAMETER[\"false_northing\",0],"
        + "UNIT[\"US survey foot\",0.304800609601219,"
        + "AUTHORITY[\"EPSG\",\"9003\"]],"
        + "AXIS[\"Easting\",EAST],AXIS[\"Northing\",NORTH]],"
        + "VERT_CS[\"NAVD88 height (ftUS)\","
        + "VERT_DATUM[\"North American Vertical Datum 1988\",2005,"
        + "AUTHORITY[\"EPSG\",\"5103\"]],"
        + "UNIT[\"US survey foot\",0.304800609601219,"
        + "AUTHORITY[\"EPSG\",\"9003\"]],"
        + "AXIS[\"Up\",UP],AUTHORITY[\"EPSG\",\"6360\"]]]";
    let crs = WktReader::new().read_crs(&wkt).unwrap().value;
    let Crs::Compound(compound) = &crs else {
        panic!("WKT is not a compound CRS");
    };

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    // Upstream's CRS identify matches the base geodetic CRS, whose name is
    // insignificant, with EPSG:6318.
    let sql = get_insert_statements_for_compound_crs(
        &mut session,
        compound,
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 6);
    assert_eq!(
        sql[4],
        "INSERT INTO compound_crs VALUES('HOBU','XXXX','unknown',\
        '','HOBU','COMPONENT_XXXX_1','EPSG','6360',0);"
    );
    assert_eq!(
        sql[5],
        "INSERT INTO usage VALUES('HOBU','USAGE_COMPOUND_CRS_XXXX',\
        'compound_crs','HOBU','XXXX','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');"
    );

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.compound_crs("HOBU", "XXXX").unwrap();
    assert_eq!(back.properties().name(), "unknown");
    let components = back.components();
    assert_eq!(components.len(), 2);
    assert!(matches!(components[0].as_ref(), Crs::Projected(_)));
    assert!(matches!(components[1].as_ref(), Crs::Vertical(_)));
    let id_of = |crs: &Crs| {
        let id = crs.properties().identifiers().first().unwrap().clone();
        (
            id.code_space().unwrap_or("").to_owned(),
            id.code().to_owned(),
        )
    };
    assert_eq!(
        id_of(&components[0]),
        ("HOBU".to_owned(), "COMPONENT_XXXX_1".to_owned())
    );
    assert_eq!(
        id_of(&components[1]),
        ("EPSG".to_owned(), "6360".to_owned())
    );

    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::CompoundCrs(compound),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(sql.is_empty());
}

// Upstream: test_factory.cpp factory.objectInsertion, dynamic geodetic datum.
#[test]
fn insert_dynamic_geodetic_datum_sql() {
    let catalog = proj_db::sqlite();
    let datum = catalog.datum("EPSG", "1165").unwrap();
    let Datum::Geodetic(datum) = datum else {
        panic!("EPSG:1165 is not geodetic");
    };

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for_datum(
        &mut session,
        &Datum::Geodetic(datum.clone()),
        "HOBU",
        "XXXX",
        false,
        &["HOBU".to_owned()],
    )
    .unwrap();
    assert!(!sql.is_empty());

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.datum("HOBU", "XXXX").unwrap();
    assert!(back.is_equivalent_to(&Datum::Geodetic(datum.clone()), Criterion::Equivalent, None));
}

// Upstream: test_factory.cpp factory.objectInsertion, dynamic vertical datum.
#[test]
fn insert_dynamic_vertical_datum_sql() {
    let catalog = proj_db::sqlite();
    let datum = catalog.datum("EPSG", "1096").unwrap();
    let Datum::Vertical(datum) = datum else {
        panic!("EPSG:1096 is not vertical");
    };

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for_datum(
        &mut session,
        &Datum::Vertical(datum.clone()),
        "HOBU",
        "XXXX",
        false,
        &["HOBU".to_owned()],
    )
    .unwrap();
    assert!(!sql.is_empty());

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.datum("HOBU", "XXXX").unwrap();
    assert!(back.is_equivalent_to(&Datum::Vertical(datum.clone()), Criterion::Equivalent, None));
}

// Upstream: test_factory.cpp factory.objectInsertion, geodetic datum ensemble
// with members added inline.
#[test]
fn insert_geodetic_ensemble_inline_sql() {
    let catalog = proj_db::sqlite();
    let ensemble = catalog
        .datum_ensemble("EPSG", "6326", "geodetic_datum")
        .unwrap();

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for_datum_ensemble(
        &mut session,
        &ensemble,
        "HOBU",
        "XXXX",
        false,
        &["HOBU".to_owned()],
    )
    .unwrap();
    assert!(!sql.is_empty());

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy
        .datum_ensemble("HOBU", "XXXX", "geodetic_datum")
        .unwrap();
    assert!(back.is_equivalent_to(&ensemble, Criterion::Equivalent));
}

// Upstream: test_factory.cpp factory.objectInsertion, geodetic datum ensemble
// with members by reference.
#[test]
fn insert_geodetic_ensemble_reference_sql() {
    let catalog = proj_db::sqlite();
    let ensemble = catalog
        .datum_ensemble("EPSG", "6326", "geodetic_datum")
        .unwrap();

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for_datum_ensemble(
        &mut session,
        &ensemble,
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert!(!sql.is_empty());

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy
        .datum_ensemble("HOBU", "XXXX", "geodetic_datum")
        .unwrap();
    assert!(back.is_equivalent_to(&ensemble, Criterion::Equivalent));
}

// Upstream: test_factory.cpp factory.objectInsertion, vertical datum ensemble.
#[test]
fn insert_vertical_ensemble_sql() {
    let catalog = proj_db::sqlite();
    let ensemble = catalog
        .datum_ensemble("EPSG", "1288", "vertical_datum")
        .unwrap();

    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for_datum_ensemble(
        &mut session,
        &ensemble,
        "HOBU",
        "XXXX",
        false,
        &["HOBU".to_owned()],
    )
    .unwrap();
    assert!(!sql.is_empty());

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy
        .datum_ensemble("HOBU", "XXXX", "vertical_datum")
        .unwrap();
    assert!(back.is_equivalent_to(&ensemble, Criterion::Equivalent));
}

// Upstream: test_factory.cpp factory.objectInsertion, non-EPSG projection
// method.
#[test]
fn insert_projected_crs_sinu_sql() {
    use projrs_core::proj_string::reader::ProjStringReader;

    let crs = ProjStringReader::new()
        .read("+proj=sinu +lon_0=195 +x_0=0 +y_0=0 +R=3396000 +units=m +no_defs +type=crs")
        .unwrap()
        .value;
    let Crs::Projected(projected) = &crs else {
        panic!("sinu string is not a projected CRS");
    };

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::ProjectedCrs(projected),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    let found = sql.iter().any(|sql| {
        sql.contains("INSERT INTO conversion")
            && sql.contains(
                "VALUES('HOBU','CONVERSION_XXXX','unknown','','PROJ','sinu','Sinusoidal',",
            )
    });
    assert!(found, "{sql:?}");

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.projected_crs("HOBU", "XXXX").unwrap();
    assert!(Crs::Projected((*back).clone()).is_equivalent_to(&crs, Criterion::Equivalent, None));
}

// Upstream: test_factory.cpp factory.objectInsertion, missing projection
// method and parameter id, with parameters not in their nominal order.
#[test]
fn insert_projected_crs_reordered_params_sql() {
    use projrs_core::wkt::WktReader;

    let wkt = "PROJCRS[\"unknown\",\n".to_owned()
        + "    BASEGEOGCRS[\"unknown\",\n"
        + "        DATUM[\"World Geodetic System 1984\",\n"
        + "            ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n"
        + "                LENGTHUNIT[\"metre\",1]]],\n"
        + "        PRIMEM[\"Greenwich\",0,\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]]],\n"
        + "    CONVERSION[\"UTM zone 31N\",\n"
        + "        METHOD[\"Transverse Mercator\"],\n"
        + "        PARAMETER[\"Longitude of natural origin\",3,\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]],\n"
        + "        PARAMETER[\"Latitude of natural origin\",0,\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]],\n"
        + "        PARAMETER[\"Scale factor at natural origin\",0.9996,\n"
        + "            SCALEUNIT[\"unity\",1]],\n"
        + "        PARAMETER[\"False easting\",500000,\n"
        + "            LENGTHUNIT[\"metre\",1]],\n"
        + "        PARAMETER[\"False northing\",0,\n"
        + "            LENGTHUNIT[\"metre\",1]]],\n"
        + "    CS[Cartesian,2],\n"
        + "        AXIS[\"(E)\",east,\n"
        + "            ORDER[1],\n"
        + "            LENGTHUNIT[\"metre\",1]],\n"
        + "        AXIS[\"(N)\",north,\n"
        + "            ORDER[2],\n"
        + "            LENGTHUNIT[\"metre\",1]]]";
    let crs = WktReader::new().read_crs(&wkt).unwrap().value;

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for_crs(
        &mut session,
        &crs,
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    // The units have no identifiers, so the search finds EPSG:9102, as
    // upstream does: both degree rows match and 9102 sorts first.
    let expected = "INSERT INTO conversion VALUES('HOBU','CONVERSION_XXXX',\
        'UTM zone 31N','','EPSG','9807','Transverse Mercator',\
        'EPSG','8801','Latitude of natural origin',0,'EPSG','9102',\
        'EPSG','8802','Longitude of natural origin',3,'EPSG','9102',\
        'EPSG','8805','Scale factor at natural origin',0.9996,'EPSG','9201',\
        'EPSG','8806','False easting',500000,'EPSG','9001',\
        'EPSG','8807','False northing',0,'EPSG','9001',\
        NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0)";
    let found = sql.iter().any(|sql| sql.contains(expected));
    assert!(found, "{sql:?}");

    let (_dir, copy) = run_on_copy(&sql);
    let back = copy.projected_crs("HOBU", "XXXX").unwrap();
    assert!(back.is_equivalent_to(
        &match &crs {
            Crs::Projected(projected) => projected.clone(),
            other => panic!("not projected: {other:?}"),
        },
        Criterion::Equivalent,
        None
    ));
}

// Upstream: test_factory.cpp factory.objectInsertion, unknown projection
// method.
#[test]
fn insert_projected_crs_unknown_method_is_an_error() {
    use projrs_core::wkt::WktReader;

    let wkt = "PROJCRS[\"unknown\",\n".to_owned()
        + "    BASEGEOGCRS[\"unknown\",\n"
        + "        DATUM[\"World Geodetic System 1984\",\n"
        + "            ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n"
        + "                LENGTHUNIT[\"metre\",1]]],\n"
        + "        PRIMEM[\"Greenwich\",0,\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]]],\n"
        + "    CONVERSION[\"unknown\",\n"
        + "        METHOD[\"unknown\"]],\n"
        + "    CS[Cartesian,2],\n"
        + "        AXIS[\"(E)\",east,\n"
        + "            ORDER[1],\n"
        + "            LENGTHUNIT[\"metre\",1]],\n"
        + "        AXIS[\"(N)\",north,\n"
        + "            ORDER[2],\n"
        + "            LENGTHUNIT[\"metre\",1]]]";
    let crs = WktReader::new().read_crs(&wkt).unwrap().value;

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let error = get_insert_statements_for_crs(
        &mut session,
        &crs,
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap_err();
    assert!(matches!(error, projrs_db::DatabaseError::Invalid { .. }));
}

// Upstream: test_factory.cpp factory.objectInsertion, unknown projection
// parameter.
#[test]
fn insert_projected_crs_unknown_parameter_is_an_error() {
    use projrs_core::wkt::WktReader;

    let wkt = "PROJCRS[\"unknown\",\n".to_owned()
        + "    BASEGEOGCRS[\"unknown\",\n"
        + "        DATUM[\"World Geodetic System 1984\",\n"
        + "            ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n"
        + "                LENGTHUNIT[\"metre\",1]]],\n"
        + "        PRIMEM[\"Greenwich\",0,\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]]],\n"
        + "    CONVERSION[\"unknown\",\n"
        + "        METHOD[\"Transverse Mercator\"],\n"
        + "        PARAMETER[\"unknown\",0,\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]]],\n"
        + "    CS[Cartesian,2],\n"
        + "        AXIS[\"(E)\",east,\n"
        + "            ORDER[1],\n"
        + "            LENGTHUNIT[\"metre\",1]],\n"
        + "        AXIS[\"(N)\",north,\n"
        + "            ORDER[2],\n"
        + "            LENGTHUNIT[\"metre\",1]]]";
    let crs = WktReader::new().read_crs(&wkt).unwrap().value;

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let error = get_insert_statements_for_crs(
        &mut session,
        &crs,
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap_err();
    assert!(matches!(error, projrs_db::DatabaseError::Invalid { .. }));
}

// Upstream: TEST_F(CApi, proj_get_insert_statements) in
// PROJ/test/unit/test_c_api.cpp, without the C-only parts.
#[test]
fn insert_gda2020_crs_like_c_api_sql() {
    use projrs_core::wkt::WktReader;

    let wkt = "GEOGCRS[\"myGDA2020\",\n".to_owned()
        + "    DATUM[\"GDA2020\",\n"
        + "        ELLIPSOID[\"GRS_1980\",6378137,298.257222101,\n"
        + "            LENGTHUNIT[\"metre\",1]]],\n"
        + "    PRIMEM[\"Greenwich\",0,\n"
        + "        ANGLEUNIT[\"Degree\",0.0174532925199433]],\n"
        + "    CS[ellipsoidal,2],\n"
        + "        AXIS[\"geodetic latitude (Lat)\",north,\n"
        + "            ORDER[1],\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]],\n"
        + "        AXIS[\"geodetic longitude (Lon)\",east,\n"
        + "            ORDER[2],\n"
        + "            ANGLEUNIT[\"degree\",0.0174532925199433]]]";
    let crs = WktReader::new().read_crs(&wkt).unwrap().value;
    let Crs::Geodetic(geodetic) = &crs else {
        panic!("GDA2020 text is not geodetic");
    };

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    assert_eq!(
        suggests_code_for(
            &session,
            ObjectKind::GeodeticCrs,
            "myGDA2020",
            "HOBU",
            false
        )
        .unwrap(),
        "MYGDA2020"
    );
    assert_eq!(
        suggests_code_for(&session, ObjectKind::GeodeticCrs, "myGDA2020", "HOBU", true).unwrap(),
        "1"
    );

    // No session state: a single object is inserted.
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(geodetic),
        "HOBU",
        "XXXX",
        false,
        &default_allowed(),
    )
    .unwrap();
    assert_eq!(sql.len(), 4);
    assert_eq!(
        sql[0],
        "INSERT INTO geodetic_datum VALUES('HOBU','GEODETIC_DATUM_XXXX','GDA2020','',\
        'EPSG','7019','EPSG','8901',NULL,NULL,NULL,NULL,NULL,0);"
    );

    // An empty authority list cannot reuse the EPSG ellipsoid and meridian.
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(geodetic),
        "HOBU",
        "XXXX",
        false,
        &[],
    )
    .unwrap();
    assert_eq!(sql.len(), 6);

    // PROJ alone cannot reuse them either.
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(geodetic),
        "HOBU",
        "XXXX",
        false,
        &["PROJ".to_owned()],
    )
    .unwrap();
    assert_eq!(sql.len(), 6);

    // EPSG alone can.
    let mut session = InsertSession::new(catalog.rows());
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(geodetic),
        "HOBU",
        "XXXX",
        false,
        &["EPSG".to_owned()],
    )
    .unwrap();
    assert_eq!(sql.len(), 4);

    // The object is already known under that code: nothing is returned.
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(geodetic),
        "HOBU",
        "XXXX",
        false,
        &["EPSG".to_owned()],
    )
    .unwrap();
    assert!(sql.is_empty());
}

// The top function dispatches every object kind: inserts for the supported
// ones, and an error for the rest.
#[test]
fn insert_top_function_covers_every_kind() {
    use projrs_core::conversion::Conversion;
    use projrs_core::coordinate_system::CoordinateSystem;

    let catalog = proj_db::sqlite();
    let mut session = InsertSession::new(catalog.rows());
    let allowed = default_allowed();

    let pm = PrimeMeridian::new(
        ObjectProperties::new("Dispatch meridian"),
        Measure::new(11.0, UnitOfMeasure::DEGREE),
    );
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::PrimeMeridian(&pm),
        "HOBU",
        "1",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    let ellipsoid = EllipsoidDefinition::flattened(
        ObjectProperties::new("Dispatch ellipsoid"),
        Measure::new(6378137.0, UnitOfMeasure::METRE),
        295.0,
        projrs_core::datum::EARTH,
    );
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::Ellipsoid(&ellipsoid),
        "HOBU",
        "1",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    let unit = UnitOfMeasure::new("Dispatch unit", 2.0, projrs_core::unit::UnitKind::Linear);
    assert!(
        get_insert_statements_for(
            &mut session,
            &InsertObject::Unit(&unit),
            "HOBU",
            "1",
            true,
            &allowed,
        )
        .is_err()
    );

    let cs = CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE);
    assert!(
        get_insert_statements_for(
            &mut session,
            &InsertObject::CoordinateSystem(&cs),
            "HOBU",
            "1",
            true,
            &allowed,
        )
        .is_err()
    );

    let datum = GeodeticDatum::new(
        ObjectProperties::new("Dispatch datum"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    );
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticDatum(&datum),
        "HOBU",
        "2",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    let vdatum = VerticalDatum::new(ObjectProperties::new("Dispatch vdatum"));
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalDatum(&vdatum),
        "HOBU",
        "3",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    let ensemble = geodetic_ensemble("Dispatch ensemble", "1.0");
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::DatumEnsemble(&ensemble),
        "HOBU",
        "4",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    let base = catalog.geographic_crs("EPSG", "4326").unwrap();
    let gcrs = GeodeticCrs::new(
        ObjectProperties::new("Dispatch geographic"),
        datum_ref_of(&base),
        base.coordinate_system().clone(),
    )
    .unwrap();
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::GeodeticCrs(&gcrs),
        "HOBU",
        "5",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    let conversion = Conversion::utm(ObjectProperties::new(""), 31, true).unwrap();
    let pcrs = ProjectedCrs::new(
        ObjectProperties::new("Dispatch projected"),
        Arc::clone(&base),
        Arc::new(conversion),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap();
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::ProjectedCrs(&pcrs),
        "HOBU",
        "6",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());
    assert!(
        get_insert_statements_for(
            &mut session,
            &InsertObject::Conversion(pcrs.conversion()),
            "HOBU",
            "7",
            true,
            &allowed,
        )
        .is_err()
    );

    let vcrs = VerticalCrs::new(
        ObjectProperties::new("Dispatch height"),
        VerticalDatum::new(ObjectProperties::new("Dispatch vdatum 2")),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .unwrap();
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::VerticalCrs(&vcrs),
        "HOBU",
        "8",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    let ccrs = CompoundCrs::new(
        ObjectProperties::new("Dispatch compound"),
        vec![
            Arc::new(Crs::Geodetic(gcrs.clone())),
            Arc::new(Crs::Vertical(vcrs.clone())),
        ],
    )
    .unwrap();
    let sql = get_insert_statements_for(
        &mut session,
        &InsertObject::CompoundCrs(&ccrs),
        "HOBU",
        "9",
        true,
        &allowed,
    )
    .unwrap();
    assert!(!sql.is_empty());

    assert!(
        !suggests_code_for(&session, ObjectKind::Unit, "Dispatch unit", "HOBU", false)
            .unwrap()
            .is_empty()
    );
    assert!(
        !suggests_code_for(
            &session,
            ObjectKind::Conversion,
            "Dispatch conversion",
            "HOBU",
            true
        )
        .unwrap()
        .is_empty()
    );
}

// `suggestsCodeFor` for every kind: `1` on an empty authority, and the
// upper-snake name otherwise.
#[test]
fn suggests_code_for_covers_every_kind() {
    let base = MemSource::default();
    let session = InsertSession::new(&base);
    for (kind, name, alpha) in [
        (ObjectKind::PrimeMeridian, "My meridian", "MY_MERIDIAN"),
        (ObjectKind::Ellipsoid, "My ellipsoid", "MY_ELLIPSOID"),
        (ObjectKind::Unit, "My unit", "MY_UNIT"),
        (ObjectKind::CoordinateSystem, "My system", "MY_SYSTEM"),
        (ObjectKind::GeodeticDatum, "My datum", "MY_DATUM"),
        (ObjectKind::VerticalDatum, "My vdatum", "MY_VDATUM"),
        (ObjectKind::GeodeticCrs, "My geographic", "MY_GEOGRAPHIC"),
        (ObjectKind::ProjectedCrs, "My projected", "MY_PROJECTED"),
        (ObjectKind::VerticalCrs, "My height", "MY_HEIGHT"),
        (ObjectKind::CompoundCrs, "My compound", "MY_COMPOUND"),
        (ObjectKind::Conversion, "My conversion", "MY_CONVERSION"),
    ] {
        assert_eq!(
            suggests_code_for(&session, kind, name, "HOBU", true).unwrap(),
            "1",
            "{kind:?}"
        );
        assert_eq!(
            suggests_code_for(&session, kind, name, "HOBU", false).unwrap(),
            alpha,
            "{kind:?}"
        );
    }
}
