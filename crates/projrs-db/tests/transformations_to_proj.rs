// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! PROJ strings of single transformations.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::sync::Arc;

use projrs_core::catalog::AuthorityCode;
use projrs_core::conversion::{Conversion, CoordinateOperation, Transformation};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{CompoundCrs, Crs, GeodeticCrs, VerticalCrs};
use projrs_core::datum::{EllipsoidDefinition, GeodeticDatum, PrimeMeridian, VerticalDatum};
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_ops::planner::grid_names;

fn unnamed() -> ObjectProperties {
    ObjectProperties::new("")
}

fn degrees(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn wgs84() -> Arc<Crs> {
    Arc::new(GeodeticCrs::epsg_4326().into())
}

fn heights(name: &str, datum: &str) -> Arc<Crs> {
    let datum = VerticalDatum::new(ObjectProperties::new(datum));
    let system = CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE);
    Arc::new(
        VerticalCrs::new(ObjectProperties::new(name), datum, system)
            .unwrap()
            .into(),
    )
}

fn odn_height() -> Arc<Crs> {
    heights("ODN height", "Ordnance Datum Newlyn")
}

/// A transformation with the method and the values of a conversion.
fn transformation(offsets: &Conversion, source: Arc<Crs>, target: Arc<Crs>) -> Transformation {
    let values = offsets.values().to_vec();
    Transformation::new(unnamed(), source, target, offsets.method().clone(), values)
}

fn text(operation: &impl ProjStringExport) -> String {
    operation.to_proj_string(&ProjStringOptions::new()).unwrap()
}

/// Between latitude and longitude in degrees.
fn in_degrees(step: &str) -> String {
    format!(
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step {step} +step +proj=unitconvert +xy_in=rad +xy_out=deg +step \
         +proj=axisswap +order=2,1"
    )
}

fn check(operation: Transformation, there: &str, back: &str) {
    assert_eq!(operation.validate_parameters(), Vec::<String>::new());
    assert_eq!(text(&operation), there);
    let inverse = CoordinateOperation::Transformation(operation)
        .inverse()
        .unwrap();
    assert_eq!(text(&inverse), back);
}

// Upstream: test_operationfactory.cpp operation.transformation_height_to_PROJ_string
// Partial: the package and the address of the grid file come with Phase 3.
#[test]
fn heights_with_a_geoid_model() {
    let ellipsoid = Arc::new(GeodeticCrs::epsg_4979().into());
    let grid = "us_nga_egm08_25.tif";
    let operation =
        Transformation::height_to_geographic_3d(unnamed(), odn_height(), ellipsoid, grid);
    let step = "+proj=vgridshift +grids=us_nga_egm08_25.tif +multiplier=1";
    assert_eq!(text(&operation), in_degrees(step));
    let names = grid_names(&CoordinateOperation::Transformation(operation));
    assert_eq!(names.into_iter().collect::<Vec<_>>(), [grid]);
}

// Upstream: test_operationfactory.cpp operation.transformation_ntv2_to_PROJ_string
#[test]
fn ntv2_from_grads() {
    let paris = Arc::new(GeodeticCrs::epsg_4807().into());
    let operation = Transformation::ntv2(unnamed(), paris, wgs84(), "foo.gsb");
    let expected = in_degrees("+proj=hgridshift +grids=foo.gsb").replacen("deg", "grad", 1);
    assert_eq!(text(&operation), expected);
}

// Upstream: test_operationfactory.cpp operation.transformation_VERTCON_to_PROJ_string
#[test]
fn vertcon_counts_in_millimetres() {
    let target = heights("", "");
    let operation = Transformation::vertcon(unnamed(), odn_height(), target, "bla.gtx");
    let expected = "+proj=vgridshift +grids=bla.gtx +multiplier=0.001";
    assert_eq!(text(&operation), expected);
}

