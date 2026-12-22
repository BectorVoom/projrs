//! Making and changing objects, from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(clippy::unwrap_used, clippy::panic)]

mod c_api;
mod c_api_text;

use std::sync::Arc;

use c_api::*;
use c_api_text::*;
use projrs_core::CoreError;
use projrs_core::conversion::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    Transformation,
};
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::coordinate_system::{Axis, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{BoundCrs, Crs, EngineeringCrs, GeodeticCrs, ProjectedCrs};
use projrs_core::datum::EngineeringDatum;
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

fn read_proj(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

fn geodetic(crs: Crs) -> GeodeticCrs {
    let Crs::Geodetic(crs) = crs else {
        panic!("not geodetic");
    };
    crs
}

fn is_same(a: &Crs, b: &Crs) -> bool {
    a.is_equivalent_to(b, Criterion::Strict, None)
}

// Upstream: test_c_api.cpp CApi.proj_crs_alter_geodetic_crs
#[test]
fn another_geodetic_crs_in_a_projection() {
    let projected = reread(&projected_crs());
    let new = Arc::new(geodetic(read_proj("+proj=longlat +type=crs")));
    let new_crs = Crs::from(new.as_ref().clone());
    let old = Crs::from(projected.geodetic_crs().unwrap().clone());
    assert!(is_same(&old.with_geodetic_crs(&new).unwrap(), &new_crs));

    let altered = projected.with_geodetic_crs(&new).unwrap();
    let Crs::Projected(altered) = altered else {
        panic!("not projected");
    };
    assert!(is_same(&altered.base().as_ref().clone().into(), &new_crs));

    let deprecated = projected.with_name("new name (deprecated)");
    let altered = deprecated.with_geodetic_crs(&new).unwrap();
    assert_eq!(altered.properties().name(), "new name");
    assert!(altered.properties().is_deprecated());
}

fn check_unit(crs: &Crs, factor: f64, id: Option<(&str, &str)>) {
    let unit = crs.coordinate_system().unwrap().axes()[0].unit();
    assert_eq!(unit.conversion_to_si(), factor);
    assert_eq!(unit.name(), "my unit");
    if let Some((authority, code)) = id {
        assert_eq!(unit.code_space(), authority);
        assert_eq!(unit.code(), code);
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_alter_cs_angular_unit
#[test]
fn another_angle_unit() {
    let crs = reread(&GeodeticCrs::epsg_4326());
    let unit = UnitOfMeasure::new("my unit", 2.0, UnitKind::Angular);
    check_unit(&crs.with_angular_unit(&unit).unwrap(), 2.0, None);
    let unit = unit.with_id("my auth", "my code");
    let altered = crs.with_angular_unit(&unit).unwrap();
    check_unit(&altered, 2.0, Some(("my auth", "my code")));

    let vertical = Crs::from(vertical_crs());
    assert_eq!(
        vertical.with_angular_unit(&unit),
        Err(CoreError::NoGeodeticCrs {
            crs: vertical.kind()
        })
    );
}

// Upstream: test_c_api.cpp CApi.proj_crs_alter_cs_linear_unit
#[test]
fn another_length_unit_of_the_axes() {
    let crs = reread(&projected_crs());
    let unit = UnitOfMeasure::new("my unit", 2.0, UnitKind::Linear);
    check_unit(&crs.with_linear_unit(&unit).unwrap(), 2.0, None);
    let unit = unit.with_id("my auth", "my code");
    let altered = crs.with_linear_unit(&unit).unwrap();
    check_unit(&altered, 2.0, Some(("my auth", "my code")));
}

// Upstream: test_c_api.cpp CApi.proj_crs_alter_parameters_linear_unit
#[test]
fn another_length_unit_of_the_parameters() {
    let Crs::Projected(crs) = reread(&projected_crs()) else {
        panic!("not projected");
    };
    let unit = UnitOfMeasure::new("my unit", 2.0, UnitKind::Linear);
    let text = wkt_2019(&crs.with_parameter_unit(&unit, false));
    assert!(text.contains("500000"), "{text}");
    assert!(text.contains("\"my unit\",2"), "{text}");
    let text = wkt_2019(&crs.with_parameter_unit(&unit, true));
    assert!(text.contains("250000"), "{text}");
    assert!(text.contains("\"my unit\",2"), "{text}");
}

fn wgs84_longitude_latitude(name: &str) -> GeodeticCrs {
    GeodeticCrs::new(
        ObjectProperties::from_name(name),
        GeodeticCrs::epsg_4326().single_datum(),
        CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
    )
    .unwrap()
}

// Upstream: test_c_api.cpp CApi.proj_create_engineering_crs
#[test]
fn an_engineering_crs_with_an_unknown_datum() {
    let crs = EngineeringCrs::new(
        named("name"),
        EngineeringDatum::new(named("Unknown engineering datum")),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    );
    assert_eq!(
        crs.to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal)).unwrap(),
        "LOCAL_CS[\"name\",\n    UNIT[\"metre\",1,\n        AUTHORITY[\"EPSG\",\"9001\"]],\n    \
         AXIS[\"Easting\",EAST],\n    AXIS[\"Northing\",NORTH]]"
    );
}

// Upstream: test_c_api.cpp CApi.proj_alter_name
#[test]
fn another_name() {
    let crs = Crs::from(wgs84_longitude_latitude("WGS 84"));
    let altered = crs.with_name("new name");
    assert_eq!(altered.properties().name(), "new name");
    assert!(!altered.properties().is_deprecated());
    let altered = crs.with_name("new name (deprecated)");
    assert_eq!(altered.properties().name(), "new name");
    assert!(altered.properties().is_deprecated());
}

// Upstream: test_c_api.cpp CApi.proj_alter_id
#[test]
fn another_identifier() {
    let crs = Crs::from(wgs84_longitude_latitude("WGS 84"));
    let altered = crs.with_id(Identifier::new("auth", "code"));
    let ids = altered.properties().identifiers();
    assert_eq!((ids[0].code_space(), ids[0].code()), (Some("auth"), "code"));
    let altered = altered.with_id(Identifier::new("auth2", "code2"));
    let ids = altered.properties().identifiers();
    assert_eq!(
        (ids[0].code_space(), ids[0].code()),
        (Some("auth2"), "code2")
    );
}

fn scale_value() -> (OperationMethod, Vec<OperationParameterValue>) {
    let id = Identifier::new("method auth", "method code");
    let method = OperationMethod::new(named("method").with_id(id));
    let unit = UnitOfMeasure::new("unnamed", 1.0, UnitKind::Scale);
    let value = OperationParameterValue {
        parameter: OperationParameter::new(named("param name")),
        value: ParameterValue::Measure(Measure::new(0.99, unit)),
    };
    (method, vec![value])
}

// Upstream: test_c_api.cpp CApi.proj_create_projected_crs
#[test]
fn a_projected_crs_from_parts() {
    let (method, values) = scale_value();
    let id = Identifier::new("conv auth", "conv code");
    let conversion = Conversion::new(named("conv").with_id(id), method, values);
    let crs = ProjectedCrs::new(
        named("my CRS"),
        wgs84_longitude_latitude("WGS 84"),
        conversion,
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    );
    assert!(crs.is_ok());
}

// Upstream: test_c_api.cpp CApi.proj_create_transformation
#[test]
fn a_transformation_from_parts() {
    let source: Arc<Crs> = Arc::new(wgs84_longitude_latitude("Source CRS").into());
    let target: Arc<Crs> = Arc::new(wgs84_longitude_latitude("WGS 84").into());
    let interpolation: Arc<Crs> = Arc::new(wgs84_longitude_latitude("Interpolation CRS").into());
    let (method, values) = scale_value();
    let id = Identifier::new("transf auth", "transf code");
    let plain = Transformation::new(
        named("transf").with_id(id),
        Arc::clone(&source),
        Arc::clone(&target),
        method,
        values,
    );
    let transformation = plain
        .clone()
        .with_interpolation_crs(interpolation)
        .with_accuracy(PositionalAccuracy::new("0"));
    assert_eq!(transformation.values().len(), 1);
    assert!(is_same(&source, transformation.source_crs()));
    assert!(is_same(&target, transformation.target_crs()));
    assert_eq!(transformation.accuracies().len(), 1);
    assert!(plain.accuracies().is_empty());
}

// Upstream: test_c_api.cpp CApi.proj_create_compound_crs
#[test]
fn a_compound_crs_from_parts() {
    let horizontal: Arc<Crs> = Arc::new(wgs84_longitude_latitude("WGS 84").into());
    let vertical = projrs_core::crs::VerticalCrs::new(
        named("myVertCRS"),
        projrs_core::datum::VerticalDatum::new(named("myVertDatum")),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .unwrap();
    let vertical: Arc<Crs> = Arc::new(vertical.into());
    assert_eq!(vertical.properties().name(), "myVertCRS");
    let crs = projrs_core::crs::CompoundCrs::new(
        named("myCompoundCRS"),
        vec![Arc::clone(&horizontal), Arc::clone(&vertical)],
    )
    .unwrap();
    assert_eq!(Crs::from(crs.clone()).properties().name(), "myCompoundCRS");
    assert!(is_same(&crs.components()[0], &horizontal));
    assert!(is_same(&crs.components()[1], &vertical));
}

// Upstream: test_c_api.cpp CApi.proj_create_cartesian_2D_cs
#[test]
fn the_cartesian_systems() {
    let unit = UnitOfMeasure::METRE;
    let systems = [
        CoordinateSystem::easting_northing(unit.clone()),
        CoordinateSystem::northing_easting(unit.clone()),
        CoordinateSystem::north_pole(unit.clone()),
        CoordinateSystem::south_pole(unit.clone()),
        CoordinateSystem::westing_southing(unit),
    ];
    for system in systems {
        assert_eq!(system.kind(), CoordinateSystemKind::Cartesian);
        assert_eq!(system.axes().len(), 2);
    }
}

fn check_axis(axis: &Axis, names: [&str; 3], unit: (&str, f64), id: Option<(&str, &str)>) {
    assert_eq!(axis.properties().name(), names[0]);
    assert_eq!(axis.abbreviation(), names[1]);
    assert_eq!(axis.direction().name(), names[2]);
    assert_eq!(axis.unit().name(), unit.0);
    assert_eq!(axis.unit().conversion_to_si(), unit.1);
    if let Some((authority, code)) = id {
        assert_eq!(axis.unit().code_space(), authority);
        assert_eq!(axis.unit().code(), code);
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_ellipsoidal_3D_cs
#[test]
fn the_ellipsoidal_3d_systems() {
    const LATITUDE: [&str; 3] = ["Latitude", "lat", "north"];
    const LONGITUDE: [&str; 3] = ["Longitude", "lon", "east"];
    const HEIGHT: [&str; 3] = ["Ellipsoidal height", "h", "up"];
    let system =
        CoordinateSystem::latitude_longitude_height(UnitOfMeasure::DEGREE, UnitOfMeasure::METRE);
    assert_eq!(system.kind(), CoordinateSystemKind::Ellipsoidal);
    let [first, second, third] = system.axes() else {
        panic!("not 3 axes");
    };
    let degree = ("degree", 0.017453292519943295);
    check_axis(first, LATITUDE, degree, Some(("EPSG", "9122")));
    check_axis(second, LONGITUDE, degree, Some(("EPSG", "9122")));
    check_axis(third, HEIGHT, ("metre", 1.0), Some(("EPSG", "9001")));

    let system = CoordinateSystem::longitude_latitude_height(
        UnitOfMeasure::new("foo", 0.5, UnitKind::Angular),
        UnitOfMeasure::new("bar", 0.6, UnitKind::Linear),
    );
    assert_eq!(system.kind(), CoordinateSystemKind::Ellipsoidal);
    let [first, second, third] = system.axes() else {
        panic!("not 3 axes");
    };
    check_axis(first, LONGITUDE, ("foo", 0.5), None);
    check_axis(second, LATITUDE, ("foo", 0.5), None);
    check_axis(third, HEIGHT, ("bar", 0.6), None);
}

fn unnamed() -> ObjectProperties {
    named("unnamed")
}

fn affine(name: ObjectProperties, units: [UnitOfMeasure; 6]) -> Conversion {
    let values = [1.1, 2.1, 3.1, 4.1, 5.1, 6.1];
    let mut units = units.into_iter();
    let values = values.map(|value| Measure::new(value, units.next().unwrap()));
    Conversion::affine(name, values).unwrap()
}

// Upstream: test_c_api.cpp CApi.proj_create_linear_affine_parametric_conversion
#[test]
fn an_affine_conversion() {
    let metre = UnitOfMeasure::METRE;
    let unity = UnitOfMeasure::SCALE_UNITY;
    let conversion = affine(
        unnamed(),
        [
            metre.clone(),
            unity.clone(),
            unity.clone(),
            metre,
            unity.clone(),
            unity,
        ],
    );
    assert_eq!(wkt_2019(&conversion), AFFINE);

    let linear = |name, factor| UnitOfMeasure::new(name, factor, UnitKind::Linear);
    let scale = |name, factor| UnitOfMeasure::new(name, factor, UnitKind::Scale);
    let conversion = affine(
        named("conversion name"),
        [
            linear("my unit1", 0.11),
            scale("my unit2", 0.12),
            scale("my unit3", 0.13),
            linear("my unit4", 0.14),
            scale("my unit5", 0.15),
            scale("my unit6", 0.16),
        ],
    );
    assert_eq!(wkt_2019(&conversion), AFFINE_NAMED);
}

// Upstream: test_c_api.cpp CApi.proj_create_linear_3D_affine_parametric_conversion
#[test]
fn an_affine_conversion_of_3_axes() {
    let numbers = [
        1.1, 2.1, 3.1, 4.1, 5.1, 6.1, 7.1, 8.1, 9.1, 10.1, 11.1, 12.1,
    ];
    let values = std::array::from_fn(|position| {
        let unit = if position % 4 == 0 {
            UnitOfMeasure::METRE
        } else {
            UnitOfMeasure::SCALE_UNITY
        };
        Measure::new(numbers[position], unit)
    });
    let conversion = Conversion::affine_3d(unnamed(), values).unwrap();
    assert_eq!(wkt_2019(&conversion), AFFINE_3D);
    assert_eq!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .unwrap(),
        "+proj=affine +xoff=1.1 +s11=2.1 +s12=3.1 +s13=4.1 +yoff=5.1 +s21=6.1 +s22=7.1 \
         +s23=8.1 +zoff=9.1 +s31=10.1 +s32=11.1 +s33=12.1"
    );
}

// From `proj_create_cs` (c_api.cpp): each kind takes a number of axes, and
// the units of the axes may differ.
#[test]
fn a_coordinate_system_from_axes() {
    let geographic = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
    assert_eq!(geographic.kind(), CoordinateSystemKind::Ellipsoidal);
    assert_eq!(geographic.axes().len(), 2);
    let axes = CoordinateSystem::easting_northing(UnitOfMeasure::METRE)
        .axes()
        .to_vec();
    let kind = CoordinateSystemKind::Cartesian;
    assert!(CoordinateSystem::with_any_units(kind, named(""), axes.clone()).is_ok());
    let one = axes[..1].to_vec();
    assert!(CoordinateSystem::with_any_units(kind, named(""), one).is_err());
}

// From `proj_create_vertical_crs_ex` (c_api.cpp): the geoid model is a
// transformation without values to EPSG:4979.
#[test]
fn a_vertical_crs_with_a_geoid_model() {
    let plain: Arc<Crs> = Arc::new(vertical_crs().into());
    let model = Transformation::new(
        named("geoid model"),
        plain,
        Arc::new(GeodeticCrs::epsg_4979().into()),
        OperationMethod::new(ObjectProperties::default()),
        Vec::new(),
    )
    .with_accuracy(PositionalAccuracy::new("0.1"));
    let crs = vertical_crs().with_geoid_model(model);
    assert_eq!(crs.geoid_models().len(), 1);
    assert_eq!(crs.geoid_models()[0].accuracies().len(), 1);
    assert!(wkt_2019(&crs).contains("GEOIDMODEL[\"geoid model\""));
}

// From `proj_coordinate_metadata_create` (c_api.cpp): a static CRS takes no
// epoch.
#[test]
fn a_static_crs_takes_no_epoch() {
    let crs = Crs::from(vertical_crs());
    assert_eq!(
        CoordinateMetadata::create_with_epoch(crs, 2010.0),
        Err(CoreError::UnexpectedEpoch)
    );
}

// From `proj_crs_create_bound_crs` (c_api.cpp): the base, the hub, and the
// transformation between them.
#[test]
fn a_bound_crs_from_parts() {
    let bound = bound_crs();
    let again = BoundCrs::new(
        ObjectProperties::default(),
        Arc::clone(bound.base()),
        Arc::clone(bound.hub()),
        Arc::clone(bound.transformation()),
    );
    assert!(is_same(&again.into(), &bound.into()));
}
