// Upstream: PROJ/test/unit/test_operationfactory.cpp
// Upstream: PROJ/test/unit/test_c_api.cpp

//! Heights with a geoid model that is a grid file, and CRSs on other bodies.

#![allow(clippy::unwrap_used)]

#[path = "planner/mod.rs"]
mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{builder, catalogs, crs, name, operations, proj, proj_crs};
use projrs_core::catalog::OperationCatalog;
use projrs_core::conversion::{OperationMethod, Transformation};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{CompoundCrs, Crs, VerticalCrs};
use projrs_core::datum::VerticalDatum;
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::ObjectProperties;
use projrs_core::projjson::{ProjJsonExport, ProjJsonOptions, ProjJsonReader};
use projrs_core::unit::{UnitKind, UnitOfMeasure};
use projrs_core::wkt::WktReader;
use projrs_ops::planner::{GridUse, PlannerError, SpatialCriterion};

/// Upstream reads these with its database.
fn read(catalog: &Arc<dyn OperationCatalog>, text: &str) -> Crs {
    let reader = WktReader::new().with_catalog(&**catalog);
    reader.read_crs(text).unwrap().value
}

#[test]
fn the_area_of_a_grid_depends_on_the_datum() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .grid_use(GridUse::Ignore);
        let source = read(&catalog, include_str!("data/virgin_islands.wkt"));
        let target = crs(&catalog, "EPSG:6319")
            .promote_to_3d(None, Some(&*catalog))
            .unwrap();
        let list = operations(&planner, &source, &target);
        assert_eq!(
            name(&list[0]),
            "Inverse of SPCS83Puerto Rico & Virgin Islands zone (meter) + \
             Transformation from VIVD09 height + \
             PROJ us_noaa_g2012bp0.tif to NAD83(2011)"
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +inv +proj=lcc +lat_0=17.8333333333333 \
             +lon_0=-66.4333333333333 +lat_1=18.4333333333333 \
             +lat_2=18.0333333333333 +x_0=200000 +y_0=200000 +ellps=GRS80 \
             +step +proj=vgridshift +grids=us_noaa_g2012bp0.tif +multiplier=1 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );
        let [domain] = list[0].domains() else {
            unreachable!("{:?}", list[0].domains());
        };
        // Not the area of Puerto Rico, which uses the same grid.
        assert_eq!(
            domain.domain_of_validity().unwrap().description(),
            Some("US Virgin Islands - onshore - St Croix, St John, and St Thomas.")
        );
    }
}

#[test]
fn a_grid_between_datums_of_an_ensemble() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .grid_use(GridUse::Ignore);
        let source = read(&catalog, include_str!("data/odn_osgm15.wkt"));
        let list = operations(&planner, &source, &crs(&catalog, "EPSG:11007"));
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +inv +proj=tmerc +lat_0=49 +lon_0=-2 +k=0.9996012717 \
             +x_0=400000 +y_0=-100000 +ellps=airy \
             +step +proj=hgridshift +grids=uk_os_OSTN15_NTv2_OSGBtoETRS.tif \
             +step +proj=vgridshift +grids=uk_os_OSGM15_GB.tif +multiplier=1 \
             +step +proj=cart +ellps=GRS80"
        );
    }
}

#[test]
fn crs_on_two_bodies_need_an_option() {
    let moon = proj_crs("+proj=longlat +R=1737400 +no_defs +type=crs");
    let earth = proj_crs("+proj=longlat +ellps=GRS80 +no_defs +type=crs");
    let planner = projrs_ops::planner::OperationPlanner::builder();
    let result = planner.clone().build().operations(&moon, &earth);
    assert!(matches!(result, Err(PlannerError::CelestialBody { .. })));
    let planner = planner.ignore_celestial_body(true);
    assert_eq!(operations(&planner, &moon, &earth).len(), 1);
}

/// A compound CRS whose height has a grid file as its geoid model, as upstream's
/// `proj_create_vertical_crs_ex` makes it.
fn with_height(
    horizontal: Crs,
    height: &VerticalCrs,
    grid: &str,
    change: impl FnOnce(Transformation) -> Transformation,
) -> Crs {
    let model = Transformation::new(
        ObjectProperties::new(format!("PROJ {grid}")),
        Arc::new(height.clone().into()),
        Arc::new(projrs_core::crs::GeodeticCrs::epsg_4979().into()),
        OperationMethod::new(ObjectProperties::default()),
        Vec::new(),
    );
    let height = height.clone().with_geoid_model(change(model));
    let parts = vec![Arc::new(horizontal), Arc::new(height.into())];
    CompoundCrs::new(ObjectProperties::new("Compound"), parts)
        .unwrap()
        .into()
}

