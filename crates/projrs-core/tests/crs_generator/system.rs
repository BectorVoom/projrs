//! Random axes and coordinate systems.

use projrs_core::coordinate_system::{
    Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind as Kind, RangeMeaning,
};
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitOfMeasure};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

use super::values::*;

/// The identifiers of a coordinate system, mostly none.
fn system_properties() -> Gen<ObjectProperties> {
    prop_oneof![
        8 => Just(ObjectProperties::default()),
        1 => identifiers().prop_map(|ids| {
            ids.into_iter().fold(ObjectProperties::default(), ObjectProperties::with_id)
        }),
    ]
    .boxed()
}

/// Rarely a range or identifiers.
fn details(axis: Gen<Axis>) -> Gen<Axis> {
    let range = (
        option::of(number(-1e4, 0.0)),
        option::of(number(0.0, 1e4)),
        option::of(prop::sample::select(vec![
            RangeMeaning::Exact,
            RangeMeaning::Wraparound,
        ])),
    )
        .prop_filter("a meaning needs both ends", |(low, high, meaning)| {
            meaning.is_none() || low.is_some() && high.is_some()
        });
    (axis, option::weighted(0.05, range))
        .prop_map(|(axis, range)| match range {
            Some((low, high, meaning)) => axis.with_range(low, high, meaning),
            None => axis,
        })
        .boxed()
}

fn axis(name: &str, abbreviation: &str, direction: AxisDirection, unit: UnitOfMeasure) -> Axis {
    Axis::new(ObjectProperties::new(name), abbreviation, direction, unit)
}

fn build(kind: Kind, axes: Gen<Vec<Axis>>) -> Gen<CoordinateSystem> {
    (system_properties(), axes)
        .prop_filter_map("a system", move |(properties, axes)| {
            CoordinateSystem::new(kind, properties, axes).ok()
        })
        .boxed()
}

fn with_details(kind: Kind, axes: Vec<Axis>) -> Gen<CoordinateSystem> {
    let axes: Vec<_> = axes
        .into_iter()
        .map(|axis| details(Just(axis).boxed()))
        .collect();
    build(kind, axes.boxed())
}

/// An axis with any name, abbreviation, and direction.
fn free_axis(unit: Gen<UnitOfMeasure>) -> Gen<Axis> {
    free_axis_towards(AxisDirection::ALL.to_vec(), unit)
}

fn free_axis_towards(directions: Vec<AxisDirection>, unit: Gen<UnitOfMeasure>) -> Gen<Axis> {
    let direction = prop::sample::select(directions);
    let abbreviation = prop_oneof![5 => "[A-Za-z]{1,3}", 1 => Just(String::new())];
    let axis = (part_properties(), abbreviation, direction, unit)
        .prop_map(|(properties, abbreviation, direction, unit)| {
            Axis::new(properties, abbreviation, direction, unit)
        })
        .boxed();
    details(axis)
}

/// Latitude and longitude, in either order, with or without a height.
pub fn ellipsoidal(has_height: bool) -> Gen<CoordinateSystem> {
    (angular_unit(), linear_unit(), any::<bool>())
        .prop_flat_map(move |(angle, linear, swapped)| {
            let mut axes = vec![
                axis("Latitude", "Lat", AxisDirection::North, angle.clone()),
                axis("Longitude", "Lon", AxisDirection::East, angle.clone()),
            ];
            if swapped {
                axes.reverse();
            }
            if has_height {
                axes.push(axis("Ellipsoidal height", "h", AxisDirection::Up, linear));
            }
            with_details(Kind::Ellipsoidal, axes)
        })
        .boxed()
}

/// The axes of a geocentric CRS.
pub fn geocentric() -> Gen<CoordinateSystem> {
    linear_unit().prop_map(CoordinateSystem::geocentric).boxed()
}

/// The axes of a planetocentric CRS.
pub fn spherical() -> Gen<CoordinateSystem> {
    angular_unit()
        .prop_flat_map(|angle| {
            let axes = vec![
                axis(
                    "Planetocentric latitude",
                    "U",
                    AxisDirection::North,
                    angle.clone(),
                ),
                axis("Planetocentric longitude", "V", AxisDirection::East, angle),
            ];
            with_details(Kind::Spherical, axes)
        })
        .boxed()
}

