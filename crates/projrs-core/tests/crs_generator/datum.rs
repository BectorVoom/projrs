//! Random ellipsoids, prime meridians, datums, and ensembles.

use projrs_core::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, EngineeringDatum, GeodeticDatum, ParametricDatum,
    PrimeMeridian, TemporalDatum, VerticalDatum, guess_celestial_body,
};
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::{DateTime, ObjectProperties};
use projrs_core::unit::{Measure, UnitOfMeasure};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

use super::values::*;

/// An ellipsoid or a sphere, of the Earth or of another body.
pub fn ellipsoid() -> Gen<EllipsoidDefinition> {
    let radius = prop_oneof![
        8 => number(6_300_000.0, 6_400_000.0),
        1 => prop::sample::select(vec![6_378_137.0, 3_396_190.0, 1_737_400.0, 71_492_000.0, 1.0]),
    ];
    let shape = prop_oneof![
        6 => number(200.0, 400.0).prop_map(|rf| (Some(rf), None)),
        1 => number(1.5, 1e6).prop_map(|rf| (Some(rf), None)),
        2 => number(0.99, 0.999).prop_map(|ratio| (None, Some(ratio))),
        2 => Just((None, None)),
    ];
    let unit = prop_oneof![8 => Just(UnitOfMeasure::METRE), 2 => linear_unit()];
    (part_properties(), radius, shape, unit)
        .prop_map(|(properties, radius, shape, unit)| {
            let body = guess_celestial_body(radius, properties.name(), None);
            let axis = |metres: f64| Measure::new(metres / unit.conversion_to_si(), unit.clone());
            match shape {
                (Some(rf), _) => EllipsoidDefinition::flattened(properties, axis(radius), rf, body),
                (None, Some(ratio)) => EllipsoidDefinition::two_axis(
                    properties,
                    axis(radius),
                    axis(radius * ratio),
                    body,
                ),
                (None, None) => EllipsoidDefinition::sphere(properties, axis(radius), body),
            }
        })
        .boxed()
}

/// Greenwich, a known meridian, or any other one.
pub fn prime_meridian() -> Gen<PrimeMeridian> {
    let other = (part_properties(), angle(-180.0, 180.0))
        .prop_map(|(properties, longitude)| PrimeMeridian::new(properties, longitude));
    prop_oneof![
        10 => Just(PrimeMeridian::greenwich()),
        1 => Just(PrimeMeridian::paris()),
        2 => other,
    ]
    .boxed()
}

/// The frame epoch and deformation model of a dynamic datum.
fn motion() -> Gen<Option<(f64, Option<String>)>> {
    option::weighted(0.2, (number(1900.0, 2100.0), option::weighted(0.4, text()))).boxed()
}

fn anchor_epoch() -> Gen<Option<f64>> {
    option::weighted(0.15, number(1900.0, 2100.0)).boxed()
}

fn years(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::YEAR)
}

/// A geodetic datum, static or dynamic.
pub fn geodetic_datum() -> Gen<GeodeticDatum> {
    (
        part_properties(),
        ellipsoid(),
        prime_meridian(),
        option::weighted(0.2, text()),
        anchor_epoch(),
        option::weighted(0.15, date()),
        motion(),
    )
        .prop_map(
            |(properties, ellipsoid, meridian, anchor, anchor_epoch, date, motion)| {
                let mut datum = GeodeticDatum::new(properties, ellipsoid, meridian);
                if let Some(anchor) = anchor {
                    datum = datum.with_anchor(anchor);
                }
                // Upstream has no dynamic datum with an anchor epoch.
                if let Some(epoch) = anchor_epoch.filter(|_| motion.is_none()) {
                    datum = datum.with_anchor_epoch(years(epoch));
                }
                if let Some(date) = date {
                    datum = datum.with_publication_date(DateTime::new(date));
                }
                if let Some((epoch, model)) = motion {
                    datum = datum.with_frame_reference_epoch(years(epoch), model);
                }
                datum
            },
        )
        .boxed()
}

