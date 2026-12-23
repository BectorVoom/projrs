// Upstream: PROJ/test/unit/test_operation.cpp

//! Upstream's tests of operations of the database.

#![allow(clippy::panic, clippy::unwrap_used)]

mod export;
mod planner;
mod proj_db;

use std::sync::Arc;

use export::{gdal, with_catalogs};
use planner::{catalogs, crs, proj};
use projrs_core::catalog::OperationCatalog;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::conversion::Transformation;
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};
use projrs_ops::planner::OperationPlanner;

/// The operation from both row sources. Upstream's writer looks up the names
/// of grids in the database. Here, the objects get these names when they are
/// made.
fn operations(code: &str) -> [CoordinateOperation; 2] {
    [
        proj_db::sqlite()
            .coordinate_operation("EPSG", code, true)
            .unwrap(),
        proj_db::compact()
            .coordinate_operation("EPSG", code, true)
            .unwrap(),
    ]
}

#[track_caller]
fn check(code: &str, forward: &str, inverse: &str) {
    for operation in operations(code) {
        assert_eq!(proj(&operation), forward);
        assert_eq!(proj(&operation.inverse().unwrap()), inverse);
    }
}

// Upstream: test_operation.cpp operation.operation_Geographic2D_Offsets_by_TIN_Interpolation_JSON
#[test]
fn offsets_by_triangles() {
    check(
        "10854",
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=tinshift \
         +file=no_kv_ETRS89NO_NGO48_TIN.json +step +proj=axisswap +order=2,1",
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +inv +proj=tinshift \
         +file=no_kv_ETRS89NO_NGO48_TIN.json +step +proj=axisswap +order=2,1",
    );
}

// Upstream: test_operation.cpp operation.operation_geocen_translations_NEU_velocities_gtg
#[test]
fn velocities_from_a_grid() {
    check(
        "10809",
        "+proj=pipeline +step +inv +proj=deformation +t_epoch=2000 \
         +grids=eur_nkg_nkgrf17vel.tif +ellps=GRS80",
        "+proj=deformation +t_epoch=2000 +grids=eur_nkg_nkgrf17vel.tif +ellps=GRS80",
    );
}

/// Upstream's `createOperation`: no catalog, the first result.
fn single(source: &Crs, target: &Crs) -> CoordinateOperation {
    let planner = OperationPlanner::builder().build();
    planner.operations(source, target).unwrap().remove(0)
}

fn is_same(a: &CoordinateOperation, b: &CoordinateOperation) -> bool {
    a.is_equivalent_to(b, Criterion::Strict)
}

#[track_caller]
fn check_through_wkt(operation: &CoordinateOperation) {
    let options = WktOptions::new(WktVersion::Wkt2_2019);
    let written = operation.to_wkt(&options).unwrap();
    let read = match WktReader::new().read(&written).unwrap().value {
        WktObject::Transformation(read) => CoordinateOperation::Transformation(read),
        WktObject::ConcatenatedOperation(read) => CoordinateOperation::Concatenated(read),
        WktObject::Conversion(read) => {
            CoordinateOperation::Conversion(projrs_core::conversion::ConversionOperation::new(read))
        }
        other => panic!("{other:?}"),
    };
    assert!(is_same(operation, &read));
    assert_eq!(proj(&read), proj(operation));
}

#[track_caller]
fn normalized(operation: &CoordinateOperation) -> CoordinateOperation {
    let normalized = operation.normalize_axis_order().unwrap();
    assert!(!is_same(&normalized, operation));
    normalized
}

