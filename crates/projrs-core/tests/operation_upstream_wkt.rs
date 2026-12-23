// Upstream: PROJ/test/unit/test_operation.cpp

//! Upstream's tests of operations in WKT.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::conversion::{
    Conversion, CoordinateOperation, FalseCoordinates, NaturalOriginPoints, Transformation,
};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, GeodeticCrs, ProjectedCrs};
use projrs_core::metadata::Identifier;
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

fn read(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

fn read_loose(text: &str) -> Crs {
    WktReader::new()
        .with_strict(false)
        .read_crs(text)
        .unwrap()
        .value
}

#[track_caller]
fn conversion_of(crs: &Crs) -> &Conversion {
    let Crs::Projected(crs) = crs else {
        panic!("expected a projected CRS");
    };
    crs.conversion()
}

#[track_caller]
fn transformation(text: &str) -> Transformation {
    let WktObject::Transformation(transformation) = WktReader::new().read(text).unwrap().value
    else {
        panic!("expected a transformation");
    };
    transformation
}

fn wkt2<T: WktExport>(object: &T) -> String {
    object
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2015))
        .unwrap()
}

fn wkt1<T: WktExport>(object: &T) -> String {
    object
        .to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal))
        .unwrap()
}

fn proj<T: ProjStringExport>(object: &T) -> String {
    object.to_proj_string(&ProjStringOptions::new()).unwrap()
}

fn degrees(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn scale(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::SCALE_UNITY)
}

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

fn web_mercator(properties: ObjectProperties) -> Crs {
    let conversion = Conversion::popular_visualisation_pseudo_mercator(
        named(""),
        degrees(0.0),
        degrees(0.0),
        metres(0.0),
        metres(0.0),
    )
    .unwrap();
    let crs = ProjectedCrs::new(
        properties,
        GeodeticCrs::epsg_4326(),
        conversion,
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    );
    Crs::Projected(crs.unwrap())
}

// Upstream: test_operation.cpp operation.webmerc_import_from_GDAL_wkt1
#[test]
fn web_mercator_is_read_from_wkt1() {
    let text = wkt1(&web_mercator(named("Pseudo-Mercator")));
    let crs = read(&text);
    assert_eq!(
        wkt2(conversion_of(&crs)),
        include_str!("operation_texts/web_mercator_conversion.wkt")
    );
}

// Upstream: test_operation.cpp operation.webmerc_import_from_GDAL_wkt1_with_EPSG_code
#[test]
fn web_mercator_with_a_code_keeps_one_identifier() {
    let properties = named("Pseudo-Mercator").with_id(Identifier::new("EPSG", "3857"));
    let text = wkt1(&web_mercator(properties));
    assert!(text.contains("3857"), "{text}");
    let crs = read(&text);
    assert!(matches!(crs, Crs::Projected(_)));
    assert_eq!(crs.properties().identifiers().len(), 1);
}

// Upstream: test_operation.cpp operation.webmerc_import_from_broken_esri_WGS_84_Pseudo_Mercator
#[test]
fn web_mercator_of_a_broken_export() {
    let crs = read_loose(include_str!("operation_texts/broken_web_mercator.wkt"));
    assert_eq!(
        wkt2(conversion_of(&crs)),
        include_str!("operation_texts/web_mercator_conversion.wkt")
    );
}

// Upstream: test_operation.cpp operation.wkt1_import_equivalent_parameters
#[test]
fn parameters_with_other_spellings() {
    let crs = read(include_str!("operation_texts/hotine_two_points.wkt"));
    let points = NaturalOriginPoints {
        latitude_point1: degrees(2.0),
        longitude_point1: degrees(3.0),
        latitude_point2: degrees(4.0),
        longitude_point2: degrees(5.0),
    };
    let expected = Conversion::hotine_oblique_mercator_two_point_natural_origin(
        named(""),
        degrees(1.0),
        points,
        scale(6.0),
        FalseCoordinates {
            easting: metres(7.0),
            northing: metres(8.0),
        },
    )
    .unwrap();
    assert_eq!(wkt1(conversion_of(&crs)), wkt1(&expected));
}

