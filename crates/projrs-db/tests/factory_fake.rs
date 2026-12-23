// Upstream: PROJ/test/unit/test_factory.cpp

//! Upstream's searches and operations on a database with fake rows.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used, clippy::panic)]

mod fake_database;
mod operation_helpers;
mod proj_db;

use std::sync::Arc;

use fake_database::FakeDatabase;
use operation_helpers::{concatenated, proj_string};
use proj_db::{Rows, open_both};
use projrs_core::catalog::{
    AuthorityCode, Catalog, CatalogError, Intermediates, OperationCatalog, OperationPair,
    OperationQuery,
};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::Crs;
use projrs_db::object_builder::{ObjectCatalog, ObjectValue};
use projrs_ops::planner::{IntermediateUse, OperationPlanner, PlannerBuilder, SpatialCriterion};

/// Upstream's fake EPSG database with more rows, over both row sources.
fn fake(sql: &str) -> (FakeDatabase, [ObjectCatalog<Rows>; 2]) {
    let fake = FakeDatabase::new();
    fake.connection.execute_batch(sql).unwrap();
    let catalogs = open_both(&fake.path());
    (fake, catalogs)
}

fn id(authority: &str, code: &str) -> AuthorityCode {
    AuthorityCode::new(authority, code)
}

fn query(authority: &str) -> OperationQuery {
    OperationQuery {
        authority: authority.to_owned(),
        ..OperationQuery::default()
    }
}

/// The operations from EPSG:4326 to itself of the authority `OTHER`.
fn from_4326_to_4326(
    catalog: &ObjectCatalog<Rows>,
) -> Result<Vec<CoordinateOperation>, CatalogError> {
    let crs = id("EPSG", "4326");
    catalog.operations(Some(&crs), &crs, &query("OTHER"))
}

fn names(operations: &[CoordinateOperation]) -> Vec<String> {
    operations
        .iter()
        .map(|operation| operation.properties().name().to_owned())
        .collect()
}

/// An operation from EPSG:4326 to itself that a text gives.
fn other(method: &str, name: &str, definition: &str) -> String {
    format!(
        "INSERT INTO other_transformation (auth_name, code, name, method_auth_name, method_code, \
         method_name, source_crs_auth_name, source_crs_code, target_crs_auth_name, \
         target_crs_code, accuracy, deprecated) VALUES ('OTHER', 'FOO', '{name}', 'PROJ', \
         '{method}', '{definition}', 'EPSG', '4326', 'EPSG', '4326', 0.0, 0);
         INSERT INTO usage VALUES ('OTHER', 'other_transformation_FOO_usage', \
         'other_transformation', 'OTHER', 'FOO', 'EPSG', '1262', 'EPSG', '1024');"
    )
}