fn check_simple_pairs(catalog: &Arc<dyn OperationCatalog>) {
    for (source, target, expected) in [
        (
            "EPSG:4326",
            "EPSG:32631",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm \
             +zone=31 +ellps=WGS84",
        ),
        (
            "EPSG:32631",
            "EPSG:4326",
            "+proj=pipeline +step +inv +proj=utm +zone=31 +ellps=WGS84 +step +proj=unitconvert \
             +xy_in=rad +xy_out=deg",
        ),
        (
            "EPSG:4326",
            "EPSG:3040",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm \
             +zone=28 +ellps=GRS80",
        ),
    ] {
        let operation = single(&crs(catalog, source), &crs(catalog, target));
        let normalized = normalized(&operation);
        assert_eq!(proj(&normalized), expected);
        check_through_wkt(&normalized);
    }
    let operation = single(&crs(catalog, "EPSG:32631"), &crs(catalog, "EPSG:32632"));
    assert!(is_same(
        &operation.normalize_axis_order().unwrap(),
        &operation
    ));
}

// Upstream: test_operation.cpp operation.operation_Geog3D_to_Geog2D_GravityRelatedHeight_with_compoundCRS
#[test]
fn geoid_model_of_a_compound_crs_is_a_noop() {
    check("10753", "+proj=noop", "+proj=noop");
}

// Upstream: test_operation.cpp operation.operation_Position_Vector_geocen_and_geocen_translations_NEU_velocities_gtg_with_source_epoch
#[test]
fn helmert_and_velocities_from_a_source_epoch() {
    check(
        "10814",
        "+proj=pipeline +step +proj=helmert +x=-0.05027 +y=-0.11595 +z=0.03012 +rx=-0.00310814 \
         +ry=0.00457237 +rz=0.00472406 +s=0.003191 +convention=position_vector +step \
         +proj=deformation +dt=-2.44 +grids=eur_nkg_nkgrf17vel.tif +ellps=GRS80",
        "+proj=pipeline +step +inv +proj=deformation +dt=-2.44 +grids=eur_nkg_nkgrf17vel.tif \
         +ellps=GRS80 +step +inv +proj=helmert +x=-0.05027 +y=-0.11595 +z=0.03012 \
         +rx=-0.00310814 +ry=0.00457237 +rz=0.00472406 +s=0.003191 +convention=position_vector",
    );
}

// Upstream: test_operation.cpp operation.operation_geocen_translations_by_grid_and_geocen_translations_NEU_velocities_gtg
#[test]
fn translations_and_velocities_from_grids() {
    check(
        "10811",
        "+proj=pipeline +step +proj=xyzgridshift +grids=no_kv_NKGETRF14_EPSG7922_2000.tif +step \
         +proj=deformation +dt=-5 +grids=eur_nkg_nkgrf17vel.tif +ellps=GRS80",
        "+proj=pipeline +step +inv +proj=deformation +dt=-5 +grids=eur_nkg_nkgrf17vel.tif \
         +ellps=GRS80 +step +inv +proj=xyzgridshift \
         +grids=no_kv_NKGETRF14_EPSG7922_2000.tif",
    );
}

// Upstream: test_operation.cpp operation.geocentric_topocentric
#[test]
fn geocentric_to_topocentric() {
    let database = proj_db::sqlite();
    let read = UserInputReader::new()
        .with_catalog(&database)
        .read(include_str!("read_text/topocentric.wkt"));
    let Ok(UserObject::Crs(target)) = read else {
        panic!("{read:?}");
    };
    let operation = single(&Crs::Geodetic(GeodeticCrs::epsg_4978()), &target);
    assert_eq!(
        proj(&operation),
        "+proj=topocentric +X_0=3771793.97 +Y_0=140253.34 +Z_0=5124304.35 +ellps=WGS84"
    );
}

// Upstream: test_operation.cpp operation.hyperbolic_cassini_soldner
#[test]
fn hyperbolic_cassini_soldner() {
    for catalog in catalogs() {
        let options = ProjStringOptions::new();
        assert_eq!(
            crs(&catalog, "EPSG:3139").to_proj_string(&options).unwrap(),
            "+proj=cass +hyperbolic +lat_0=-16.25 +lon_0=179.333333333333 +x_0=251727.9155424 \
             +y_0=334519.953768 +a=6378306.3696 +b=6356571.996 +units=link +no_defs +type=crs"
        );
    }
}

