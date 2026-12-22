//! Tests for axes and coordinate systems.

#![allow(clippy::unwrap_used)]

use projrs_core::CoreError;
use projrs_core::coordinate_system::{
    Axis, AxisDirection, AxisOrder, AxisProblem, CoordinateSystem, CoordinateSystemKind,
    RangeMeaning,
};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};

#[test]
fn directions_have_upstream_names() {
    for (direction, name) in [
        (AxisDirection::North, "north"),
        (AxisDirection::NorthNorthEast, "northNorthEast"),
        (AxisDirection::SouthSouthWest, "southSouthWest"),
        (AxisDirection::GeocentricX, "geocentricX"),
        (AxisDirection::ColumnPositive, "columnPositive"),
        (AxisDirection::DisplayLeft, "displayLeft"),
        (AxisDirection::CounterClockwise, "counterClockwise"),
        (AxisDirection::AwayFrom, "awayFrom"),
        (AxisDirection::Future, "future"),
        (AxisDirection::Unspecified, "unspecified"),
    ] {
        assert_eq!(direction.name(), name);
        assert_eq!(AxisDirection::from_name(name), Some(direction));
    }
    assert_eq!(AxisDirection::from_name("sideways"), None);
    assert_eq!(AxisDirection::ALL.len(), 40);
}

#[test]
fn ready_made_systems_match_upstream() {
    let summary = |system: &CoordinateSystem| -> Vec<(String, String, AxisDirection)> {
        let axes = system.axes().iter();
        axes.map(|axis| {
            (
                axis.properties().name().to_owned(),
                axis.abbreviation().to_owned(),
                axis.direction(),
            )
        })
        .collect()
    };
    let text = |name: &str, abbreviation: &str, direction| {
        (name.to_owned(), abbreviation.to_owned(), direction)
    };
    let system = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
    assert_eq!(system.kind(), CoordinateSystemKind::Ellipsoidal);
    assert_eq!(
        summary(&system),
        [
            text("Latitude", "lat", AxisDirection::North),
            text("Longitude", "lon", AxisDirection::East)
        ]
    );
    let system = CoordinateSystem::easting_northing(UnitOfMeasure::METRE);
    assert_eq!(system.kind(), CoordinateSystemKind::Cartesian);
    assert_eq!(
        summary(&system),
        [
            text("Easting", "E", AxisDirection::East),
            text("Northing", "N", AxisDirection::North)
        ]
    );
    let system = CoordinateSystem::geocentric(UnitOfMeasure::METRE);
    assert_eq!(system.axes()[2].direction(), AxisDirection::GeocentricZ);
    let system = CoordinateSystem::gravity_related_height(UnitOfMeasure::FOOT);
    assert_eq!(
        summary(&system),
        [text("Gravity-related height", "H", AxisDirection::Up)]
    );
    assert_eq!(system.axes()[0].unit(), &UnitOfMeasure::FOOT);
}

#[test]
fn the_number_of_axes_is_checked() {
    let axis = || {
        Axis::new(
            ObjectProperties::new("Easting"),
            "E",
            AxisDirection::East,
            UnitOfMeasure::METRE,
        )
    };
    let build =
        |kind, count| CoordinateSystem::new(kind, ObjectProperties::new(""), vec![axis(); count]);
    use CoordinateSystemKind::{Cartesian, Ellipsoidal, Ordinal, Spherical, Vertical};
    for (kind, count) in [
        (Cartesian, 2),
        (Cartesian, 3),
        (Ellipsoidal, 3),
        (Vertical, 1),
        (Ordinal, 5),
        (Ordinal, 0),
    ] {
        assert!(build(kind, count).is_ok(), "{kind:?} {count}");
    }
    for (kind, count) in [
        (Cartesian, 1),
        (Cartesian, 4),
        (Ellipsoidal, 1),
        (Vertical, 2),
        (Spherical, 1),
    ] {
        assert!(
            matches!(
                build(kind, count),
                Err(CoreError::InvalidCoordinateSystem { .. })
            ),
            "{kind:?} {count}"
        );
    }
}

