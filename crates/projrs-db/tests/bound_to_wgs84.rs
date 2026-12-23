// Upstream: PROJ/test/unit/test_crs.cpp
// Upstream: PROJ/test/unit/test_c_api.cpp

//! CRSs get their transformation to WGS 84 from the catalog.

#![allow(clippy::panic, clippy::unwrap_used)]

#[path = "planner/mod.rs"]
mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{catalogs, crs, proj_crs};
use projrs_core::catalog::OperationCatalog;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs, VerticalCrs};
use projrs_core::object::{AliasSource, Criterion, ObjectProperties};
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use projrs_ops::planner::{IntermediateUse, OperationPlanner};

fn bound(catalog: &Arc<dyn OperationCatalog>, crs: &Crs) -> Crs {
    let planner = OperationPlanner::builder()
        .catalog(Arc::clone(catalog))
        .intermediate_use(IntermediateUse::Never);
    planner.build().bound_to_wgs84(crs).unwrap()
}

fn proj(crs: &Crs) -> String {
    crs.to_proj_string(&ProjStringOptions::new()).unwrap()
}

/// Checks the PROJ string of the bound CRS, and that it is not bound again.
#[track_caller]
fn check(catalog: &Arc<dyn OperationCatalog>, crs: &Crs, expected: &str) {
    let found = bound(catalog, crs);
    assert_ne!(&found, crs);
    assert_eq!(proj(&found), expected);
    assert_eq!(bound(catalog, &found), found);
}

// Upstream: test_crs.cpp crs.crs_createBoundCRSToWGS84IfPossible
#[test]
fn a_crs_with_one_transformation_gets_bound() {
    for catalog in catalogs() {
        check(
            &catalog,
            &crs(&catalog, "EPSG:4807"),
            "+proj=longlat +ellps=clrk80ign +pm=paris \
             +towgs84=-168,-60,320,0,0,0,0 +no_defs +type=crs",
        );
        // EPSG only has the other direction.
        check(
            &catalog,
            &crs(&catalog, "EPSG:6990"),
            "+proj=longlat +ellps=GRS80 \
             +towgs84=23.772,17.49,17.859,-0.3132,-1.85274,1.67299,-5.4262 \
             +no_defs +type=crs",
        );
        check(
            &catalog,
            &crs(&catalog, "IGNF:TERA50STEREO"),
            "+proj=stere +lat_0=-90 +lon_0=140 +k=0.960272946 \
             +x_0=300000 +y_0=-2299363.482 +ellps=intl \
             +towgs84=324.8,153.6,172.1,0,0,0,0 +units=m +no_defs +type=crs",
        );
        check(
            &catalog,
            &crs(&catalog, "IGNF:PGP50"),
            "+proj=geocent +ellps=intl \
             +towgs84=324.8,153.6,172.1,0,0,0,0 +units=m +no_defs +type=crs",
        );
        let user = UserInputReader::new().with_catalog(&*catalog);
        let UserObject::Crs(crs) = user.read("EPSG:4326+3855").unwrap() else {
            unreachable!("not a CRS");
        };
        check(
            &catalog,
            &crs,
            "+proj=longlat +datum=WGS84 +geoidgrids=us_nga_egm08_25.tif \
             +geoid_crs=WGS84 +vunits=m +no_defs +type=crs",
        );
    }
}

// Upstream: test_crs.cpp crs.crs_createBoundCRSToWGS84IfPossible
#[test]
fn a_crs_without_a_clear_transformation_stays() {
    for catalog in catalogs() {
        // WGS 84 itself, several candidates, and two areas (EPSG:6316).
        for id in [
            "EPSG:4326",
            "EPSG:32631",
            "EPSG:5670",
            "EPSG:3844",
            "EPSG:2171",
            "EPSG:4269",
            "EPSG:5340",
            "EPSG:6316",
            "EPSG:2936",
        ] {
            let crs = crs(&catalog, id);
            assert_eq!(bound(&catalog, &crs), crs, "{id}");
        }
        // The same CRS from WKT 1.
        let source: Arc<dyn OperationCatalog> = Arc::clone(&catalog);
        let options = WktOptions::new(WktVersion::Wkt1Gdal).with_source(source);
        let wkt = crs(&catalog, "EPSG:2936").to_wkt(&options).unwrap();
        let from_wkt = WktReader::new()
            .with_catalog(&*catalog)
            .read_crs(&wkt)
            .unwrap()
            .value;
        assert_eq!(bound(&catalog, &from_wkt), from_wkt);

        // CRSs that the catalog does not have.
        let height = planner::wkt(
            "VERTCRS[\"ODN height\",VDATUM[\"Ordnance Datum Newlyn\"],\
             CS[vertical,1],AXIS[\"up\",up],LENGTHUNIT[\"metre\",1]]",
        );
        assert!(matches!(height, Crs::Vertical(VerticalCrs { .. })));
        assert_eq!(bound(&catalog, &height), height);
        let both = vec![Arc::new(crs(&catalog, "EPSG:32631")), Arc::new(height)];
        let both = CompoundCrs::new(ObjectProperties::new("both"), both).unwrap();
        let both = Crs::from(both);
        assert_eq!(bound(&catalog, &both), both);
    }
}

