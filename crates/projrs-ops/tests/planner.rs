// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! The operation planner for projected and bound CRSs, without a catalog.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{Conversion, CoordinateOperation};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{BoundCrs, Crs, GeodeticCrs, ProjectedCrs};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_ops::planner::OperationPlanner;

/// Upstream's `createOperation`: no catalog, the first result.
fn single(source: &Crs, target: &Crs) -> CoordinateOperation {
    OperationPlanner::builder()
        .build()
        .operations(source, target)
        .unwrap()
        .remove(0)
}

fn proj(operation: &CoordinateOperation) -> String {
    operation.to_proj_string(&ProjStringOptions::new()).unwrap()
}

fn utm(base: GeodeticCrs, zone: u32) -> ProjectedCrs {
    ProjectedCrs::new(
        ObjectProperties::new("unknown"),
        base,
        Conversion::utm(ObjectProperties::default(), zone, true).unwrap(),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap()
}

fn utm_wgs84(zone: u32) -> Crs {
    Crs::Projected(utm(GeodeticCrs::epsg_4326(), zone))
}

fn bound(base: Crs) -> Crs {
    Crs::Bound(
        BoundCrs::from_towgs84(Arc::new(base), &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]).unwrap(),
    )
}

#[test]
fn geog_to_projected() {
    let wgs84 = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let operation = single(&wgs84, &utm_wgs84(31));
    assert!(matches!(operation, CoordinateOperation::Conversion(_)));
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm +zone=31 +ellps=WGS84"#
    );
    let operation = single(&utm_wgs84(31), &wgs84);
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +inv +proj=utm +zone=31 +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
    );
}

#[test]
fn longlat_to_latlong() {
    let source = Crs::Geodetic(GeodeticCrs::ogc_crs84());
    let target = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let operation = single(&source, &target);
    assert!(matches!(operation, CoordinateOperation::Conversion(_)));
    let ends = |operation: &CoordinateOperation, from: &Crs, to: &Crs| {
        let is = |end: Option<&Arc<Crs>>, crs: &Crs| {
            end.is_some_and(|end| end.is_equivalent_to(crs, Criterion::Equivalent, None))
        };
        is(operation.source_crs(), from) && is(operation.target_crs(), to)
    };
    assert!(ends(&operation, &source, &target));
    assert_eq!(proj(&operation), "+proj=axisswap +order=2,1");
    let inverse = operation.inverse().unwrap();
    assert!(matches!(inverse, CoordinateOperation::Conversion(_)));
    assert!(ends(&inverse, &target, &source));
}

#[test]
fn longlat_to_projected() {
    let source = Crs::Geodetic(GeodeticCrs::ogc_crs84());
    let operation = single(&source, &utm_wgs84(31));
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm +zone=31 +ellps=WGS84"#
    );
}

#[test]
fn projected_to_projected() {
    let operation = single(&utm_wgs84(31), &utm_wgs84(32));
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +inv +proj=utm +zone=31 +ellps=WGS84 +step +proj=utm +zone=32 +ellps=WGS84"#
    );
}

#[test]
fn bound_geog_to_geog() {
    let source = bound(Crs::Geodetic(GeodeticCrs::epsg_4807()));
    let target = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let operation = single(&source, &target);
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=push +v_3 +step +proj=cart +ellps=clrk80ign +step +proj=helmert +x=1 +y=2 +z=3 +rx=4 +ry=5 +rz=6 +s=7 +convention=position_vector +step +inv +proj=cart +ellps=WGS84 +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
    );
}

#[test]
fn bound_geog_to_geocentric() {
    let source = bound(Crs::Geodetic(GeodeticCrs::epsg_4807()));
    let target = Crs::Geodetic(GeodeticCrs::epsg_4978());
    let operation = single(&source, &target);
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=cart +ellps=clrk80ign +step +proj=helmert +x=1 +y=2 +z=3 +rx=4 +ry=5 +rz=6 +s=7 +convention=position_vector"#
    );
}

#[test]
fn bound_projected_to_geog() {
    let source = bound(Crs::Projected(utm(GeodeticCrs::epsg_4807(), 31)));
    let target = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let operation = single(&source, &target);
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +inv +proj=utm +zone=31 +ellps=clrk80ign +pm=paris +step +proj=push +v_3 +step +proj=cart +ellps=clrk80ign +step +proj=helmert +x=1 +y=2 +z=3 +rx=4 +ry=5 +rz=6 +s=7 +convention=position_vector +step +inv +proj=cart +ellps=WGS84 +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
    );
}

// Upstream: test_operation.cpp operation.webmerc_export
#[test]
fn geog_to_web_mercator() {
    let mercator = ProjectedCrs::new(
        ObjectProperties::new("unknown"),
        GeodeticCrs::epsg_4326(),
        Conversion::popular_visualisation_pseudo_mercator(
            ObjectProperties::default(),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
            Measure::new(2.0, UnitOfMeasure::DEGREE),
            Measure::new(3.0, UnitOfMeasure::METRE),
            Measure::new(4.0, UnitOfMeasure::METRE),
        )
        .unwrap(),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap();
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    assert_eq!(
        proj(&single(&source, &Crs::Projected(mercator))),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
         +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=webmerc \
         +lat_0=0 +lon_0=2 +x_0=3 +y_0=4 +ellps=WGS84"
    );
}

#[test]
fn a_proj_string_can_need_the_time_of_each_point() {
    use projrs_core::conversion::ProjBasedOperation;
    use projrs_core::object::ObjectProperties;
    use projrs_ops::planner::requires_input_time;
    for (text, expected) in [
        ("+proj=helmert +t_epoch=2010", true),
        ("+proj=helmert", false),
        ("+proj=deformation +t_epoch=2010 +grids=a.tif", true),
        ("+proj=deformation +dt=1 +grids=a.tif", false),
        ("+proj=defmodel +model=a.json", true),
        (
            "+proj=pipeline +step +proj=set +v_4=2020 +step +proj=helmert +t_epoch=2010",
            false,
        ),
    ] {
        let properties = ObjectProperties::new("");
        let operation = ProjBasedOperation::without_crs(properties, text).unwrap();
        let operation = CoordinateOperation::ProjBased(operation);
        assert_eq!(requires_input_time(&operation), expected, "{text}");
    }
}