/// Offsets from one of the CRSs to another one, in metres.
fn grid_offsets(source: &Crs, target: &Crs, offsets: [f64; 2]) -> CoordinateOperation {
    let [easting, northing] = offsets.map(|value| Measure::new(value, UnitOfMeasure::METRE));
    CoordinateOperation::Transformation(Transformation::cartesian_grid_offsets(
        ObjectProperties::new(""),
        Arc::new(source.clone()),
        Arc::new(target.clone()),
        easting,
        northing,
    ))
}

fn visual(operation: &CoordinateOperation) -> String {
    proj(&operation.normalize_axis_order().unwrap())
}

// Upstream: test_operation.cpp operation.export_of_Cartesian_Grid_Offsets_with_EngineeringCRS_northing_easting
#[test]
fn grid_offsets_from_northing_and_easting() {
    for catalog in catalogs() {
        // Maturin Grid (north, east), PSAD56 / UTM zone 20N (east, north), and
        // Astra Minas Grid (north, west).
        let [local, projected, west] =
            ["EPSG:5803", "EPSG:24820", "EPSG:5800"].map(|id| crs(&catalog, id));

        let operation = grid_offsets(&local, &projected, [478_000.0, 1_078_000.0]);
        assert_eq!(
            proj(&operation),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=affine +xoff=478000 \
             +yoff=1078000"
        );
        assert_eq!(
            proj(&operation.inverse().unwrap()),
            "+proj=pipeline +step +proj=affine +xoff=-478000 +yoff=-1078000 +step \
             +proj=axisswap +order=2,1"
        );
        assert_eq!(
            visual(&operation),
            "+proj=affine +xoff=478000 +yoff=1078000"
        );

        let operation = grid_offsets(&projected, &local, [-478_000.0, -1_078_000.0]);
        assert_eq!(
            proj(&operation),
            "+proj=pipeline +step +proj=affine +xoff=-478000 +yoff=-1078000 +step \
             +proj=axisswap +order=2,1"
        );
        assert_eq!(
            visual(&operation),
            "+proj=affine +xoff=-478000 +yoff=-1078000"
        );

        let operation = grid_offsets(&local, &local, [10.0, 20.0]);
        assert_eq!(
            proj(&operation),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=affine +xoff=10 \
             +yoff=20 +step +proj=axisswap +order=2,1"
        );
        assert_eq!(visual(&operation), "+proj=affine +xoff=10 +yoff=20");

        assert_eq!(proj(&single(&local, &local)), "+proj=noop");

        let operation = grid_offsets(&west, &projected, [478_000.0, 1_078_000.0]);
        let expected = "+proj=pipeline +step +proj=axisswap +order=-2,1 +step +proj=affine \
                        +xoff=478000 +yoff=1078000";
        assert_eq!(proj(&operation), expected);
        assert_eq!(visual(&operation), expected);
    }
}

// Upstream: test_operation.cpp operation.webmerc_import_from_WKT2_EPSG_3785_deprecated
#[test]
fn deprecated_web_mercator_from_wkt2() {
    let text = |file: &'static str| file.trim_end_matches('\n');
    let written = text(include_str!("read_text/web_mercator_3785_wkt2.wkt"));
    let target = WktReader::new().read_crs(written).unwrap().value;
    assert_eq!(
        target.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +k=1 +units=m \
         +nadgrids=@null +wktext +no_defs +type=crs"
    );
    let options = WktOptions::new(WktVersion::Wkt2_2015);
    assert_eq!(target.to_wkt(&options).unwrap(), written);
    let expected = text(include_str!("read_text/web_mercator_3785_wkt1_written.wkt"));
    with_catalogs(|catalog| assert_eq!(gdal(catalog, &target), expected));
}

// The WKT round trips of operation.normalizeForVisualization. Its other checks
// are in normalize_axis_order.rs.
#[test]
fn normalized_operations_are_read_again_from_wkt() {
    for catalog in catalogs() {
        check_simple_pairs(&catalog);
    }
}
