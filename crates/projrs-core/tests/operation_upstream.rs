// Upstream: PROJ/test/unit/test_operation.cpp

//! Upstream's tests of transformations and their comparison.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{
    ConcatenatedOperation, Conversion, CoordinateOperation, HelmertConvention,
    MolodenskyParameters, OperationMethod, OperationParameter, OperationParameterValue,
    ParameterValue, TimeDependentHelmert, Transformation,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

fn shared(crs: GeodeticCrs) -> Arc<Crs> {
    Arc::new(Crs::Geodetic(crs))
}

fn unnamed() -> ObjectProperties {
    ObjectProperties::new("")
}

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

fn wkt<T: WktExport>(object: &T) -> String {
    object
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2015))
        .unwrap()
}

fn proj<T: ProjStringExport>(object: &T) -> String {
    object.to_proj_string(&ProjStringOptions::new()).unwrap()
}

fn without_space(text: &str) -> String {
    text.replace([' ', '\n'], "")
}

#[track_caller]
fn contains(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part} not in {text}");
    }
}

fn wrap(transformation: Transformation) -> CoordinateOperation {
    CoordinateOperation::Transformation(transformation)
}

fn inverse_of(transformation: &Transformation) -> CoordinateOperation {
    wrap(transformation.clone()).inverse().unwrap()
}

/// The inverse of an operation that stays a transformation.
#[track_caller]
fn inverse_transformation(forward: &Transformation) -> Transformation {
    let CoordinateOperation::Transformation(inverse) = inverse_of(forward) else {
        panic!("expected a transformation");
    };
    inverse
}

#[track_caller]
fn assert_swapped(forward: &Transformation, inverse: &CoordinateOperation) {
    let name = |crs: Option<&Arc<Crs>>| crs.unwrap().properties().name().to_owned();
    assert_eq!(name(Some(forward.source_crs())), name(inverse.target_crs()));
    assert_eq!(name(Some(forward.target_crs())), name(inverse.source_crs()));
}

/// A transformation from EPSG:4326 to EPSG:4807 with grid files.
fn with_files(name: &str, files: &[(&str, &str)]) -> Transformation {
    let values = files
        .iter()
        .map(|(parameter, file)| OperationParameterValue {
            parameter: OperationParameter::new(named(parameter)),
            value: ParameterValue::FileName((*file).to_owned()),
        });
    Transformation::new(
        named(name),
        shared(GeodeticCrs::epsg_4326()),
        shared(GeodeticCrs::epsg_4807()),
        OperationMethod::new(unnamed()),
        values.collect(),
    )
}

// Upstream: test_operation.cpp operation.SingleOperation
#[test]
fn transformations_are_compared() {
    let create = |files: &[(&str, &str)]| {
        with_files("", files)
            .with_interpolation_crs(shared(GeodeticCrs::epsg_4979()))
            .with_accuracy(PositionalAccuracy::new("0.1"))
    };
    let first = create(&[("paramName", "foo.bin")]);
    let strict = Criterion::Strict;
    assert!(first.is_equivalent_to(&first, strict));
    let whole = wrap(first.clone());
    assert!(whole.is_equivalent_to(&whole.clone(), strict));
    let inverse = whole.inverse().unwrap();
    assert!(inverse.is_equivalent_to(&inverse.clone(), strict));
    for other in [
        create(&[("paramName2", "foo.bin")]),
        create(&[("paramName", "foo.bin"), ("paramName2", "foo2.bin")]),
        create(&[("paramName", "foo2.bin")]),
    ] {
        assert!(!first.is_equivalent_to(&other, strict));
    }
}