/// The axes of a projected CRS, without a height.
pub fn map_plane() -> Gen<CoordinateSystem> {
    linear_unit()
        .prop_flat_map(|unit| {
            let pair = |first: (&str, &str, AxisDirection), second: (&str, &str, AxisDirection)| {
                vec![
                    axis(first.0, first.1, first.2, unit.clone()),
                    axis(second.0, second.1, second.2, unit.clone()),
                ]
            };
            let east = ("Easting", "E", AxisDirection::East);
            let north = ("Northing", "N", AxisDirection::North);
            let plain = prop_oneof![
                8 => Just(pair(east, north)),
                2 => Just(pair(north, east)),
                1 => Just(pair(
                    ("Easting", "Y", AxisDirection::West),
                    ("Northing", "X", AxisDirection::South),
                )),
                1 => Just(pair(
                    ("Southing", "X", AxisDirection::South),
                    ("Westing", "Y", AxisDirection::West),
                )),
            ];
            let poles = prop_oneof![
                Just(CoordinateSystem::north_pole(unit.clone()).axes().to_vec()),
                Just(CoordinateSystem::south_pole(unit.clone()).axes().to_vec()),
            ]
            .boxed();
            // The same with other meridians.
            let turned = (poles.clone(), meridian(), meridian()).prop_map(|(axes, a, b)| {
                axes.into_iter()
                    .zip([a, b])
                    .map(|(axis, meridian)| axis.with_meridian(meridian))
                    .collect()
            });
            prop_oneof![18 => plain, 1 => poles, 1 => turned]
                .prop_flat_map(|axes| with_details(Kind::Cartesian, axes))
        })
        .boxed()
}

/// The same axes with an ellipsoidal height.
pub fn with_height(system: CoordinateSystem) -> CoordinateSystem {
    let mut axes = system.axes().to_vec();
    let unit = axes
        .first()
        .map_or(UnitOfMeasure::METRE, |a| a.unit().clone());
    axes.push(axis("Ellipsoidal height", "h", AxisDirection::Up, unit));
    CoordinateSystem::new(Kind::Cartesian, system.properties().clone(), axes).unwrap_or(system)
}

/// The axis of a vertical CRS.
pub fn vertical() -> Gen<CoordinateSystem> {
    linear_unit()
        .prop_flat_map(|unit| {
            let height = axis(
                "Gravity-related height",
                "H",
                AxisDirection::Up,
                unit.clone(),
            );
            let depth = axis("Depth", "D", AxisDirection::Down, unit.clone());
            prop_oneof![
                6 => Just(height),
                2 => Just(depth),
                1 => free_axis(Just(unit).boxed()),
            ]
            .prop_flat_map(|axis| with_details(Kind::Vertical, vec![axis]))
        })
        .boxed()
}

/// The axis of a temporal CRS. Dates have no unit.
pub fn temporal() -> Gen<CoordinateSystem> {
    // Upstream's grammar allows no north, south, or clockwise here.
    let directions = vec![AxisDirection::Future, AxisDirection::Past];
    let dates = free_axis_towards(directions.clone(), Just(UnitOfMeasure::NONE).boxed());
    let counted = free_axis_towards(directions, time_unit());
    prop_oneof![
        build(Kind::TemporalDateTime, dates.prop_map(|a| vec![a]).boxed()),
        build(
            Kind::TemporalCount,
            counted.clone().prop_map(|a| vec![a]).boxed()
        ),
        build(Kind::TemporalMeasure, counted.prop_map(|a| vec![a]).boxed()),
    ]
    .boxed()
}

/// The axis of a parametric CRS.
pub fn parametric() -> Gen<CoordinateSystem> {
    let unit = (text(), number(1e-3, 1e6))
        .prop_map(|(name, factor)| {
            UnitOfMeasure::new(name, factor, projrs_core::unit::UnitKind::Parametric)
        })
        .boxed();
    build(
        Kind::Parametric,
        free_axis(unit).prop_map(|a| vec![a]).boxed(),
    )
}

/// Any axes that an engineering or derived CRS may have.
pub fn engineering() -> Gen<CoordinateSystem> {
    let plane = linear_unit()
        .prop_flat_map(|unit| {
            (
                vec(free_axis(Just(unit).boxed()), 2..4),
                system_properties(),
            )
                .prop_filter_map("a system", |(axes, properties)| {
                    CoordinateSystem::new(Kind::Cartesian, properties, axes).ok()
                })
        })
        .boxed();
    let affine = build(Kind::Affine, vec(free_axis(linear_unit()), 2..4).boxed());
    let ordinal = build(
        Kind::Ordinal,
        vec(free_axis(Just(UnitOfMeasure::NONE).boxed()), 1..4).boxed(),
    );
    prop_oneof![4 => plane, 1 => affine, 1 => ordinal, 2 => map_plane(), 1 => vertical()].boxed()
}

/// A meridian for an axis from a pole.
pub fn meridian() -> Gen<Measure> {
    angle(-180.0, 180.0)
}