const WKT: &str = r#"COORDINATEOPERATION["My WKT string based op",
    SOURCECRS[
        GEODCRS["unknown",
            DATUM["World Geodetic System 1984",
                ELLIPSOID["WGS 84",6378137,298.257223563,
                    LENGTHUNIT["metre",1]],
                ID["EPSG",6326]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8901]],
            CS[ellipsoidal,2],
                AXIS["geodetic latitude (Lat)",north],
                AXIS["geodetic longitude (Lon)",east],
                ANGLEUNIT["degree",0.0174532925199433]]],
    TARGETCRS[
        GEODCRS["unknown",
            DATUM["World Geodetic System 1984",
                ELLIPSOID["WGS 84",6378137,298.257223563,
                    LENGTHUNIT["metre",1]],
                ID["EPSG",6326]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8901]],
            CS[ellipsoidal,2],
                AXIS["geodetic latitude (Lat)",north],
                AXIS["geodetic longitude (Lon)",east],
                ANGLEUNIT["degree",0.0174532925199433]]],
    METHOD["Geocentric translations (geog2D domain)"],
    PARAMETER["X-axis translation",1,UNIT["metre",1]],
    PARAMETER["Y-axis translation",2,UNIT["metre",1]],
    PARAMETER["Z-axis translation",3,UNIT["metre",1]]]"#;

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_proj_based_transformation
#[test]
fn proj_based_transformation() {
    let definition = "+proj=pipeline +ellps=WGS84 +step +proj=longlat";
    let sql = other("PROJString", "My PROJ string based op", definition);
    for catalog in fake(&sql).1 {
        let found = from_4326_to_4326(&catalog).unwrap();
        assert_eq!(names(&found), ["My PROJ string based op"]);
        assert_eq!(proj_string(&found[0]), definition);
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_wkt_based_transformation
#[test]
fn wkt_based_transformation() {
    let sql = other("WKT", "My WKT string based op", WKT);
    for catalog in fake(&sql).1 {
        let found = from_4326_to_4326(&catalog).unwrap();
        assert_eq!(names(&found), ["My WKT string based op"]);
        assert_eq!(
            proj_string(&found[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=WGS84 +step +proj=helmert +x=1 +y=2 +z=3 +step +inv +proj=cart +ellps=WGS84 +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
        );
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_wkt_based_transformation_not_wkt
#[test]
fn text_that_is_not_wkt() {
    let sql = other("WKT", "My WKT string based op", "invalid_wkt");
    for catalog in fake(&sql).1 {
        let error = from_4326_to_4326(&catalog).unwrap_err();
        assert!(matches!(error, CatalogError::Invalid { .. }), "{error:?}");
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_wkt_based_transformation_not_co_wkt
#[test]
fn wkt_that_is_not_an_operation() {
    let sql = other("WKT", "My WKT string based op", "LOCAL_CS[\"foo\"]");
    for catalog in fake(&sql).1 {
        let error = from_4326_to_4326(&catalog).unwrap_err();
        assert!(matches!(error, CatalogError::Invalid { .. }), "{error:?}");
        let text = error.to_string();
        assert!(
            text.contains("does not express a coordinate operation"),
            "{text}"
        );
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_test_sorting_of_coordinate_operations
#[test]
fn sorting_of_operations() {
    for catalog in fake(include_str!("data/sorting_operations.sql")).1 {
        let found = from_4326_to_4326(&catalog).unwrap();
        assert_eq!(
            names(&found),
            [
                "TRANSFORMATION_1M",
                "TRANSFORMATION_10M",
                "TRANSFORMATION_1M_SMALL_EXTENT"
            ]
        );
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_test_with_fake_EPSG_and_OTHER_database
#[test]
fn operations_of_two_authorities() {
    let count = |catalog: &ObjectCatalog<Rows>, source: AuthorityCode, target, authority| {
        catalog
            .operations(Some(&source), &target, &query(authority))
            .unwrap()
            .len()
    };
    let (other_4326, utm) = (id("OTHER", "OTHER_4326"), id("OTHER", "OTHER_32631"));
    for catalog in fake(include_str!("data/other_crs.sql")).1 {
        for (authority, expected) in [("", 1), ("EPSG", 1), ("OTHER", 0)] {
            // The conversion is in the EPSG space.
            let found = count(&catalog, other_4326.clone(), utm.clone(), authority);
            assert_eq!(found, expected, "{authority}");
        }
    }
    let sql = [
        include_str!("data/other_crs.sql"),
        include_str!("data/other_grid.sql"),
    ]
    .concat();
    for catalog in fake(&sql).1 {
        for (authority, expected) in [("", 1), ("EPSG", 0), ("OTHER", 1)] {
            let found = count(&catalog, id("EPSG", "4326"), other_4326.clone(), authority);
            assert_eq!(found, expected, "{authority}");
        }
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.check_fixup_direction_concatenated_inverse_map_projection
#[test]
fn directions_of_map_projections_in_a_chain() {
    for catalog in fake(include_str!("data/noop_chain.sql")).1 {
        let operation = catalog
            .coordinate_operation("EPSG", "TEST_CONCATENATED", false)
            .unwrap();
        assert_eq!(proj_string(&operation), "+proj=noop");
        let chain = concatenated(operation);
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

fn shared(catalogs: [ObjectCatalog<Rows>; 2]) -> [Arc<ObjectCatalog<Rows>>; 2] {
    catalogs.map(Arc::new)
}

fn planner(catalog: &Arc<ObjectCatalog<Rows>>, authority: &str) -> PlannerBuilder {
    OperationPlanner::builder()
        .catalog(catalog.clone())
        .authority(authority)
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.createOperations_exact_transform_not_whole_area
#[test]
fn exact_transformation_of_a_part_of_the_area() {
    for catalog in shared(fake(include_str!("data/partial_area.sql")).1) {
        let crs = catalog.crs(&id("EPSG", "4326")).unwrap();
        let found = planner(&catalog, "OTHER")
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .build()
            .operations(&crs, &crs)
            .unwrap();
        assert_eq!(
            names(&found),
            [
                "WHOLE_AREA_APPROX_ACCURACY",
                "PARTIAL_AREA_PERFECT_ACCURACY"
            ]
        );
    }
}

/// The CRSs `SOURCE`, `TARGET`, and `PIVOT`, each on a datum of its own.
fn pivot_crs() -> String {
    ["SOURCE", "TARGET", "PIVOT"]
        .map(|name| {
            format!(
                "INSERT INTO geodetic_datum VALUES('FOO','{name}','{name}','',\
                 'EPSG','7030','EPSG','8901',NULL,NULL,NULL,NULL,NULL,0);
                 INSERT INTO usage VALUES('FOO','geodetic_datum_{name}_usage',\
                 'geodetic_datum','FOO','{name}','EPSG','1262','EPSG','1024');
                 INSERT INTO geodetic_crs VALUES('NS_{name}','{name}','{name}',NULL,\
                 'geographic 2D','EPSG','6422','FOO','{name}',NULL,0);
                 INSERT INTO usage VALUES('FOO','geodetic_crs_{name}_usage',\
                 'geodetic_crs','NS_{name}','{name}','EPSG','1262','EPSG','1024');"
            )
        })
        .concat()
}

fn pivot_transformation((source, target): (&str, &str)) -> String {
    format!(
        "INSERT INTO helmert_transformation VALUES('OTHER','{source}_{target}',\
         'Transformation from {source} to {target}',NULL,'EPSG','9603',\
         'Geocentric translations (geog2D domain)','NS_{source}','{source}',\
         'NS_{target}','{target}',1.0,0,0,0,'EPSG','9001',NULL,NULL,NULL,NULL,NULL,NULL,\
         NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,\
         NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0);
         INSERT INTO usage VALUES('OTHER','helmert_transformation{source}_{target}_usage',\
         'helmert_transformation','OTHER','{source}_{target}','EPSG','1262','EPSG','1024');"
    )
}

/// The pairs from `NS_{from}:{from}` to `NS_{to}:{to}`.
fn pairs(
    catalog: &ObjectCatalog<Rows>,
    (from, to): (&str, &str),
    authority: &str,
    only: &[AuthorityCode],
) -> Vec<OperationPair> {
    catalog
        .operations_with_intermediates(
            &id(&format!("NS_{from}"), from),
            &id(&format!("NS_{to}"), to),
            &query(authority),
            &[],
            Intermediates {
                only,
                geographic_only: false,
            },
            false,
        )
        .unwrap()
}

/// Upstream's `checkSourceToOther`, with the two transformations of a test.
fn check_source_to_other(first: (&str, &str), second: (&str, &str)) {
    let sql = [
        pivot_crs(),
        pivot_transformation(first),
        pivot_transformation(second),
    ]
    .concat();
    let ends = ("SOURCE", "TARGET");
    for catalog in shared(fake(&sql).1) {
        for (only, expected) in [
            (vec![], 1),
            (vec![id("NS_PIVOT", "PIVOT")], 1),
            (vec![id("NS_PIVOT", "NOT_EXISTING")], 0),
            (vec![id("BAD_NS", "PIVOT")], 0),
        ] {
            let found = pairs(&catalog, ends, "OTHER", &only);
            assert_eq!(found.len(), expected, "{only:?}");
        }
        assert_eq!(pairs(&catalog, ("TARGET", "SOURCE"), "OTHER", &[]).len(), 1);
        assert_eq!(pairs(&catalog, ends, "", &[]).len(), 1);

        let source: Crs = catalog.crs(&id("NS_SOURCE", "SOURCE")).unwrap();
        let target = catalog.crs(&id("NS_TARGET", "TARGET")).unwrap();
        for (builder, over_pivot) in [
            (planner(&catalog, ""), true),
            (
                planner(&catalog, "").intermediates(vec![id("NS_PIVOT", "PIVOT")]),
                true,
            ),
            (
                planner(&catalog, "").intermediate_use(IntermediateUse::Never),
                false,
            ),
            (
                planner(&catalog, "").intermediates(vec![id("NS_PIVOT", "NOT_EXISTING")]),
                false,
            ),
        ] {
            let found = builder.build().operations(&source, &target).unwrap();
            assert_eq!(found.len(), 1);
            let operation = &found[0];
            if over_pivot {
                assert!(
                    matches!(operation, CoordinateOperation::Concatenated(_)),
                    "{operation:?}"
                );
            } else {
                assert!(
                    matches!(operation, CoordinateOperation::Transformation(_)),
                    "{operation:?}"
                );
            }
        }
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_createFromCRSCodesWithIntermediates_case_source_pivot_target_pivot
#[test]
fn source_pivot_target_pivot() {
    check_source_to_other(("SOURCE", "PIVOT"), ("TARGET", "PIVOT"));
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_createFromCRSCodesWithIntermediates_case_source_pivot_pivot_target
#[test]
fn source_pivot_pivot_target() {
    check_source_to_other(("SOURCE", "PIVOT"), ("PIVOT", "TARGET"));
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_createFromCRSCodesWithIntermediates_case_pivot_source_pivot_target
#[test]
fn pivot_source_pivot_target() {
    check_source_to_other(("PIVOT", "SOURCE"), ("PIVOT", "TARGET"));
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_createFromCRSCodesWithIntermediates_case_pivot_source_target_pivot
#[test]
fn pivot_source_target_pivot() {
    check_source_to_other(("PIVOT", "SOURCE"), ("TARGET", "PIVOT"));
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_createFromCRSCodesWithIntermediates_source_equals_target
#[test]
fn intermediates_between_equal_codes() {
    let crs = id("EPSG", "4326");
    for catalog in fake("").1 {
        let none = Intermediates {
            only: &[],
            geographic_only: false,
        };
        let found = catalog
            .operations_with_intermediates(&crs, &crs, &query(""), &[], none, false)
            .unwrap();
        assert!(found.is_empty());
    }
}

/// A text in WKT may give a chain, too.
#[test]
fn wkt_based_concatenated_operation() {
    let text =
        include_str!("../../projrs-core/tests/operation_texts/conversion_operation_conversion.wkt");
    let sql = other("WKT", "chain", &text.replace('\'', "''"));
    for catalog in fake(&sql).1 {
        let found = from_4326_to_4326(&catalog).unwrap();
        assert!(
            matches!(found[..], [CoordinateOperation::Concatenated(_)]),
            "{found:?}"
        );
    }
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_test_with_fake_EPSG_database
#[test]
fn every_kind_of_object_is_read_by_code() {
    use ObjectValue::{
        Conversion, Crs as AnyCrs, Ellipsoid, Extent, GeodeticDatum, Operation, PrimeMeridian,
        Unit, VerticalDatum,
    };
    for catalog in fake("").1 {
        let object = |code: &str| catalog.object("EPSG", code).unwrap();
        assert!(matches!(object("9001"), Unit(_)));
        assert!(matches!(object("1262"), Extent(_)));
        assert!(matches!(object("8901"), PrimeMeridian(_)));
        assert!(matches!(object("7030"), Ellipsoid(_)));
        let GeodeticDatum(datum) = object("6326") else {
            panic!("expected a geodetic datum");
        };
        assert_eq!(datum.anchor(), Some("my anchor"));
        let VerticalDatum(datum) = object("1027") else {
            panic!("expected a vertical datum");
        };
        assert_eq!(datum.anchor(), Some("my anchor"));
        assert!(matches!(
            object("4326"),
            AnyCrs(Crs::Geodetic(crs)) if crs.is_geographic()
        ));
        assert!(matches!(object("3855"), AnyCrs(Crs::Vertical(_))));
        assert!(matches!(object("16031"), Conversion(_)));
        assert!(matches!(object("32631"), AnyCrs(Crs::Projected(_))));
        assert!(matches!(object("MY_COMPOUND"), AnyCrs(Crs::Compound(_))));
        for code in [
            "DUMMY_HELMERT",
            "DUMMY_GRID_TRANSFORMATION",
            "DUMMY_OTHER_TRANSFORMATION",
        ] {
            assert!(
                matches!(object(code), Operation(operation)
                    if matches!(*operation, CoordinateOperation::Transformation(_))),
                "{code}"
            );
        }
        assert!(matches!(object("DUMMY_CONCATENATED"), Operation(operation)
            if matches!(*operation, CoordinateOperation::Concatenated(_))));
    }
}