// Upstream: test_operation.cpp operation.SingleOperation_different_order
#[test]
fn order_of_parameters_matters_only_in_a_strict_comparison() {
    let first = with_files(
        "ignored1",
        &[("paramName", "foo.bin"), ("paramName2", "foo2.bin")],
    );
    let swapped = with_files(
        "ignored2",
        &[("paramName2", "foo2.bin"), ("paramName", "foo.bin")],
    );
    let other = with_files(
        "ignored3",
        &[("paramName", "foo2.bin"), ("paramName2", "foo.bin")],
    );
    assert!(!first.is_equivalent_to(&swapped, Criterion::Strict));
    assert!(first.is_equivalent_to(&swapped, Criterion::Equivalent));
    assert!(!first.is_equivalent_to(&other, Criterion::Equivalent));
}

// Upstream: test_operation.cpp operation.transformation_to_wkt
#[test]
fn transformation_with_all_parts_is_written() {
    let id = |space: &str, code: &str| Identifier::new(space, code);
    let value = OperationParameterValue {
        parameter: OperationParameter::new(named("paramName")),
        value: ParameterValue::FileName("foo.bin".into()),
    };
    let method =
        named("operationMethodName").with_id(id("codeSpaceOperationMethod", "codeOperationMethod"));
    let transformation = Transformation::new(
        named("transformationName")
            .with_id(id("codeSpaceTransformation", "codeTransformation"))
            .with_remarks("my remarks"),
        shared(GeodeticCrs::epsg_4326()),
        shared(GeodeticCrs::epsg_4807()),
        OperationMethod::new(method),
        vec![value],
    )
    .with_interpolation_crs(shared(GeodeticCrs::epsg_4979()))
    .with_accuracy(PositionalAccuracy::new("0.1"));

    // Upstream writes the CRSs without their identifiers.
    let crs = |crs: GeodeticCrs, code: u32| {
        let text = without_space(&wkt(&Crs::Geodetic(crs)));
        let identifier = format!(",ID[\"EPSG\",{code}]]");
        assert!(text.ends_with(&identifier), "{text}");
        format!("{}]", text.trim_end_matches(&identifier))
    };
    let expected = format!(
        "COORDINATEOPERATION[\"transformationName\",\
         SOURCECRS[{}],TARGETCRS[{}],\
         METHOD[\"operationMethodName\",\
         ID[\"codeSpaceOperationMethod\",\"codeOperationMethod\"]],\
         PARAMETERFILE[\"paramName\",\"foo.bin\"],\
         INTERPOLATIONCRS[{}],\
         OPERATIONACCURACY[0.1],\
         ID[\"codeSpaceTransformation\",\"codeTransformation\"],\
         REMARK[\"my remarks\"]]",
        crs(GeodeticCrs::epsg_4326(), 4326),
        crs(GeodeticCrs::epsg_4807(), 4807),
        crs(GeodeticCrs::epsg_4979(), 4979),
    );
    assert_eq!(
        without_space(&wkt(&transformation)),
        without_space(&expected)
    );
    assert!(
        transformation
            .to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal))
            .is_err()
    );
    assert!(transformation.is_equivalent_to(&transformation, Criterion::Strict));
}

fn helmert(
    convention: HelmertConvention,
    values: [f64; 7],
    from: GeodeticCrs,
    to: GeodeticCrs,
) -> Transformation {
    Transformation::helmert(unnamed(), shared(from), shared(to), convention, &values).unwrap()
}

fn nad83_to_wgs84(convention: HelmertConvention, values: [f64; 7]) -> Transformation {
    helmert(
        convention,
        values,
        GeodeticCrs::epsg_4269(),
        GeodeticCrs::epsg_4326(),
    )
}

