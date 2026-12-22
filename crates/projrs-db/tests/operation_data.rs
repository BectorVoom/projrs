// Upstream: PROJ/test/unit/test_factory.cpp

//! The branches that build operations, with all operations of the database.
//!
//! The expected values are those of upstream on the same database.

#![allow(clippy::unwrap_used, clippy::panic)]

mod operation_helpers;
mod proj_db;

use operation_helpers::{build, concatenated, file, numbers, transformation};
use proj_db::{Rows, catalogs, changed};
use projrs_core::catalog::CatalogError;
use projrs_core::conversion::{CoordinateOperation, ParameterValue};
use projrs_db::object_builder::{ObjectCatalog, ObjectValue};
use projrs_db::row::{RowSource, TableId, Value};

/// Upstream refuses these: their CRSs do not chain, and three have no value
/// for a parameter.
const REFUSED: [&str; 12] = [
    "10095", "10096", "10097", "11005", "11206", "11398", "8422", "8481", "8482", "8565", "8566",
    "8572",
];

const TABLES: [(TableId, usize); 4] = [
    (TableId::HelmertTransformationTable, 2927),
    (TableId::GridTransformation, 1195),
    (TableId::OtherTransformation, 592),
    (TableId::ConcatenatedOperation, 394),
];

fn text(value: &Value) -> String {
    match value {
        Value::Text(text) => text.to_string(),
        Value::Integer(number) => number.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn every_operation_from_both_sources() {
    let catalogs = catalogs();
    for use_proj_names in [false, true] {
        let mut refused = Vec::new();
        for (table, count) in TABLES {
            let rows = catalogs[0].rows().scan(table).unwrap();
            assert_eq!(rows.len(), count, "{table:?}");
            for row in &rows {
                let (authority, code) = (text(row.value(0)), text(row.value(1)));
                let [a, b] = catalogs
                    .each_ref()
                    .map(|catalog| catalog.coordinate_operation(&authority, &code, use_proj_names));
                match (a, b) {
                    (Ok(a), Ok(b)) => assert_eq!(a, b, "{authority}:{code}"),
                    (Err(a), Err(b)) => {
                        assert_eq!(a.to_string(), b.to_string(), "{authority}:{code}");
                        assert_eq!(authority, "EPSG");
                        refused.push(code);
                    }
                    (a, b) => panic!("{authority}:{code}: {a:?} {b:?}"),
                }
            }
        }
        refused.sort();
        assert_eq!(refused, REFUSED);
    }
}

fn with_proj_names(catalog: &ObjectCatalog<Rows>, code: &str) -> CoordinateOperation {
    catalog.coordinate_operation("EPSG", code, true).unwrap()
}

#[test]
fn grid_names_of_proj() {
    for catalog in catalogs() {
        // A velocity grid of a point motion.
        let operation = with_proj_names(&catalog, "9483");
        let CoordinateOperation::PointMotion(motion) = &operation else {
            panic!("no point motion: {operation:?}");
        };
        let grid = ParameterValue::FileName("ca_nrc_NAD83v70VG.tif".into());
        assert_eq!(motion.values()[0].value, grid);
        // A file that gives the opposite direction.
        let operation = with_proj_names(&catalog, "9890");
        assert!(matches!(operation, CoordinateOperation::Inverse(_)));
        assert_eq!(operation.source_crs(), build(&catalog, "9890").source_crs());
        assert_eq!(
            operation.properties().name(),
            "ETRS89-FRA [RGF93 v2] to NTF (2)"
        );
        let id = &operation.properties().identifiers()[0].clone();
        assert_eq!(
            (id.code_space(), id.code()),
            (Some("DERIVED_FROM(EPSG)"), "9890")
        );

        // NADCON5 has one method of PROJ.
        let operation = transformation(with_proj_names(&catalog, "8546"));
        assert_eq!(
            operation.method().properties().name(),
            "GENERAL_SHIFT_GTIFF"
        );
        assert_eq!(
            file(&operation, 8656),
            "us_noaa_nadcon5_sg1952_nad83_1986_stgeorge.tif"
        );

        // Two files, and the other parameters stay.
        let operation = transformation(with_proj_names(&catalog, "10811"));
        assert_eq!(file(&operation, 8727), "no_kv_NKGETRF14_EPSG7922_2000.tif");
        assert_eq!(file(&operation, 1050), "eur_nkg_nkgrf17vel.tif");
        assert_eq!(numbers(&operation, &[1068, 1069]), [2000.0, 1995.0]);

        let operation = transformation(with_proj_names(&catalog, "11313"));
        assert_eq!(file(&operation, 1050), "eur_nkg_nkgrf17vel.tif");
        assert_eq!(operation.values().len(), 10);

        let operation = transformation(with_proj_names(&catalog, "5409"));
        assert_eq!(file(&operation, 8732), "us_noaa_vertconw.tif");

        let operation = transformation(with_proj_names(&catalog, "9084"));
        assert_eq!(file(&operation, 1050), "nz_linz_nzgd2000-20000101.json");
    }
}

#[test]
fn inverses_with_other_values() {
    for catalog in catalogs() {
        let inverse = transformation(build(&catalog, "1055").inverse().unwrap());
        assert_eq!(inverse.method().epsg_code(), Some(9603));
        assert_eq!(numbers(&inverse, &[8605, 8606, 8607]), [145.7, 249.1, -1.5]);
        assert_eq!(
            inverse.properties().name(),
            "Inverse of Ain el Abd to WGS 84 (3)"
        );

        let inverse = transformation(build(&catalog, "1884").inverse().unwrap());
        assert_eq!(numbers(&inverse, &[8602]), [17.666666666666668]);
        assert_eq!(inverse.accuracies()[0].value(), "0");

        // Without such a rule, the same data is used backwards.
        let forward = build(&catalog, "8364");
        let inverse = forward.inverse().unwrap();
        assert!(matches!(inverse, CoordinateOperation::Inverse(_)));
        assert_eq!(inverse.source_crs(), forward.target_crs());
        assert_eq!(inverse.inverse().unwrap(), forward);
    }
}

#[test]
fn inverse_of_a_proj_string() {
    for catalog in catalogs() {
        let chain = concatenated(
            catalog
                .coordinate_operation("NKG", "ITRF2000_TO_DK", false)
                .unwrap(),
        );
        let found = chain.operations().iter().any(|step| {
            matches!(step, CoordinateOperation::ProjBased(operation)
            if operation.proj_string().starts_with(
                "+proj=pipeline +step +inv +proj=deformation +t_epoch=2000.0"
            ))
        });
        assert!(found, "{chain:?}");
    }
}

/// An other transformation from EPSG:4326 to itself.
fn other(code: &str, method: &str, definition: &str) -> String {
    format!(
        "INSERT INTO other_transformation (auth_name, code, name, method_auth_name, method_code, \
         method_name, source_crs_auth_name, source_crs_code, target_crs_auth_name, \
         target_crs_code, deprecated) VALUES ('OTHER', '{code}', 'name', 'PROJ', '{method}', \
         '{definition}', 'EPSG', 4326, 'EPSG', 4326, 0);"
    )
}

fn broken(catalog: &ObjectCatalog<Rows>, authority: &str, code: &str, reason: &str) {
    let error = catalog
        .coordinate_operation(authority, code, false)
        .unwrap_err();
    assert!(matches!(error, CatalogError::Invalid { .. }), "{error:?}");
    assert!(error.to_string().contains(reason), "{error}");
}

#[test]
fn broken_rows() {
    let sql = [
        other("STRING", "PROJString", "+proj=pipeline +proj=pipeline"),
        "INSERT INTO concatenated_operation VALUES
            ('OTHER','NESTED','n',NULL,'EPSG',4326,'EPSG',4326,NULL,NULL,0),
            ('OTHER','HALF','h',NULL,'EPSG',4326,'EPSG',4326,NULL,NULL,0),
            ('OTHER','ONE','o',NULL,'EPSG',4326,'EPSG',4326,NULL,NULL,0);
         INSERT INTO concatenated_operation_step VALUES
            ('OTHER','NESTED',1,'EPSG',3896,NULL),
            ('OTHER','HALF',1,'EPSG',1618,'forward'),
            ('OTHER','HALF',2,'EPSG',1618,NULL),
            ('OTHER','ONE',1,'EPSG',1618,NULL);"
            .to_owned(),
    ]
    .concat();
    for catalog in changed(&sql) {
        broken(&catalog, "OTHER", "STRING", "not a PROJ string");
        broken(&catalog, "OTHER", "NESTED", "cannot be a concatenated");
        broken(&catalog, "OTHER", "HALF", "not all steps have a defined");
        broken(&catalog, "OTHER", "ONE", "");
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_proj_based_transformation
// Partial: the search between two CRSs (lines 2857-2862) is a part of Phase 2.
// The operation is built by its code.
#[test]
fn proj_based_transformation() {
    let sql = other(
        "FOO",
        "PROJString",
        "+proj=pipeline +ellps=WGS84 +step +proj=longlat",
    );
    for catalog in changed(&sql) {
        let operation = catalog.coordinate_operation("OTHER", "FOO", false).unwrap();
        let CoordinateOperation::ProjBased(operation) = operation else {
            panic!("{operation:?}");
        };
        assert_eq!(
            operation.proj_string(),
            "+proj=pipeline +ellps=WGS84 +step +proj=longlat"
        );
    }
}

/// The WKT of upstream's test, without the line breaks.
const WKT: &str = r#"COORDINATEOPERATION["My WKT string based op",
    SOURCECRS[GEODCRS["unknown",DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,LENGTHUNIT["metre",1]],ID["EPSG",6326]],
        PRIMEM["Greenwich",0,ANGLEUNIT["degree",0.0174532925199433],ID["EPSG",8901]],
        CS[ellipsoidal,2],AXIS["geodetic latitude (Lat)",north],
        AXIS["geodetic longitude (Lon)",east],ANGLEUNIT["degree",0.0174532925199433]]],
    TARGETCRS[GEODCRS["unknown",DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,LENGTHUNIT["metre",1]],ID["EPSG",6326]],
        PRIMEM["Greenwich",0,ANGLEUNIT["degree",0.0174532925199433],ID["EPSG",8901]],
        CS[ellipsoidal,2],AXIS["geodetic latitude (Lat)",north],
        AXIS["geodetic longitude (Lon)",east],ANGLEUNIT["degree",0.0174532925199433]]],
    METHOD["Geocentric translations (geog2D domain)"],
    PARAMETER["X-axis translation",1,UNIT["metre",1]],
    PARAMETER["Y-axis translation",2,UNIT["metre",1]],
    PARAMETER["Z-axis translation",3,UNIT["metre",1]]]"#;

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_wkt_based_transformation
// Partial: the search between two CRSs (lines 2911-2916) and the PROJ string of
// the result (2917-2923) are parts of Phase 2. The operation is built by its
// code.
#[test]
fn wkt_based_transformation() {
    for catalog in changed(&other("FOO", "WKT", WKT)) {
        let operation =
            transformation(catalog.coordinate_operation("OTHER", "FOO", false).unwrap());
        assert_eq!(operation.properties().name(), "My WKT string based op");
        assert_eq!(operation.source_crs().properties().epsg_code(), Some(4326));
        let values: Vec<_> = operation
            .values()
            .iter()
            .map(|entry| match &entry.value {
                ParameterValue::Measure(measure) => measure.value(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(values, [1.0, 2.0, 3.0]);
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_wkt_based_transformation_not_wkt
// Partial: upstream raises the error in the search between two CRSs of Phase 2.
#[test]
fn text_that_is_not_wkt() {
    for catalog in changed(&other("FOO", "WKT", "invalid_wkt")) {
        broken(&catalog, "OTHER", "FOO", "");
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_wkt_based_transformation_not_co_wkt
// Partial: upstream raises the error in the search between two CRSs of Phase 2.
#[test]
fn wkt_that_is_not_an_operation() {
    for catalog in changed(&other("FOO", "WKT", "LOCAL_CS[\"foo\"]")) {
        broken(
            &catalog,
            "OTHER",
            "FOO",
            "does not express a coordinate operation",
        );
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_test_inversion_first_and_last_steps_of_concat_op
#[test]
fn inversion_of_first_and_last_step() {
    // Upstream uses a database with only these rows. Here the rows are added to
    // the real one, whose EPSG:4326 they use.
    let row = |code: &str, source: &str, target: &str, offset: &str| {
        format!(
            "INSERT INTO other_transformation (auth_name, code, name, method_auth_name, \
             method_code, method_name, source_crs_auth_name, source_crs_code, \
             target_crs_auth_name, target_crs_code, accuracy, param1_auth_name, param1_code, \
             param1_name, param1_value, param1_uom_auth_name, param1_uom_code, deprecated) VALUES \
             ('EPSG','{code}','{code}','EPSG','9601','Longitude rotation','EPSG','{source}',\
             'EPSG','{target}',0.0,'EPSG','8602','Longitude offset',{offset},'EPSG','9110',0);"
        )
    };
    let sql = [
        "INSERT INTO geodetic_datum VALUES('EPSG','OTHER_DATUM','Other datum','','EPSG','7030',\
         'EPSG','8901',NULL,NULL,NULL,'my anchor',NULL,0);
         INSERT INTO geodetic_crs VALUES('EPSG','OTHER_GEOG_CRS','OTHER_GEOG_CRS',NULL,\
         'geographic 2D','EPSG','6422','EPSG','OTHER_DATUM',NULL,0);"
            .to_owned(),
        row("4326_TO_OTHER_GEOG_CRS", "4326", "OTHER_GEOG_CRS", "-17.4"),
        row("OTHER_GEOG_CRS_TO_4326", "OTHER_GEOG_CRS", "4326", "17.4"),
        "INSERT INTO concatenated_operation VALUES('EPSG','DUMMY_CONCATENATED_2',\
         'dummy_concatenated_2',NULL,'EPSG','4326','EPSG','4326',NULL,NULL,0);
         INSERT INTO concatenated_operation_step VALUES
            ('EPSG','DUMMY_CONCATENATED_2',1,'EPSG','OTHER_GEOG_CRS_TO_4326',NULL),
            ('EPSG','DUMMY_CONCATENATED_2',2,'EPSG','4326_TO_OTHER_GEOG_CRS',NULL);"
            .to_owned(),
    ]
    .concat();
    for catalog in changed(&sql) {
        let object = catalog.object("EPSG", "DUMMY_CONCATENATED_2").unwrap();
        assert!(matches!(
            object,
            ObjectValue::Operation(operation)
                if matches!(*operation, CoordinateOperation::Concatenated(_))
        ));
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.check_fixup_direction_concatenated_inverse_map_projection
// Partial: the PROJ string of the result (line 3985) is a text format of Phase 2.
// The directions of the steps are checked.
#[test]
fn directions_of_map_projections_in_a_chain() {
    let noop = |code: &str, crs: &str| {
        format!(
            "INSERT INTO other_transformation (auth_name, code, name, method_auth_name, \
             method_code, method_name, source_crs_auth_name, source_crs_code, \
             target_crs_auth_name, target_crs_code, accuracy, deprecated) VALUES \
             ('EPSG','{code}','{code}','PROJ','PROJString','+proj=noop','EPSG',{crs},\
             'EPSG',{crs},0.0,0);"
        )
    };
    let steps: Vec<String> = [
        "16031",
        "NOOP_32631",
        "16031",
        "NOOP_4326",
        "16031",
        "NOOP_32631",
        "16031",
    ]
    .iter()
    .zip(1..)
    .map(|(code, number)| format!("('EPSG','TEST_CONCATENATED',{number},'EPSG','{code}',NULL)"))
    .collect();
    let sql = [
        noop("NOOP_32631", "32631"),
        noop("NOOP_4326", "4326"),
        "INSERT INTO concatenated_operation VALUES('EPSG','TEST_CONCATENATED','name',NULL,\
         'EPSG','4326','EPSG','4326',NULL,NULL,0);"
            .to_owned(),
        format!(
            "INSERT INTO concatenated_operation_step VALUES {};",
            steps.join(",")
        ),
    ]
    .concat();
    for catalog in changed(&sql) {
        let chain = concatenated(build(&catalog, "TEST_CONCATENATED"));
        let ends: Vec<_> = chain
            .operations()
            .iter()
            .map(|step| step.target_crs().unwrap().properties().name())
            .collect();
        let (geographic, projected) = ("WGS 84", "WGS 84 / UTM zone 31N");
        assert_eq!(
            ends,
            [
                projected, projected, geographic, geographic, projected, projected, geographic
            ]
        );
    }
}