/// A vertical datum, static or dynamic. It has no realization method: no text
/// format holds one.
pub fn vertical_datum() -> Gen<VerticalDatum> {
    (
        part_properties(),
        option::weighted(0.2, text()),
        anchor_epoch(),
        option::weighted(0.15, date()),
        motion(),
    )
        .prop_map(|(properties, anchor, anchor_epoch, date, motion)| {
            let mut datum = VerticalDatum::new(properties);
            if let Some(anchor) = anchor {
                datum = datum.with_anchor(anchor);
            }
            if let Some(epoch) = anchor_epoch.filter(|_| motion.is_none()) {
                datum = datum.with_anchor_epoch(years(epoch));
            }
            if let Some(date) = date {
                datum = datum.with_publication_date(DateTime::new(date));
            }
            if let Some((epoch, model)) = motion {
                datum = datum.with_frame_reference_epoch(years(epoch), model);
            }
            datum
        })
        .boxed()
}

fn accuracy() -> Gen<PositionalAccuracy> {
    "[0-9]{1,3}(\\.[0-9]{1,3}){0,1}"
        .prop_map(PositionalAccuracy::new)
        .boxed()
}

fn ensemble_of(members: Gen<Vec<Datum>>) -> Gen<DatumEnsemble> {
    (part_properties(), members, accuracy(), domains())
        .prop_filter_map("an ensemble", |(properties, members, accuracy, domains)| {
            let ensemble = DatumEnsemble::new(properties, members, accuracy).ok()?;
            Some(
                domains
                    .into_iter()
                    .fold(ensemble, DatumEnsemble::with_domain),
            )
        })
        .boxed()
}

/// An ensemble of geodetic datums with the same ellipsoid and meridian.
pub fn geodetic_ensemble() -> Gen<DatumEnsemble> {
    let members = (vec(part_properties(), 2..5), ellipsoid(), prime_meridian())
        .prop_map(|(names, ellipsoid, meridian)| {
            names
                .into_iter()
                .map(|name| {
                    Datum::Geodetic(GeodeticDatum::new(
                        name,
                        ellipsoid.clone(),
                        meridian.clone(),
                    ))
                })
                .collect()
        })
        .boxed();
    ensemble_of(members)
}

/// An ensemble of vertical datums.
pub fn vertical_ensemble() -> Gen<DatumEnsemble> {
    let members = vec(part_properties(), 2..5)
        .prop_map(|names| {
            names
                .into_iter()
                .map(|name| Datum::Vertical(VerticalDatum::new(name)))
                .collect()
        })
        .boxed();
    ensemble_of(members)
}

/// A temporal datum.
pub fn temporal_datum() -> Gen<TemporalDatum> {
    let calendar = prop_oneof![
        4 => Just(TemporalDatum::PROLEPTIC_GREGORIAN.to_owned()),
        1 => text(),
    ];
    let origin = prop_oneof![5 => date(), 1 => Just(String::new())];
    (part_properties(), origin, calendar)
        .prop_map(|(properties, origin, calendar)| {
            TemporalDatum::new(properties, DateTime::new(origin), calendar)
        })
        .boxed()
}

/// An engineering datum.
pub fn engineering_datum() -> Gen<EngineeringDatum> {
    let properties = prop_oneof![
        5 => part_properties(),
        1 => Just(ObjectProperties::new("")),
        1 => Just(ObjectProperties::new(EngineeringDatum::UNKNOWN)),
    ];
    (properties, option::weighted(0.2, text()))
        .prop_map(|(properties, anchor)| {
            let datum = EngineeringDatum::new(properties);
            match anchor {
                Some(anchor) => datum.with_anchor(anchor),
                None => datum,
            }
        })
        .boxed()
}

/// A parametric datum.
pub fn parametric_datum() -> Gen<ParametricDatum> {
    (part_properties(), option::weighted(0.2, text()))
        .prop_map(|(properties, anchor)| {
            let datum = ParametricDatum::new(properties);
            match anchor {
                Some(anchor) => datum.with_anchor(anchor),
                None => datum,
            }
        })
        .boxed()
}
