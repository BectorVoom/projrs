//! Rules of conversions and transformations.

#![allow(clippy::float_cmp, clippy::unwrap_used)]

mod crs_samples;

use crs_samples::*;
use projrs_core::CoreError;
use projrs_core::conversion::{
    Conversion, CoordinateOperation, EsriMethod, EsriValue, HelmertConvention, MethodMapping,
    OperationMethod, OperationParameter, OperationParameterValue, ParameterValue, Transformation,
    codes, method_name, parameter_name,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::datum::EllipsoidDefinition;
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::{Criterion, ObjectDomain};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};

use Criterion::{Equivalent, EquivalentExceptAxisOrder, Strict};

/// Any valid values for a method.
fn sample_values(mapping: &MethodMapping) -> Vec<Measure> {
    let unit = |kind| match kind {
        UnitKind::Angular => DEGREE,
        UnitKind::Linear => METRE,
        UnitKind::Scale => UnitOfMeasure::SCALE_UNITY,
        _ => UnitOfMeasure::NONE,
    };
    let values = mapping.parameters.iter().zip(1_u8..);
    values
        .map(|(parameter, value)| Measure::new(f64::from(value), unit(parameter.kind)))
        .collect()
}

fn from_code(code: i32) -> Conversion {
    let mapping = MethodMapping::from_code(code).unwrap();
    Conversion::from_mapping(named("x"), mapping, sample_values(mapping)).unwrap()
}

#[test]
fn methods_are_found_by_any_name() {
    let mercator = MethodMapping::from_code(9807).unwrap();
    assert_eq!(mercator.wkt2_name, "Transverse Mercator");
    assert_eq!(mercator.wkt1_name, Some("Transverse_Mercator"));
    assert_eq!(mercator.proj_name, Some("tmerc"));
    let find = MethodMapping::from_wkt2_name;
    assert_eq!(find("transverse_mercator"), Some(mercator));
    assert_eq!(find("No such method"), None);
    let find = MethodMapping::from_wkt1_name;
    assert_eq!(find("Transverse Mercator"), Some(mercator));
    assert_eq!(find("utm ZONE 31N"), Some(mercator));
    assert_eq!(find("UTM"), None);
    assert!(MethodMapping::from_proj_name("tmerc").any(|mapping| mapping == mercator));
    assert_eq!(MethodMapping::from_proj_name("nothing").count(), 0);
    assert!(MethodMapping::from_proj_name("lcc").count() > 1);
    assert_eq!(MethodMapping::from_code(1), None);

    let of = |name: &str, code| {
        let properties = named(name).with_id(Identifier::new(Identifier::EPSG, code));
        MethodMapping::of(&OperationMethod::new(properties))
    };
    assert_eq!(of("Any name", 9807), Some(mercator));
    assert_eq!(of("Transverse Mercator", 1), Some(mercator));
    assert_eq!(of("Any name", 1), None);

    assert_eq!(method_name(9807), Some("Transverse Mercator"));
    assert_eq!(method_name(1), None);
    assert_eq!(parameter_name(8801), Some("Latitude of natural origin"));
    assert_eq!(parameter_name(1), None);
}

#[test]
fn parameters_are_found_by_any_name() {
    let conic = MethodMapping::from_code(codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP).unwrap();
    let find = |properties| {
        let parameter = conic.parameter(&OperationParameter::new(properties));
        parameter.map(|mapping| mapping.epsg_code)
    };
    assert_eq!(find(epsg("Any name", 8826)), Some(8826));
    assert_eq!(find(named("Easting at false origin")), Some(8826));
    assert_eq!(find(named("False easting")), Some(8826));
    assert_eq!(find(named("Any name")), None);
    let find = |name| {
        let parameter = conic.parameter_from_wkt1_name(name);
        parameter.map(|mapping| mapping.epsg_code)
    };
    assert_eq!(find("standard_parallel_1"), Some(8823));
    assert_eq!(find("false_easting"), Some(8826));
    assert_eq!(find("nothing"), None);

    let conversion = from_code(codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP);
    let by_code = conversion.value(8826);
    assert!(by_code.is_some());
    assert_eq!(conversion.value_by_name("easting at FALSE origin"), by_code);
    assert_eq!(conversion.value_by_name("False easting"), by_code);
    assert_eq!(conversion.value_by_name("Any name"), None);
}

