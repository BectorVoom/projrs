// Upstream: PROJ/test/unit/test_c_api.cpp

//! What the planner put together, and the operations inside a CRS.

#![allow(clippy::unwrap_used)]

#[path = "planner/mod.rs"]
mod planner;
mod proj_db;

use planner::{between, builder, catalogs, code, crs, name};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_ops::planner::{GridUse, SpatialCriterion};

/// The names and codes of the operations that one was made from.
#[track_caller]
fn parts(operation: &CoordinateOperation) -> Vec<(String, String)> {
    let parts = operation.constituents().unwrap();
    parts.iter().map(|part| (name(part), code(part))).collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(name, code): &(&str, &str)| ((*name).to_owned(), (*code).to_owned());
    expected.iter().map(owned).collect()
}

fn second_step(operation: &CoordinateOperation) -> &CoordinateOperation {
    let CoordinateOperation::Concatenated(chain) = operation else {
        unreachable!("not a chain: {}", name(operation));
    };
    assert_eq!(chain.operations().len(), 2);
    &chain.operations()[1]
}

// Upstream: test_c_api.cpp CApi.proj_coordoperation_get_constituent
#[test]
fn constituents_of_an_operation() {
    for catalog in catalogs() {
        let id = "EPSG:8048".parse().unwrap();
        let single = catalog.coordinate_operation(&id, false).unwrap();
        assert!(single.constituents().unwrap().is_empty());

        let planner = builder(&catalog, "")
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .grid_use(GridUse::Ignore);

        // A horizontal and a vertical transformation.
        let found = between(&catalog, planner.clone(), "EPSG:7405", "EPSG:4937");
        assert_eq!(
            name(&found[0]),
            "Inverse of British National Grid + \
             OSGB36 to ETRS89-GBR [OSNet v2009] (2) + \
             Inverse of ETRS89-GBR [OSNet v2009] to ODN height (2)"
        );
        assert!(found[0].constituents().unwrap().is_empty());
        let step = second_step(&found[0]);
        let expected = pairs(&[
            ("OSGB36 to ETRS89-GBR [OSNet v2009] (2)", "11509"),
            (
                "Inverse of ETRS89-GBR [OSNet v2009] to ODN height (2)",
                "11879",
            ),
        ]);
        assert_eq!(parts(step), expected);
        // The inverse has the inverse parts in the other order.
        let inverse = step.inverse().unwrap();
        let backwards = pairs(&[
            ("ETRS89-GBR [OSNet v2009] to ODN height (2)", "11879"),
            ("Inverse of OSGB36 to ETRS89-GBR [OSNet v2009] (2)", "11509"),
        ]);
        assert_eq!(parts(&inverse), backwards);
        assert_eq!(parts(&inverse.inverse().unwrap()), expected);

        // Only a vertical transformation.
        let found = between(&catalog, planner.clone(), "EPSG:4979", "EPSG:9707");
        assert_eq!(name(&found[0]), "WGS 84 to EGM96 height (1)");
        assert!(!matches!(found[0], CoordinateOperation::Concatenated(_)));
        assert_eq!(code(&found[0]), "");
        let expected = pairs(&[("WGS 84 to EGM96 height (1)", "10084")]);
        assert_eq!(parts(&found[0]), expected);

        // A vertical transformation between a horizontal one and its inverse,
        // which is not in the name.
        let target = crs(&catalog, "EPSG:4289")
            .promote_to_3d(None, None)
            .unwrap();
        let found = planner
            .clone()
            .build()
            .operations(&crs(&catalog, "EPSG:7415"), &target)
            .unwrap();
        let step = second_step(&found[0]);
        assert_eq!(
            name(step),
            "Inverse of ETRS89-NLD [AGRS2010] to NAP height (2) using \
             Amersfoort to ETRS89-NLD [AGRS2010] (8)"
        );
        let expected = pairs(&[
            ("Amersfoort to ETRS89-NLD [AGRS2010] (8)", "11480"),
            (
                "Inverse of ETRS89-NLD [AGRS2010] to NAP height (2)",
                "11482",
            ),
            (
                "Inverse of Amersfoort to ETRS89-NLD [AGRS2010] (8)",
                "11480",
            ),
        ]);
        assert_eq!(parts(step), expected);

        // A vertical transformation without an interpolation CRS.
        let user = UserInputReader::new().with_catalog(&*catalog);
        let UserObject::Crs(source) = user.read("EPSG:4258+5714").unwrap() else {
            unreachable!("not a CRS");
        };
        let found = planner
            .build()
            .operations(&source, &crs(&catalog, "EPSG:4979"))
            .unwrap();
        assert_eq!(found.len(), 4);
        let guess = "Transformation from MSL height to WGS 84 (ballpark vertical \
                     transformation, without ellipsoid height to vertical height correction)";
        assert_eq!(name(&found[2]), format!("ETRS89 to WGS 84 (1) + {guess}"));
        let expected = pairs(&[("ETRS89 to WGS 84 (1)", "1149"), (guess, "")]);
        assert_eq!(parts(&found[2]), expected);
    }
}

#[test]
fn the_operation_of_a_crs() {
    for catalog in catalogs() {
        // A projection.
        let projected = crs(&catalog, "EPSG:32631");
        let operation = projected.coordinate_operation().unwrap();
        assert_eq!(name(&operation), "UTM zone 31N");
        assert_eq!(**operation.target_crs().unwrap(), projected);
        let source = operation.source_crs().unwrap();
        assert_eq!(source.properties().epsg_code(), Some(4326));

        // A transformation to a hub.
        let bound = ProjStringReader::new()
            .read("+proj=longlat +ellps=intl +towgs84=1,2,3 +type=crs")
            .unwrap();
        let operation = bound.value.coordinate_operation().unwrap();
        assert!(matches!(operation, CoordinateOperation::Transformation(_)));

        assert!(crs(&catalog, "EPSG:4326").coordinate_operation().is_none());
        assert!(crs(&catalog, "EPSG:7415").coordinate_operation().is_none());
    }
}
