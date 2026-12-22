//! Upstream's factory and database context tests.

// Upstream: PROJ/test/unit/test_factory.cpp

#![cfg(feature = "sqlite")]
#![allow(clippy::float_cmp, clippy::unwrap_used)]

mod proj_db;

use std::path::PathBuf;

use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::object::Criterion;
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::sqlite::SqliteRows;
use rusqlite::Connection;

use proj_db::{catalogs, database};

// Upstream: test_factory.cpp factory.AuthorityFactory_EPSG_4326_approximate_equivalent_to_builtin
#[test]
fn wgs84_of_the_catalog_is_the_built_in_one() {
    for catalog in catalogs() {
        let crs = catalog.crs(&AuthorityCode::new("EPSG", "4326")).unwrap();
        let built_in = Crs::from(GeodeticCrs::epsg_4326());
        assert!(crs.is_equivalent_to(&built_in, Criterion::Equivalent, None));
    }
}

// Upstream: test_factory.cpp factory.ogc_crs
// Upstream: test_factory.cpp factory.ogc_timecrs
#[test]
fn ogc_codes_are_crss() {
    for catalog in catalogs() {
        for code in [
            "CRS84",
            "84",
            "CRS27",
            "CRS83",
            "AnsiDate",
            "JulianDate",
            "UnixTime",
        ] {
            let crs = catalog.crs(&AuthorityCode::new("OGC", code));
            assert!(crs.is_ok(), "{code}: {crs:?}");
        }
    }
}

/// An empty database with the layout of the real one, then some statements.
fn auxiliary(sql: &str) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("aux.db");
    let structure = SqliteRows::open(database(), &[])
        .unwrap()
        .structure()
        .unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys = OFF; BEGIN")
        .unwrap();
    // Upstream leaves out the triggers.
    for statement in structure {
        if !statement.contains("CREATE TRIGGER") {
            connection.execute_batch(&statement).unwrap();
        }
    }
    connection.execute_batch(sql).unwrap();
    connection.execute_batch("COMMIT").unwrap();
    (directory, path)
}

fn open(additional: &[PathBuf]) -> ObjectCatalog<SqliteRows> {
    ObjectCatalog::new(SqliteRows::open(database(), additional).unwrap())
}

fn has_geographic(catalog: &ObjectCatalog<SqliteRows>, authority: &str, code: &str) -> bool {
    catalog
        .geodetic_crs(authority, code)
        .is_ok_and(|crs| crs.is_geographic())
}

// Upstream: test_factory.cpp factory.attachExtraDatabases_auxiliary
#[test]
fn additional_databases_add_their_rows() {
    let (_directory, path) = auxiliary(
        "INSERT INTO geodetic_crs VALUES('OTHER','OTHER_4326','WGS 84',NULL,\
         'geographic 2D','EPSG','6422','EPSG','6326',NULL,0);",
    );
    let structure = SqliteRows::open(database(), &[])
        .unwrap()
        .structure()
        .unwrap();
    let memory = PathBuf::from(":memory:");

    let rows = SqliteRows::open(database(), std::slice::from_ref(&path)).unwrap();
    assert_eq!(rows.structure().unwrap(), structure);
    for additional in [vec![path.clone()], vec![path.clone(), memory.clone()]] {
        let catalog = open(&additional);
        assert!(has_geographic(&catalog, "EPSG", "4326"));
        assert!(has_geographic(&catalog, "OTHER", "OTHER_4326"));
    }

    let catalog = open(&[memory]);
    assert!(has_geographic(&catalog, "EPSG", "4326"));
    assert!(catalog.geodetic_crs("OTHER", "OTHER_4326").is_err());
}

// Upstream: test_factory.cpp factory.attachExtraDatabases_auxiliary_error
#[test]
fn a_missing_additional_database_is_an_error() {
    let missing = PathBuf::from("i_dont_exist_db");
    assert!(SqliteRows::open(database(), &[missing]).is_err());
}

// Upstream: test_factory.cpp factory.attachExtraDatabases_none
#[test]
fn no_additional_database() {
    assert!(has_geographic(&open(&[]), "EPSG", "4979"));
}

// Upstream: test_factory.cpp factory.databasecontext_create
#[test]
fn opening_a_missing_database_is_an_error() {
    assert!(SqliteRows::open(database(), &[]).is_ok());
    assert!(SqliteRows::open("/i/do_not/exist".as_ref(), &[]).is_err());
}

// Upstream: test_factory.cpp factory.toWGS84AutocorrectWrongValues
#[test]
fn rotations_with_the_wrong_sign_are_corrected() {
    let belgian = [
        -106.8686, 52.2978, -103.7239, -0.3366, 0.457, -1.8422, -1.2747,
    ];
    let mut corrected = belgian;
    corrected[3..6].copy_from_slice(&[0.3366, -0.457, 1.8422]);
    let mut almost = belgian;
    almost[0] = -106.0;
    for catalog in catalogs() {
        let search = catalog.search("");
        let fix = |parameters| search.towgs84_with_rotations_corrected(parameters).unwrap();
        assert_eq!(fix([1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0]), None);
        assert_eq!(fix(belgian), Some(corrected));
        assert_eq!(fix(almost), None);
        assert_eq!(fix([612.4, 77.0, 440.2, -0.054, 0.057, -2.797, 2.55]), None);
        assert_eq!(fix(corrected), None);
    }
}