#[test]
fn cartesian_axes_need_the_same_unit() {
    let axis = |unit| Axis::new(ObjectProperties::new("x"), "x", AxisDirection::East, unit);
    let axes = || vec![axis(UnitOfMeasure::METRE), axis(UnitOfMeasure::FOOT)];
    let empty = ObjectProperties::default;
    let cartesian = CoordinateSystemKind::Cartesian;
    let result = CoordinateSystem::new(cartesian, empty(), axes());
    let problem = AxisProblem::DifferentUnits;
    assert_eq!(
        result,
        Err(CoreError::InvalidCoordinateSystem {
            kind: cartesian,
            problem
        })
    );
    assert!(CoordinateSystem::with_any_units(cartesian, empty(), axes()).is_ok());
    assert!(CoordinateSystem::new(CoordinateSystemKind::Affine, empty(), axes()).is_ok());
    assert!(CoordinateSystem::with_any_units(cartesian, empty(), vec![]).is_err());
}

#[test]
fn axis_orders_are_recognized() {
    let (degree, metre) = (UnitOfMeasure::DEGREE, UnitOfMeasure::METRE);
    for (system, order) in [
        (
            CoordinateSystem::latitude_longitude(degree.clone()),
            AxisOrder::LatitudeLongitude,
        ),
        (
            CoordinateSystem::longitude_latitude(degree.clone()),
            AxisOrder::LongitudeLatitude,
        ),
        (
            CoordinateSystem::latitude_longitude_height(degree.clone(), metre.clone()),
            AxisOrder::LatitudeLongitudeHeight,
        ),
        (
            CoordinateSystem::longitude_latitude_height(degree, metre.clone()),
            AxisOrder::LongitudeLatitudeHeight,
        ),
        (CoordinateSystem::easting_northing(metre), AxisOrder::Other),
    ] {
        assert_eq!(system.axis_order(), order);
    }
}

#[test]
fn units_can_be_replaced() {
    let units = |system: &CoordinateSystem| -> Vec<String> {
        system
            .axes()
            .iter()
            .map(|axis| axis.unit().name().to_owned())
            .collect()
    };
    let system =
        CoordinateSystem::latitude_longitude_height(UnitOfMeasure::DEGREE, UnitOfMeasure::METRE);
    assert_eq!(
        units(&system.with_angular_unit(&UnitOfMeasure::GRAD)),
        ["grad", "grad", "metre"]
    );
    assert_eq!(
        units(&system.with_linear_unit(&UnitOfMeasure::FOOT)),
        ["degree", "degree", "foot"]
    );
    let pole = CoordinateSystem::north_pole(UnitOfMeasure::METRE).with_unit(&UnitOfMeasure::FOOT);
    assert_eq!(units(&pole), ["foot", "foot"]);
    let meridians: Vec<_> = pole
        .axes()
        .iter()
        .map(|axis| axis.meridian().unwrap().value())
        .collect();
    assert_eq!(meridians, [90.0, 180.0]);
    assert!(
        pole.axes()
            .iter()
            .all(|axis| axis.direction() == AxisDirection::South)
    );
    let pole = CoordinateSystem::south_pole(UnitOfMeasure::METRE);
    assert_eq!(pole.axes()[1].meridian().unwrap().value(), 0.0);
    assert!(
        pole.axes()
            .iter()
            .all(|axis| axis.direction() == AxisDirection::North)
    );
}