// Upstream: test_operation.cpp operation.transformation_createGeocentricTranslations
#[test]
fn geocentric_translations() {
    let values = [1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0];
    let forward = nad83_to_wgs84(HelmertConvention::Translation, values);
    assert!(forward.validate_parameters().is_empty());
    assert_eq!(forward.towgs84_parameters(), Some(values));
    let inverse = inverse_transformation(&forward);
    assert_swapped(&forward, &wrap(inverse.clone()));
    assert_eq!(
        inverse.towgs84_parameters(),
        Some([-1.0, -2.0, -3.0, 0.0, 0.0, 0.0, 0.0])
    );
    assert_eq!(
        proj(&wrap(forward)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=GRS80 +step +proj=helmert \
         +x=1 +y=2 +z=3 +step +inv +proj=cart +ellps=WGS84 +step +proj=pop +v_3 +step \
         +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
    );
}

/// The inverse of a translation between geocentric CRSs of WGS 84.
fn geocentric_inverse(translation: [f64; 3]) -> String {
    let [x, y, z] = translation;
    let forward = helmert(
        HelmertConvention::Translation,
        [x, y, z, 0.0, 0.0, 0.0, 0.0],
        GeodeticCrs::epsg_4978(),
        GeodeticCrs::epsg_4978(),
    );
    proj(&inverse_of(&forward))
}

// Upstream: test_operation.cpp operation.transformation_createGeocentricTranslations_null
#[test]
fn null_translation_is_a_noop() {
    assert_eq!(geocentric_inverse([0.0, 0.0, 0.0]), "+proj=noop");
}

// Upstream: test_operation.cpp operation.transformation_createGeocentricTranslations_neg_zero
#[test]
fn inverse_translation_has_no_negative_zero() {
    assert_eq!(
        geocentric_inverse([1.0, -0.0, 0.0]),
        "+proj=helmert +x=-1 +y=0 +z=0"
    );
}

/// The forward and inverse steps of a Helmert between NAD83 and WGS 84.
fn steps(first: &str, helmert: &str, second: &str) -> String {
    format!(
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps={first} +step {helmert} +step \
         +inv +proj=cart +ellps={second} +step +proj=pop +v_3 +step +proj=unitconvert \
         +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
    )
}

/// The parts that upstream looks for in the WKT of an inverse Helmert.
fn inverse_parts(method: &str, id: &str, rotations: [i32; 3]) -> Vec<String> {
    let mut parts = vec![
        "Transformation from WGS 84 to NAD83 (approx. inversion)".to_owned(),
        method.to_owned(),
        format!("ID[\"EPSG\",{id}]]"),
        "\"X-axis translation\",-1".to_owned(),
        "\"Y-axis translation\",-2".to_owned(),
        "\"Z-axis translation\",-3".to_owned(),
        "\"Scale difference\",-7".to_owned(),
    ];
    for (axis, rotation) in ["X", "Y", "Z"].into_iter().zip(rotations) {
        parts.push(format!("\"{axis}-axis rotation\",{rotation}"));
    }
    parts
}

#[track_caller]
fn contains_all(text: &str, parts: &[String]) {
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    contains(text, &parts);
}

// Upstream: test_operation.cpp operation.transformation_createPositionVector
#[test]
fn position_vector() {
    let values = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let forward = nad83_to_wgs84(HelmertConvention::PositionVector, values)
        .with_accuracy(PositionalAccuracy::new("100"));
    assert!(forward.validate_parameters().is_empty());
    assert_eq!(forward.accuracies().len(), 1);
    assert_eq!(forward.towgs84_parameters(), Some(values));
    let text = "+proj=helmert +x=1 +y=2 +z=3 +rx=4 +ry=5 +rz=6 +s=7 +convention=position_vector";
    assert_eq!(proj(&wrap(forward.clone())), steps("GRS80", text, "WGS84"));
    let inverse = inverse_of(&forward);
    assert_eq!(inverse.accuracies().len(), 1);
    assert_swapped(&forward, &inverse);
    assert_eq!(
        proj(&inverse),
        steps("WGS84", &format!("+inv {text}"), "GRS80")
    );
    contains_all(
        &wkt(&inverse),
        &inverse_parts(
            "Position Vector transformation (geog2D domain)",
            "9606",
            [-4, -5, -6],
        ),
    );
}

// Upstream: test_operation.cpp operation.transformation_createCoordinateFrameRotation
#[test]
fn coordinate_frame_rotation() {
    let values = [1.0, 2.0, 3.0, -4.0, -5.0, -6.0, 7.0];
    let forward = nad83_to_wgs84(HelmertConvention::CoordinateFrame, values);
    assert!(forward.validate_parameters().is_empty());
    assert_eq!(
        forward.towgs84_parameters(),
        Some([1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0])
    );
    let text =
        "+proj=helmert +x=1 +y=2 +z=3 +rx=-4 +ry=-5 +rz=-6 +s=7 +convention=coordinate_frame";
    assert_eq!(proj(&wrap(forward.clone())), steps("GRS80", text, "WGS84"));
    let inverse = inverse_of(&forward);
    assert_eq!(inverse.accuracies().len(), 0);
    assert_swapped(&forward, &inverse);
    assert_eq!(
        proj(&inverse),
        steps("WGS84", &format!("+inv {text}"), "GRS80")
    );
    contains_all(
        &wkt(&inverse),
        &inverse_parts(
            "Coordinate Frame rotation (geog2D domain)",
            "9607",
            [4, 5, 6],
        ),
    );
}

/// Checks what upstream checks for both time-dependent methods, and gives the
/// forward operation and its inverse.
fn time_dependent(
    convention: HelmertConvention,
    name: &str,
    method: &str,
    id: &str,
) -> (Transformation, CoordinateOperation) {
    let parameters = TimeDependentHelmert {
        values: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        rates: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7],
        reference_epoch: 2018.5,
    };
    let forward = Transformation::time_dependent_helmert(
        unnamed(),
        shared(GeodeticCrs::epsg_4269()),
        shared(GeodeticCrs::epsg_4326()),
        convention,
        &parameters,
    )
    .unwrap();
    assert!(forward.validate_parameters().is_empty());
    let inverse = inverse_of(&forward);
    assert_swapped(&forward, &inverse);
    contains(
        &proj(&inverse),
        &[&format!(
            "+proj=helmert +x=1 +y=2 +z=3 +rx=4 +ry=5 +rz=6 +s=7 +dx=0.1 +dy=0.2 +dz=0.3 \
             +drx=0.4 +dry=0.5 +drz=0.6 +ds=0.7 +t_epoch=2018.5 +convention={name}"
        )],
    );
    let mut parts = inverse_parts(method, id, [-4, -5, -6]);
    for (name, value) in [
        ("X-axis translation", "-0.1"),
        ("Y-axis translation", "-0.2"),
        ("Z-axis translation", "-0.3"),
        ("X-axis rotation", "-0.4"),
        ("Y-axis rotation", "-0.5"),
        ("Z-axis rotation", "-0.6"),
        ("Scale difference", "-0.7"),
    ] {
        parts.push(format!("\"Rate of change of {name}\",{value}"));
    }
    parts.push("\"Parameter reference epoch\",2018.5".to_owned());
    contains_all(&wkt(&inverse), &parts);
    (forward, inverse)
}