// Upstream: test_operationfactory.cpp operation.transformation_NZLVD_to_PROJ_string
// Upstream: test_operationfactory.cpp operation.transformation_BEV_AT_to_PROJ_string
#[test]
fn grids_between_heights() {
    for catalog in planner::catalogs() {
        for (code, grid) in [
            ("7860", "nz_linz_auckht1946-nzvd2016.tif"),
            ("9275", "at_bev_GV_Hoehengrid_V1.tif"),
        ] {
            // The names of PROJ's grids come from the catalog, not the writer.
            let id = AuthorityCode::new("EPSG", code);
            let operation = catalog.coordinate_operation(&id, true).unwrap();
            let expected = format!("+proj=vgridshift +grids={grid} +multiplier=1");
            assert_eq!(text(&operation), expected);
        }
    }
}

// Upstream: test_operationfactory.cpp operation.transformation_longitude_rotation_to_PROJ_string
#[test]
fn a_rotation_of_longitudes() {
    let crs = |meridian| -> Arc<Crs> {
        let datum = GeodeticDatum::new(unnamed(), EllipsoidDefinition::wgs84(), meridian);
        let system = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
        Arc::new(GeodeticCrs::new(unnamed(), datum, system).unwrap().into())
    };
    let [source, target] = [PrimeMeridian::greenwich(), PrimeMeridian::paris()].map(crs);
    check(
        Transformation::longitude_rotation(unnamed(), source, target, degrees(10.0)),
        &in_degrees("+inv +proj=longlat +ellps=WGS84 +pm=10"),
        &in_degrees("+inv +proj=longlat +ellps=WGS84 +pm=-10"),
    );
}

// Upstream: test_operationfactory.cpp operation.transformation_Geographic2D_offsets_to_PROJ_string
#[test]
fn offsets_of_latitude_and_longitude() {
    let offsets = Conversion::geographic_2d_offsets(unnamed(), degrees(0.5), degrees(-1.0));
    check(
        transformation(&offsets.unwrap(), wgs84(), wgs84()),
        &in_degrees("+proj=geogoffset +dlat=1800 +dlon=-3600"),
        &in_degrees("+proj=geogoffset +dlat=-1800 +dlon=3600"),
    );
}

// Upstream: test_operationfactory.cpp operation.transformation_Geographic3D_offsets_to_PROJ_string
#[test]
fn offsets_with_an_ellipsoidal_height() {
    let offsets =
        Conversion::geographic_3d_offsets(unnamed(), degrees(0.5), degrees(-1.0), metres(2.0));
    check(
        transformation(&offsets.unwrap(), wgs84(), wgs84()),
        &in_degrees("+proj=geogoffset +dlat=1800 +dlon=-3600 +dh=2"),
        &in_degrees("+proj=geogoffset +dlat=-1800 +dlon=3600 +dh=-2"),
    );
}

// Upstream: test_operationfactory.cpp operation.transformation_Geographic2D_with_height_offsets_to_PROJ_string
#[test]
fn offsets_with_a_height_of_a_compound_crs() {
    let compound = CompoundCrs::new(unnamed(), vec![wgs84(), odn_height()]).unwrap();
    let offsets = Conversion::geographic_2d_with_height_offsets(
        unnamed(),
        degrees(0.5),
        degrees(-1.0),
        metres(2.0),
    );
    check(
        transformation(&offsets.unwrap(), Arc::new(compound.into()), wgs84()),
        &in_degrees("+proj=geogoffset +dlat=1800 +dlon=-3600 +dh=2"),
        &in_degrees("+proj=geogoffset +dlat=-1800 +dlon=3600 +dh=-2"),
    );
}

// Upstream: test_operationfactory.cpp operation.transformation_vertical_offset_to_PROJ_string
#[test]
fn an_offset_of_heights() {
    let offset = Conversion::vertical_offset(unnamed(), metres(1.0)).unwrap();
    check(
        transformation(&offset, odn_height(), odn_height()),
        "+proj=geogoffset +dh=1",
        "+proj=geogoffset +dh=-1",
    );
}

// Upstream: test_operationfactory.cpp operation.transformation_Geographic3D_to_GravityRelatedHeight_gtx
#[test]
fn a_gtx_file_is_used_backwards() {
    let read = UserInputReader::new().read(include_str!("data/etrs89_to_nap.wkt"));
    let UserObject::Transformation(operation) = read.unwrap() else {
        unreachable!("the text is a transformation");
    };
    let step = "+inv +proj=vgridshift +grids=naptrans2008.gtx +multiplier=1";
    assert_eq!(text(&operation), in_degrees(step));
}