#[test]
fn systems_are_compared() {
    let metre = || UnitOfMeasure::METRE;
    let system = CoordinateSystem::easting_northing(metre());
    assert!(system.is_equivalent_to(&system, Criterion::Strict));
    let swapped = CoordinateSystem::northing_easting(metre());
    assert!(!system.is_equivalent_to(&swapped, Criterion::Equivalent));
    assert!(!system.is_equivalent_to(
        &system.with_unit(&UnitOfMeasure::FOOT),
        Criterion::Equivalent
    ));
    let axis = |name: &str, abbreviation: &str, direction, unit| {
        Axis::new(ObjectProperties::new(name), abbreviation, direction, unit)
    };
    let build =
        |kind, axes| CoordinateSystem::new(kind, ObjectProperties::default(), axes).unwrap();
    let metres = || UnitOfMeasure::new("metres", 1.0, UnitKind::Linear);
    let axes = |x: &str, unit: UnitOfMeasure| {
        vec![
            axis("Easting", x, AxisDirection::East, unit.clone()),
            axis("Northing", "N", AxisDirection::North, unit),
        ]
    };
    for other in [axes("X", metre()), axes("E", metres())] {
        let other = build(CoordinateSystemKind::Cartesian, other);
        assert!(!system.is_equivalent_to(&other, Criterion::Strict));
        assert!(system.is_equivalent_to(&other, Criterion::Equivalent));
    }
    let three = CoordinateSystem::latitude_longitude_height(UnitOfMeasure::DEGREE, metre());
    let two = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
    assert!(!two.is_equivalent_to(&three, Criterion::Equivalent));
    assert!(!three.is_equivalent_to(&two, Criterion::Equivalent));
    let affine = build(CoordinateSystemKind::Affine, axes("E", metre()));
    assert!(!system.is_equivalent_to(&affine, Criterion::Equivalent));
    let geocentric = CoordinateSystem::geocentric(metre());
    assert!(!system.is_equivalent_to(&geocentric, Criterion::Equivalent));
}

#[test]
fn names_for_wkt() {
    let kind = CoordinateSystemKind::TemporalCount;
    assert_eq!(
        (kind.name(), kind.wkt2_2015_name()),
        ("TemporalCount", "temporal")
    );
    let kind = CoordinateSystemKind::Cartesian;
    assert_eq!(
        (kind.name(), kind.wkt2_2015_name()),
        ("Cartesian", "Cartesian")
    );
    assert_eq!(
        AxisDirection::from_name("NORTH"),
        Some(AxisDirection::North)
    );
    assert_eq!(
        RangeMeaning::from_name("WrapAround"),
        Some(RangeMeaning::Wraparound)
    );
    assert_eq!(RangeMeaning::from_name("x"), None);
    let axis = Axis::new(
        ObjectProperties::new("x"),
        "x",
        AxisDirection::East,
        UnitOfMeasure::DEGREE,
    )
    .with_range(Some(0.0), Some(360.0), Some(RangeMeaning::Wraparound));
    assert_eq!((axis.minimum(), axis.maximum()), (Some(0.0), Some(360.0)));
    assert_eq!(
        axis.range_meaning().map(RangeMeaning::name),
        Some("wraparound")
    );
}

