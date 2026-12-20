//! Writing PROJJSON with different options, and errors from reading it.
//!
//! `text_samples.rs` compares many texts with upstream.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::conversion::ParameterValue;
use projrs_core::coordinate_system::{
    Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind, RangeMeaning,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::datum::{GeodeticDatum, PrimeMeridian};
use projrs_core::metadata::{Extent, Identifier};
use projrs_core::object::{Criterion, ObjectDomain, ObjectProperties};
use projrs_core::projjson::{ProjJsonExport, ProjJsonObject, ProjJsonOptions, ProjJsonReader};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::{ParseError, ParseErrorKind, TextFormat};

fn without_schema() -> ProjJsonOptions {
    ProjJsonOptions::new().with_schema("")
}

#[track_caller]
fn error(text: &str) -> ParseErrorKind {
    ProjJsonReader::new().read(text).unwrap_err().kind()
}

// Upstream: test_datum.cpp datum.prime_meridian_to_JSON
#[test]
fn prime_meridians_are_written() {
    assert_eq!(
        PrimeMeridian::greenwich().to_projjson(&without_schema()),
        r#"{
  "type": "PrimeMeridian",
  "name": "Greenwich",
  "longitude": 0,
  "id": {
    "authority": "EPSG",
    "code": 8901
  }
}"#
    );
    assert_eq!(
        PrimeMeridian::paris().to_projjson(&without_schema()),
        r#"{
  "type": "PrimeMeridian",
  "name": "Paris",
  "longitude": {
    "value": 2.5969213,
    "unit": {
      "type": "AngularUnit",
      "name": "grad",
      "conversion_factor": 0.015707963267949
    }
  },
  "id": {
    "authority": "EPSG",
    "code": 8903
  }
}"#
    );
}

// Upstream: test_io.cpp json_export.coordinate_system_id
#[test]
fn coordinate_systems_are_written_with_their_identifier() {
    let axes = GeodeticCrs::epsg_4326().coordinate_system().axes().to_vec();
    let properties = ObjectProperties::default().with_id(Identifier::new("EPSG", 6422));
    let system = CoordinateSystem::new(CoordinateSystemKind::Ellipsoidal, properties, axes);
    let text = system
        .unwrap()
        .to_projjson(&ProjJsonOptions::new().with_schema("foo"));
    assert!(
        text.starts_with("{\n  \"$schema\": \"foo\",\n  \"type\": \"CoordinateSystem\",\n  \"subtype\": \"ellipsoidal\",\n  \"axis\": [\n    {\n      \"name\": "),
        "{text}"
    );
    assert!(
        text.ends_with(
            "\n    }\n  ],\n  \"id\": {\n    \"authority\": \"EPSG\",\n    \"code\": 6422\n  }\n}"
        ),
        "{text}"
    );
}

#[test]
fn layout_can_be_chosen() {
    let meridian = PrimeMeridian::greenwich();
    assert_eq!(
        meridian.to_projjson(&ProjJsonOptions::new().with_multi_line(false)),
        r#"{"$schema":"https://proj.org/schemas/v0.7/projjson.schema.json","type":"PrimeMeridian","name":"Greenwich","longitude":0,"id":{"authority":"EPSG","code":8901}}"#
    );
    let wide = meridian.to_projjson(&without_schema().with_indentation(4));
    assert!(
        wide.contains("\n    \"id\": {\n        \"authority\""),
        "{wide}"
    );
}

