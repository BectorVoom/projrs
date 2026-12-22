//! Upstream's factory tests with a database of their own.

// Upstream: PROJ/test/unit/test_factory.cpp

#![cfg(feature = "sqlite")]
#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use std::path::PathBuf;

use projrs_core::catalog::{AuthorityCode, Catalog, CatalogError};
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::coordinate_system::CoordinateSystemKind;
use projrs_core::crs::Crs;
use projrs_core::object::Criterion;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_db::identify::AuthorityCatalog;
use projrs_db::search::{CrsFilter, ObjectType};
use projrs_db::sqlite::SqliteRows;
use rusqlite::Connection;

use projrs_core::proj_string::reader::ProjStringReader;

use proj_db::{database, open_both};

fn from_proj_string(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

/// A database with the layout of the real one and only upstream's fake rows.
struct FakeDatabase {
    directory: tempfile::TempDir,
    connection: Connection,
}

impl FakeDatabase {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let structure = SqliteRows::open(database(), &[])
            .unwrap()
            .structure()
            .unwrap();
        let connection = Connection::open(directory.path().join("fake.db")).unwrap();
        for sql in structure {
            connection.execute_batch(&sql).unwrap();
        }
        connection
            .execute_batch(include_str!("data/fake_epsg.sql"))
            .unwrap();
        Self {
            directory,
            connection,
        }
    }

    fn path(&self) -> PathBuf {
        self.directory.path().join("fake.db")
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.getAuthorities
#[test]
fn a_small_database_lists_its_authorities() {
    let fake = FakeDatabase::new();
    for catalog in open_both(&fake.path()) {
        let found = catalog.search("").authorities().unwrap();
        assert_eq!(found.len(), 2);
        assert!(found.contains("EPSG") && found.contains("PROJ"));
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.custom_geodetic_crs
#[test]
fn geodetic_crs_from_text_definitions() {
    let fake = FakeDatabase::new();
    fake.connection
        .execute_batch(include_str!("data/custom_geodetic_crs.sql"))
        .unwrap();
    for catalog in open_both(&fake.path()) {
        for (code, name, is_geographic, is_bound) in [
            ("TEST", "my name TEST", true, Some(false)),
            ("TEST_BOUND", "my name TEST", true, Some(true)),
            ("TEST_GC", "my name", false, None),
            ("TEST_REF_ANOTHER", "my name TEST_REF_ANOTHER", true, None),
        ] {
            let crs = catalog.geodetic_crs("TEST_NS", code).unwrap();
            assert_eq!(crs.properties().name(), name, "{code}");
            assert_eq!(crs.properties().identifiers().len(), 1);
            let ellipsoid = crs.ellipsoid();
            assert_eq!(
                ellipsoid.semi_major_axis(),
                &Measure::new(2.0, UnitOfMeasure::METRE)
            );
            assert_eq!(ellipsoid.inverse_flattening(), Some(300.0));
            let whole = Crs::from((*crs).clone());
            let system = whole.coordinate_system().unwrap().kind();
            let found = system == CoordinateSystemKind::Ellipsoidal;
            assert_eq!(found, is_geographic, "{code}");
            if let Some(is_bound) = is_bound {
                assert_eq!(whole.canonical_bound_crs().is_some(), is_bound, "{code}");
            }
        }
        for code in ["TEST_WRONG", "TEST_RECURSIVE"] {
            let result = catalog.geodetic_crs("TEST_NS", code);
            assert!(result.is_err(), "{code}");
            assert!(!matches!(result, Err(CatalogError::NotFound { .. })));
        }
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.custom_projected_crs
#[test]
fn projected_crs_from_text_definitions() {
    let fake = FakeDatabase::new();
    fake.connection
        .execute_batch(include_str!("data/custom_projected_crs.sql"))
        .unwrap();
    for catalog in open_both(&fake.path()) {
        for (code, name, is_bound) in [
            ("TEST", "custom_projected_crs", false),
            ("TEST_BOUND", "custom_projected_crs2", true),
        ] {
            let crs = catalog.projected_crs("TEST_NS", code).unwrap();
            assert_eq!(crs.properties().name(), name);
            assert_eq!(crs.properties().identifiers().len(), 1);
            let crs = Crs::from((*crs).clone());
            assert_eq!(
                crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
                "+proj=mbt_s +datum=WGS84 +units=m +no_defs +type=crs"
            );
            assert_eq!(crs.canonical_bound_crs().is_some(), is_bound, "{code}");
        }
        let result = catalog.projected_crs("TEST_NS", "TEST_WRONG");
        assert!(result.is_err());

        let factory = AuthorityCatalog::new(&catalog, "TEST_NS");
        for (text, name) in [
            ("+proj=merc +a=1 +b=1 +type=crs", "merc"),
            ("+proj=merc +ellps=GRS80 +type=crs", "merc2"),
            ("+proj=merc +a=6378137 +rf=298.257222101 +type=crs", "merc2"),
            ("+proj=merc +ellps=WGS84 +type=crs", "WKT1_GDAL"),
        ] {
            let found = from_proj_string(text).identify(Some(&factory)).unwrap();
            assert_eq!(found.len(), 1, "{text}");
            assert_eq!(found[0].crs.properties().name(), name);
        }

        let list = catalog
            .search("TEST_NS")
            .crs_list(&CrsFilter::default())
            .unwrap();
        assert!(list.iter().any(|info| info.id.code() == "TEST_BOUND"));
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.custom_derived_projected_crs
#[test]
fn derived_projected_crs_of_an_own_database() {
    let fake = FakeDatabase::new();
    let run = |sql: &str| fake.connection.execute_batch(sql);
    run("INSERT INTO conversion_table VALUES('TEST_NS','DERIVING_CONV','Deriving conversion',NULL,'EPSG','9807',NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0);").unwrap();
    run("INSERT INTO usage VALUES('TEST_NS','deriving_conv_usage','conversion','TEST_NS','DERIVING_CONV','EPSG','1262','EPSG','1024');").unwrap();
    // Registered through the columns.
    run("INSERT INTO derived_projected_crs VALUES('TEST_NS','DERIVED1','my derived projected crs',NULL,'EPSG','4400','EPSG','32631','TEST_NS','DERIVING_CONV',NULL,0);").unwrap();
    run("INSERT INTO usage VALUES('TEST_NS','derived1_usage','derived_projected_crs','TEST_NS','DERIVED1','EPSG','1262','EPSG','1024');").unwrap();
    // Registered with a text definition.
    run(r#"INSERT INTO derived_projected_crs VALUES('TEST_NS','DERIVED2','my derived projected crs text_def',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'DERIVEDPROJCRS["my derived projected crs text_def",  BASEPROJCRS["WGS 84 / UTM zone 31N",    BASEGEOGCRS["WGS 84",      DATUM["World Geodetic System 1984",        ELLIPSOID["WGS 84",6378137,298.257223563,          LENGTHUNIT["metre",1]]],      PRIMEM["Greenwich",0,ANGLEUNIT["degree",0.0174532925199433]],      CS[ellipsoidal,2],        AXIS["latitude",north],AXIS["longitude",east],        ANGLEUNIT["degree",0.0174532925199433]],    CONVERSION["UTM zone 31N",METHOD["Transverse Mercator"],      PARAMETER["Latitude of natural origin",0,        ANGLEUNIT["degree",0.0174532925199433]],      PARAMETER["Longitude of natural origin",3,        ANGLEUNIT["degree",0.0174532925199433]],      PARAMETER["Scale factor at natural origin",0.9996,        SCALEUNIT["unity",1]],      PARAMETER["False easting",500000,LENGTHUNIT["metre",1]],      PARAMETER["False northing",0,LENGTHUNIT["metre",1]]]],  DERIVINGCONVERSION["Deriving conversion",    METHOD["Transverse Mercator"]],  CS[Cartesian,2],    AXIS["easting (E)",east,LENGTHUNIT["metre",1]],    AXIS["northing (N)",north,LENGTHUNIT["metre",1]]]',0);"#).unwrap();
    // A PROJCRS in derived_projected_crs, to fail when it is read.
    run("INSERT INTO derived_projected_crs VALUES('TEST_NS','DERIVED_WRONG','wrong',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'+proj=utm +zone=31',0);").unwrap();
    // A DERIVEDPROJCRS in projected_crs, to fail when it is read.
    run(r#"INSERT INTO projected_crs VALUES('TEST_NS','PROJ_WITH_DERIVED_WKT','proj with derived wkt',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'DERIVEDPROJCRS["test",  BASEPROJCRS["WGS 84 / UTM zone 31N",    BASEGEOGCRS["WGS 84",      DATUM["World Geodetic System 1984",        ELLIPSOID["WGS 84",6378137,298.257223563,          LENGTHUNIT["metre",1]]],      PRIMEM["Greenwich",0,ANGLEUNIT["degree",0.0174532925199433]],      CS[ellipsoidal,2],        AXIS["latitude",north],AXIS["longitude",east],        ANGLEUNIT["degree",0.0174532925199433]],    CONVERSION["UTM zone 31N",METHOD["Transverse Mercator"],      PARAMETER["Latitude of natural origin",0,        ANGLEUNIT["degree",0.0174532925199433]],      PARAMETER["Longitude of natural origin",3,        ANGLEUNIT["degree",0.0174532925199433]],      PARAMETER["Scale factor at natural origin",0.9996,        SCALEUNIT["unity",1]],      PARAMETER["False easting",500000,LENGTHUNIT["metre",1]],      PARAMETER["False northing",0,LENGTHUNIT["metre",1]]]],  DERIVINGCONVERSION["test",METHOD["Transverse Mercator"]],  CS[Cartesian,2],    AXIS["easting (E)",east,LENGTHUNIT["metre",1]],    AXIS["northing (N)",north,LENGTHUNIT["metre",1]]]',0);"#).unwrap();
    // The triggers reject a code that is already in use,
    assert!(
        run("INSERT INTO derived_projected_crs VALUES('EPSG','32631','duplicate',NULL,'EPSG','4400','EPSG','32631','TEST_NS','DERIVING_CONV',NULL,0);")
        .is_err()
    );
    // a deprecated base,
    run("UPDATE projected_crs SET deprecated=1 WHERE auth_name='EPSG' AND code='32631';").unwrap();
    assert!(
        run("INSERT INTO derived_projected_crs VALUES('TEST_NS','DERIVED_DEP_BASE','dep base',NULL,'EPSG','4400','EPSG','32631','TEST_NS','DERIVING_CONV',NULL,0);")
        .is_err()
    );
    run("UPDATE projected_crs SET deprecated=0 WHERE auth_name='EPSG' AND code='32631';").unwrap();
    // a row with neither a conversion nor a text definition,
    assert!(
        run("INSERT INTO derived_projected_crs VALUES('TEST_NS','DERIVED_NO_CONV','no conv',NULL,'EPSG','4400','EPSG','32631',NULL,NULL,NULL,0);")
        .is_err()
    );
    // and coordinate systems of other types.
    assert!(
        run("INSERT INTO derived_projected_crs VALUES('TEST_NS','DERIVED_ELLIPS_CS','ellips cs',NULL,'EPSG','6422','EPSG','32631','TEST_NS','DERIVING_CONV',NULL,0);")
        .is_err()
    );
    assert!(
        run("INSERT INTO derived_projected_crs VALUES('TEST_NS','DERIVED_VERT_CS','vert cs',NULL,'EPSG','6499','EPSG','32631','TEST_NS','DERIVING_CONV',NULL,0);")
        .is_err()
    );

    for catalog in open_both(&fake.path()) {
        let crs = catalog
            .derived_projected_crs("TEST_NS", "DERIVED1")
            .unwrap();
        assert_eq!(crs.properties().name(), "my derived projected crs");
        assert_eq!(crs.properties().identifiers().len(), 1);
        assert_eq!(crs.base().properties().name(), "WGS 84 / UTM zone 31N");

        let any = catalog.crs(&AuthorityCode::new("TEST_NS", "DERIVED1"));
        assert!(matches!(any, Ok(Crs::DerivedProjected(_))));

        let crs = catalog
            .derived_projected_crs("TEST_NS", "DERIVED2")
            .unwrap();
        assert_eq!(crs.properties().name(), "my derived projected crs text_def");
        let wrong = catalog.derived_projected_crs("TEST_NS", "DERIVED_WRONG");
        assert!(wrong.is_err());
        let wrong = catalog.projected_crs("TEST_NS", "PROJ_WITH_DERIVED_WKT");
        assert!(wrong.is_err());

        let search = catalog.search("TEST_NS");
        let codes = search
            .authority_codes(ObjectType::DerivedProjectedCrs, true)
            .unwrap();
        assert_eq!(codes.len(), 3);
        assert!(codes.contains("DERIVED1"));
        assert_eq!(
            search.description("DERIVED1").unwrap().as_deref(),
            Some("my derived projected crs")
        );
        let list = search.crs_list(&CrsFilter::default()).unwrap();
        let info = list.iter().find(|info| info.id.code() == "DERIVED1");
        let info = info.unwrap();
        assert_eq!(info.id.authority(), "TEST_NS");
        assert_eq!(info.name, "my derived projected crs");
        assert_eq!(info.kind, ObjectType::DerivedProjectedCrs);
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.CoordinateMetadata
#[test]
fn coordinate_metadata_by_code_and_urn() {
    let fake = FakeDatabase::new();
    let wkt = r#"GEOGCRS["WGS 84",
    ENSEMBLE["World Geodetic System 1984 ensemble",
        MEMBER["World Geodetic System 1984 (Transit)"],
        MEMBER["World Geodetic System 1984 (G730)"],
        MEMBER["World Geodetic System 1984 (G873)"],
        MEMBER["World Geodetic System 1984 (G1150)"],
        MEMBER["World Geodetic System 1984 (G1674)"],
        MEMBER["World Geodetic System 1984 (G1762)"],
        MEMBER["World Geodetic System 1984 (G2139)"],
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1]],
        ENSEMBLEACCURACY[2.0]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["geodetic latitude (Lat)",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["geodetic longitude (Lon)",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]],
    USAGE[
        SCOPE["Horizontal component of 3D system."],
        AREA["World."],
        BBOX[-90,-180,90,180]],
    ID["EPSG",4326]]"#;
    fake.connection
        .execute_batch(&format!(
            "INSERT INTO coordinate_metadata VALUES('TEST_NS','TEST','my desc','EPSG',4326,NULL,2020.1,0);
             INSERT INTO coordinate_metadata VALUES('TEST_NS','TEST2','my desc',NULL,NULL,'{wkt}',2021.1,0);
             INSERT INTO coordinate_metadata VALUES('TEST_NS','TEST_NO_EPOCH','my desc','EPSG',4326,NULL,NULL,0);"
        ))
        .unwrap();
    for catalog in open_both(&fake.path()) {
        let wgs84 = catalog.crs(&AuthorityCode::new("EPSG", "4326")).unwrap();
        let read = |code: &str| {
            catalog
                .coordinate_metadata(&AuthorityCode::new("TEST_NS", code))
                .unwrap()
        };
        let check = |found: &CoordinateMetadata, epoch: Option<f64>, criterion| {
            assert!(found.crs().is_equivalent_to(&wgs84, criterion, None));
            match (found.epoch(), epoch) {
                (Some(found), Some(epoch)) => assert!((found - epoch).abs() < 1e-10),
                (found, epoch) => assert_eq!(found, epoch),
            }
        };
        check(&read("TEST"), Some(2020.1), Criterion::Strict);
        check(&read("TEST2"), Some(2021.1), Criterion::Equivalent);
        check(&read("TEST_NO_EPOCH"), None, Criterion::Strict);
        let reader = UserInputReader::new().with_catalog(&catalog);
        let object = reader
            .read("urn:ogc:def:coordinateMetadata:TEST_NS::TEST")
            .unwrap();
        let UserObject::CoordinateMetadata(found) = object else {
            panic!("{object:?}");
        };
        check(&found, Some(2020.1), Criterion::Strict);
    }
}