#[test]
fn every_direction_has_the_name_of_upstream() {
    let names = [
        (AxisDirection::North, "north"),
        (AxisDirection::NorthNorthEast, "northNorthEast"),
        (AxisDirection::NorthEast, "northEast"),
        (AxisDirection::EastNorthEast, "eastNorthEast"),
        (AxisDirection::East, "east"),
        (AxisDirection::EastSouthEast, "eastSouthEast"),
        (AxisDirection::SouthEast, "southEast"),
        (AxisDirection::SouthSouthEast, "southSouthEast"),
        (AxisDirection::South, "south"),
        (AxisDirection::SouthSouthWest, "southSouthWest"),
        (AxisDirection::SouthWest, "southWest"),
        (AxisDirection::WestSouthWest, "westSouthWest"),
        (AxisDirection::West, "west"),
        (AxisDirection::WestNorthWest, "westNorthWest"),
        (AxisDirection::NorthWest, "northWest"),
        (AxisDirection::NorthNorthWest, "northNorthWest"),
        (AxisDirection::Up, "up"),
        (AxisDirection::Down, "down"),
        (AxisDirection::GeocentricX, "geocentricX"),
        (AxisDirection::GeocentricY, "geocentricY"),
        (AxisDirection::GeocentricZ, "geocentricZ"),
        (AxisDirection::ColumnPositive, "columnPositive"),
        (AxisDirection::ColumnNegative, "columnNegative"),
        (AxisDirection::RowPositive, "rowPositive"),
        (AxisDirection::RowNegative, "rowNegative"),
        (AxisDirection::DisplayRight, "displayRight"),
        (AxisDirection::DisplayLeft, "displayLeft"),
        (AxisDirection::DisplayUp, "displayUp"),
        (AxisDirection::DisplayDown, "displayDown"),
        (AxisDirection::Forward, "forward"),
        (AxisDirection::Aft, "aft"),
        (AxisDirection::Port, "port"),
        (AxisDirection::Starboard, "starboard"),
        (AxisDirection::Clockwise, "clockwise"),
        (AxisDirection::CounterClockwise, "counterClockwise"),
        (AxisDirection::Towards, "towards"),
        (AxisDirection::AwayFrom, "awayFrom"),
        (AxisDirection::Future, "future"),
        (AxisDirection::Past, "past"),
        (AxisDirection::Unspecified, "unspecified"),
    ];
    assert_eq!(
        names.map(|(direction, _)| direction.name()),
        names.map(|(_, name)| name)
    );
}

#[test]
fn unusual_axes() {
    let westing = CoordinateSystem::westing_southing(UnitOfMeasure::METRE);
    let parts: Vec<_> = westing
        .axes()
        .iter()
        .map(|axis| {
            (
                axis.properties().name(),
                axis.abbreviation(),
                axis.direction().name(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        [("Easting", "Y", "west"), ("Northing", "X", "south")]
    );
    let longitude = Measure::new(45.0, UnitOfMeasure::DEGREE);
    let axis = westing.axes()[0]
        .clone()
        .with_meridian(longitude.clone())
        .with_range(None, None, Some(RangeMeaning::Exact));
    assert_eq!(axis.meridian(), Some(&longitude));
    assert_eq!(axis.range_meaning(), Some(RangeMeaning::Exact));
    assert_eq!(RangeMeaning::Exact.name(), "exact");
}

// Upstream: test_crs.cpp cs.CartesianCS
#[test]
fn cartesian_axes_must_share_a_unit() {
    let axis = |name, short, direction, unit| {
        Axis::new(ObjectProperties::new(name), short, direction, unit)
    };
    let east = axis("Easting", "X", AxisDirection::East, UnitOfMeasure::METRE);
    let north = axis("Northing", "Y", AxisDirection::North, UnitOfMeasure::METRE);
    let up = axis("Height", "H", AxisDirection::Up, UnitOfMeasure::METRE);
    let up_in_feet = axis("Height", "H", AxisDirection::Up, UnitOfMeasure::FOOT);
    let kind = CoordinateSystemKind::Cartesian;
    let create = |axes: &[&Axis]| {
        let axes = axes.iter().map(|&axis| axis.clone()).collect();
        CoordinateSystem::new(kind, ObjectProperties::new(""), axes)
    };
    let create_any = |axes: &[&Axis]| {
        let axes = axes.iter().map(|&axis| axis.clone()).collect();
        CoordinateSystem::with_any_units(kind, ObjectProperties::new(""), axes)
    };
    assert!(create(&[&east, &north]).is_ok());
    assert!(create(&[&east, &north, &up]).is_ok());
    assert!(create(&[&east, &up_in_feet]).is_err());
    assert!(create_any(&[&east, &up_in_feet]).is_ok());
    assert!(create(&[&east, &north, &up_in_feet]).is_err());
    assert!(create_any(&[&east, &north, &up_in_feet]).is_ok());
}