// Upstream: test_operation.cpp operation.transformation_createTimeDependentPositionVector
#[test]
fn time_dependent_position_vector() {
    let (forward, inverse) = time_dependent(
        HelmertConvention::PositionVector,
        "position_vector",
        "Time-dependent Position Vector tfm (geog2D)",
        "1054",
    );
    assert!(forward.requires_input_time());
    assert!(inverse.requires_input_time());
}

// Upstream: test_operation.cpp operation.transformation_createTimeDependentCoordinateFrameRotation
#[test]
fn time_dependent_coordinate_frame_rotation() {
    time_dependent(
        HelmertConvention::CoordinateFrame,
        "coordinate_frame",
        "Time-dependent Coordinate Frame rotation (geog2D)",
        "1057",
    );
}

/// A chain of two Helmert transformations from WGS 84 to NAD83 and back.
fn there_and_back(second: HelmertConvention, values: [f64; 7]) -> String {
    let first = helmert(
        HelmertConvention::PositionVector,
        [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        GeodeticCrs::epsg_4326(),
        GeodeticCrs::epsg_4269(),
    );
    let second = nad83_to_wgs84(second, values);
    let steps = vec![wrap(first), wrap(second)];
    let chain = ConcatenatedOperation::new(unnamed(), steps, Vec::new()).unwrap();
    proj(&CoordinateOperation::Concatenated(chain))
}

// Upstream: test_operation.cpp operation.transformation_successive_helmert_noop
#[test]
fn opposite_helmerts_are_a_noop() {
    let values = [-1.0, -2.0, -3.0, -4.0, -5.0, -6.0, -7.0];
    let text = there_and_back(HelmertConvention::PositionVector, values);
    assert_eq!(text, "+proj=noop");
}

// Upstream: test_operation.cpp operation.transformation_successive_helmert_non_trivial_1
#[test]
fn helmerts_with_another_scale_stay() {
    let values = [-1.0, -2.0, -3.0, -4.0, -5.0, -6.0, 7.0];
    assert_ne!(
        there_and_back(HelmertConvention::PositionVector, values),
        ""
    );
}

// Upstream: test_operation.cpp operation.transformation_successive_helmert_non_trivial_2
#[test]
fn helmerts_with_two_conventions_stay() {
    let values = [-1.0, -2.0, -3.0, -4.0, -5.0, -6.0, -7.0];
    assert_ne!(
        there_and_back(HelmertConvention::CoordinateFrame, values),
        ""
    );
}

fn molodensky(abridged: bool) -> (Transformation, String) {
    let parameters = MolodenskyParameters {
        translation: [1.0, 2.0, 3.0],
        semi_major_axis_difference: 4.0,
        flattening_difference: 5.0,
    };
    let create = if abridged {
        Transformation::abridged_molodensky
    } else {
        Transformation::molodensky
    };
    let forward = create(
        unnamed(),
        shared(GeodeticCrs::epsg_4326()),
        shared(GeodeticCrs::epsg_4269()),
        &parameters,
    );
    let inverse = inverse_transformation(&forward);
    assert_swapped(&forward, &wrap(inverse.clone()));
    let option = if abridged { " +abridged" } else { "" };
    assert_eq!(
        proj(&wrap(inverse)),
        format!(
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad +step +proj=molodensky +ellps=GRS80 +dx=-1 +dy=-2 +dz=-3 +da=-4 \
             +df=-5{option} +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap \
             +order=2,1"
        )
    );
    let text = without_space(&wkt(&forward));
    (forward, text)
}

// Upstream: test_operation.cpp operation.transformation_createMolodensky
#[test]
fn molodensky_and_its_inverse() {
    let (forward, text) = molodensky(false);
    assert!(forward.validate_parameters().is_empty());
    contains(&text, &["METHOD[\"Molodensky\",ID[\"EPSG\",9604]]"]);
}

// Upstream: test_operation.cpp operation.transformation_createAbridgedMolodensky
#[test]
fn abridged_molodensky_and_its_inverse() {
    let (_, text) = molodensky(true);
    let method = without_space("METHOD[\"Abridged Molodensky\",ID[\"EPSG\",9605]]");
    contains(&text, &[&method]);
}

// Upstream: test_operation.cpp operation.createChangeVerticalUnitNoconvFactor
#[test]
fn change_of_vertical_unit_without_a_factor() {
    let conversion = Conversion::change_vertical_unit(unnamed(), None::<Measure>).unwrap();
    assert!(conversion.validate_parameters().is_empty());
    let factor = Measure::new(1.0, UnitOfMeasure::SCALE_UNITY);
    assert!(Conversion::change_vertical_unit(unnamed(), Some(factor)).is_ok());
}
