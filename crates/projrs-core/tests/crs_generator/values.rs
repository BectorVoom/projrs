//! Random names, numbers, units, identifiers, and uses.

use projrs_core::metadata::{
    Citation, Extent, GeographicBoundingBox, Identifier, TemporalExtent, VerticalExtent,
};
use projrs_core::object::{ObjectDomain, ObjectProperties};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

/// A strategy whose type does not matter.
pub type Gen<T> = BoxedStrategy<T>;

/// A text: mostly a plain name, sometimes one with quotes, punctuation,
/// letters outside ASCII, or a long one.
pub fn text() -> Gen<String> {
    prop_oneof![
        12 => "[A-Za-z][A-Za-z0-9 ]{0,18}[A-Za-z0-9]",
        2 => "[A-Za-z][A-Za-z0-9 _/.,:;+*=()\\[\\]{}<>'\"&|%#@!?-]{0,16}[A-Za-z0-9)\\]\"]",
        2 => "[A-Z][a-zÀ-ÿĀ-žΑ-ωА-я一-龥 °²µ’“”]{0,12}[a-z]",
        1 => "[A-Za-z][a-z \"]{200,600}[a-z]",
    ]
    .boxed()
}

/// A name for an object.
pub fn name() -> Gen<String> {
    text()
}

/// The number with the 15 significant digits that every format writes.
pub fn short(value: f64) -> f64 {
    format!("{value:.14e}").parse().unwrap_or(value)
}

/// A number from the range, a whole number, or a number at an edge.
pub fn number(low: f64, high: f64) -> Gen<f64> {
    let edges: Vec<f64> = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        90.0,
        -90.0,
        180.0,
        -180.0,
        45.0,
        0.1,
        1e-9,
        -1e-12,
        0.333_333_333_333_333_3,
        12_345.678_901_234_567,
        29.999_999_999_999_996,
    ]
    .into_iter()
    .filter(|value| (low..=high).contains(value))
    .chain([low, high])
    .collect();
    prop_oneof![
        6 => low..=high,
        3 => (low..=high).prop_map(move |value: f64| value.round().clamp(low, high)),
        2 => prop::sample::select(edges),
    ]
    .prop_map(short)
    .boxed()
}

/// Any length, also a huge or a tiny one.
pub fn length() -> Gen<f64> {
    prop_oneof![
        10 => number(-2e7, 2e7),
        1 => prop::sample::select(vec![1e300, -1e300, 1e-300, 1e15, 123_456_789_012_345.67, 5e-7]),
    ]
    .boxed()
}

/// A length above zero.
pub fn positive_length() -> Gen<f64> {
    prop_oneof![10 => number(1.0, 2e7), 1 => prop::sample::select(vec![1e-9, 1e12, 1e300])].boxed()
}

/// A custom unit of a kind.
fn custom_unit(kind: UnitKind, factors: Gen<f64>) -> Gen<UnitOfMeasure> {
    (
        name(),
        factors,
        option::weighted(0.3, (code_space(), "[0-9]{1,6}")),
    )
        .prop_map(move |(name, factor, id)| {
            let unit = UnitOfMeasure::new(name, factor, kind);
            match id {
                Some((space, code)) => unit.with_id(space, code),
                None => unit,
            }
        })
        .boxed()
}

/// A unit for angles.
pub fn angular_unit() -> Gen<UnitOfMeasure> {
    prop_oneof![
        8 => Just(UnitOfMeasure::DEGREE),
        2 => Just(UnitOfMeasure::GRAD),
        1 => Just(UnitOfMeasure::RADIAN),
        1 => Just(UnitOfMeasure::ARC_SECOND),
        1 => custom_unit(UnitKind::Angular, number(1e-6, 1.0)),
    ]
    .boxed()
}

/// A unit for lengths.
pub fn linear_unit() -> Gen<UnitOfMeasure> {
    prop_oneof![
        8 => Just(UnitOfMeasure::METRE),
        2 => Just(UnitOfMeasure::FOOT),
        2 => Just(UnitOfMeasure::US_FOOT),
        1 => custom_unit(UnitKind::Linear, number(1e-3, 1e4)),
    ]
    .boxed()
}

/// A unit for scales.
pub fn scale_unit() -> Gen<UnitOfMeasure> {
    prop_oneof![
        8 => Just(UnitOfMeasure::SCALE_UNITY),
        1 => Just(UnitOfMeasure::PARTS_PER_MILLION),
        1 => custom_unit(UnitKind::Scale, number(1e-9, 1.0)),
    ]
    .boxed()
}

/// A unit for time.
pub fn time_unit() -> Gen<UnitOfMeasure> {
    prop_oneof![
        3 => Just(UnitOfMeasure::YEAR),
        3 => Just(UnitOfMeasure::SECOND),
        1 => custom_unit(UnitKind::Time, number(1.0, 1e7)),
    ]
    .boxed()
}

/// An angle in degrees, in some unit.
pub fn angle(low: f64, high: f64) -> Gen<Measure> {
    (number(low, high), angular_unit())
        .prop_map(|(degrees, unit)| {
            let value = if unit == UnitOfMeasure::DEGREE {
                degrees
            } else {
                Measure::new(degrees, UnitOfMeasure::DEGREE).convert_to(&unit)
            };
            Measure::new(short(value), unit)
        })
        .boxed()
}

