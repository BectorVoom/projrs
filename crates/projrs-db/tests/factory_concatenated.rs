// Upstream: PROJ/test/unit/test_factory.cpp

//! The operations of the database, as upstream builds them.

#![allow(clippy::unwrap_used, clippy::panic)]

mod operation_helpers;
mod proj_db;

use operation_helpers::{build, concatenated, proj_string};
use proj_db::catalogs;
use projrs_core::catalog::CatalogError;
use projrs_core::conversion::{ConcatenatedOperation, CoordinateOperation};

use projrs_core::crs::Crs;
use projrs_core::object::Criterion;
use projrs_db::search::ObjectType;

/// The concatenated operations of EPSG that upstream refuses.
const REFUSED: [&str; 9] = [
    "8422", "8481", "8482", "8565", "8566", "8572", "11005", "11398", "11206",
];

#[track_caller]
fn assert_steps(chain: &ConcatenatedOperation, expected: &[CoordinateOperation]) {
    assert_eq!(chain.operations().len(), expected.len());
    for (step, expected) in chain.operations().iter().zip(expected) {
        assert!(
            step.is_equivalent_to(expected, Criterion::Strict),
            "{step:?}\n{expected:?}"
        );
    }
}

fn name_of(crs: Option<&std::sync::Arc<Crs>>) -> &str {
    crs.unwrap().properties().name()
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_concatenated_operation
#[test]
fn two_steps() {
    for catalog in catalogs() {
        let chain = concatenated(build(&catalog, "3896"));
        let expected: [CoordinateOperation; 2] = [build(&catalog, "3895"), build(&catalog, "1618")];
        assert_steps(&chain, &expected);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_concatenated_operation_three_steps
#[test]
fn three_steps() {
    for catalog in catalogs() {
        let chain = concatenated(build(&catalog, "8647"));
        let expected: [CoordinateOperation; 3] = [
            build(&catalog, "1313"),
            build(&catalog, "1950"),
            build(&catalog, "1946"),
        ];
        assert_steps(&chain, &expected);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_concatenated_operation_inverse_step1
#[test]
fn inverse_first_step() {
    for catalog in catalogs() {
        let chain = concatenated(build(&catalog, "8443"));
        let expected: [CoordinateOperation; 2] = [
            build(&catalog, "8364").inverse().unwrap(),
            build(&catalog, "8367"),
        ];
        assert_steps(&chain, &expected);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_concatenated_operation_inverse_step2
#[test]
fn inverse_second_step() {
    for catalog in catalogs() {
        let chain = concatenated(build(&catalog, "7811"));
        let expected: [CoordinateOperation; 2] = [
            build(&catalog, "1763"),
            build(&catalog, "15958").inverse().unwrap(),
        ];
        assert_steps(&chain, &expected);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_concatenated_operation_step1_is_conversion
#[test]
fn first_step_is_a_conversion() {
    for catalog in catalogs() {
        let chain = concatenated(build(&catalog, "7973"));
        let expected: [CoordinateOperation; 2] = [build(&catalog, "7813"), build(&catalog, "7969")];
        assert_steps(&chain, &expected);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_concatenated_operation_step_2_and_3_are_conversion
#[test]
fn two_conversion_steps() {
    for catalog in catalogs() {
        let chain = concatenated(build(&catalog, "7987"));
        let expected: [CoordinateOperation; 3] = [
            build(&catalog, "7980"),
            build(&catalog, "7812"),
            build(&catalog, "7813"),
        ];
        assert_steps(&chain, &expected);
        let [_, second, third] = chain.operations() else {
            panic!("not three steps");
        };
        assert_eq!(name_of(second.target_crs()), "KOC WD depth");
        assert_eq!(name_of(third.source_crs()), name_of(second.target_crs()));
        let chain = CoordinateOperation::Concatenated(chain);
        assert_eq!(
            proj_string(&chain),
            "+proj=pipeline +step +proj=geogoffset +dh=-4.74 +step +proj=axisswap +order=1,2,-3 \
             +step +proj=unitconvert +z_in=m +z_out=ft"
        );
        assert_eq!(
            proj_string(&chain.inverse().unwrap()),
            "+proj=pipeline +step +proj=unitconvert +z_in=ft +z_out=m +step +proj=axisswap \
             +order=1,2,-3 +step +proj=geogoffset +dh=4.74"
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_concatenated_operation_epsg_9103
#[test]
fn added_geocentric_step() {
    for catalog in catalogs() {
        let chain = concatenated(build(&catalog, "9103"));
        let names: Vec<String> = chain
            .operations()
            .iter()
            .map(|step| step.properties().name().to_owned())
            .collect();
        assert_eq!(
            names,
            [
                "NAD27 to NAD83 (1)",
                "NAD83 to NAD83(2011) (1)",
                "Conversion from NAD83(2011) (geog2D) to NAD83(2011) (geocentric)",
                "Inverse of ITRF2008 to NAD83(2011) (1)",
                "ITRF2008 to ITRF2014 (1)",
            ]
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_build_all_concatenated
#[test]
fn build_all_concatenated() {
    for catalog in catalogs() {
        let search = catalog.search("EPSG");
        let kind = ObjectType::ConcatenatedOperation;
        let all = search.authority_codes(kind, true).unwrap();
        let current = search.authority_codes(kind, false).unwrap();
        assert!(current.len() < all.len());
        for code in all {
            let result = catalog.coordinate_operation("EPSG", &code, false);
            if REFUSED.contains(&code.as_str()) {
                assert!(
                    matches!(result, Err(CatalogError::Invalid { .. })),
                    "{code}"
                );
            } else {
                assert!(result.is_ok(), "{code}: {result:?}");
            }
        }
    }
}