#[test]
fn codes_come_from_names_if_needed() {
    let method = |name: &str| OperationMethod::new(named(name)).epsg_code();
    assert_eq!(method("Transverse Mercator"), Some(9807));
    assert_eq!(method("Transverse Mercator (3D)"), Some(9807));
    assert_eq!(method("Any name"), None);
    let parameter = |name: &str| OperationParameter::new(named(name)).epsg_code();
    assert_eq!(parameter("False easting"), Some(8806));
    assert_eq!(parameter("Latitude of origin"), Some(8801));
    assert_eq!(parameter("Scale factor"), Some(8805));
    assert_eq!(parameter("Any name"), None);

    let known = OperationParameter::from_code(8806).unwrap();
    assert_eq!(known.properties().name(), "False easting");
    let other_name = OperationParameter::new(epsg("Any name", 8806));
    assert!(known.is_equivalent_to(&other_name, Equivalent));
    assert!(!known.is_equivalent_to(&other_name, Strict));
    let unknown = |name| OperationParameter::new(named(name));
    assert!(!unknown("a").is_equivalent_to(&unknown("b"), Equivalent));
    assert!(OperationMethod::from_code(1).is_none());
    assert!(OperationParameter::from_code(1).is_none());
}

#[test]
fn esri_methods_have_known_defaults() {
    assert_eq!(EsriMethod::all().len(), 85);
    let stereographic: Vec<_> = EsriMethod::from_name("stereographic_north_pole").collect();
    assert!(!stereographic.is_empty());
    for method in EsriMethod::all() {
        assert!(EsriMethod::from_name(method.esri_name).any(|found| found == method));
        for parameter in method.parameters {
            if let EsriValue::Default(value) | EsriValue::Fixed(value) = parameter.value {
                assert!(value.parse::<f64>().is_ok(), "{value}");
            }
        }
    }
}

#[test]
fn conversions_need_the_right_number_of_values() {
    let error = Conversion::from_method_code(named(""), 9807, Vec::new()).unwrap_err();
    assert_eq!(error.to_string(), "expected 5 parameter values, got 0");
    let error = Conversion::from_method_code(named(""), 1, Vec::new()).unwrap_err();
    assert_eq!(error, CoreError::UnknownMethod { code: 1 });
    for zone in [0, 61] {
        let error = Conversion::utm(named(""), zone, true).unwrap_err();
        assert_eq!(error, CoreError::InvalidUtmZone { zone });
    }
    let mapping = MethodMapping::from_code(9807).unwrap();
    let conversion = Conversion::from_mapping(named(""), mapping, sample_values(mapping)).unwrap();
    assert_eq!(conversion.properties().name(), "Transverse Mercator");
    assert_eq!(conversion.measure(8806), Some(&metres(4.0)));
    assert_eq!(
        Conversion::utm(named("Mine"), 1, true)
            .unwrap()
            .properties()
            .name(),
        "Mine"
    );
    let with_domain = conversion.with_domain(ObjectDomain::new(Some("a".to_owned()), None));
    assert_eq!(with_domain.domains().len(), 1);
}

#[test]
fn utm_zones_are_recognized() {
    for zone in 1..=60 {
        for is_north in [true, false] {
            let conversion = Conversion::utm(named("Mine"), zone, is_north).unwrap();
            assert_eq!(conversion.utm_zone(), Some((zone, is_north)));
            let found = conversion.identify();
            let usual = Conversion::utm(named(""), zone, is_north).unwrap();
            assert_eq!(found.properties(), usual.properties());
        }
    }
    let usual = vec![
        degrees(0.0),
        degrees(3.0),
        scale(0.9996),
        metres(500_000.0),
        metres(0.0),
    ];
    let create = |index: usize, value: Measure| {
        let mut values = usual.clone();
        values[index] = value;
        Conversion::from_method_code(named("Mine"), 9807, values).unwrap()
    };
    assert_eq!(create(1, degrees(3.0)).utm_zone(), Some((31, true)));
    let foot = UnitOfMeasure::FOOT;
    for (index, value) in [
        (0, degrees(1.0)),
        (1, degrees(4.0)),
        (1, degrees(183.0)),
        (1, degrees(-183.0)),
        (1, Measure::new(3.0, UnitOfMeasure::GRAD)),
        (2, scale(1.0)),
        (2, Measure::new(0.9996, UnitOfMeasure::PARTS_PER_MILLION)),
        (3, metres(0.0)),
        (3, Measure::new(500_000.0, foot.clone())),
        (4, metres(1.0)),
        (4, Measure::new(0.0, foot)),
    ] {
        let conversion = create(index, value);
        assert_eq!(conversion.utm_zone(), None);
        assert_eq!(conversion.identify(), conversion);
    }
    assert_eq!(from_code(9804).utm_zone(), None);
}