// Upstream: test_operation.cpp operation.wkt1_import_mercator_variant_A
#[test]
fn mercator_with_one_parallel() {
    let crs = read(include_str!("operation_texts/mercator_a.wkt"));
    let expected = Conversion::mercator_variant_a(
        named("unknown"),
        degrees(0.0),
        degrees(1.0),
        scale(2.0),
        metres(3.0),
        metres(4.0),
    )
    .unwrap();
    assert_eq!(wkt2(conversion_of(&crs)), wkt2(&expected));
}

// Upstream: test_operation.cpp operation.wkt1_import_mercator_variant_A_that_is_variant_B
#[test]
fn mercator_that_names_a_standard_parallel() {
    let crs = read(include_str!("operation_texts/mercator_b.wkt"));
    let expected = Conversion::mercator_variant_b(
        named("unnamed"),
        degrees(-1.0),
        degrees(2.0),
        metres(3.0),
        metres(4.0),
    )
    .unwrap();
    assert!(conversion_of(&crs).is_equivalent_to(&expected, Criterion::Equivalent));
}

// Upstream: test_operation.cpp operation.wkt1_import_polar_stereographic_variantA
#[test]
fn polar_stereographic_at_a_pole() {
    let crs = read(include_str!("operation_texts/polar_a.wkt"));
    let expected = Conversion::polar_stereographic_variant_a(
        named("unknown"),
        degrees(-90.0),
        degrees(2.0),
        scale(3.0),
        metres(4.0),
        metres(5.0),
    )
    .unwrap();
    assert_eq!(wkt2(conversion_of(&crs)), wkt2(&expected));
}

// Upstream: test_operation.cpp operation.wkt1_import_polar_stereographic_variantB
#[test]
fn polar_stereographic_with_a_standard_parallel() {
    let crs = read(include_str!("operation_texts/polar_b.wkt"));
    let expected = Conversion::polar_stereographic_variant_b(
        named("unknown"),
        degrees(-70.0),
        degrees(2.0),
        metres(4.0),
        metres(5.0),
    )
    .unwrap();
    assert_eq!(wkt2(conversion_of(&crs)), wkt2(&expected));
}

// Upstream: test_operation.cpp operation.wkt1_import_polar_stereographic_ambiguous
#[test]
fn polar_stereographic_that_is_neither() {
    let crs = read(include_str!("operation_texts/polar_ambiguous.wkt"));
    let method = conversion_of(&crs).method();
    assert_eq!(method.properties().name(), "Polar_Stereographic");
}

// Upstream: test_operation.cpp operation.conversion_missing_parameter
#[test]
fn missing_zero_parameters_are_the_same() {
    let texts = [
        include_str!("operation_texts/missing_parameter_1.wkt"),
        include_str!("operation_texts/missing_parameter_2.wkt"),
        include_str!("operation_texts/missing_parameter_3.wkt"),
        include_str!("operation_texts/missing_parameter_4.wkt"),
        include_str!("operation_texts/missing_parameter_5.wkt"),
    ];
    let [first, second, third, fourth, fifth] = texts.map(read);
    let same = |a: &Crs, b: &Crs| a.is_equivalent_to(b, Criterion::Equivalent, None);
    for (a, b) in [(&first, &second), (&first, &third), (&second, &third)] {
        assert!(same(a, b) && same(b, a));
    }
    for other in [&fourth, &fifth] {
        assert!(!same(&first, other) && !same(other, &first));
    }
}

// Upstream: test_operation.cpp operation.conversion_missing_parameter_scale
#[test]
fn missing_scale_of_one_is_the_same() {
    let texts = [
        include_str!("operation_texts/missing_scale_1.wkt"),
        include_str!("operation_texts/missing_scale_2.wkt"),
        include_str!("operation_texts/missing_scale_3.wkt"),
    ];
    let [first, second, third] = texts.map(read);
    let same = |a: &Crs, b: &Crs| a.is_equivalent_to(b, Criterion::Equivalent, None);
    assert!(same(&first, &second) && same(&second, &first));
    for other in [&first, &second] {
        assert!(!same(other, &third) && !same(&third, other));
    }
}

