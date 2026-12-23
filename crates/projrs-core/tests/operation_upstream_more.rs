// Upstream: PROJ/test/unit/test_operation.cpp

//! Upstream's tests of parameters, chains of operations, and their texts.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{
    ConcatenatedOperation, Conversion, CoordinateOperation, FalseCoordinates, HelmertConvention,
    OperationMethod, OperationParameter, OperationParameterValue, ParameterValue, Transformation,
};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

fn degrees(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn wkt<T: WktExport>(object: &T, version: WktVersion) -> String {
    object.to_wkt(&WktOptions::new(version)).unwrap()
}

fn proj<T: ProjStringExport>(object: &T) -> String {
    object.to_proj_string(&ProjStringOptions::new()).unwrap()
}

fn read(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

fn without_space(text: &str) -> String {
    text.replace([' ', '\n'], "")
}

/// A text of a data file without the line end that the file has.
fn text(file: &str) -> &str {
    file.trim_end_matches('\n')
}

fn parameter(name: &str) -> OperationParameter {
    OperationParameter::new(named(name))
}

// Upstream: test_operation.cpp operation.OperationParameter
#[test]
fn parameters_are_compared() {
    let [first, second] = [parameter("paramName"), parameter("paramName2")];
    assert!(first.is_equivalent_to(&first, Criterion::Strict));
    assert!(!first.is_equivalent_to(&second, Criterion::Strict));
}

// Upstream: test_operation.cpp operation.OperationParameterValue
#[test]
fn parameter_values_are_compared() {
    let value = |name: &str, text: &str| OperationParameterValue {
        parameter: parameter(name),
        value: ParameterValue::Text(text.into()),
    };
    let first = value("paramName", "str1");
    assert!(first.is_equivalent_to(&first, Criterion::Strict));
    let other = value("paramName", "str2");
    assert!(!first.is_equivalent_to(&other, Criterion::Strict));
    // Upstream makes a value of the other parameter, and compares `other` again.
    let _ = value("paramName2", "str1");
    assert!(!first.is_equivalent_to(&other, Criterion::Strict));
}

// Upstream: test_operation.cpp operation.ParameterValue
#[test]
fn values_are_compared() {
    use Criterion::{Equivalent, Strict};
    let first = ParameterValue::Text("str1".into());
    let second = ParameterValue::Text("str2".into());
    assert!(first.is_equivalent_to(&first, Strict));
    assert!(!first.is_equivalent_to(&second, Strict));

    let angle = |value| ParameterValue::Measure(degrees(value));
    let measure = angle(-90.0);
    let near = angle(-90.0 - 1e-11);
    let far = angle(-89.0);
    assert!(measure.is_equivalent_to(&measure, Strict));
    assert!(measure.is_equivalent_to(&measure, Equivalent));
    assert!(!measure.is_equivalent_to(&near, Strict));
    assert!(measure.is_equivalent_to(&near, Equivalent));
    assert!(!measure.is_equivalent_to(&first, Strict));
    assert!(!measure.is_equivalent_to(&far, Strict));
    assert!(!measure.is_equivalent_to(&far, Equivalent));

    let [one, two] = [ParameterValue::Integer(1), ParameterValue::Integer(2)];
    assert!(one.is_equivalent_to(&one, Strict));
    assert!(!one.is_equivalent_to(&two, Strict));
    let [yes, no] = [
        ParameterValue::Boolean(true),
        ParameterValue::Boolean(false),
    ];
    assert!(yes.is_equivalent_to(&yes, Strict));
    assert!(!yes.is_equivalent_to(&no, Strict));
}

fn step(source: GeodeticCrs, target: GeodeticCrs) -> CoordinateOperation {
    let id = Identifier::new("codeSpaceTransformation", "codeTransformation");
    let value = OperationParameterValue {
        parameter: parameter("paramName"),
        value: ParameterValue::FileName("foo.bin".into()),
    };
    CoordinateOperation::Transformation(Transformation::new(
        named("transformationName")
            .with_id(id)
            .with_remarks("my remarks"),
        Arc::new(Crs::Geodetic(source)),
        Arc::new(Crs::Geodetic(target)),
        OperationMethod::new(named("operationMethodName")),
        vec![value],
    ))
}

fn chain(steps: &[&CoordinateOperation]) -> CoordinateOperation {
    let steps = steps.iter().map(|step| (*step).clone()).collect();
    let chain = ConcatenatedOperation::new(named(""), steps, Vec::new()).unwrap();
    CoordinateOperation::Concatenated(chain)
}

// Upstream: test_operation.cpp operation.concatenated_operation
#[test]
fn concatenated_operation_is_written_and_inverted() {
    let first = step(GeodeticCrs::epsg_4326(), GeodeticCrs::epsg_4807());
    let second = step(GeodeticCrs::epsg_4807(), GeodeticCrs::epsg_4979());
    let properties = named("name")
        .with_id(Identifier::new("codeSpace", "code"))
        .with_remarks("my remarks");
    let concatenated = ConcatenatedOperation::new(
        properties,
        vec![first.clone(), second.clone()],
        vec![PositionalAccuracy::new("0.1")],
    )
    .unwrap();
    let concatenated = CoordinateOperation::Concatenated(concatenated);

    let version = WktVersion::Wkt2_2019;
    let expected = format!(
        "CONCATENATEDOPERATION[\"name\",SOURCECRS[{}],TARGETCRS[{}],STEP[{}],STEP[{}],\
         OPERATIONACCURACY[0.1],ID[\"codeSpace\",\"code\"],REMARK[\"my remarks\"]]",
        wkt(&Crs::Geodetic(GeodeticCrs::epsg_4326()), version),
        wkt(&Crs::Geodetic(GeodeticCrs::epsg_4979()), version),
        wkt(&first, version),
        wkt(&second, version),
    );
    assert_eq!(
        without_space(&wkt(&concatenated, version)),
        without_space(&expected)
    );
    let old = WktOptions::new(WktVersion::Wkt2_2015);
    assert!(concatenated.to_wkt(&old).is_err());
    let unchained = vec![first.clone(), first.clone()];
    assert!(ConcatenatedOperation::new(named("name"), unchained, Vec::new()).is_err());

    let inverse = concatenated.inverse().unwrap();
    assert_eq!(inverse.properties().name(), "Inverse of name");
    let name = |crs: Option<&Arc<Crs>>| crs.unwrap().properties().name().to_owned();
    assert_eq!(name(inverse.source_crs()), name(concatenated.target_crs()));
    assert_eq!(name(inverse.target_crs()), name(concatenated.source_crs()));
    let CoordinateOperation::Concatenated(parts) = &inverse else {
        panic!("expected a concatenated operation");
    };
    assert_eq!(parts.operations().len(), 2);
    for part in parts.operations() {
        assert_eq!(part.properties().name(), "Inverse of transformationName");
    }

    let strict = Criterion::Strict;
    assert!(concatenated.is_equivalent_to(&concatenated, strict));
    assert!(concatenated.is_equivalent_to(&concatenated.clone(), strict));
    let back = first.inverse().unwrap();
    let there = chain(&[&first, &back]);
    assert!(!there.is_equivalent_to(&chain(&[&back, &first]), strict));
    assert!(!there.is_equivalent_to(&chain(&[&first, &back, &first]), strict));
}

/// A conversion with a method of its own and the values 1 of the parameters.
fn problems(method: ObjectProperties, parameters: Vec<ObjectProperties>) -> Vec<String> {
    let values = parameters
        .into_iter()
        .map(|properties| OperationParameterValue {
            parameter: OperationParameter::new(properties),
            value: ParameterValue::Measure(Measure::new(1.0, UnitOfMeasure::SCALE_UNITY)),
        });
    let method = OperationMethod::new(method);
    Conversion::new(named(""), method, values.collect()).validate_parameters()
}

// Upstream: test_operation.cpp operation.validateParameters
#[test]
fn parameters_are_checked() {
    const METHOD: &str = "Change of Vertical Unit";
    const MISSING: &str = "Cannot find expected parameter Unit conversion scalar";
    let epsg = |name: &str, code: &str| named(name).with_id(Identifier::new("EPSG", code));
    assert_eq!(
        problems(named("unknown"), vec![]),
        ["Unknown method unknown"]
    );
    assert_eq!(
        problems(named("change of vertical unit"), vec![]),
        [
            "Method name change of vertical unit is equivalent to official Change of Vertical \
             Unit but not strictly equal",
            MISSING
        ]
    );
    assert_eq!(
        problems(epsg(METHOD, "1234"), vec![]),
        [
            "Method of EPSG code 1234 does not match official code (1069)",
            MISSING
        ]
    );
    assert_eq!(
        problems(epsg("some fancy name", "1069"), vec![]),
        [
            "Method name some fancy name, matched to Change of Vertical Unit, through its EPSG \
             code has not an equivalent name",
            MISSING
        ]
    );
    assert_eq!(
        problems(named(METHOD), vec![named("unit conversion scalar")]),
        [
            "Parameter name unit conversion scalar is equivalent to official Unit conversion \
             scalar but not strictly equal"
        ]
    );
    assert_eq!(
        problems(named(METHOD), vec![epsg("fancy name", "1051")]),
        [
            "Parameter name fancy name, matched to Unit conversion scalar, through its EPSG code \
             has not an equivalent name"
        ]
    );
    assert_eq!(
        problems(named(METHOD), vec![named("extra param")]),
        [
            MISSING,
            "Parameter extra param found but not expected for this method"
        ]
    );
}

/// A geocentric CRS on the datum of WGS 84.
fn geocentric(properties: ObjectProperties, unit: UnitOfMeasure) -> Arc<Crs> {
    let crs = GeodeticCrs::new(
        properties,
        GeodeticDatum::epsg_6326(),
        CoordinateSystem::geocentric(unit),
    );
    Arc::new(Crs::Geodetic(crs.unwrap()))
}

// Upstream: test_operation.cpp operation.transformation_createGeocentricTranslations_between_geocentricCRS
#[test]
fn translations_between_geocentric_units() {
    let metre = geocentric(
        named("WGS 84").with_id(Identifier::new("EPSG", "4328")),
        UnitOfMeasure::METRE,
    );
    let kilometre = geocentric(
        named("Based on WGS 84"),
        UnitOfMeasure::new("kilometre", 1000.0, UnitKind::Linear),
    );
    let text = |source: &Arc<Crs>, target: &Arc<Crs>| {
        let transformation = Transformation::helmert(
            named(""),
            Arc::clone(source),
            Arc::clone(target),
            HelmertConvention::Translation,
            &[1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0],
        );
        proj(&CoordinateOperation::Transformation(
            transformation.unwrap(),
        ))
    };
    assert_eq!(
        text(&metre, &kilometre),
        "+proj=pipeline +step +proj=helmert +x=1 +y=2 +z=3 +step +proj=unitconvert +xy_in=m \
         +z_in=m +xy_out=km +z_out=km"
    );
    assert_eq!(
        text(&kilometre, &metre),
        "+proj=pipeline +step +proj=unitconvert +xy_in=km +z_in=km +xy_out=m +z_out=m +step \
         +proj=helmert +x=1 +y=2 +z=3"
    );
    assert_eq!(
        text(&kilometre, &kilometre),
        "+proj=pipeline +step +proj=unitconvert +xy_in=km +z_in=km +xy_out=m +z_out=m +step \
         +proj=helmert +x=1 +y=2 +z=3 +step +proj=unitconvert +xy_in=m +z_in=m +xy_out=km \
         +z_out=km"
    );
}

// Upstream: test_operation.cpp operation.equidistant_cylindrical_lat_0
#[test]
fn equidistant_cylindrical_with_a_latitude_of_origin() {
    let crs = projrs_core::proj_string::reader::ProjStringReader::new()
        .read("+proj=eqc +ellps=sphere +lat_0=-2 +lat_ts=1 +lon_0=-10 +type=crs")
        .unwrap()
        .value;
    let written = wkt(&crs, WktVersion::Wkt2_2015);
    let parameter = "PARAMETER[\"Latitude of natural origin\",-2";
    assert!(written.contains(parameter), "{written}");
    let options = ProjStringOptions::new().with_convention(ProjConvention::Proj4);
    assert_eq!(
        crs.to_proj_string(&options).unwrap(),
        "+proj=eqc +lat_ts=1 +lat_0=-2 +lon_0=-10 +x_0=0 +y_0=0 +ellps=sphere +units=m \
         +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_variant_A_export_equivalent_modulo_360
#[test]
fn hotine_azimuths_are_equivalent_modulo_360() {
    let create = |azimuth: f64, angle: f64| {
        Conversion::hotine_oblique_mercator_variant_a(
            named(""),
            degrees(1.0),
            degrees(2.0),
            degrees(azimuth),
            degrees(angle),
            Measure::new(5.0, UnitOfMeasure::SCALE_UNITY),
            FalseCoordinates {
                easting: metres(6.0),
                northing: metres(7.0),
            },
        )
        .unwrap()
    };
    let first = create(-3.0, -4.0);
    let second = create(-3.0 + 360.0, -4.0 + 360.0);
    assert!(first.is_equivalent_to(&second, Criterion::Equivalent));
}

// Upstream: test_operation.cpp operation.vertical_perspective_export_no_topocentric_height_and_false_easting_northing
#[test]
fn vertical_perspective_without_height_and_offsets() {
    let conversion = Conversion::vertical_perspective(
        named(""),
        degrees(1.0),
        degrees(2.0),
        metres(0.0),
        metres(4.0),
        metres(0.0),
        metres(0.0),
    )
    .unwrap();
    // The writer of PROJ strings takes a conversion as a step.
    let operation = CoordinateOperation::Conversion(
        projrs_core::conversion::ConversionOperation::new(conversion.clone()),
    );
    assert_eq!(
        proj(&operation),
        "+proj=nsper +lat_0=1 +lon_0=2 +h=4 +x_0=0 +y_0=0"
    );
    assert_eq!(
        wkt(&conversion, WktVersion::Wkt2_2015),
        text(include_str!("operation_texts/vertical_perspective.wkt"))
    );
}

// Upstream: test_operation.cpp operation.mercator_spherical_import
#[test]
fn spherical_mercator_is_read_and_written() {
    let written = text(include_str!("operation_texts/mercator_spherical.wkt"));
    let crs = read(written);
    assert_eq!(
        proj(&crs),
        "+proj=merc +R_C +lat_0=0 +lon_0=0 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs \
         +type=crs"
    );
    assert_eq!(wkt(&crs, WktVersion::Wkt2_2019), written);
}

const WEB_MERCATOR_3785: &str = "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 \
                                 +y_0=0 +k=1 +units=m +nadgrids=@null +wktext +no_defs +type=crs";

// Upstream: test_operation.cpp operation.webmerc_import_from_GDAL_wkt1_EPSG_3785_deprecated
#[test]
fn deprecated_web_mercator_from_wkt1() {
    let crs = read(include_str!("operation_texts/web_mercator_3785_wkt1.wkt"));
    assert_eq!(proj(&crs), WEB_MERCATOR_3785);
    let Crs::Projected(crs) = crs else {
        panic!("expected a projected CRS");
    };
    let expected = include_str!("operation_texts/web_mercator_3785_conversion.wkt");
    assert_eq!(wkt(crs.conversion(), WktVersion::Wkt2_2015), text(expected));
}

// Upstream: test_operation.cpp operation.export_of_Geographic3D_to_GravityRelatedHeight_gtx_unknown_grid
#[test]
fn unknown_geoid_grid_keeps_the_direction() {
    let written = include_str!("operation_texts/unknown_geoid_grid.wkt");
    let WktObject::Transformation(transformation) = WktReader::new().read(written).unwrap().value
    else {
        panic!("expected a transformation");
    };
    assert!(!transformation.requires_input_time());
    assert_eq!(
        proj(&CoordinateOperation::Transformation(transformation)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
         +xy_out=rad +step +inv +proj=vgridshift +grids=foo.gtx +multiplier=1 +step \
         +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
    );
}