// Upstream limits the time of this case.
#[test]
fn intermediate_crs_can_be_used() {
    for catalog in catalogs() {
        let planner = OperationPlanner::builder()
            .catalog(Arc::clone(&catalog))
            .intermediate_use(IntermediateUse::IfNoDirect);
        let geocentric = crs(&catalog, "EPSG:7842");
        planner.build().bound_to_wgs84(&geocentric).unwrap();
    }
}

// Upstream: test_crs.cpp crs.boundCRS_crs_link
#[test]
fn a_base_crs_that_knows_its_bound_crs_needs_no_catalog() {
    let Crs::Bound(crs) = proj_crs("+proj=longlat +datum=NAD27 +towgs84=1,2,3,4,5,6,7 +type=crs")
    else {
        unreachable!("not a bound CRS");
    };
    let planner = OperationPlanner::builder().build();
    // The plain base has no link.
    assert!(crs.base().canonical_bound_crs().is_none());
    assert_eq!(planner.bound_to_wgs84(crs.base()).unwrap(), **crs.base());
    let base = crs.base_with_bound_crs();
    let known = Crs::Bound((**base.canonical_bound_crs().unwrap()).clone());
    let found = planner.bound_to_wgs84(&base).unwrap();
    assert!(found.is_equivalent_to(&known, Criterion::Strict, None::<&dyn AliasSource>));
}

// Upstream: test_c_api.cpp CApi.proj_crs_create_bound_crs_to_WGS84
#[test]
fn the_parts_of_a_new_bound_crs() {
    for catalog in catalogs() {
        let found = bound(&catalog, &crs(&catalog, "EPSG:4807"));
        let Crs::Bound(parts) = &found else {
            unreachable!("not bound");
        };
        let Some(CoordinateOperation::Transformation(operation)) = found.coordinate_operation()
        else {
            unreachable!("no transformation");
        };
        let expected = [-168.0, -60.0, 320.0, 0.0, 0.0, 0.0, 0.0];
        assert_eq!(operation.towgs84_parameters(), Some(expected));
        let again = BoundCrs::new(
            ObjectProperties::default(),
            Arc::clone(parts.base()),
            Arc::clone(parts.hub()),
            operation,
        );
        assert!(found.is_equivalent_to(&again.into(), Criterion::Strict, None::<&dyn AliasSource>));
    }
}

// Upstream: test_crs.cpp crs.normalizeForVisualization_bound
#[test]
fn a_bound_crs_with_longitude_first() {
    let normalized = "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
        +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=WGS84 +step \
        +proj=helmert +x=168 +y=60 +z=-320 +step +inv +proj=cart +ellps=clrk80ign +step \
        +proj=pop +v_3 +step +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=unitconvert \
        +xy_in=rad +xy_out=grad";
    let wgs84 = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let text = |target: &Crs| {
        let found = OperationPlanner::builder()
            .build()
            .operations(&wgs84, target)
            .unwrap();
        found[0].to_proj_string(&ProjStringOptions::new()).unwrap()
    };
    for catalog in catalogs() {
        let bound = bound(&catalog, &crs(&catalog, "EPSG:4807"));
        assert_eq!(
            text(&bound),
            format!("{normalized} +step +proj=axisswap +order=2,1")
        );
        let east_first = bound.normalize_axis_order().unwrap();
        let Crs::Bound(inner) = &east_first else {
            panic!("no bound CRS: {east_first:?}");
        };
        let axes = inner.base().coordinate_system().unwrap().axes();
        let directions: Vec<_> = axes.iter().map(|axis| axis.direction().name()).collect();
        assert_eq!(directions, ["east", "north"]);
        assert_eq!(text(&east_first), normalized);
    }
}
