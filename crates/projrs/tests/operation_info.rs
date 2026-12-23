// Upstream: PROJ/test/unit/test_c_api.cpp

//! What is known about one operation, and texts that are not operations.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

mod database;

use projrs::Direction::Forward;
use projrs::{Context, Coord, DEG_TO_RAD, Error, Transformer};
use projrs_core::crs::Crs;
use projrs_core::geodesic::Geodesic;
use projrs_core::user_input::UserObject;
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

fn context() -> Context {
    Context::builder()
        .database_path(database::database("operation_info").clone())
        .build()
}

// Upstream: test_operationfactory.cpp operation.isPROJInstantiable
#[test]
fn operations_that_can_run() {
    use std::sync::Arc;

    use projrs_core::conversion::{
        CoordinateOperation, HelmertConvention, OperationMethod, Transformation,
    };
    use projrs_core::crs::GeodeticCrs;
    use projrs_core::object::ObjectProperties;

    let unnamed = || ObjectProperties::new("test");
    let shared = |crs: GeodeticCrs| Arc::new(Crs::Geodetic(crs));
    let wgs84 = || shared(GeodeticCrs::epsg_4326());
    let nad83 = shared(GeodeticCrs::epsg_4269());
    let translation = Transformation::helmert(
        unnamed(),
        Arc::clone(&nad83),
        wgs84(),
        HelmertConvention::Translation,
        &[1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0],
    )
    .unwrap();
    let paris = shared(GeodeticCrs::epsg_4807());
    let missing_grid = Transformation::ntv2(unnamed(), paris, wgs84(), "foo.gsb");
    let method = OperationMethod::new(ObjectProperties::new("no known method"));
    let unknown = Transformation::new(unnamed(), nad83, wgs84(), method, Vec::new());
    for (operation, can_run) in [(translation, true), (missing_grid, false), (unknown, false)] {
        let text = CoordinateOperation::Transformation(operation)
            .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
            .unwrap();
        let transformer = Transformer::from_operation(&context(), &text);
        let is_usable = transformer
            .is_ok_and(|transformer| transformer.operations().all(|one| one.is_usable()));
        assert_eq!(is_usable, can_run, "{text}");
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_from_database
#[test]
fn definitions_of_operations_by_code() {
    let urn = "urn:ogc:def:coordinateOperation:EPSG::";
    let transformer = Transformer::from_operation(&context(), &format!("{urn}16031")).unwrap();
    let operation = transformer.operations().next().unwrap();
    assert_eq!(operation.name(), "UTM zone 31N");
    // `proj_pj_info` adds the default ellipsoid. The operation uses it as well.
    assert_eq!(operation.definition(), Some("+proj=utm +zone=31"));
    let explicit = "+proj=utm +zone=31 +ellps=GRS80";
    let explicit = Transformer::from_operation(&context(), explicit).unwrap();
    let input = Coord::new(4.0 * DEG_TO_RAD, 49.0 * DEG_TO_RAD, 0.0, 0.0);
    assert_eq!(
        transformer.transform(Forward, input).unwrap(),
        explicit.transform(Forward, input).unwrap()
    );
    assert_eq!(operation.accuracy(), Some(0.0));

    let transformer = Transformer::from_operation(&context(), &format!("{urn}1024")).unwrap();
    let operation = transformer.operations().next().unwrap();
    assert_eq!(operation.name(), "MGI to ETRS89 (4)");
    assert_eq!(
        operation.definition(),
        Some(
            "+proj=pipeline +step +proj=axisswap +order=2,1 \
             +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 \
             +step +proj=cart +ellps=bessel +step +proj=helmert \
             +x=601.705 +y=84.263 +z=485.227 +rx=-4.7354 +ry=-1.3145 \
             +rz=-5.393 +s=-2.3887 +convention=coordinate_frame \
             +step +inv +proj=cart +ellps=GRS80 +step +proj=pop +v_3 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        )
    );
    assert_eq!(operation.accuracy(), Some(1.0));
}

// Upstream: test_c_api.cpp CApi.proj_get_scope
#[test]
fn noop_has_no_scope() {
    let object = context().create_from_user_input("+proj=noop").unwrap();
    let UserObject::Operation(operation) = object else {
        unreachable!("{object:?}");
    };
    assert!(
        operation
            .domains()
            .iter()
            .all(|domain| domain.scope().is_none())
    );
}

// Upstream: test_c_api.cpp CApi.proj_create
#[test]
fn a_crs_is_not_an_operation() {
    let context = context();
    assert!(context.create_from_user_input("invalid").is_err());
    let catalog = context.create_from_user_input("EPSG:4326").unwrap();
    let UserObject::Crs(catalog) = catalog else {
        unreachable!("{catalog:?}");
    };
    let text = catalog
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
        .unwrap();
    let UserObject::Crs(crs) = context.create_from_user_input(&text).unwrap() else {
        unreachable!("{text}");
    };
    assert_eq!(crs.properties().name(), "WGS 84");
    let error = Transformer::from_operation(&context, &text).unwrap_err();
    assert!(matches!(error, Error::WrongObject { .. }));

    // The geodesic functions use the ellipsoid of the CRS.
    let Crs::Geodetic(crs) = &crs else {
        unreachable!("{text}");
    };
    let shape = crs.ellipsoid();
    let axis = shape.semi_major_axis().si_value();
    let geodesic = Geodesic::new(axis, 1.0 / shape.computed_inverse_flattening());
    let first = Coord::new(2.0 * DEG_TO_RAD, 49.0 * DEG_TO_RAD, 0.0, 0.0);
    let second = Coord::new(2.0 * DEG_TO_RAD, 50.0 * DEG_TO_RAD, 0.0, 0.0);
    let line = geodesic.inverse_coords(first, second);
    assert!((line.x - 111_219.409).abs() < 1e-3 && line.y.abs() < 1e-3);
    let end = geodesic.direct_coords(first, line.y, line.x);
    assert!((end.x - second.x).abs() < 1e-3 && (end.y - second.y).abs() < 1e-3);
    assert!((geodesic.lp_distance(first, second) - 111_219.409).abs() < 1e-3);

    let error = context
        .create_from_user_input("EPSG:i_do_not_exist")
        .unwrap_err();
    assert_eq!(error.to_string(), "no CRS found for EPSG:i_do_not_exist");
}
