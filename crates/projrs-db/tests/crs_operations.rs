// Upstream: PROJ/test/unit/test_crs.cpp

//! The operations to CRSs, and their PROJ strings.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{catalogs, crs, proj, proj_crs, wkt};
use projrs_core::conversion::{Conversion, CoordinateOperation, OperationMethod};
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{BoundCrs, Crs, DerivedProjectedCrs, GeodeticCrs, ProjectedCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::unit::{UnitKind, UnitOfMeasure};
use projrs_ops::planner::OperationPlanner;

/// Upstream's `createOperation`: no catalog, the first result.
fn single(source: &Crs, target: &Crs) -> CoordinateOperation {
    let planner = OperationPlanner::builder().build();
    planner.operations(source, target).unwrap().remove(0)
}

fn wgs84() -> Crs {
    Crs::Geodetic(GeodeticCrs::epsg_4326())
}

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

/// The CRS that a derived or projected CRS comes from.
fn base_of(crs: &Crs) -> Crs {
    match crs {
        Crs::Geodetic(crs) => Crs::Geodetic(crs.base().unwrap().as_ref().clone()),
        Crs::Projected(crs) => Crs::Geodetic(crs.base().as_ref().clone()),
        _ => wgs84(),
    }
}

// Upstream: test_crs.cpp crs.EPSG_32661_projected_north_pole_north_east,
// crs.EPSG_32761_projected_south_pole_north_east,
// crs.EPSG_5041_projected_north_pole_east_north,
// crs.EPSG_5042_projected_south_pole_east_north, and
// crs.EPSG_5482_projected_south_pole_south_west
#[test]
fn polar_stereographic_operations() {
    let [catalog, _] = catalogs();
    for (source, target, expected, normalized) in [
        (
            "EPSG:4326",
            "EPSG:32661",
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84 +step +proj=axisswap +order=2,1",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84",
        ),
        (
            "EPSG:4326",
            "EPSG:32761",
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84 +step +proj=axisswap +order=2,1",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84",
        ),
        (
            "EPSG:4326",
            "EPSG:5041",
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84",
        ),
        (
            "EPSG:4326",
            "EPSG:5042",
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=0 +k=0.994 +x_0=2000000 +y_0=2000000 +ellps=WGS84",
        ),
        (
            "EPSG:4764",
            "EPSG:5482",
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=180 +k=0.994 +x_0=5000000 +y_0=1000000 +ellps=GRS80 +step +proj=axisswap +order=2,1",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=180 +k=0.994 +x_0=5000000 +y_0=1000000 +ellps=GRS80",
        ),
    ] {
        let target_crs = crs(&catalog, target);
        assert!(matches!(target_crs, Crs::Projected(_)), "{target}");
        let source_crs = if source == "EPSG:4326" {
            wgs84()
        } else {
            crs(&catalog, source)
        };
        let operation = single(&source_crs, &target_crs);
        assert_eq!(proj(&operation), expected, "{target}");
        let operation = operation.normalize_axis_order().unwrap();
        assert_eq!(proj(&operation), normalized, "{target}");
        if target == "EPSG:32661" {
            let source = operation.source_crs().unwrap();
            assert_eq!(source.domains().len(), 1);
            assert_eq!(
                source.properties().remarks(),
                "Axis order reversed compared to EPSG:4326"
            );
        }
    }
}

// Upstream: test_crs.cpp crs.boundCRS_nadcon_to_PROJ_string_usePROJAlternativeGridNames_true
// The other form of this test needs a PROJ string writer that reads a catalog.
#[test]
fn bound_crs_with_a_nadcon_transformation() {
    let CoordinateOperation::Transformation(transformation) = proj_db::sqlite()
        .coordinate_operation("EPSG", "15851", true)
        .unwrap()
    else {
        unreachable!("a transformation");
    };
    let bound = BoundCrs::new(
        named(""),
        Crs::Geodetic(GeodeticCrs::epsg_4267()),
        wgs84(),
        Arc::new(transformation),
    );
    let options = ProjStringOptions::new().with_convention(ProjConvention::Proj4);
    assert_eq!(
        Crs::Bound(bound).to_proj_string(&options).unwrap(),
        "+proj=longlat +ellps=clrk66 +nadgrids=us_noaa_conus.tif +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.derivedGeographicCRS_to_PROJ
#[test]
fn operation_to_a_rotated_pole() {
    let crs = wkt(include_str!("data/atlantic_pole.wkt"));
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=ob_tran +o_proj=longlat +o_lat_p=52 +o_lon_p=-30 +lon_0=-25 +datum=WGS84 +no_defs +type=crs"
    );
    assert_eq!(
        proj(&single(&base_of(&crs), &crs)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step +proj=ob_tran +o_proj=longlat +o_lat_p=52 +o_lon_p=-30 +lon_0=-25 \
         +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap \
         +order=2,1"
    );
}

// Upstream: test_crs.cpp crs.derivedGeographicCRS_with_affine_transform_to_PROJ
#[test]
fn operation_to_a_translated_crs() {
    let crs = wkt(include_str!("data/translated_wgs84.wkt"));
    let Crs::Geodetic(derived) = &crs else {
        unreachable!("a geodetic CRS");
    };
    assert!(
        derived
            .conversion()
            .unwrap()
            .validate_parameters()
            .is_empty()
    );
    assert_eq!(
        proj(&single(&base_of(&crs), &crs)),
        "+proj=affine +xoff=0.5 +s11=1 +s12=0 +yoff=2.5 +s21=0 +s22=1"
    );
}

fn geocentric(unit: UnitOfMeasure) -> Crs {
    let axis = |name, direction| Axis::new(named(name), name, direction, unit.clone());
    let system = CoordinateSystem::new(
        CoordinateSystemKind::Cartesian,
        named(""),
        vec![
            axis("X", AxisDirection::GeocentricX),
            axis("Y", AxisDirection::GeocentricY),
            axis("Z", AxisDirection::GeocentricZ),
        ],
    )
    .unwrap();
    Crs::Geodetic(GeodeticCrs::new(named(""), GeodeticDatum::epsg_6326(), system).unwrap())
}

// Upstream: test_crs.cpp crs.geocentricCRS_non_meter_unit_as_PROJ_string and
// crs.geocentricCRS_unsupported_unit_as_PROJ_string
#[test]
fn operations_to_geocentric_units() {
    let steps = "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
                 +xy_in=deg +xy_out=rad +step +proj=cart +ellps=WGS84 +step \
                 +proj=unitconvert +xy_in=m +z_in=m";
    for (name, factor, out, has_crs_string) in [
        ("kilometre", 1000.0, "km", false),
        ("my unit", 500.0, "500", true),
    ] {
        let target = geocentric(UnitOfMeasure::new(name, factor, UnitKind::Linear));
        assert_eq!(
            proj(&single(&wgs84(), &target)),
            format!("{steps} +xy_out={out} +z_out={out}")
        );
        // Upstream checks the string of the CRS only for the first unit.
        if !has_crs_string {
            assert!(target.to_proj_string(&ProjStringOptions::new()).is_err());
        }
    }
}

fn utm31() -> ProjectedCrs {
    ProjectedCrs::new(
        named("WGS 84 / UTM zone 31N"),
        GeodeticCrs::epsg_4326(),
        Conversion::utm(named(""), 31, true).unwrap(),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap()
}

// Upstream: test_crs.cpp crs.normalizeForVisualization_derivedprojected_operation
#[test]
fn operation_to_a_derived_projected_crs() {
    let method = OperationMethod::new(named("PROJ unimplemented"));
    let target = Crs::DerivedProjected(DerivedProjectedCrs::new(
        named("derived projectedCRS"),
        utm31(),
        Conversion::new(named("unnamed"), method, Vec::new()),
        CoordinateSystem::northing_easting(UnitOfMeasure::FOOT),
    ));
    let operation = single(&wgs84(), &target);
    assert_eq!(
        proj(&operation),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step +proj=utm +zone=31 +ellps=WGS84 +step +proj=unimplemented +step \
         +proj=unitconvert +xy_in=m +xy_out=ft +step +proj=axisswap +order=2,1"
    );
    assert_eq!(
        proj(&operation.normalize_axis_order().unwrap()),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm \
         +zone=31 +ellps=WGS84 +step +proj=unimplemented +step +proj=unitconvert +xy_in=m \
         +xy_out=ft"
    );
}

// Upstream: test_crs.cpp crs.projectedCRS_as_PROJ_string
#[test]
fn operation_to_utm() {
    let target = Crs::Projected(utm31());
    assert_eq!(
        proj(&single(&wgs84(), &target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step +proj=utm +zone=31 +ellps=WGS84"
    );
    assert_eq!(
        target.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=utm +zone=31 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.projectedCRS_Krovak_EPSG_5221_as_PROJ_string and
// crs.projectedCRS_Krovak_with_approximate_alpha_as_PROJ_string
#[test]
fn operations_to_krovak() {
    let [catalog, _] = catalogs();
    let from_catalog = crs(&catalog, "EPSG:5221");
    assert_eq!(
        proj(&single(&base_of(&from_catalog), &from_catalog)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step +inv +proj=longlat +ellps=bessel +pm=ferro +step +proj=krovak \
         +lat_0=49.5 +lon_0=42.5 +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 \
         +ellps=bessel +pm=ferro"
    );
    let approximate = proj_crs(
        "+proj=krovak +lat_0=49.5 +lon_0=42.5 +alpha=30.28813972222222 +k=0.9999 +x_0=0 \
         +y_0=0 +ellps=bessel +pm=ferro +units=m +no_defs +type=crs",
    );
    assert_eq!(
        proj(&single(&base_of(&approximate), &approximate)),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +inv \
         +proj=longlat +ellps=bessel +pm=ferro +step +proj=krovak +lat_0=49.5 +lon_0=42.5 \
         +alpha=30.2881397222222 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel +pm=ferro"
    );
}

// The test that upstream names
// crs.projected_normalizeForVisualization_do_not_mess_deriving_conversion.
#[test]
fn normalizing_leaves_the_crs() {
    let [catalog, _] = catalogs();
    let target = crs(&catalog, "EPSG:3035");
    let before = target.clone();
    single(&wgs84(), &target).normalize_axis_order().unwrap();
    assert_eq!(target, before);
}