fn height_in_feet(name: &str) -> VerticalCrs {
    let feet = UnitOfMeasure::new("US survey foot", 0.304_800_609_601_219, UnitKind::Linear);
    VerticalCrs::new(
        ObjectProperties::new(name),
        VerticalDatum::new(ObjectProperties::new("myVertDatum")),
        CoordinateSystem::gravity_related_height(feet),
    )
    .unwrap()
}

const FROM_FEET: &str = "+proj=pipeline \
     +step +inv +proj=utm +zone=11 +ellps=GRS80 \
     +step +proj=unitconvert +z_in=us-ft +z_out=m \
     +step +proj=vgridshift +grids=@foo.gtx +multiplier=1 \
     +step +proj=unitconvert +xy_in=rad +xy_out=deg \
     +step +proj=axisswap +order=2,1";

// Upstream: test_c_api.cpp CApi.proj_create_vertical_crs_ex
#[test]
fn a_grid_with_an_accuracy() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "")
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .grid_use(GridUse::Ignore);
        let height = height_in_feet("myVertCRS (ftUS)");
        let utm = crs(&catalog, "EPSG:6340");
        let source = with_height(utm, &height, "@foo.gtx", |model| {
            model.with_accuracy(PositionalAccuracy::new("123"))
        });
        let list = operations(&planner, &source, &crs(&catalog, "EPSG:6319"));
        assert_eq!(
            name(&list[0]),
            "Inverse of UTM zone 11N + \
             Conversion from myVertCRS (ftUS) to myVertCRS + \
             Transformation from myVertCRS to NAD83(2011)"
        );
        assert_eq!(proj(&list[0]), FROM_FEET);
        assert_eq!(list[0].accuracies()[0].value(), "123");
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_vertical_crs_ex_with_geog_crs
#[test]
fn a_grid_in_another_geographic_crs() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "")
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .grid_use(GridUse::Ignore);
        let wgs84 = Arc::new(crs(&catalog, "EPSG:4979"));
        let height = height_in_feet("myVertCRS");
        let utm = crs(&catalog, "EPSG:6340");
        let source = with_height(utm, &height, "@foo.gtx", |model| {
            model.with_interpolation_crs(wgs84)
        });
        let text = source.to_projjson(&ProjJsonOptions::new());
        let reread = ProjJsonReader::new().read_crs(&text).unwrap().value;
        for source in [source, reread] {
            let list = operations(&planner, &source, &crs(&catalog, "EPSG:6319"));
            assert_eq!(
                name(&list[0]),
                "Inverse of UTM zone 11N + \
                 Conversion from myVertCRS to myVertCRS (metre) + \
                 Transformation from myVertCRS (metre) to WGS 84 \
                 using NAD83(2011) to WGS 84 (1)"
            );
            assert_eq!(proj(&list[0]), FROM_FEET);
        }
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_vertical_crs_ex_implied_accuracy
#[test]
fn a_grid_gets_its_accuracy_from_the_catalog() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "")
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .grid_use(GridUse::Ignore);
        let Crs::Vertical(known) = crs(&catalog, "EPSG:5711") else {
            unreachable!("not a vertical CRS");
        };
        let height = VerticalCrs::new(
            ObjectProperties::new("Vertical"),
            known.datum().clone(),
            CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
        )
        .unwrap();
        let target = crs(&catalog, "EPSG:4939");
        let interpolation = Arc::new(target.clone());
        let grid = "au_ga_AUSGeoid09_V1.01.tif";
        let source = with_height(crs(&catalog, "EPSG:4283"), &height, grid, |model| {
            model.with_interpolation_crs(interpolation)
        });
        let list = operations(&planner, &source, &target);
        // The accuracy of EPSG:5656 and EPSG:5657.
        assert_eq!(list[0].accuracies()[0].value(), "0.15");
        let area = list[0].domains()[0].domain_of_validity().unwrap();
        let area = area.geographic_elements().first().unwrap();
        assert!(area.north() <= -10.0 && area.west() >= 110.0, "{area:?}");
    }
}