#[test]
fn linear_units_of_parameters_change() {
    let foot = UnitOfMeasure::FOOT;
    let conversion = utm(31);
    let changed = conversion.with_linear_unit(&foot, true);
    assert_eq!(changed.properties().name(), "unknown");
    let easting = changed.measure(8806).unwrap();
    assert_eq!(easting.unit(), &foot);
    assert_eq!(easting.value(), 500_000.0 / 0.3048);
    assert_eq!(changed.measure(8802), conversion.measure(8802));
    let changed = conversion.with_linear_unit(&foot, false);
    assert_eq!(changed.measure(8806).unwrap().value(), 500_000.0);
    assert_eq!(conversion.with_linear_unit(&METRE, true), conversion);
}

#[test]
fn missing_neutral_parameters_do_not_matter() {
    let create = |values: Vec<OperationParameterValue>| {
        let method = OperationMethod::from_code(9807).unwrap();
        Conversion::new(named("x"), method, values)
    };
    let usual = vec![
        parameter("Longitude of natural origin", degrees(3.0)),
        parameter("False easting", metres(5.0)),
    ];
    let with = |name, value| {
        let mut values = usual.clone();
        values.push(parameter(name, value));
        create(values)
    };
    let short = create(usual.clone());
    let both = |other: &Conversion, criterion| {
        let result = short.is_equivalent_to(other, criterion);
        assert_eq!(other.is_equivalent_to(&short, criterion), result);
        result
    };
    let neutral = with("False northing", metres(0.0));
    assert!(both(&neutral, Equivalent));
    assert!(!both(&neutral, Strict));
    assert!(!both(&neutral, EquivalentExceptAxisOrder));
    assert!(both(
        &with("Scale factor at natural origin", scale(1.0)),
        Equivalent
    ));
    assert!(!both(&with("False northing", metres(1.0)), Equivalent));
    assert!(!both(
        &with("Scale factor at natural origin", scale(0.0)),
        Equivalent
    ));

    let mut reversed = usual.clone();
    reversed.reverse();
    let reversed = create(reversed);
    assert!(both(&reversed, Equivalent));
    assert!(!both(&reversed, Strict));
    assert!(short.is_equivalent_to(&short, Strict));
    let text = OperationParameterValue {
        parameter: OperationParameter::new(named("Extra")),
        value: ParameterValue::Text(String::new()),
    };
    let mut values = usual.clone();
    values.push(text);
    assert!(!both(&create(values), Equivalent));
}

#[test]
fn values_of_different_kinds_differ() {
    let values = [
        ParameterValue::Measure(metres(1.0)),
        ParameterValue::Text("a".to_owned()),
        ParameterValue::FileName("a".to_owned()),
        ParameterValue::Integer(1),
        ParameterValue::Boolean(true),
    ];
    for (row, a) in values.iter().enumerate() {
        assert_eq!(a.as_measure().is_some(), row == 0);
        for (column, b) in values.iter().enumerate() {
            assert_eq!(a.is_equivalent_to(b, Equivalent), row == column);
        }
    }
    let measure = |value| ParameterValue::Measure(metres(value));
    assert!(measure(1.0).is_equivalent_to(&measure(1.0 + 1e-10), Equivalent));
    assert!(!measure(1.0).is_equivalent_to(&measure(1.0 + 1e-9), Equivalent));
    assert!(!measure(1.0).is_equivalent_to(&measure(1.0 + 1e-10), Strict));
}

#[test]
fn angles_repeat_after_a_full_turn() {
    let create = |code: i32, value: f64| OperationParameterValue {
        parameter: OperationParameter::from_code(code).unwrap(),
        value: ParameterValue::Measure(degrees(value)),
    };
    for code in [
        codes::PARAMETER_AZIMUTH_PROJECTION_CENTRE,
        codes::PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID,
    ] {
        let angle = create(code, -30.0);
        assert!(angle.is_equivalent_to(&create(code, 330.0), Equivalent));
        assert!(!angle.is_equivalent_to(&create(code, 330.0), Strict));
        assert!(!angle.is_equivalent_to(&create(code, 331.0), Equivalent));
    }
    let longitude = create(8802, -30.0);
    assert!(!longitude.is_equivalent_to(&create(8802, 330.0), Equivalent));
}