#[test]
fn texts_are_escaped_and_read_again() {
    let name = "a\"b\\c\u{8}\u{c}\n\r\t\u{1}é";
    let meridian = PrimeMeridian::new(
        ObjectProperties::new(name),
        Measure::new(1.0, UnitOfMeasure::DEGREE),
    );
    let text = meridian.to_projjson(&without_schema().with_multi_line(false));
    assert!(text.contains(r#""a\"b\\c\b\f\n\r\t\u0001é""#), "{text}");
    let read = ProjJsonReader::new().read(&text).unwrap().value;
    assert_eq!(read, ProjJsonObject::PrimeMeridian(meridian));
}

#[test]
fn numbers_are_written_as_upstream_writes_them() {
    let axis = |minimum: f64, maximum: f64| {
        Axis::new(
            ObjectProperties::new("a"),
            "b",
            AxisDirection::North,
            UnitOfMeasure::NONE,
        )
        .with_range(Some(minimum), Some(maximum), Some(RangeMeaning::Exact))
        .to_projjson(&without_schema().with_multi_line(false))
    };
    let text = axis(1.0 / 3.0, f64::INFINITY);
    assert!(
        text.ends_with(
            r#""minimum_value":0.3333333333333333,"maximum_value":"Infinity","range_meaning":"exact"}"#
        ),
        "{text}"
    );
    let text = axis(f64::NEG_INFINITY, f64::NAN);
    assert!(
        text.contains(r#""minimum_value":"-Infinity","maximum_value":"NaN""#),
        "{text}"
    );
    let text = axis(-2_147_483_648.0, 1e20);
    assert!(
        text.contains(r#""minimum_value":-2147483648,"maximum_value":1e+20"#),
        "{text}"
    );
}

#[test]
fn identifiers_without_code_are_left_out() {
    // Upstream writes `"id": }`, which is not JSON.
    let properties = ObjectProperties::new("a")
        .with_id(Identifier::new("EPSG", ""))
        .with_id(Identifier::from_code(1));
    let meridian = PrimeMeridian::new(properties, Measure::new(0.0, UnitOfMeasure::DEGREE));
    assert_eq!(
        meridian.to_projjson(&without_schema().with_multi_line(false)),
        r#"{"type":"PrimeMeridian","name":"a","longitude":0}"#
    );
}

#[test]
fn only_the_outermost_object_has_uses() {
    let domain = |scope: &str| {
        ObjectDomain::new(
            Some(scope.to_owned()),
            Some(Extent::new(
                Some("area".to_owned()),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )),
        )
    };
    let datum = GeodeticDatum::epsg_6326().with_domain(domain("inner"));
    let axes = GeodeticCrs::epsg_4326().coordinate_system().clone();
    let crs = GeodeticCrs::new(ObjectProperties::new("a"), datum.clone(), axes).unwrap();
    let options = without_schema().with_multi_line(false);
    let outer = crs.with_domain(domain("outer")).to_projjson(&options);
    assert!(
        outer.contains(r#""scope":"outer","area":"area""#),
        "{outer}"
    );
    assert!(!outer.contains("inner"), "{outer}");
    let inner = datum.with_domain(domain("two")).to_projjson(&options);
    assert!(
        inner.contains(
            r#""usages":[{"scope":"inner","area":"area"},{"scope":"two","area":"area"}]"#
        ),
        "{inner}"
    );
}

#[test]
fn only_invalid_json_has_a_position() {
    let problem = ProjJsonReader::new().read("{\n  \"é\": x").unwrap_err();
    assert_eq!(problem.format(), TextFormat::ProjJson);
    assert_eq!(problem.kind(), ParseErrorKind::InvalidJson);
    assert_eq!(problem.position(), 10);
    assert_eq!(
        problem.to_string(),
        "PROJJSON parse error at byte 10: invalid JSON"
    );
    let problem = ProjJsonReader::new().read("{}").unwrap_err();
    assert_eq!(problem.position(), 0);
    assert_eq!(
        problem.to_string(),
        "PROJJSON parse error: missing \"type\" key"
    );
}

#[test]
fn errors_name_the_key() {
    assert_eq!(error("[]"), ParseErrorKind::UnexpectedContent);
    assert_eq!(error(r#"{"type":"x"}"#), ParseErrorKind::UnknownType);
    assert_eq!(
        error(r#"{"type":"PrimeMeridian","name":"a","longitude":null}"#),
        ParseErrorKind::WrongType { key: "longitude" }
    );
    assert_eq!(
        error(r#"{"type":"PrimeMeridian","longitude":1}"#),
        ParseErrorKind::MissingKey { key: "name" }
    );
    assert_eq!(
        error(r#"{"type":"Ellipsoid","name":"a","radius":1,"usages":[{}]}"#),
        ParseErrorKind::EmptyUsage
    );
    assert_eq!(
        error(
            r#"{"type":"Ellipsoid","name":"a","radius":{"value":1,"unit":{"type":"x","name":"a","conversion_factor":1}}}"#
        ),
        ParseErrorKind::UnknownType
    );
    assert_eq!(
        error(r#"{"type":"Ellipsoid","name":"a","radius":{"value":1,"unit":"foot"}}"#),
        ParseErrorKind::InvalidValue
    );
    assert_eq!(
        error(r#"{"type":"DatumEnsemble","name":"a"}"#),
        ParseErrorKind::EmptyEnsemble
    );
    assert_eq!(
        error(r#"{"type":"CoordinateSystem","subtype":"x","axis":[]}"#),
        ParseErrorKind::InvalidValue
    );
}

#[test]
fn only_crs_are_read_as_crs() {
    let reader = ProjJsonReader::new();
    let crs = Crs::from(GeodeticCrs::epsg_4326());
    let text = crs.to_projjson(&ProjJsonOptions::new());
    let outcome = reader.read_crs(&text).unwrap();
    // The identifiers inside an object with an identifier are not written.
    assert!(
        outcome
            .value
            .is_equivalent_to(&crs, Criterion::Strict, None)
    );
    assert_eq!(outcome.value.properties(), crs.properties());
    assert!(outcome.warnings.is_empty());
    let text = PrimeMeridian::greenwich().to_projjson(&ProjJsonOptions::new());
    assert_eq!(
        reader.read_crs(&text).unwrap_err().kind(),
        ParseErrorKind::UnexpectedContent
    );
}

#[test]
fn different_units_are_a_warning() {
    let axis = |direction: &str, unit: &str| {
        format!(r#"{{"name":"a","abbreviation":"a","direction":"{direction}","unit":"{unit}"}}"#)
    };
    let text = format!(
        r#"{{"type":"CoordinateSystem","subtype":"Cartesian","axis":[{},{}]}}"#,
        axis("east", "metre"),
        axis("north", "degree")
    );
    let outcome = ProjJsonReader::new().read(&text).unwrap();
    let kinds: Vec<_> = outcome
        .warnings
        .iter()
        .map(|warning| warning.kind())
        .collect();
    assert_eq!(kinds, [ParseErrorKind::DifferentAxisUnits]);
}

#[test]
fn types_of_geodetic_crs_need_a_fitting_coordinate_system() {
    let crs = |kind: &str, subtype: &str, axes: &[&str]| {
        let axes: Vec<String> = axes
            .iter()
            .map(|direction| {
                let unit = if *direction == "east" && subtype == "ellipsoidal" {
                    "degree"
                } else {
                    "metre"
                };
                format!(
                    r#"{{"name":"a","abbreviation":"a","direction":"{direction}","unit":"{unit}"}}"#
                )
            })
            .collect();
        let text = format!(
            r#"{{"type":"{kind}","name":"a","datum":{{"type":"GeodeticReferenceFrame","name":"d","ellipsoid":{{"name":"e","radius":1}}}},"coordinate_system":{{"subtype":"{subtype}","axis":[{}]}}}}"#,
            axes.join(",")
        );
        ProjJsonReader::new().read(&text).is_ok()
    };
    let geocentric = ["geocentricX", "geocentricY", "geocentricZ"];
    assert!(crs("GeodeticCRS", "Cartesian", &geocentric));
    assert!(!crs("GeographicCRS", "Cartesian", &geocentric));
    assert!(!crs("GeodeticCRS", "Cartesian", &["east", "north"]));
    assert!(!crs("GeographicCRS", "Cartesian", &["east", "north"]));
    assert!(!crs("GeodeticCRS", "vertical", &["up"]));
    assert!(!crs("GeographicCRS", "vertical", &["up"]));
}

#[test]
fn codes_that_are_numbers_must_fit() {
    let code = |code: &str| {
        let text = format!(
            r#"{{"type":"Ellipsoid","name":"a","radius":1,"id":{{"authority":"b","code":{code}}}}}"#
        );
        match ProjJsonReader::new()
            .read(&text)
            .map(|outcome| outcome.value)
        {
            Ok(ProjJsonObject::Ellipsoid(ellipsoid)) => {
                Some(ellipsoid.properties().identifiers()[0].code().to_owned())
            }
            _ => None,
        }
    };
    assert_eq!(code("-2147483648").as_deref(), Some("-2147483648"));
    assert_eq!(code("2147483647").as_deref(), Some("2147483647"));
    for other in ["1.5", "3000000000", "-3000000000"] {
        assert_ne!(code(other), code("1"));
        assert_ne!(code(other), code("2147483647"));
        assert_ne!(code(other), code("-2147483648"));
    }
}

#[test]
fn units_in_objects_without_identifier_keep_theirs() {
    let meridian = PrimeMeridian::new(
        ObjectProperties::new("a"),
        Measure::new(2.0, UnitOfMeasure::GRAD),
    );
    let axis = Axis::new(
        ObjectProperties::new("a"),
        "b",
        AxisDirection::North,
        UnitOfMeasure::METRE,
    )
    .with_meridian(Measure::new(2.0, UnitOfMeasure::GRAD));
    let options = without_schema().with_multi_line(false);
    let id = r#""id":{"authority":"EPSG","code":9105}}"#;
    let text = meridian.to_projjson(&options);
    assert!(text.contains(id), "{text}");
    let text = axis.to_projjson(&options);
    assert!(text.contains(id), "{text}");
}

#[test]
fn parameters_with_a_crs_code_are_integers() {
    let conversion = |value: &str| {
        let text = format!(
            r#"{{"type":"Conversion","name":"a","method":{{"name":"b"}},"parameters":[{{"name":"EPSG code for Horizontal CRS","value":{value},"id":{{"authority":"EPSG","code":1037}}}}]}}"#
        );
        match ProjJsonReader::new().read(&text)?.value {
            ProjJsonObject::Conversion(conversion) => Ok(conversion.values()[0].value.clone()),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(conversion("4326"), Ok(ParameterValue::Integer(4326)));
    for value in ["1.5", "3000000000", "-3000000000"] {
        let kind = conversion(value).map_err(|error: ParseError| error.kind());
        assert_eq!(kind, Err(ParseErrorKind::WrongType { key: "value" }));
    }
}

#[test]
fn units_need_an_authority_and_a_code_for_an_identifier() {
    let unit = |members: &str| {
        let text = format!(
            r#"{{"type":"PrimeMeridian","name":"a","longitude":{{"value":1,"unit":{{"type":"AngularUnit","name":"u","conversion_factor":1{members}}}}}}}"#
        );
        match ProjJsonReader::new().read(&text).unwrap().value {
            ProjJsonObject::PrimeMeridian(meridian) => {
                meridian.to_projjson(&without_schema().with_multi_line(false))
            }
            other => panic!("{other:?}"),
        }
    };
    let id = r#""id":{"authority":"x","code":2}"#;
    assert!(unit(r#","authority":"x","code":2"#).contains(id));
    assert!(!unit(r#","authority":"x""#).contains(r#""id""#));
    assert!(!unit(r#","code":2"#).contains(r#""id""#));
}
