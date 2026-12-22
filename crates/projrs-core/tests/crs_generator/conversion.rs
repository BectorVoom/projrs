//! Random conversions: map projections from the mapping tables, conversions of
//! derived CRSs, and methods that no table knows.

use projrs_core::conversion::{
    Conversion, MethodMapping, OperationMethod, OperationParameter, OperationParameterValue,
    ParameterMapping, ParameterValue,
};
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

use super::values::*;

/// A value for a parameter of a table.
pub fn parameter_value(parameter: &'static ParameterMapping) -> Gen<Measure> {
    let name = parameter.wkt2_name.to_ascii_lowercase();
    let with = |values: Gen<f64>, unit: Gen<UnitOfMeasure>| {
        (values, unit)
            .prop_map(|(value, unit)| Measure::new(value, unit))
            .boxed()
    };
    match parameter.kind {
        UnitKind::Angular if name.starts_with("latitude") => angle(-90.0, 90.0),
        UnitKind::Angular if name.starts_with("longitude") => angle(-180.0, 180.0),
        UnitKind::Angular => angle(-360.0, 360.0),
        UnitKind::Linear if name.contains("height") || name.contains("width") => {
            with(positive_length(), linear_unit())
        }
        UnitKind::Linear => with(length(), linear_unit()),
        UnitKind::Scale => with(number(1e-3, 10.0), scale_unit()),
        UnitKind::Time => with(number(1900.0, 2100.0), Just(UnitOfMeasure::YEAR).boxed()),
        _ => with(number(-100.0, 100.0), Just(UnitOfMeasure::NONE).boxed()),
    }
}

/// The properties of a conversion, whose name may be empty.
fn conversion_properties() -> Gen<ObjectProperties> {
    prop_oneof![
        3 => part_properties(),
        1 => Just(ObjectProperties::default()),
    ]
    .boxed()
}

/// A conversion with the method and parameters of a table.
pub fn of_mapping(mapping: &'static MethodMapping) -> Gen<Conversion> {
    let values: Vec<_> = mapping
        .parameters
        .iter()
        .map(|parameter| parameter_value(parameter))
        .collect();
    let files: Vec<_> = mapping.parameters.iter().map(|_| grid_name()).collect();
    (conversion_properties(), values, files)
        .prop_filter_map("a conversion", move |(properties, values, files)| {
            let conversion = Conversion::from_mapping(properties, mapping, values).ok()?;
            let values = conversion
                .values()
                .iter()
                .zip(files)
                .map(|(value, file)| {
                    let mut value = value.clone();
                    if value.parameter.properties().name().ends_with(" file") {
                        value.value = ParameterValue::FileName(file);
                    }
                    value
                })
                .collect();
            Some(Conversion::new(
                conversion.properties().clone(),
                conversion.method().clone(),
                values,
            ))
        })
        .boxed()
}

/// The name of a grid file.
pub fn grid_name() -> Gen<String> {
    "@?[A-Za-z0-9_.-]{1,20}\\.(gsb|gtx|tif)".boxed()
}

/// A map projection with any method of the tables, or a UTM zone.
pub fn projection() -> Gen<Conversion> {
    let utm = (1_u32..=60, any::<bool>()).prop_filter_map("a zone", |(zone, is_north)| {
        Conversion::utm(ObjectProperties::default(), zone, is_north).ok()
    });
    prop_oneof![
        12 => prop::sample::select(
            MethodMapping::projections().iter().collect::<Vec<_>>()
        )
        .prop_flat_map(of_mapping),
        1 => utm,
    ]
    .boxed()
}

fn any_value() -> Gen<ParameterValue> {
    let measure = prop_oneof![
        angle(-360.0, 360.0),
        (length(), linear_unit()).prop_map(|(v, u)| Measure::new(v, u)),
        (number(-10.0, 10.0), scale_unit()).prop_map(|(v, u)| Measure::new(v, u)),
        (number(-10.0, 10.0), time_unit()).prop_map(|(v, u)| Measure::new(v, u)),
        number(-1e9, 1e9).prop_map(|v| Measure::new(v, UnitOfMeasure::NONE)),
    ];
    prop_oneof![
        8 => measure.prop_map(ParameterValue::Measure),
        1 => text().prop_map(ParameterValue::FileName),
        1 => text().prop_map(ParameterValue::Text),
    ]
    .boxed()
}

/// A method that no table knows. It has at most one identifier, as upstream's
/// grammar allows for a `DERIVINGCONVERSION`.
pub fn unknown() -> Gen<Conversion> {
    // Upstream's grammar also allows one identifier only for `PARAMETERFILE`.
    let value = (part_properties(), any_value())
        .prop_filter("one identifier for a file", |(properties, value)| {
            !matches!(value, ParameterValue::FileName(_)) || properties.identifiers().len() < 2
        })
        .prop_map(|(properties, value)| OperationParameterValue {
            parameter: OperationParameter::new(properties),
            value,
        });
    let method = part_properties().prop_filter("one identifier", |properties| {
        properties.identifiers().len() < 2
    });
    (conversion_properties(), method, vec(value, 0..4))
        .prop_map(|(properties, method, values)| {
            Conversion::new(properties, OperationMethod::new(method), values)
        })
        .boxed()
}

/// A method that is not a projection, such as an affine one or a pole rotation.
pub fn other() -> Gen<Conversion> {
    prop::sample::select(MethodMapping::others().iter().collect::<Vec<_>>())
        .prop_flat_map(of_mapping)
        .boxed()
}

fn named_method(method: &str, names: Vec<(String, f64)>) -> Conversion {
    let values = names
        .into_iter()
        .map(|(name, value)| OperationParameterValue {
            parameter: OperationParameter::new(ObjectProperties::new(name)),
            value: ParameterValue::Measure(Measure::new(value, UnitOfMeasure::DEGREE)),
        })
        .collect();
    Conversion::new(
        ObjectProperties::new("Rotation"),
        OperationMethod::new(ObjectProperties::new(method)),
        values,
    )
}

/// An oblique rotation as PROJ strings describe it.
pub fn oblique_rotation() -> Gen<Conversion> {
    let ob_tran = (
        number(-90.0, 90.0),
        number(-180.0, 180.0),
        option::of(number(-180.0, 180.0)),
    )
        .prop_map(|(latitude, longitude, central)| {
            let mut values = vec![
                ("o_lat_p".to_owned(), latitude),
                ("o_lon_p".to_owned(), longitude),
            ];
            if let Some(central) = central {
                values.push(("lon_0".to_owned(), central));
            }
            named_method("PROJ ob_tran o_proj=longlat", values)
        });
    let pole = |method: &'static str| {
        MethodMapping::others()
            .iter()
            .find(move |mapping| mapping.wkt2_name == method)
    };
    let rotations: Vec<_> = [
        "Pole rotation (GRIB convention)",
        "Pole rotation (netCDF CF convention)",
    ]
    .into_iter()
    .filter_map(pole)
    .collect();
    prop_oneof![
        ob_tran,
        prop::sample::select(rotations).prop_flat_map(of_mapping)
    ]
    .boxed()
}

/// A conversion of any kind for a derived CRS.
pub fn deriving() -> Gen<Conversion> {
    prop_oneof![3 => other(), 2 => unknown(), 2 => oblique_rotation()].boxed()
}