/// The PROJ strings of a transformation and of its inverse.
fn both_ways(text: &str) -> [String; 2] {
    let forward = CoordinateOperation::Transformation(transformation(text));
    let inverse = forward.inverse().unwrap();
    [proj(&forward), proj(&inverse)]
}

// Upstream: test_operation.cpp operation.export_of_Cartesian_Grid_Offsets_with_EngineeringCRS
#[test]
fn grid_offsets_from_an_engineering_crs() {
    assert_eq!(
        both_ways(include_str!("operation_texts/grid_offsets.wkt")),
        [
            "+proj=affine +xoff=550015 +yoff=8780001",
            "+proj=affine +xoff=-550015 +yoff=-8780001"
        ]
    );
}

// Upstream: test_operation.cpp operation.export_of_boundCRS_with_proj_string_method
#[test]
fn bound_crs_with_a_proj_string_as_method() {
    let Crs::Bound(bound) = read(include_str!("operation_texts/bound_proj_method.wkt")) else {
        panic!("expected a bound CRS");
    };
    assert_eq!(
        proj(bound.transformation().as_ref()),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=axisswap \
         +order=2,1 +step +proj=cart +ellps=GRS80 +step +proj=helmert \
         +convention=coordinate_frame +exact +step +inv +proj=cart +ellps=WGS84 +step \
         +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=rad +xy_out=deg"
    );
}

// Upstream: test_operation.cpp operation.Geographic3DToGravityRelatedHeight
#[test]
fn geoid_height_as_a_parameter() {
    assert_eq!(
        both_ways(include_str!("operation_texts/geoid_height.wkt")),
        [
            "+proj=affine +zoff=-10",
            "+proj=pipeline +step +inv +proj=affine +zoff=-10"
        ]
    );
}

// Upstream: test_operation.cpp operation.inverse_of_Geographic3DToGravityRelatedHeight
#[test]
fn inverse_geoid_height_as_a_parameter() {
    assert_eq!(
        both_ways(include_str!("operation_texts/geoid_height_inverse.wkt")),
        [
            "+proj=affine +zoff=10",
            "+proj=pipeline +step +inv +proj=affine +zoff=10"
        ]
    );
}

// Upstream: test_operation.cpp operation.CoordinateFrameRotationFullMatrixGeog2D
#[test]
fn coordinate_frame_rotation_with_the_full_matrix() {
    let helmert = "+proj=helmert +exact +x=1138.7432 +y=-2064.4761 +z=110.7016 +rx=-214.615206 \
                   +ry=479.360036 +rz=-164.703951 +s=-402.32073 +convention=coordinate_frame";
    let pipeline = |first: &str, step: String, second: &str| {
        format!(
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps={first} +step {step} \
             +step +inv +proj=cart +ellps={second} +step +proj=pop +v_3 +step +proj=unitconvert \
             +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
        )
    };
    assert_eq!(
        both_ways(include_str!("operation_texts/full_matrix.wkt")),
        [
            pipeline("intl", helmert.to_owned(), "WGS84"),
            pipeline("WGS84", format!("+inv {helmert}"), "intl"),
        ]
    );
}

// Upstream: test_operation.cpp operation.helmert_between_geog3D_and_compound
#[test]
fn helmert_from_3d_to_a_compound_crs() {
    let helmert = "+proj=helmert +x=-646.6552 +y=-165.0859 +z=-437.6858 +rx=4.77773 \
                   +ry=-0.39139 +rz=-1.07485 +s=2.0025 +convention=coordinate_frame";
    let [forward, inverse] = both_ways(include_str!("operation_texts/helmert_to_compound.wkt"));
    assert_eq!(
        forward,
        format!(
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=GRS80 +step {helmert} +step \
             +inv +proj=cart +ellps=bessel +step +proj=unitconvert +xy_in=rad +xy_out=deg +step \
             +proj=axisswap +order=2,1"
        )
    );
    assert_eq!(
        inverse,
        format!(
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad +step +proj=cart +ellps=bessel +step +inv {helmert} +step +inv \
             +proj=cart +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg \
             +z_out=m +step +proj=axisswap +order=2,1"
        )
    );
}