#[test]
fn methods_for_spheres_equal_those_for_ellipsoids_on_a_sphere() {
    let sphere = EllipsoidDefinition::sphere(named("s"), metres(6_371_000.0), "Earth");
    let wgs84 = EllipsoidDefinition::wgs84();
    for (code, spherical) in [(9820, 1027), (9835, 9834), (1028, 1029)] {
        let values = |code| {
            let mapping = MethodMapping::from_code(code).unwrap();
            let values = mapping.parameters.iter();
            values
                .map(|parameter| match parameter.kind {
                    UnitKind::Angular => degrees(10.0),
                    _ => metres(5.0),
                })
                .collect()
        };
        let create = |code| Conversion::from_method_code(named("x"), code, values(code)).unwrap();
        let (a, b) = (create(code), create(spherical));
        let is_same = |a: &Conversion, b: &Conversion, first, second| {
            a.is_equivalent_on(first, b, second, Equivalent)
        };
        assert!(is_same(&a, &b, Some(&sphere), Some(&sphere)));
        assert!(is_same(&b, &a, Some(&sphere), Some(&sphere)));
        assert!(!is_same(&a, &b, Some(&sphere), Some(&wgs84)));
        assert!(!is_same(&a, &b, Some(&wgs84), Some(&sphere)));
        assert!(!is_same(&a, &b, None, None));
        let strict = a.is_equivalent_on(Some(&sphere), &b, Some(&sphere), Strict);
        assert!(!strict);
    }
}

fn helmert(
    source: impl Into<Crs>,
    target: impl Into<Crs>,
    convention: HelmertConvention,
) -> Result<Transformation, CoreError> {
    let parameters = [1.0, 2.0, 3.0, 4.0, 0.0, 6.0, 7.0];
    Transformation::helmert(
        named("x"),
        shared(source),
        shared(target),
        convention,
        &parameters,
    )
}

#[test]
fn helmert_methods_depend_on_the_axes() {
    use HelmertConvention::{CoordinateFrame, PositionVector, Translation};
    let flat = GeodeticCrs::epsg_4326;
    let high = GeodeticCrs::epsg_4979;
    let geocentric = GeodeticCrs::epsg_4978;
    for (convention, expected, sign) in [
        (Translation, [1031, 9603, 1035], 0.0),
        (PositionVector, [1033, 9606, 1037], 1.0),
        (CoordinateFrame, [1032, 9607, 1038], -1.0),
    ] {
        let create = |source, target| helmert(source, target, convention).unwrap();
        for (transformation, code) in [
            (create(geocentric(), geocentric()), expected[0]),
            (create(flat(), flat()), expected[1]),
            (create(high(), flat()), expected[2]),
            (create(high(), high()), expected[2]),
        ] {
            assert_eq!(transformation.method().epsg_code(), Some(code));
            let parameters = transformation.towgs84_parameters().unwrap();
            let scale = if convention == Translation { 0.0 } else { 7.0 };
            assert_eq!(
                parameters,
                [1.0, 2.0, 3.0, 4.0 * sign, 0.0, 6.0 * sign, scale]
            );
            assert!(
                parameters
                    .iter()
                    .all(|value| !value.is_sign_negative() || *value != 0.0)
            );
        }
    }
    helmert(flat(), geocentric(), Translation).unwrap_err();
    helmert(geocentric(), flat(), Translation).unwrap_err();
    let error = helmert(projected(), flat(), Translation).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no Helmert transformation from a projected CRS to a geodetic CRS"
    );
}

#[test]
fn towgs84_uses_the_form_that_fits_the_source() {
    let create = |crs: GeodeticCrs, values: &[f64]| {
        Transformation::from_towgs84(&crs.into(), values).unwrap()
    };
    let three = create(GeodeticCrs::epsg_4267(), &[1.0, 2.0, 3.0]);
    assert_eq!(three.method().epsg_code(), Some(9603));
    assert_eq!(three.values().len(), 3);
    assert_eq!(
        three.properties().name(),
        "Transformation from NAD27 to WGS84"
    );
    assert_eq!(**three.target_crs(), GeodeticCrs::epsg_4326().into());
    assert_eq!(**three.source_crs(), GeodeticCrs::epsg_4267().into());
    let seven = create(
        GeodeticCrs::epsg_4978(),
        &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
    );
    assert_eq!(seven.method().epsg_code(), Some(1033));
    assert_eq!(**seven.target_crs(), GeodeticCrs::epsg_4978().into());
    assert_eq!(
        seven.towgs84_parameters(),
        Some([1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0])
    );
    for count in [0, 1, 2, 4, 5, 6, 8] {
        let values = vec![0.0; count];
        let crs = GeodeticCrs::epsg_4267().into();
        Transformation::from_towgs84(&crs, &values).unwrap_err();
    }
}

