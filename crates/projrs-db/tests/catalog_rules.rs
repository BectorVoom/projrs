//! Rules of the catalog that upstream has no unit test for.
//!
//! The made-up rows use the authority `TEST`. Each rule names the function in
//! `factory.cpp` that it comes from.

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, Catalog, CatalogError, ObjectKind};
use projrs_core::coordinate_system::CoordinateSystemKind;
use projrs_core::crs::{Crs, CrsSource, DatumRef, TemporalCrs};
use projrs_core::metadata::Identifier;
use projrs_core::object::{AliasSource, Criterion, ObjectProperties};
use projrs_core::unit::UnitKind;
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};
use projrs_db::object_builder::ObjectValue;

use proj_db::{catalogs, changed, compact, sqlite};

fn test_id(code: &str) -> AuthorityCode {
    AuthorityCode::new("TEST", code)
}

/// The object is there, but broken, and the message names the reason.
#[track_caller]
fn broken<T: std::fmt::Debug>(result: Result<T, CatalogError>, reason: &str) {
    match result {
        Err(error @ CatalogError::Invalid { .. }) => {
            assert!(error.to_string().contains(reason), "{error}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn ogc_time_crs_are_built_in() {
    let day = ("day", 0.0);
    for catalog in catalogs() {
        for (code, name, datum, origin, unit) in [
            (
                "AnsiDate",
                "Ansi Date",
                "Epoch time for the ANSI date (1-Jan-1601, 00h00 UTC) as day 1.",
                "1600-12-31T00:00:00Z",
                day,
            ),
            (
                "JulianDate",
                "Julian Date",
                "The beginning of the Julian period.",
                "-4714-11-24T12:00:00Z",
                day,
            ),
            (
                "UnixTime",
                "Unix Time",
                "Unix epoch",
                "1970-01-01T00:00:00Z",
                ("second", 1.0),
            ),
        ] {
            let crs = catalog.crs(&AuthorityCode::new("OGC", code)).unwrap();
            let Crs::Temporal(crs) = crs else {
                panic!("{crs:?}");
            };
            let crs: TemporalCrs = crs;
            let id = &crs.properties().identifiers()[0];
            assert_eq!((id.code_space(), id.code()), (Some("OGC"), code));
            assert_eq!(crs.properties().name(), name);
            assert_eq!(crs.datum().properties().name(), datum);
            assert_eq!(crs.datum().origin().as_str(), origin);
            assert_eq!(crs.datum().calendar(), "proleptic Gregorian");
            let system = crs.coordinate_system();
            assert_eq!(system.kind(), CoordinateSystemKind::TemporalCount);
            let axis = &system.axes()[0];
            assert_eq!((axis.unit().name(), axis.unit().conversion_to_si()), unit);
            assert_eq!(axis.unit().kind(), UnitKind::Time);
        }
        // "84" is another name of CRS84.
        assert_eq!(
            catalog.crs(&AuthorityCode::new("OGC", "84")).unwrap(),
            catalog.crs(&AuthorityCode::new("OGC", "CRS84")).unwrap()
        );
    }
}

#[test]
fn object_of_every_kind() {
    for catalog in changed(
        "INSERT INTO derived_projected_crs VALUES
            ('TEST','DERIVED','D','','EPSG',4400,'EPSG',32631,'EPSG',16031,NULL,0);
         INSERT INTO engineering_datum VALUES('TEST','ENGINEERING','e',NULL,NULL,NULL,0);
         INSERT INTO geodetic_datum VALUES
            ('TEST','ENSEMBLE','e',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,2.0,NULL,NULL,0);
         INSERT INTO geodetic_datum_ensemble_member VALUES
            ('TEST','ENSEMBLE','EPSG',1166,1),('TEST','ENSEMBLE','EPSG',1152,2);",
    ) {
        let kind = |authority: &str, code: &str| {
            let object = catalog.object(authority, code).unwrap();
            match object {
                ObjectValue::Extent(_) => "extent",
                ObjectValue::Unit(_) => "unit",
                ObjectValue::PrimeMeridian(_) => "prime meridian",
                ObjectValue::Ellipsoid(_) => "ellipsoid",
                ObjectValue::GeodeticDatum(_) => "geodetic datum",
                ObjectValue::VerticalDatum(_) => "vertical datum",
                ObjectValue::EngineeringDatum(_) => "engineering datum",
                ObjectValue::DatumEnsemble(_) => "ensemble",
                ObjectValue::Conversion(_) => "conversion",
                ObjectValue::Operation(_) => "operation",
                ObjectValue::Crs(crs) => crs.kind().name(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(kind("EPSG", "1589"), "extent");
        assert_eq!(kind("ESRI", "109002"), "unit");
        assert_eq!(kind("ESRI", "108900"), "prime meridian");
        assert_eq!(kind("ESRI", "7023"), "ellipsoid");
        assert_eq!(kind("ESRI", "6023"), "geodetic datum");
        assert_eq!(kind("TEST", "ENSEMBLE"), "ensemble");
        assert_eq!(kind("ESRI", "105100"), "vertical datum");
        assert_eq!(kind("TEST", "ENGINEERING"), "engineering datum");
        assert_eq!(kind("EPSG", "5000"), "conversion");
        let crs = |code: &str| catalog.object("EPSG", code).unwrap();
        for code in ["4882", "4873", "5237", "5318", "5800"] {
            let expected = catalog.crs(&AuthorityCode::new("EPSG", code)).unwrap();
            assert_eq!(crs(code), ObjectValue::Crs(expected));
        }
        let derived = catalog.object("TEST", "DERIVED").unwrap();
        assert!(matches!(
            derived,
            ObjectValue::Crs(Crs::DerivedProjected(_))
        ));
        // Upstream finds bodies too, but cannot build them.
        let reason = "unimplemented factory for celestial_body";
        broken(catalog.object("PROJ", "EARTH"), reason);
    }
}

#[test]
fn aliases_belong_to_one_datum() {
    for catalog in changed(
        "INSERT INTO geodetic_datum VALUES
            ('TEST','OLD','Twice',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,1),
            ('TEST','ZNEW','Twice',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,0);
         INSERT INTO alias_name VALUES
            ('geodetic_datum','TEST','OLD','old alias','EPSG'),
            ('geodetic_datum','TEST','ZNEW','new alias','EPSG'),
            ('geodetic_datum','TEST','ZNEW','esri alias','ESRI'),
            ('geodetic_datum','TEST','OLD','shared','EPSG'),
            ('geodetic_datum','TEST','ZNEW','shared','EPSG');",
    ) {
        // A datum in use comes before a deprecated one.
        let aliases = ["new alias", "esri alias", "shared"];
        assert_eq!(catalog.datum_aliases_by_name("Twice"), aliases);
        // An alias of EPSG or PROJ finds its datum, one of ESRI does not.
        assert_eq!(catalog.datum_aliases_by_name("new alias"), aliases);
        assert!(catalog.datum_aliases_by_name("esri alias").is_empty());
        assert!(catalog.datum_aliases_by_name("shared").is_empty());
        assert!(catalog.datum_aliases_by_name("nothing").is_empty());
        let id = Identifier::new("TEST", "OLD");
        assert_eq!(catalog.datum_name(&id).as_deref(), Some("Twice"));
        assert_eq!(catalog.datum_aliases(&id), ["old alias", "shared"]);
    }
}

#[test]
fn datums_are_equal_through_an_alias() {
    for catalog in catalogs() {
        let datum = catalog.geodetic_datum("EPSG", "6269").unwrap();
        let renamed = |name: &str| {
            projrs_core::datum::GeodeticDatum::new(
                ObjectProperties::new(name),
                datum.ellipsoid().clone(),
                datum.prime_meridian().clone(),
            )
        };
        let official = renamed("North American Datum 1983");
        let alias = renamed("NAD83");
        let equal = |a: &projrs_core::datum::GeodeticDatum, b, aliases| {
            a.is_equivalent_to(b, Criterion::Equivalent, aliases)
        };
        assert!(equal(&official, &alias, Some(&catalog)));
        assert!(equal(&alias, &official, Some(&catalog)));
        assert!(!equal(&official, &alias, None));
        assert!(!equal(&official, &renamed("No such alias"), Some(&catalog)));
    }
}

#[test]
fn replacements_of_proj_hide_the_others() {
    for catalog in changed(
        "INSERT INTO deprecation VALUES
            ('geodetic_crs','TEST','A','EPSG',4326,'EPSG'),
            ('geodetic_crs','TEST','A','EPSG',4258,'PROJ'),
            ('geodetic_crs','TEST','A','EPSG',4269,'PROJ'),
            ('geodetic_datum','TEST','D','EPSG',6326,'EPSG');",
    ) {
        let found = catalog
            .non_deprecated(ObjectKind::GeodeticCrs, &test_id("A"))
            .unwrap();
        let epsg = |code| AuthorityCode::new("EPSG", code);
        assert_eq!(found, [epsg("4258"), epsg("4269")]);
        let any = catalog.non_deprecated(ObjectKind::Crs, &test_id("A"));
        assert_eq!(any.unwrap(), found);
        let datum = catalog
            .non_deprecated(ObjectKind::GeodeticDatum, &test_id("D"))
            .unwrap();
        assert_eq!(datum, [epsg("6326")]);
    }
}

#[test]
fn versioned_authorities_have_increasing_priority() {
    for catalog in changed(
        "INSERT INTO versioned_auth_name_mapping VALUES
            ('TEST_HIGH','TEST','high',7),('TEST_LOW','TEST','low',3);",
    ) {
        let names = catalog.versioned_authorities_from_name("TEST").unwrap();
        assert_eq!(names, ["TEST_LOW", "TEST_HIGH"]);
        let parts = catalog.authority_and_version("TEST_LOW").unwrap();
        assert_eq!(parts, Some(("TEST".to_owned(), "low".to_owned())));
        let name = catalog.versioned_authority("TEST", "high").unwrap();
        assert_eq!(name.as_deref(), Some("TEST_HIGH"));
        let name = catalog.versioned_authority("IAU", "2015").unwrap();
        assert_eq!(name.as_deref(), Some("IAU_2015"));
        assert_eq!(catalog.authority_and_version("IAU").unwrap(), None);
        assert_eq!(catalog.versioned_authority("TEST", "x").unwrap(), None);
    }
}

#[test]
fn unreadable_numbers_are_errors() {
    for catalog in changed(
        "INSERT INTO unit_of_measure VALUES('TEST','U','u','length','x',NULL,0);
         INSERT INTO prime_meridian VALUES('TEST','P','p','x','EPSG',9102,0);
         INSERT INTO ellipsoid VALUES
            ('TEST','A','a',NULL,'PROJ','EARTH','x','EPSG',9001,300,NULL,0),
            ('TEST','F','f',NULL,'PROJ','EARTH',6378137,'EPSG',9001,'x',NULL,0),
            ('TEST','B','b',NULL,'PROJ','EARTH',6378137,'EPSG',9001,NULL,'x',0),
            ('TEST','U','u',NULL,'PROJ','EARTH',6378137,'TEST','U',300,NULL,0),
            ('TEST','N','n',NULL,'TEST','NOBODY',6378137,'EPSG',9001,300,NULL,0);
         INSERT INTO geodetic_datum VALUES
            ('TEST','D','d',NULL,'EPSG',7030,'EPSG',8901,NULL,'x',NULL,NULL,NULL,0),
            ('TEST','N','n',NULL,'TEST','N','EPSG',8901,NULL,NULL,NULL,NULL,NULL,0);
         INSERT INTO extent VALUES
            ('TEST','X','x','x',1,NULL,1,2,0),
            ('TEST','Y','y','y',2,1,1,2,0);",
    ) {
        broken(catalog.unit_of_measure("TEST", "U"), "factor");
        broken(catalog.prime_meridian("TEST", "P"), "longitude");
        broken(catalog.ellipsoid("TEST", "A"), "semi-major");
        broken(catalog.ellipsoid("TEST", "F"), "inverse flattening");
        broken(catalog.ellipsoid("TEST", "B"), "semi-minor");
        broken(catalog.ellipsoid("TEST", "U"), "factor");
        broken(catalog.geodetic_datum("TEST", "D"), "epoch");
        broken(catalog.extent("TEST", "X"), "limit");
        broken(catalog.extent("TEST", "Y"), "");
        // Without its body the ellipsoid is not found, but a datum with that
        // ellipsoid is broken.
        let missing = catalog.ellipsoid("TEST", "N").unwrap_err();
        assert!(matches!(missing, CatalogError::NotFound { .. }));
        broken(catalog.geodetic_datum("TEST", "N"), "no ellipsoid found");
    }
}

#[test]
fn usages_follow_the_upstream_query() {
    for catalog in changed(
        "INSERT INTO engineering_datum VALUES('TEST','D','d',NULL,NULL,NULL,0);
         INSERT INTO extent VALUES
            ('TEST','GOOD','g','good',1,2,1,2,0),
            ('TEST','BAD','b','bad',2,1,1,2,0);
         INSERT INTO scope VALUES
            ('TEST','LARGE','For LARGE Scale maps',0),('TEST','OTHER','Other',0);
         INSERT INTO usage VALUES
            ('TEST','1','engineering_datum','TEST','D','TEST','GOOD','TEST','OTHER'),
            ('TEST','2','engineering_datum','TEST','D','TEST','GOOD','TEST','LARGE'),
            ('TEST','3','engineering_datum','TEST','D','TEST','BAD','TEST','OTHER'),
            ('TEST','4','engineering_datum','TEST','D','TEST','MISSING','TEST','OTHER'),
            ('TEST','5','engineering_datum','TEST','D','TEST','GOOD','TEST','MISSING'),
            ('TEST','6','engineering_datum','TEST','D','PROJ','EXTENT_UNKNOWN','TEST','OTHER'),
            ('TEST','7','engineering_datum','TEST','D','TEST','GOOD','PROJ','SCOPE_UNKNOWN');",
    ) {
        let datum = catalog.engineering_datum("TEST", "D").unwrap();
        let scopes: Vec<_> = datum
            .domains()
            .iter()
            .map(|domain| domain.scope())
            .collect();
        assert_eq!(scopes, [Some("For LARGE Scale maps"), Some("Other")]);
    }
}

#[test]
fn unnamed_conversions_take_the_name_of_the_crs() {
    for catalog in changed(
        "CREATE TEMP TABLE copy AS SELECT * FROM conversion_table
            WHERE auth_name = 'EPSG' AND code = 16031;
         UPDATE copy SET auth_name = 'TEST', code = 'C', name = 'unnamed';
         INSERT INTO conversion_table SELECT * FROM copy;
         INSERT INTO projected_crs VALUES
            ('TEST','P','My CRS','','EPSG',4400,'EPSG',4326,'TEST','C',NULL,0);
         INSERT INTO derived_projected_crs VALUES
            ('TEST','D','My derived','','EPSG',4400,'EPSG',32631,'TEST','C',NULL,0);",
    ) {
        let conversion = catalog.conversion("TEST", "C").unwrap();
        assert_eq!(conversion.properties().name(), "unnamed");
        let crs = catalog.projected_crs("TEST", "P").unwrap();
        assert_eq!(crs.conversion().properties().name(), "My CRS");
        assert_eq!(crs.conversion().values(), conversion.values());
        let crs = catalog.derived_projected_crs("TEST", "D").unwrap();
        assert_eq!(crs.conversion().properties().name(), "My derived");
        let base = catalog.projected_crs("EPSG", "32631").unwrap();
        assert_eq!(crs.base(), &base);
    }
}

#[test]
fn types_need_their_coordinate_system() {
    for catalog in changed(
        "INSERT INTO geodetic_crs VALUES
            ('TEST','A','a','','geographic 2D','EPSG',6500,'EPSG',6326,NULL,0),
            ('TEST','B','b','','geocentric','EPSG',6422,'EPSG',6326,NULL,0),
            ('TEST','C','c','','other','EPSG',6422,'EPSG',6326,NULL,0),
            ('TEST','D','d','','geocentric','EPSG',6500,'EPSG',6326,NULL,0);
         INSERT INTO vertical_crs VALUES
            ('TEST','V','v','','EPSG',6422,'EPSG',5100,0);
         INSERT INTO projected_crs VALUES
            ('TEST','P','p','','EPSG',6422,'EPSG',4326,'EPSG',16031,NULL,0);",
    ) {
        for code in ["A", "B", "C"] {
            broken(catalog.geodetic_crs("TEST", code), "unsupported");
        }
        assert!(catalog.geodetic_crs("TEST", "D").unwrap().is_geocentric());
        broken(catalog.vertical_crs("TEST", "V"), "unsupported");
        broken(catalog.projected_crs("TEST", "P"), "");
    }
}

#[test]
fn compound_crs_have_no_compound_part() {
    for catalog in changed(
        "INSERT INTO compound_crs VALUES
            ('TEST','LOOP','loop','','TEST','LOOP','EPSG',3855,0),
            ('TEST','DEEP','deep','','EPSG',6871,'EPSG',3855,0);",
    ) {
        for code in ["LOOP", "DEEP"] {
            let reason = "unhandled CRS type: compound";
            broken(catalog.compound_crs("TEST", code), reason);
            broken(catalog.crs(&test_id(code)), reason);
        }
    }
}

#[test]
fn some_conversions_are_in_the_table_of_transformations() {
    for catalog in catalogs() {
        // Height Depth Reversal, without parameters.
        let conversion = catalog.conversion("EPSG", "7982").unwrap();
        assert_eq!(conversion.properties().name(), "HKPD height to HKPD depth");
        assert_eq!(conversion.method().epsg_code(), Some(1068));
        assert!(conversion.values().is_empty());
        // A vertical offset is a transformation.
        let error = catalog.conversion("EPSG", "5447").unwrap_err();
        assert!(matches!(error, CatalogError::NotFound { .. }), "{error}");
    }
}

#[test]
fn text_definitions_take_the_properties_of_the_row() {
    let options = WktOptions::new(WktVersion::Wkt2_2019);
    let text = |crs: Crs| crs.to_wkt(&options).unwrap().replace('\'', "''");
    let catalog = sqlite();
    let find = |authority: &str, code: &str| {
        catalog
            .crs(&AuthorityCode::new(authority, code))
            .unwrap_or_else(|error| panic!("{error}"))
    };
    let bound = |crs: Crs| {
        projrs_core::crs::BoundCrs::from_towgs84(crs, &[1.0, 2.0, 3.0])
            .map(Crs::Bound)
            .unwrap()
    };
    let geographic = find("EPSG", "4269");
    let spherical = find("IAU_2015", "19902");
    let projected = find("EPSG", "26931");
    let sql = format!(
        "INSERT INTO geodetic_crs VALUES
            ('TEST','G','mine','notes','geographic 2D',NULL,NULL,NULL,NULL,'{}',0),
            ('TEST','S','mine','','other',NULL,NULL,NULL,NULL,'{}',0),
            ('TEST','B','mine','','geographic 2D',NULL,NULL,NULL,NULL,'{}',0),
            ('TEST','W','mine','','geographic 2D',NULL,NULL,NULL,NULL,'{}',0);
         INSERT INTO projected_crs VALUES
            ('TEST','P','mine','',NULL,NULL,NULL,NULL,NULL,NULL,'{}',0),
            ('TEST','Q','mine','',NULL,NULL,NULL,NULL,NULL,NULL,'{}',0);",
        text(geographic.clone()),
        text(spherical.clone()),
        text(bound(geographic.clone())),
        text(projected.clone()),
        text(projected.clone()),
        text(bound(projected.clone())),
    );
    for catalog in changed(&sql) {
        let crs = catalog.geodetic_crs("TEST", "G").unwrap();
        assert_eq!(crs.properties().name(), "mine");
        assert_eq!(crs.properties().remarks(), "notes");
        assert_eq!(crs.properties().identifiers()[0].code(), "G");
        // Other coordinate systems keep the CRS as it was read.
        let crs = catalog.geodetic_crs("TEST", "S").unwrap();
        assert_eq!(crs.properties().name(), spherical.properties().name());
        broken(catalog.geodetic_crs("TEST", "W"), "does not define");
        let crs = catalog.projected_crs("TEST", "P").unwrap();
        assert_eq!(crs.properties().name(), "mine");
        // A bound CRS gives its base, which remembers the transformation.
        let crs = catalog.geodetic_crs("TEST", "B").unwrap();
        assert_eq!(crs.properties().name(), "mine");
        assert!(
            Crs::Geodetic((*crs).clone())
                .canonical_bound_crs()
                .is_some()
        );
        let crs = catalog.projected_crs("TEST", "Q").unwrap();
        assert_eq!(crs.properties().name(), "mine");
        assert!(
            Crs::Projected((*crs).clone())
                .canonical_bound_crs()
                .is_some()
        );
        let stored = catalog.text_definition("TEST", "projected_crs", "P");
        assert_eq!(stored.unwrap(), projected.to_wkt(&options).unwrap());
    }
}

#[test]
fn proj_string_definitions_are_read() {
    // Upstream: factory.cpp createCoordinateReferenceSystem / createFromUserInput
    // reads text_definition rows through the PROJ string parser when the text is
    // a PROJ string.
    for catalog in changed(
        "INSERT INTO geodetic_crs VALUES
            ('TEST','G','g',NULL,'geographic 2D',NULL,NULL,NULL,NULL,
             '+proj=longlat +datum=WGS84 +no_defs +type=crs',0);
         INSERT INTO projected_crs VALUES
            ('TEST','P','p','',NULL,NULL,'EPSG','4326',NULL,NULL,
             '+proj=utm +zone=32 +datum=WGS84 +units=m +no_defs +type=crs',0);",
    ) {
        let geodetic = catalog.geodetic_crs("TEST", "G").unwrap();
        let wgs84 = catalog.crs(&AuthorityCode::new("EPSG", "4326")).unwrap();
        assert!(geodetic.is_geographic());
        assert_eq!(geodetic.coordinate_system().axes().len(), 2);
        assert!(Crs::Geodetic((*geodetic).clone()).is_equivalent_to(
            &wgs84,
            Criterion::EquivalentExceptAxisOrder,
            None
        ));

        let projected = catalog.projected_crs("TEST", "P").unwrap();
        assert_eq!(projected.coordinate_system().axes().len(), 2);
        let Crs::Geodetic(base) = &wgs84 else {
            panic!("expected geodetic CRS")
        };
        assert!(projected.base().is_equivalent_to(
            base,
            Criterion::EquivalentExceptAxisOrder,
            None
        ));
    }
}

// Upstream's own test is in `tmp_database.rs`.
#[test]
fn coordinate_metadata_rows() {
    let options = WktOptions::new(WktVersion::Wkt2_2019);
    let wgs84 = sqlite().crs(&AuthorityCode::new("EPSG", "4326")).unwrap();
    let wkt = wgs84.to_wkt(&options).unwrap();
    for catalog in changed(&format!(
        "INSERT INTO coordinate_metadata VALUES
            ('TEST','TEST','my desc','EPSG',4326,NULL,2020.1,0),
            ('TEST','TEST2','my desc',NULL,NULL,'{wkt}',2021.1,0),
            ('TEST','TEST_NO_EPOCH','my desc','EPSG',4326,NULL,NULL,0),
            ('TEST','BAD_EPOCH','my desc','EPSG',4326,NULL,'x',0),
            ('TEST','BAD_CRS','my desc','EPSG',-1,NULL,NULL,0);"
    )) {
        for (code, epoch) in [
            ("TEST", Some(2020.1)),
            ("TEST2", Some(2021.1)),
            ("TEST_NO_EPOCH", None),
        ] {
            let found = catalog.coordinate_metadata(&test_id(code)).unwrap();
            assert_eq!(found.epoch(), epoch, "{code}");
            assert!(
                found
                    .crs()
                    .is_equivalent_to(&wgs84, Criterion::Equivalent, None)
            );
        }
        broken(catalog.coordinate_metadata(&test_id("BAD_EPOCH")), "epoch");
        broken(catalog.coordinate_metadata(&test_id("BAD_CRS")), "no CRS");
        let error = catalog.coordinate_metadata(&test_id("-1")).unwrap_err();
        assert!(matches!(error, CatalogError::NotFound { .. }));
    }
}

#[test]
fn geographic_crs_by_name() {
    for catalog in catalogs() {
        let find = |name, axes| CrsSource::geographic_crs(&catalog, "EPSG", name, axes);
        let code = |name, axes| {
            let crs = find(name, axes).unwrap();
            crs.properties().identifiers()[0].code().to_owned()
        };
        assert_eq!(code("WGS 84", 2), "4326");
        assert_eq!(code("WGS 84", 3), "4979");
        assert!(find("No such name", 2).is_none());
    }
}

#[test]
fn threads_share_a_catalog() {
    let catalog = Arc::new(compact());
    let expected = sqlite().projected_crs("EPSG", "32631").unwrap();
    assert!(matches!(expected.base().datum(), DatumRef::Ensemble(_)));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let (catalog, expected) = (Arc::clone(&catalog), Arc::clone(&expected));
            std::thread::spawn(move || {
                for _ in 0..25 {
                    assert_eq!(catalog.projected_crs("EPSG", "32631").unwrap(), expected);
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}

// `createCoordinateMetadata` does not add `+type=crs` to a text definition, as
// the factory functions of CRSs do.
#[test]
fn coordinate_metadata_reads_its_text_as_it_is() {
    for catalog in changed(
        "INSERT INTO coordinate_metadata VALUES
            ('TEST','TYPED','m',NULL,NULL,'+proj=longlat +datum=WGS84 +type=crs',NULL,0),
            ('TEST','UNTYPED','m',NULL,NULL,'+proj=longlat +datum=WGS84',NULL,0);",
    ) {
        let found = catalog.coordinate_metadata(&test_id("TYPED")).unwrap();
        assert!(matches!(found.crs(), Crs::Geodetic(_)));
        broken(
            catalog.coordinate_metadata(&test_id("UNTYPED")),
            "does not define a CRS",
        );
    }
}

// Upstream's `RecursionDetector` counts `createCoordinateMetadata` also when the
// row names its CRS by code.
#[test]
fn coordinate_metadata_counts_as_a_recursive_call() {
    for catalog in changed(
        "INSERT INTO geodetic_crs VALUES
            ('TEST','OUTER','o',NULL,'geographic 2D',NULL,NULL,NULL,NULL,'TEST:INNER',0);
         INSERT INTO geodetic_crs VALUES
            ('TEST','INNER','i',NULL,'geographic 2D',NULL,NULL,NULL,NULL,
             '+proj=longlat +datum=WGS84',0);
         INSERT INTO coordinate_metadata VALUES
            ('TEST','OUTER','m','TEST','OUTER',NULL,NULL,0),
            ('TEST','INNER','m','TEST','INNER',NULL,NULL,0);",
    ) {
        broken(
            catalog.coordinate_metadata(&test_id("OUTER")),
            "recursive calls",
        );
        catalog.coordinate_metadata(&test_id("INNER")).unwrap();
        // Without the metadata, the same CRS is within the limit.
        catalog.geodetic_crs("TEST", "OUTER").unwrap();
    }
}