/// An authority.
pub fn code_space() -> Gen<String> {
    prop_oneof![
        5 => Just("EPSG".to_owned()),
        1 => Just("ESRI".to_owned()),
        1 => Just("IGNF".to_owned()),
        1 => Just("OGC".to_owned()),
        1 => "[A-Z][A-Za-z_]{1,10}",
        1 => text(),
    ]
    .boxed()
}

/// An identifier.
pub fn identifier() -> Gen<Identifier> {
    let code = prop_oneof![
        6 => (1_u32..200_000).prop_map(|code| code.to_string()),
        1 => "[A-Z][A-Z0-9_.-]{0,10}",
        1 => text(),
    ];
    let version = prop_oneof![
        3 => "[1-9][0-9]{0,3}(\\.[0-9]{1,3}){0,1}",
        1 => text(),
    ];
    (
        code_space(),
        code,
        option::weighted(0.25, version),
        option::weighted(0.15, text()),
        option::weighted(0.15, "urn:[a-z]{1,8}:[a-z0-9:]{1,20}"),
    )
        .prop_map(|(space, code, version, citation, uri)| {
            let mut id = Identifier::new(space, code);
            if let Some(version) = version {
                id = id.with_version(version);
            }
            if let Some(title) = citation {
                id = id.with_authority(Citation::new(title));
            }
            if let Some(uri) = uri {
                id = id.with_uri(uri);
            }
            id
        })
        .boxed()
}

/// Up to two identifiers, mostly none or one.
pub fn identifiers() -> Gen<Vec<Identifier>> {
    prop_oneof![
        5 => Just(Vec::new()),
        4 => vec(identifier(), 1),
        1 => vec(identifier(), 2),
    ]
    .boxed()
}

/// Remarks, mostly none.
pub fn remarks() -> Gen<String> {
    prop_oneof![
        6 => Just(String::new()),
        1 => text(),
        1 => "[A-Za-z][a-z \"\n]{0,60}[a-z]",
    ]
    .boxed()
}

/// A name with identifiers and remarks.
pub fn properties_named(names: Gen<String>) -> Gen<ObjectProperties> {
    (names, identifiers(), remarks())
        .prop_map(|(name, ids, remarks)| {
            ids.into_iter().fold(
                ObjectProperties::new(name).with_remarks(remarks),
                ObjectProperties::with_id,
            )
        })
        .boxed()
}

/// The properties of an object.
pub fn properties() -> Gen<ObjectProperties> {
    properties_named(name())
}

/// The name and identifiers of a part, such as a datum, which has no remarks.
pub fn part_properties() -> Gen<ObjectProperties> {
    (name(), identifiers())
        .prop_map(|(name, ids)| {
            ids.into_iter()
                .fold(ObjectProperties::new(name), ObjectProperties::with_id)
        })
        .boxed()
}

/// A date.
pub fn date() -> Gen<String> {
    prop_oneof![
        3 => "(1[89]|20)[0-9]{2}-(0[1-9]|1[0-2])-(0[1-9]|2[0-8])",
        1 => "(19|20)[0-9]{2}",
        1 => "[A-Z][a-z]{2,8} [a-z]{1,8}",
    ]
    .boxed()
}

fn extent() -> Gen<Extent> {
    let bounds = (
        number(-180.0, 180.0),
        number(-90.0, 90.0),
        number(-180.0, 180.0),
        number(-90.0, 90.0),
    )
        .prop_filter_map("a box", |(west, south, east, north)| {
            GeographicBoundingBox::new(west, south.min(north), east, south.max(north)).ok()
        });
    let heights = (length(), length(), linear_unit())
        .prop_map(|(a, b, unit)| VerticalExtent::new(a.min(b), a.max(b), unit));
    let times = (date(), date()).prop_map(|(start, stop)| TemporalExtent::new(start, stop));
    (
        option::weighted(0.6, text()),
        option::weighted(0.6, bounds),
        option::weighted(0.15, heights),
        option::weighted(0.15, times),
    )
        .prop_filter_map(
            "an empty extent",
            |(description, bounds, heights, times)| {
                // Upstream's reader drops an extent without an area and a box.
                if description.is_none() && bounds.is_none() {
                    return None;
                }
                Some(Extent::new(
                    description,
                    bounds.into_iter().collect(),
                    heights.into_iter().collect(),
                    times.into_iter().collect(),
                ))
            },
        )
        .boxed()
}

/// A use of an object.
pub fn domain() -> Gen<ObjectDomain> {
    (
        option::weighted(0.7, text()),
        option::weighted(0.7, extent()),
    )
        .prop_filter_map("an empty use", |(scope, extent)| {
            (scope.is_some() || extent.is_some()).then(|| ObjectDomain::new(scope, extent))
        })
        .boxed()
}

/// The uses of an object, mostly none or one.
pub fn domains() -> Gen<Vec<ObjectDomain>> {
    prop_oneof![
        6 => Just(Vec::new()),
        3 => vec(domain(), 1),
        1 => vec(domain(), 2..4),
    ]
    .boxed()
}