#[test]
fn towgs84_values_come_from_any_matching_method() {
    let create = |method: &str, count: usize| {
        let parameters = [
            ("X-axis translation", metres(1.0)),
            ("Y-axis translation", Measure::new(2.0, UnitOfMeasure::FOOT)),
            ("Z-axis translation", metres(3.0)),
            (
                "X-axis rotation",
                Measure::new(4.0, UnitOfMeasure::ARC_SECOND),
            ),
            (
                "Y-axis rotation",
                Measure::new(5.0, UnitOfMeasure::ARC_SECOND),
            ),
            (
                "Z-axis rotation",
                Measure::new(6.0, UnitOfMeasure::ARC_SECOND),
            ),
            ("Scale difference", scale(7e-6)),
        ];
        let values = parameters.into_iter().take(count);
        let wgs84 = || shared(GeodeticCrs::epsg_4326());
        Transformation::new(
            named("x"),
            wgs84(),
            wgs84(),
            OperationMethod::new(named(method)),
            values.map(|(name, value)| parameter(name, value)).collect(),
        )
        .towgs84_parameters()
    };
    let near = |found: Option<[f64; 7]>, expected: [f64; 7]| {
        let found = found.unwrap();
        for (a, b) in found.iter().zip(expected) {
            assert!((a - b).abs() < 1e-12, "{a} is not {b}");
        }
    };
    near(
        create("my position VECTOR method", 7),
        [1.0, 0.6096, 3.0, 4.0, 5.0, 6.0, 7.0],
    );
    near(
        create("my coordinate frame method", 7),
        [1.0, 0.6096, 3.0, -4.0, -5.0, -6.0, 7.0],
    );
    near(
        create("my geocentric translations", 3),
        [1.0, 0.6096, 3.0, 0.0, 0.0, 0.0, 0.0],
    );
    assert_eq!(create("my position vector method", 6), None);
    assert_eq!(
        create("Position Vector transformation (geog2D domain)", 6),
        None
    );
    assert_eq!(create("my geocentric translations", 2), None);
    assert_eq!(create("Any name", 7), None);
}

#[test]
fn transformations_keep_their_parts() {
    let wgs84 = || shared(GeodeticCrs::epsg_4326());
    let nad27 = || shared(GeodeticCrs::epsg_4267());
    let grid = Transformation::ntv2(named("grid"), nad27(), wgs84(), "a.gsb")
        .with_accuracy(PositionalAccuracy::new("0.5"))
        .with_interpolation_crs(nad27())
        .with_domain(ObjectDomain::new(Some("Maps".to_owned()), None));
    assert_eq!(grid.method().epsg_code(), Some(9615));
    assert_eq!(
        grid.value(8656),
        Some(&ParameterValue::FileName("a.gsb".to_owned()))
    );
    assert_eq!(grid.accuracies(), [PositionalAccuracy::new("0.5")]);
    assert_eq!(grid.interpolation_crs(), Some(&nad27()));
    assert_eq!(grid.domains().len(), 1);
    assert_eq!(grid.towgs84_parameters(), None);

    let other = Transformation::ntv2(named("grid"), wgs84(), nad27(), "a.gsb");
    assert!(grid.is_equivalent_to(&other, Equivalent));
    let other = Transformation::ntv2(named("grid"), nad27(), wgs84(), "b.gsb");
    assert!(!grid.is_equivalent_to(&other, Equivalent));
}

#[test]
fn methods_without_an_epsg_code_have_no_identifier() {
    let mapping = MethodMapping::from_wkt2_name("Robinson").unwrap();
    assert_eq!(mapping.epsg_code, 0);
    let conversion = Conversion::from_mapping(named("x"), mapping, sample_values(mapping)).unwrap();
    assert!(conversion.method().properties().identifiers().is_empty());
}

#[test]
fn the_inverse_of_an_inverse_is_the_original() {
    let from = shared(GeodeticCrs::epsg_4807());
    let to = shared(GeodeticCrs::epsg_4326());
    let rotation = Transformation::new(
        named("NTF (Paris) to NTF (1)"),
        from,
        to,
        OperationMethod::from_code(9601).unwrap(),
        vec![OperationParameterValue {
            parameter: OperationParameter::from_code(8602).unwrap(),
            value: ParameterValue::Measure(Measure::new(2.5, UnitOfMeasure::DEGREE)),
        }],
    )
    .with_accuracy(PositionalAccuracy::new("1.0"));
    let forward = CoordinateOperation::Transformation(rotation);
    let inverse = forward.inverse().unwrap();
    // The inverse of a longitude rotation is taken as exact.
    assert_eq!(inverse.accuracies(), [PositionalAccuracy::new("0")]);
    let twice = inverse.inverse().unwrap();
    assert_eq!(twice, forward);
    assert_eq!(twice.accuracies(), [PositionalAccuracy::new("1.0")]);
}
